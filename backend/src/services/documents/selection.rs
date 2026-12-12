//! Actions groupées (sélection multiple) : déplacer et supprimer, tout ou rien.

use std::collections::HashSet;

use super::{
    Rights, delete_tree, descendant_ids, drop_objects, folder, name_conflict, rights, user_names,
};
use crate::errors::{AppError, AppResult};
use crate::models::document::{Document, DocumentFolder};
use crate::services::access::CurrentUser;
use crate::state::AppState;
use crate::utils::fields::casefold;
use crate::views::documents::{DocumentBulkMoveOut, DocumentFolderOut, DocumentOut};

pub const GONE: &str = "Un des éléments sélectionnés n'existe plus : rechargez la page.";

/// Éléments choisis : tous les dossiers, les dossiers choisis (sans doublon,
/// dans l'ordre donné) et les fichiers choisis ; 404 si l'un n'existe plus.
pub struct Selection {
    pub folders: Vec<DocumentFolder>,
    pub chosen_folders: Vec<DocumentFolder>,
    pub documents: Vec<Document>,
}

pub async fn select(
    conn: &mut sqlx::PgConnection,
    folder_ids: &[i32],
    document_ids: &[i32],
) -> AppResult<Selection> {
    if folder_ids.is_empty() && document_ids.is_empty() {
        return Err(AppError::unprocessable("Aucun élément sélectionné."));
    }
    let folders = DocumentFolder::all(&mut *conn).await?;
    let mut seen = HashSet::new();
    let unique_folders: Vec<i32> = folder_ids
        .iter()
        .copied()
        .filter(|id| seen.insert(*id))
        .collect();
    let chosen_folders: Vec<DocumentFolder> = unique_folders
        .iter()
        .filter_map(|id| folders.iter().find(|f| f.id == *id).cloned())
        .collect();
    let unique_documents: Vec<i32> = document_ids
        .iter()
        .copied()
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let documents = if unique_documents.is_empty() {
        Vec::new()
    } else {
        Document::by_ids(&mut *conn, &unique_documents).await?
    };
    if chosen_folders.len() != unique_folders.len() || documents.len() != unique_documents.len() {
        return Err(AppError::not_found(GONE));
    }
    Ok(Selection {
        folders,
        chosen_folders,
        documents,
    })
}

/// Chaque élément choisi doit être modifiable là où il est (404 pour ce que le
/// compte ne voit pas).
fn require_editable(rights: &Rights, selection: &Selection) -> AppResult<()> {
    if rights.manager {
        return Ok(());
    }
    for chosen in &selection.chosen_folders {
        if rights.hidden().contains(&chosen.id) {
            return Err(AppError::not_found(GONE));
        }
        rights.require_edit_folder(&selection.folders, chosen)?;
    }
    for document in &selection.documents {
        if document
            .folder_id
            .is_some_and(|id| rights.hidden().contains(&id))
        {
            return Err(AppError::not_found(GONE));
        }
        rights.require_edit_in(document.folder_id)?;
    }
    Ok(())
}

/// « « a », « b », « c », « d » et 2 autre(s) ».
fn quoted_list(names: &[String]) -> String {
    const LIMIT: usize = 4;
    let shown = names
        .iter()
        .take(LIMIT)
        .map(|name| format!("« {name} »"))
        .collect::<Vec<_>>()
        .join(", ");
    if names.len() > LIMIT {
        format!("{shown} et {} autre(s)", names.len() - LIMIT)
    } else {
        shown
    }
}

