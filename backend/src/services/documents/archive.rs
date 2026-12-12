//! Fichiers et dossiers choisis dans un ZIP (arborescence gardée), produit au
//! fil de l'eau : chaque fichier part dès qu'il est lu sur le S3, rien n'est
//! écrit sur le disque.

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use futures::SinkExt;
use futures::channel::mpsc;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use super::selection::{GONE, select};
use super::{descendant_ids, ensure_storage, free_name, hidden_folder_ids};
use crate::errors::{AppError, AppResult};
use crate::models::document::{Document, DocumentFolder};
use crate::services::access::CurrentUser;
use crate::services::document_search::extension_of;
use crate::state::AppState;
use crate::utils::url::content_disposition;

pub const MAX_ARCHIVE_BYTES: u64 = 500 * 1024 * 1024;
/// Déjà compressés : rangés tels quels dans le ZIP (plus rapide, pas plus lourd).
const STORED_EXTENSIONS: [&str; 20] = [
    "jpg", "jpeg", "png", "gif", "webp", "zip", "7z", "rar", "gz", "mp3", "mp4", "webm", "ogg",
    "docx", "xlsx", "pptx", "odt", "ods", "odp", "pdf",
];

/// Contenu du ZIP : fichiers (chemin, clé S3, taille) et dossiers vides.
#[derive(Debug, Default, PartialEq)]
struct Plan {
    entries: Vec<(String, String, u64)>,
    directories: Vec<String>,
    name: String,
}

/// Chemins uniques dans le ZIP : « rapport.pdf » deux fois dans un dossier
/// donne « rapport (2).pdf ».
#[derive(Default)]
struct Paths(HashSet<String>);

impl Paths {
    fn unique(&mut self, path: &str) -> String {
        let (directory, name) = path.rsplit_once('/').unwrap_or(("", path));
        let siblings: Vec<String> = self
            .0
            .iter()
            .filter(|existing| existing.rsplit_once('/').map_or("", |(dir, _)| dir) == directory)
            .map(|existing| {
                existing
                    .rsplit_once('/')
                    .map_or(existing.as_str(), |(_, n)| n)
                    .to_owned()
            })
            .collect();
        let name = free_name(name, &siblings);
        let full = if directory.is_empty() {
            name
        } else {
            format!("{directory}/{name}")
        };
        self.0.insert(full.clone());
        full
    }
}

fn plan(
    folders: &[DocumentFolder],
    chosen_folders: &[DocumentFolder],
    documents: &[Document],
    inside: &HashMap<i32, Vec<Document>>,
) -> Plan {
    let by_id: HashMap<i32, &DocumentFolder> = folders.iter().map(|f| (f.id, f)).collect();
    let chosen: HashSet<i32> = chosen_folders.iter().map(|f| f.id).collect();
    let has_chosen_ancestor = |mut folder_id: Option<i32>| {
        let mut seen = HashSet::new();
        while let Some(id) = folder_id {
            let Some(folder) = by_id.get(&id) else { break };
            if chosen.contains(&id) {
                return true;
            }
            if !seen.insert(id) {
                break;
            }
            folder_id = folder.parent_id;
        }
        false
    };
    let mut paths = Paths::default();
    let mut result = Plan::default();
    let tops: Vec<&DocumentFolder> = chosen_folders
        .iter()
        .filter(|f| !has_chosen_ancestor(f.parent_id))
        .collect();
    for top in &tops {
        let mut folder_paths: Vec<(i32, String)> = vec![(top.id, paths.unique(&top.name))];
        let mut pending: Vec<i32> = descendant_ids(folders, top.id)
            .into_iter()
            .filter(|id| *id != top.id)
            .collect();
        pending.sort_unstable();
        // Parents avant enfants : chemins construits de proche en proche.
        while !pending.is_empty() {
            let before = pending.len();
            pending.retain(|id| {
                let folder = by_id[id];
                let parent = folder_paths
                    .iter()
                    .find(|(pid, _)| Some(*pid) == folder.parent_id)
                    .map(|(_, p)| p.clone());
                match parent {
                    Some(parent) => {
                        folder_paths
                            .push((*id, paths.unique(&format!("{parent}/{}", folder.name))));
                        false
                    }
                    None => true,
                }
            });
            if pending.len() == before {
                break;
            }
        }
        let mut filled = HashSet::new();
        for (folder_id, path) in &folder_paths {
            for document in inside.get(folder_id).into_iter().flatten() {
                result.entries.push((
                    paths.unique(&format!("{path}/{}", document.name)),
                    document.object_key.clone(),
                    u64::try_from(document.size).unwrap_or(0),
                ));
                filled.insert(*folder_id);
            }
        }
        result.directories.extend(
            folder_paths
                .iter()
                .filter(|(id, _)| !filled.contains(id))
                .map(|(_, p)| p.clone()),
        );
    }
    for document in documents {
        if has_chosen_ancestor(document.folder_id) {
            continue; // Déjà dans un dossier choisi.
        }
        result.entries.push((
            paths.unique(&document.name),
            document.object_key.clone(),
            u64::try_from(document.size).unwrap_or(0),
        ));
    }
    result.name = if tops.len() == 1 && documents.is_empty() {
        format!("{}.zip", tops[0].name)
    } else {
        "Documents.zip".into()
    };
    result
}

