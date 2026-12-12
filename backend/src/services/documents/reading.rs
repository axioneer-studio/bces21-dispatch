//! Lecture des documents : page, téléchargement et recherche.

use std::collections::HashMap;

use axum::body::Body;
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::{IntoResponse, Response};

use super::{
    MAX_SEARCH_RESULTS, MAX_UPLOAD_BYTES, Rights, document, ensure_storage, hidden_folder_ids,
    not_found_if_hidden, user_names,
};
use crate::errors::{AppError, AppResult};
use crate::models::document::{Document, DocumentFolder};
use crate::models::grade::Grade;
use crate::models::role::Role;
use crate::models::training::Training;
use crate::services::access::CurrentUser;
use crate::services::document_search::{
    Candidate, CompiledQuery, extension_of, normalize, parse_query,
};
use crate::state::AppState;
use crate::utils::fields::casefold;
use crate::utils::number::py_round;
use crate::utils::url::content_disposition;
use crate::views::documents::{
    DocumentFolderOut, DocumentGradeOut, DocumentOut, DocumentPoleOut, DocumentRoleOut,
    DocumentSearchOut, DocumentSearchResult, DocumentsPageOut, previewable,
};

pub async fn page(state: &AppState, user: &CurrentUser) -> AppResult<DocumentsPageOut> {
    let folders = DocumentFolder::all(&state.db).await?;
    let rights = Rights::load(&state.db, user, &folders).await?;
    let hidden = rights.hidden();
    let folders: Vec<DocumentFolder> = folders
        .into_iter()
        .filter(|f| !hidden.contains(&f.id))
        .collect();
    let documents: Vec<Document> = Document::all(&state.db)
        .await?
        .into_iter()
        .filter(|d| d.folder_id.is_none_or(|id| !hidden.contains(&id)))
        .collect();
    let manager = rights.manager;
    let (grades, roles, poles) = if manager {
        (
            Grade::all(&state.db).await?,
            Role::all(&state.db).await?,
            Training::general(&state.db).await?,
        )
    } else {
        (Vec::new(), Vec::new(), Vec::new())
    };
    let names = user_names(
        &state.db,
        folders.iter().map(|f| f.created_by_user_id).chain(
            documents
                .iter()
                .flat_map(|d| [d.created_by_user_id, d.updated_by_user_id]),
        ),
    )
    .await?;
    let mut folder_views: Vec<DocumentFolderOut> = folders
        .iter()
        .map(|f| DocumentFolderOut::new(f, &names))
        .collect();
    folder_views.sort_by_cached_key(|f| casefold(&f.name));
    let mut document_views: Vec<DocumentOut> = documents
        .iter()
        .map(|d| DocumentOut::new(d, &names))
        .collect();
    document_views.sort_by_cached_key(|d| casefold(&d.name));
    Ok(DocumentsPageOut {
        folders: folder_views,
        documents: document_views,
        can_manage: manager,
        editable_folder_ids: rights.editable_ids(),
        max_upload_bytes: MAX_UPLOAD_BYTES as u64,
        grades: grades.iter().map(DocumentGradeOut::from).collect(),
        roles: roles.iter().map(DocumentRoleOut::from).collect(),
        poles: poles.iter().map(DocumentPoleOut::from).collect(),
    })
}

/// Fichier servi par l'API : ouvert dans le navigateur (`inline`, formats sans
/// script seulement) ou téléchargé.
pub async fn download(
    state: &AppState,
    user: &CurrentUser,
    document_id: i32,
    inline: bool,
) -> AppResult<Response> {
    ensure_storage(state)?;
    let document = document(&state.db, document_id).await?;
    let folders = DocumentFolder::all(&state.db).await?;
    not_found_if_hidden(
        &hidden_folder_ids(&state.db, user, &folders).await?,
        document.folder_id,
        "Document",
    )?;
    let object = state
        .storage
        .get_stream(&document.object_key)
        .await
        .map_err(|error| AppError::bad_gateway(error.0))?
        .ok_or_else(|| AppError::not_found("Fichier introuvable sur le stockage."))?;
    let show = inline && previewable(&document.content_type);
    let mut headers = HeaderMap::new();
    let disposition =
        content_disposition(if show { "inline" } else { "attachment" }, &document.name);
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&disposition).map_err(AppError::internal)?,
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    if show && document.content_type != "application/pdf" {
        // Ouvert dans le navigateur : aucun script, même si le fichier en
        // contenait. Pas pour le PDF : Chrome refuse d'afficher un PDF « sandbox ».
        headers.insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(
                "sandbox; default-src 'none'; img-src 'self' data:; media-src 'self'; style-src 'unsafe-inline'",
            ),
        );
    }
    if show {
        // Visionneuse de la page : affichage dans un cadre du même site seulement.
        headers.insert(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("SAMEORIGIN"),
        );
    }
    let media_type = if show {
        document.content_type.as_str()
    } else {
        "application/octet-stream"
    };
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(media_type).map_err(AppError::internal)?,
    );
    if let Some(length) = object.content_length.and_then(|l| u64::try_from(l).ok()) {
        headers.insert(header::CONTENT_LENGTH, HeaderValue::from(length));
    }
    let body = Body::from_stream(tokio_util::io::ReaderStream::new(
        object.body.into_async_read(),
    ));
    Ok((headers, body).into_response())
}