/// Déplace plusieurs fichiers et dossiers d'un coup : tout ou rien.
pub async fn bulk_move(
    state: &AppState,
    user: &CurrentUser,
    folder_ids: &[i32],
    document_ids: &[i32],
    destination: Option<i32>,
) -> AppResult<DocumentBulkMoveOut> {
    folder(&state.db, destination).await?;
    let mut tx = state.db.begin().await?;
    let selection = select(&mut tx, folder_ids, document_ids).await?;
    let (rights, _) = rights(&state.db, user).await?;
    require_editable(&rights, &selection)?;
    rights.require_edit_in(destination)?;
    for chosen in &selection.chosen_folders {
        if destination.is_some_and(|d| descendant_ids(&selection.folders, chosen.id).contains(&d)) {
            return Err(AppError::unprocessable(format!(
                "« {} » ne peut pas aller dans lui-même ni dans un de ses sous-dossiers.",
                chosen.name
            )));
        }
    }
    let moving_folders: HashSet<i32> = selection.chosen_folders.iter().map(|f| f.id).collect();
    let moving_documents: HashSet<i32> = selection.documents.iter().map(|d| d.id).collect();
    // Noms déjà pris dans la destination (hors éléments déplacés), puis ceux
    // des éléments qui y arrivent.
    let mut conflicts: Vec<String> = Vec::new();
    let mut taken: HashSet<String> = selection
        .folders
        .iter()
        .filter(|f| f.parent_id == destination && !moving_folders.contains(&f.id))
        .map(|f| casefold(&f.name))
        .collect();
    for chosen in &selection.chosen_folders {
        if !taken.insert(casefold(&chosen.name)) {
            conflicts.push(chosen.name.clone());
        }
    }
    let mut taken_files: HashSet<String> = Document::names_in(&mut *tx, destination)
        .await?
        .into_iter()
        .filter(|(id, _)| !moving_documents.contains(id))
        .map(|(_, name)| casefold(&name))
        .collect();
    for document in &selection.documents {
        if !taken_files.insert(casefold(&document.name)) {
            conflicts.push(document.name.clone());
        }
    }
    if !conflicts.is_empty() {
        return Err(AppError::conflict(format!(
            "Même nom déjà présent dans la destination : {}. Renommez avant de déplacer.",
            quoted_list(&conflicts)
        )));
    }
    let folder_list: Vec<i32> = selection.chosen_folders.iter().map(|f| f.id).collect();
    let document_list: Vec<i32> = selection.documents.iter().map(|d| d.id).collect();
    DocumentFolder::move_to(&mut *tx, &folder_list, destination)
        .await
        .map_err(name_conflict)?;
    Document::move_to(&mut *tx, &document_list, destination, user.id())
        .await
        .map_err(name_conflict)?;
    tx.commit().await.map_err(name_conflict)?;
    // Relus après l'écriture, dans l'ordre de la sélection.
    let all_folders = DocumentFolder::all(&state.db).await?;
    let folders: Vec<DocumentFolder> = folder_list
        .iter()
        .filter_map(|id| all_folders.iter().find(|f| f.id == *id).cloned())
        .collect();
    let fresh = Document::by_ids(&state.db, &document_list).await?;
    let documents: Vec<Document> = selection
        .documents
        .iter()
        .filter_map(|d| fresh.iter().find(|f| f.id == d.id).cloned())
        .collect();
    let names = user_names(
        &state.db,
        folders.iter().map(|f| f.created_by_user_id).chain(
            documents
                .iter()
                .flat_map(|d| [d.created_by_user_id, d.updated_by_user_id]),
        ),
    )
    .await?;
    Ok(DocumentBulkMoveOut {
        folders: folders
            .iter()
            .map(|f| DocumentFolderOut::new(f, &names))
            .collect(),
        documents: documents
            .iter()
            .map(|d| DocumentOut::new(d, &names))
            .collect(),
    })
}

/// Supprime plusieurs fichiers et dossiers (contenu compris) : tout ou rien.
pub async fn bulk_delete(
    state: &AppState,
    user: &CurrentUser,
    folder_ids: &[i32],
    document_ids: &[i32],
) -> AppResult<String> {
    let mut tx = state.db.begin().await?;
    let selection = select(&mut tx, folder_ids, document_ids).await?;
    let (rights, _) = rights(&state.db, user).await?;
    require_editable(&rights, &selection)?;
    let mut ids: HashSet<i32> = HashSet::new();
    for chosen in &selection.chosen_folders {
        ids.extend(descendant_ids(&selection.folders, chosen.id));
    }
    let inside = if ids.is_empty() {
        Vec::new()
    } else {
        Document::in_folders(&mut *tx, &ids.iter().copied().collect::<Vec<_>>()).await?
    };
    let mut all_documents: Vec<Document> = inside;
    for document in &selection.documents {
        if !all_documents.iter().any(|d| d.id == document.id) {
            all_documents.push(document.clone());
        }
    }
    let keys = delete_tree(&mut tx, &selection.folders, &ids, &all_documents).await?;
    tx.commit().await?;
    drop_objects(state, &keys).await;
    let count = selection.chosen_folders.len() + selection.documents.len();
    let files = all_documents.len();
    let plural = if count > 1 { "s" } else { "" };
    let detail = if selection.chosen_folders.is_empty() {
        String::new()
    } else {
        format!(
            " ({files} fichier{} au total)",
            if files > 1 { "s" } else { "" }
        )
    };
    Ok(format!("{count} élément{plural} supprimé{plural}{detail}."))
}

#[cfg(test)]
mod tests {
    use super::quoted_list;

    #[test]
    fn long_lists_are_shortened() {
        let names: Vec<String> = ["a", "b", "c", "d", "e", "f"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        assert_eq!(
            quoted_list(&names),
            "« a », « b », « c », « d » et 2 autre(s)"
        );
        assert_eq!(quoted_list(&names[..1]), "« a »");
    }
}