/// Flux d'écriture sans retour en arrière : le ZIP y écrit, les octets sont
/// repris au fur et à mesure pour être envoyés.
#[derive(Clone, Default)]
struct Sink(Arc<Mutex<Vec<u8>>>);

impl Sink {
    fn take(&self) -> Vec<u8> {
        std::mem::take(
            &mut *self
                .0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        )
    }
}

impl Write for Sink {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .extend_from_slice(data);
        Ok(data.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

type Chunk = Result<Vec<u8>, std::io::Error>;

async fn produce(state: AppState, plan: Plan, mut sender: mpsc::Sender<Chunk>) {
    let sink = Sink::default();
    let mut writer = ZipWriter::new_stream(sink.clone());
    let deflated = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .compression_level(Some(6));
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for (path, key, _) in plan.entries {
        let data = match state.storage.get_bytes(&key).await {
            Ok(Some(data)) => data,
            Ok(None) => continue,
            Err(error) => {
                // En-têtes déjà partis : le téléchargement s'arrête (fichier
                // incomplet, signalé par le navigateur).
                tracing::error!(key, %error, "ZIP interrompu : fichier illisible sur le S3");
                let _ = sender.send(Err(std::io::Error::other("S3"))).await;
                return;
            }
        };
        let options = if STORED_EXTENSIONS.contains(&extension_of(&path).as_str()) {
            stored
        } else {
            deflated
        };
        let written = tokio::task::spawn_blocking(move || {
            writer.start_file(path, options)?;
            writer.write_all(&data)?;
            Ok::<_, zip::result::ZipError>(writer)
        })
        .await;
        writer = match written {
            Ok(Ok(writer)) => writer,
            Ok(Err(error)) => {
                tracing::error!(%error, "ZIP interrompu : écriture impossible");
                let _ = sender.send(Err(std::io::Error::other("ZIP"))).await;
                return;
            }
            Err(error) => {
                tracing::error!(%error, "ZIP interrompu : tâche d'écriture arrêtée");
                let _ = sender.send(Err(std::io::Error::other("ZIP"))).await;
                return;
            }
        };
        if sender.send(Ok(sink.take())).await.is_err() {
            return; // Téléchargement annulé.
        }
    }
    let finished = tokio::task::spawn_blocking(move || {
        for directory in plan.directories {
            writer.add_directory(format!("{directory}/"), stored)?;
        }
        writer.finish().map(|_| ())
    })
    .await;
    let chunk = match finished {
        Ok(Ok(())) => Ok(sink.take()),
        Ok(Err(error)) => {
            tracing::error!(%error, "ZIP interrompu : fin d'archive impossible");
            Err(std::io::Error::other("ZIP"))
        }
        Err(error) => {
            tracing::error!(%error, "ZIP interrompu : tâche d'écriture arrêtée");
            Err(std::io::Error::other("ZIP"))
        }
    };
    let _ = sender.send(chunk).await;
}

/// Ouvert à tous les comptes qui lisent les documents. `check` : vérifie
/// seulement la sélection (existe, pas trop lourde), sans construire le ZIP.
pub async fn archive(
    state: &AppState,
    user: &CurrentUser,
    folder_ids: &[i32],
    document_ids: &[i32],
    check: bool,
) -> AppResult<Response> {
    ensure_storage(state)?;
    let selection = select(&mut *state.db.acquire().await?, folder_ids, document_ids).await?;
    let hidden = hidden_folder_ids(&state.db, user, &selection.folders).await?;
    if selection
        .chosen_folders
        .iter()
        .any(|f| hidden.contains(&f.id))
        || selection
            .documents
            .iter()
            .any(|d| d.folder_id.is_some_and(|id| hidden.contains(&id)))
    {
        return Err(AppError::not_found(GONE));
    }
    // Les sous-dossiers réservés à d'autres grades, rôles ou pôles restent hors du ZIP.
    let folders: Vec<DocumentFolder> = selection
        .folders
        .into_iter()
        .filter(|f| !hidden.contains(&f.id))
        .collect();
    let mut tree: HashSet<i32> = HashSet::new();
    for chosen in &selection.chosen_folders {
        tree.extend(descendant_ids(&folders, chosen.id));
    }
    let mut inside: HashMap<i32, Vec<Document>> = HashMap::new();
    if !tree.is_empty() {
        for document in
            Document::in_folders(&state.db, &tree.into_iter().collect::<Vec<_>>()).await?
        {
            if let Some(folder_id) = document.folder_id {
                inside.entry(folder_id).or_default().push(document);
            }
        }
    }
    let plan = plan(
        &folders,
        &selection.chosen_folders,
        &selection.documents,
        &inside,
    );
    let total: u64 = plan.entries.iter().map(|(_, _, size)| size).sum();
    if total > MAX_ARCHIVE_BYTES {
        return Err(AppError::payload_too_large(format!(
            "Sélection trop lourde pour un ZIP : {} Mo au plus.",
            MAX_ARCHIVE_BYTES / (1024 * 1024)
        )));
    }
    if check {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/zip"),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&content_disposition("attachment", &plan.name))
            .map_err(AppError::internal)?,
    );
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    let (sender, receiver) = mpsc::channel::<Chunk>(2);
    tokio::spawn(produce(state.clone(), plan, sender));
    Ok((headers, Body::from_stream(receiver)).into_response())
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;

    fn folder(id: i32, name: &str, parent_id: Option<i32>) -> DocumentFolder {
        DocumentFolder {
            id,
            name: name.into(),
            parent_id,
            created_by_user_id: None,
            grade_ids: "[]".into(),
            role_ids: "[]".into(),
            pole_ids: "[]".into(),
            members_can_edit: false,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    fn document(id: i32, name: &str, folder_id: Option<i32>) -> Document {
        Document {
            id,
            folder_id,
            name: name.into(),
            object_key: format!("documents/{id}"),
            content_type: "application/pdf".into(),
            size: 10,
            content_indexed: false,
            ocr_pending: false,
            created_by_user_id: None,
            updated_by_user_id: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    #[test]
    fn plans_keep_the_tree_and_unique_names() {
        let folders = vec![
            folder(1, "Protocoles", None),
            folder(2, "Vide", Some(1)),
            folder(3, "Sous", Some(1)),
        ];
        let inside = HashMap::from([
            (1, vec![document(10, "a.pdf", Some(1))]),
            (3, vec![document(11, "b.pdf", Some(3))]),
        ]);
        let chosen = vec![folders[0].clone(), folders[2].clone()];
        let loose = vec![
            document(12, "Protocoles", None),
            document(10, "a.pdf", Some(1)),
        ];
        let plan = plan(&folders, &chosen, &loose, &inside);
        let paths: Vec<&str> = plan.entries.iter().map(|(p, _, _)| p.as_str()).collect();
        assert_eq!(
            paths,
            vec![
                "Protocoles/a.pdf",
                "Protocoles/Sous/b.pdf",
                "Protocoles (2)"
            ]
        );
        assert_eq!(plan.directories, vec!["Protocoles/Vide"]);
        assert_eq!(plan.name, "Documents.zip");
        let alone = super::plan(&folders, &chosen, &[], &inside);
        assert_eq!(alone.name, "Protocoles.zip");
    }

    #[tokio::test]
    async fn the_stream_is_a_valid_zip() {
        let sink = Sink::default();
        let mut writer = ZipWriter::new_stream(sink.clone());
        writer
            .start_file("a.txt", SimpleFileOptions::default())
            .unwrap();
        writer.write_all(b"bonjour").unwrap();
        writer
            .add_directory("vide/", SimpleFileOptions::default())
            .unwrap();
        writer.finish().unwrap();
        let bytes = sink.take();
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        assert_eq!(archive.len(), 2);
        let mut text = String::new();
        std::io::Read::read_to_string(&mut archive.by_name("a.txt").unwrap(), &mut text).unwrap();
        assert_eq!(text, "bonjour");
    }
}
