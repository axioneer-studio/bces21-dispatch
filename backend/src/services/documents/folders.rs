//! Dossiers de la page Documents.

use std::collections::HashSet;

use super::{
    clean_name, delete_tree, descendant_ids, drop_objects, existing_folder, folder, name_conflict,
    require_manage, same_name, user_names,
};
use crate::errors::{AppError, AppResult};
use crate::models::document::{Document, DocumentFolder};
use crate::models::grade::Grade;
use crate::services::access::CurrentUser;
use crate::state::AppState;
use crate::utils::patch::Patch;
use crate::views::documents::DocumentFolderOut;

/// Changements d'un dossier ; absents : inchangés.
pub struct FolderChanges {
    pub name: Option<String>,
    /// `Null` : à la racine.
    pub parent_id: Patch<i32>,
    pub grade_ids: Option<Vec<i32>>,
}

async fn ensure_name_free(
    db: impl sqlx::PgExecutor<'_>,
    parent_id: Option<i32>,
    name: &str,
    exclude: Option<i32>,
) -> AppResult<()> {
    let siblings = DocumentFolder::children(db, parent_id).await?;
    if siblings
        .iter()
        .any(|sibling| same_name(&sibling.name, name) && Some(sibling.id) != exclude)
    {
        return Err(AppError::conflict(format!(
            "Un dossier « {name} » existe déjà ici."
        )));
    }
    Ok(())
}

pub async fn create_folder(
    state: &AppState,
    user: &CurrentUser,
    name: &str,
    parent_id: Option<i32>,
) -> AppResult<DocumentFolderOut> {
    require_manage(&state.db, user).await?;
    let name = clean_name(name, 120)?;
    folder(&state.db, parent_id).await?;
    ensure_name_free(&state.db, parent_id, &name, None).await?;
    let created = DocumentFolder::insert(&state.db, &name, parent_id, user.id())
        .await
        .map_err(name_conflict)?;
    Ok(DocumentFolderOut::new(
        &created,
        &user_names(&state.db, [Some(user.id())]).await?,
    ))
}

pub async fn update_folder(
    state: &AppState,
    user: &CurrentUser,
    folder_id: i32,
    changes: FolderChanges,
) -> AppResult<DocumentFolderOut> {
    require_manage(&state.db, user).await?;
    let mut current = existing_folder(&state.db, folder_id).await?;
    let name = match &changes.name {
        Some(name) => clean_name(name, 120)?,
        None => current.name.clone(),
    };
    let parent_id = if changes.parent_id.is_set() {
        changes.parent_id.into_value()
    } else {
        current.parent_id
    };
    if parent_id != current.parent_id {
        folder(&state.db, parent_id).await?;
        let folders = DocumentFolder::all(&state.db).await?;
        if parent_id.is_some_and(|parent| descendant_ids(&folders, current.id).contains(&parent)) {
            return Err(AppError::unprocessable(
                "Un dossier ne peut pas aller dans lui-même ni dans un de ses sous-dossiers.",
            ));
        }
    }
    ensure_name_free(&state.db, parent_id, &name, Some(current.id)).await?;
    if let Some(grade_ids) = changes.grade_ids {
        let wanted: HashSet<i32> = grade_ids.into_iter().collect();
        let mut known: Vec<i32> = Grade::all(&state.db)
            .await?
            .into_iter()
            .map(|g| g.id)
            .filter(|id| wanted.contains(id))
            .collect();
        known.sort_unstable();
        current.grade_ids = serde_json::to_string(&known)
            .map_err(AppError::internal)?
            .replace(',', ", ");
    }
    current.name = name;
    current.parent_id = parent_id;
    let saved = current.save(&state.db).await.map_err(name_conflict)?;
    Ok(DocumentFolderOut::new(
        &saved,
        &user_names(&state.db, [saved.created_by_user_id]).await?,
    ))
}

/// Supprime le dossier, ses sous-dossiers et leurs fichiers.
pub async fn delete_folder(
    state: &AppState,
    user: &CurrentUser,
    folder_id: i32,
) -> AppResult<String> {
    require_manage(&state.db, user).await?;
    let current = existing_folder(&state.db, folder_id).await?;
    let mut tx = state.db.begin().await?;
    let folders = DocumentFolder::all(&mut *tx).await?;
    let ids = descendant_ids(&folders, current.id);
    let documents =
        Document::in_folders(&mut *tx, &ids.iter().copied().collect::<Vec<_>>()).await?;
    let keys = delete_tree(&mut tx, &folders, &ids, &documents).await?;
    tx.commit().await?;
    drop_objects(state, &keys).await;
    let count = documents.len();
    Ok(format!(
        "Dossier supprimé ({count} fichier{}).",
        if count > 1 { "s" } else { "" }
    ))
}
