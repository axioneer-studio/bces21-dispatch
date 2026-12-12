//! Rangement des rapports d'autopsie dans les Documents : le dossier
//! « Rapports d'autopsie » (retrouvé, créé ou réservé) et le PDF généré
//! (nouveau document, ou nouveau contenu du précédent).

use crate::errors::{AppError, AppResult};
use crate::models::document::{Document, DocumentContent, DocumentFolder};
use crate::models::role::Role;
use crate::models::setting::ApplicationSetting;
use crate::models::training::Training;
use crate::services::access::CurrentUser;
use crate::services::access::training_rights::FORENSIC;
use crate::services::document_search::{extract_text, needs_ocr};
use crate::services::documents::{
    self, clean_name, document_names, drop_objects, free_name, indexing, name_conflict, same_name,
};
use crate::state::AppState;

const FOLDER_SETTING: &str = "autopsy_reports_folder_id";
const FOLDER_NAME: &str = "Rapports d'autopsie";

fn id_list(ids: impl IntoIterator<Item = i32>) -> String {
    let mut ids: Vec<i32> = ids.into_iter().collect();
    ids.sort_unstable();
    ids.dedup();
    serde_json::to_string(&ids).unwrap_or_else(|_| "[]".to_owned())
}

/// Dossier « Rapports d'autopsie » (à la racine) : celui mémorisé, sinon un
/// dossier de ce nom déjà présent, sinon un nouveau, réservé par défaut aux
/// pôles de légistes et aux rôles qui ont la page Direction. Ceux qui le
/// voient peuvent en modifier le contenu (« les membres peuvent modifier »).
async fn reports_folder(state: &AppState, user: &CurrentUser) -> AppResult<i32> {
    if let Some(id) = ApplicationSetting::get(&state.db, FOLDER_SETTING)
        .await?
        .and_then(|value| value.trim().parse::<i32>().ok())
        && DocumentFolder::find(&state.db, id).await?.is_some()
    {
        return Ok(id);
    }
    let existing = |folders: Vec<DocumentFolder>| {
        folders
            .into_iter()
            .find(|folder| same_name(&folder.name, FOLDER_NAME))
    };
    let folder = match existing(DocumentFolder::children(&state.db, None).await?) {
        Some(folder) => folder,
        None => match DocumentFolder::insert(&state.db, FOLDER_NAME, None, user.id()).await {
            Ok(folder) => folder,
            // Créé au même moment par une autre génération.
            Err(error) if crate::errors::is_unique_violation(&error) => {
                existing(DocumentFolder::children(&state.db, None).await?)
                    .ok_or_else(|| AppError::from(error))?
            }
            Err(error) => return Err(error.into()),
        },
    };
    // Nouveau dossier, ou dossier du même nom repris alors qu'il est ouvert à
    // tous : les rapports ne doivent pas devenir visibles de tout le service.
    let id = if folder_is_open(&folder) {
        restrict_to_autopsy(state, folder).await?
    } else if !folder.members_can_edit {
        // Dossier du même nom déjà réservé : ceux qui le voient le modifient.
        let mut folder = folder;
        folder.members_can_edit = true;
        folder.save(&state.db).await?.id
    } else {
        folder.id
    };
    ApplicationSetting::set(&state.db, FOLDER_SETTING, &id.to_string()).await?;
    Ok(id)
}

fn folder_is_open(folder: &DocumentFolder) -> bool {
    use crate::views::documents::{folder_grade_ids, folder_pole_ids, folder_role_ids};
    folder_grade_ids(folder).is_empty()
        && folder_role_ids(folder).is_empty()
        && folder_pole_ids(folder).is_empty()
}

/// Réserve le dossier aux pôles de légistes et aux rôles qui ont la page
/// Direction (Direction, EM), qui peuvent aussi en modifier le contenu.
async fn restrict_to_autopsy(state: &AppState, mut folder: DocumentFolder) -> AppResult<i32> {
    let poles = Training::general(&state.db)
        .await?
        .into_iter()
        .filter(|training| {
            training
                .permission_list()
                .iter()
                .any(|permission| permission == FORENSIC)
        });
    let roles = Role::all(&state.db)
        .await?
        .into_iter()
        .filter(|role| role.page_list().iter().any(|page| page == "direction"));
    folder.pole_ids = id_list(poles.map(|training| training.id));
    folder.role_ids = id_list(roles.map(|role| role.id));
    folder.members_can_edit = true;
    Ok(folder.save(&state.db).await?.id)
}

/// Range le PDF dans les Documents : nouveau contenu du document précédent
/// s'il existe encore (renommé si le nom attendu est libre), sinon nouveau
/// document dans le dossier des rapports.
pub(super) async fn store_document(
    state: &AppState,
    user: &CurrentUser,
    previous: Option<i32>,
    wanted: &str,
    data: Vec<u8>,
) -> AppResult<Document> {
    let wanted = clean_name(wanted, 200)?;
    let current = match previous {
        Some(id) => Document::find(&state.db, id).await?,
        None => None,
    };
    let (folder_id, name) = match &current {
        Some(document) => {
            let taken = document_names(&state.db, document.folder_id, Some(document.id)).await?;
            let name = if taken.iter().any(|existing| same_name(existing, &wanted)) {
                document.name.clone()
            } else {
                wanted
            };
            (document.folder_id, name)
        }
        None => {
            let folder_id = reports_folder(state, user).await?;
            let taken = document_names(&state.db, Some(folder_id), None).await?;
            (Some(folder_id), free_name(&wanted, &taken))
        }
    };
    // Texte du PDF pour la recherche des Documents (OCR inutile en principe).
    let (data, extracted, pending) = {
        let name = name.clone();
        tokio::task::spawn_blocking(move || {
            let extracted = extract_text(&name, &data, false);
            let pending = needs_ocr(&name, &data, &extracted.original);
            (data, extracted, pending)
        })
        .await
        .map_err(AppError::internal)?
    };
    let size = i32::try_from(data.len()).unwrap_or(i32::MAX);
    let kind = "application/pdf";
    let key = documents::store(state, data, kind).await?;
    let content = DocumentContent {
        name: &name,
        object_key: &key,
        content_type: kind,
        size,
        search_text: &extracted.text,
        content_text: &extracted.original,
        content_indexed: extracted.indexed,
        ocr_pending: pending,
    };
    let saved = match &current {
        Some(document) => {
            Document::replace_content(&state.db, document.id, &content, user.id()).await
        }
        None => Document::insert(&state.db, folder_id, &content, user.id()).await,
    };
    let saved = match saved {
        Ok(saved) => saved,
        Err(error) => {
            drop_objects(state, std::slice::from_ref(&key)).await;
            return Err(name_conflict(error));
        }
    };
    if let Some(document) = current {
        drop_objects(state, &[document.object_key]).await;
    }
    if saved.ocr_pending {
        indexing::schedule(state, vec![saved.id]);
    }
    Ok(saved)
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;

    #[test]
    fn id_lists_are_sorted_and_unique() {
        assert_eq!(id_list([3, 1, 3]), "[1,3]");
        assert_eq!(id_list([]), "[]");
    }

    #[test]
    fn open_folder_has_no_restriction() {
        let mut folder = DocumentFolder {
            id: 1,
            name: FOLDER_NAME.into(),
            parent_id: None,
            created_by_user_id: None,
            grade_ids: "[]".into(),
            role_ids: "[]".into(),
            pole_ids: "[]".into(),
            members_can_edit: false,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        assert!(folder_is_open(&folder));
        folder.role_ids = "[4]".into();
        assert!(!folder_is_open(&folder));
    }
}