/// Dossiers parents, de la racine au dossier `folder_id`.
fn path_of(by_id: &HashMap<i32, &DocumentFolder>, mut folder_id: Option<i32>) -> Vec<String> {
    let mut path = Vec::new();
    let mut seen = std::collections::HashSet::new();
    while let Some(id) = folder_id {
        let Some(folder) = by_id.get(&id) else { break };
        if !seen.insert(id) {
            break;
        }
        path.insert(0, folder.name.clone());
        folder_id = folder.parent_id;
    }
    path
}

pub async fn search(
    state: &AppState,
    user: &CurrentUser,
    raw_query: &str,
) -> AppResult<DocumentSearchOut> {
    let query = parse_query(raw_query);
    if query.is_empty() {
        return Ok(DocumentSearchOut {
            query: raw_query.to_owned(),
            results: Vec::new(),
            total: 0,
        });
    }
    let compiled = CompiledQuery::new(&query);
    let all_folders = DocumentFolder::all(&state.db).await?;
    let hidden = hidden_folder_ids(&state.db, user, &all_folders).await?;
    let folders: Vec<&DocumentFolder> = all_folders
        .iter()
        .filter(|f| !hidden.contains(&f.id))
        .collect();
    let by_id: HashMap<i32, &DocumentFolder> = folders.iter().map(|f| (f.id, *f)).collect();
    let mut results: Vec<DocumentSearchResult> = Vec::new();
    if query.extensions.is_empty() {
        for folder in &folders {
            let parents = path_of(&by_id, folder.parent_id);
            let path = normalize(&parents.join(" "));
            if let Some(found) = compiled.score(&Candidate {
                name: &folder.name,
                path: &path,
                ..Default::default()
            }) {
                results.push(DocumentSearchResult {
                    kind: "folder",
                    id: folder.id,
                    name: folder.name.clone(),
                    path: parents,
                    folder_id: folder.parent_id,
                    snippet: None,
                    // Un dossier au nom exact passe devant.
                    score: found.score + 0.5,
                    matched: found.matched,
                    document: None,
                });
            }
        }
    }
    let documents = Document::all_with_text(&state.db).await?;
    let mut matched = Vec::new();
    for item in &documents {
        if item
            .document
            .folder_id
            .is_some_and(|id| hidden.contains(&id))
        {
            continue;
        }
        let parents = path_of(&by_id, item.document.folder_id);
        let path = normalize(&parents.join(" "));
        let extension = extension_of(&item.document.name);
        let candidate = Candidate {
            name: &item.document.name,
            path: &path,
            content: &item.search_text,
            extension: &extension,
            original: &item.content_text,
        };
        if let Some(found) = compiled.score(&candidate) {
            matched.push((&item.document, found, parents));
        }
    }
    let names = user_names(
        &state.db,
        matched
            .iter()
            .flat_map(|(d, _, _)| [d.created_by_user_id, d.updated_by_user_id]),
    )
    .await?;
    for (document, found, parents) in matched {
        results.push(DocumentSearchResult {
            kind: "document",
            id: document.id,
            name: document.name.clone(),
            path: parents,
            folder_id: document.folder_id,
            snippet: found.snippet,
            score: py_round(found.score, 2),
            matched: found.matched,
            document: Some(DocumentOut::new(document, &names)),
        });
    }
    results.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| casefold(&a.name).cmp(&casefold(&b.name)))
    });
    let total = results.len();
    results.truncate(MAX_SEARCH_RESULTS);
    Ok(DocumentSearchOut {
        query: raw_query.to_owned(),
        results,
        total,
    })
}
