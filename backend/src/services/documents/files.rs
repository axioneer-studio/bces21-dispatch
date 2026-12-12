//! Fichiers de la page Documents : envoi, nouvelle version, renommage,
//! suppression.

use super::{
    MAX_FILES_PER_UPLOAD, clean_name, content_type, document, document_names, drop_objects,
    ensure_storage, folder, free_name, indexing, keep_extension, name_conflict, rights, same_name,
    store, user_names,
};
use crate::errors::{AppError, AppResult};
use crate::extractors::UploadedFile;
use crate::models::document::{Document, DocumentContent};
use crate::services::access::CurrentUser;
use crate::services::document_search::{Extracted, extension_of, extract_text, needs_ocr};
use crate::state::AppState;
use crate::utils::patch::Patch;
use crate::views::documents::DocumentOut;

/// Texte lu tout de suite (sans OCR, trop lent pour la requête), et s'il
/// reste une lecture OCR à faire en arrière-plan.
async fn read_text(name: String, data: Vec<u8>) -> AppResult<(Vec<u8>, Extracted, bool)> {
    tokio::task::spawn_blocking(move || {
        let extracted = extract_text(&name, &data, false);
        let pending = needs_ocr(&name, &data, &extracted.original);
        (data, extracted, pending)
    })
    .await
    .map_err(AppError::internal)
}

/// Droits du compte sur un fichier de ce dossier : 404 s'il ne le voit pas,
/// 403 s'il ne peut pas le modifier.
async fn editable_document(
    state: &AppState,
    user: &CurrentUser,
    folder_id: Option<i32>,
) -> AppResult<super::Rights> {
    let (rights, _) = rights(&state.db, user).await?;
    super::not_found_if_hidden(rights.hidden(), folder_id, "Document")?;
    rights.require_edit_in(folder_id)?;
    Ok(rights)
}

fn size_of(data: &[u8]) -> i32 {
    i32::try_from(data.len()).unwrap_or(i32::MAX)
}

pub async fn upload(
    state: &AppState,
    user: &CurrentUser,
    folder_id: Option<i32>,
    files: Vec<UploadedFile>,
) -> AppResult<Vec<DocumentOut>> {
    ensure_storage(state)?;
    if files.is_empty() {
        return Err(AppError::unprocessable("Aucun fichier envoyé."));
    }
    if files.len() > MAX_FILES_PER_UPLOAD {
        return Err(AppError::unprocessable(format!(
            "{MAX_FILES_PER_UPLOAD} fichiers au plus par envoi."
        )));
    }
    folder(&state.db, folder_id).await?;
    rights(&state.db, user)
        .await?
        .0
        .require_edit_in(folder_id)?;
    let mut taken = document_names(&state.db, folder_id, None).await?;
    let mut stored_keys: Vec<String> = Vec::new();
    let result: AppResult<Vec<Document>> = async {
        let mut prepared = Vec::new();
        for file in files {
            let name = free_name(
                &clean_name(file.filename.as_deref().unwrap_or("document"), 200)?,
                &taken,
            );
            taken.push(name.clone());
            let kind = content_type(&name, file.content_type.as_deref(), &file.data);
            let (data, extracted, pending) = read_text(name.clone(), file.data).await?;
            let size = size_of(&data);
            let key = store(state, data, &kind).await?;
            stored_keys.push(key.clone());
            prepared.push((name, key, kind, size, extracted, pending));
        }
        let mut tx = state.db.begin().await?;
        let mut created = Vec::new();
        for (name, key, kind, size, extracted, pending) in &prepared {
            let content = DocumentContent {
                name,
                object_key: key,
                content_type: kind,
                size: *size,
                search_text: &extracted.text,
                content_text: &extracted.original,
                content_indexed: extracted.indexed,
                ocr_pending: *pending,
            };
            created.push(
                Document::insert(&mut *tx, folder_id, &content, user.id())
                    .await
                    .map_err(name_conflict)?,
            );
        }
        tx.commit().await.map_err(name_conflict)?;
        Ok(created)
    }
    .await;
    let created = match result {
        Ok(created) => created,
        Err(error) => {
            drop_objects(state, &stored_keys).await;
            return Err(error);
        }
    };
    indexing::schedule(
        state,
        created
            .iter()
            .filter(|d| d.ocr_pending)
            .map(|d| d.id)
            .collect(),
    );
    let names = user_names(&state.db, [Some(user.id())]).await?;
    Ok(created
        .iter()
        .map(|d| DocumentOut::new(d, &names))
        .collect())
}

/// Nouvelle version du fichier : même nom et même dossier. L'extension du nom
/// suit celle du nouveau fichier si elle change.
pub async fn replace_content(
    state: &AppState,
    user: &CurrentUser,
    document_id: i32,
    file: UploadedFile,
) -> AppResult<DocumentOut> {
    ensure_storage(state)?;
    let current = document(&state.db, document_id).await?;
    editable_document(state, user, current.folder_id).await?;
    let mut name = current.name.clone();
    let new_ext = extension_of(file.filename.as_deref().unwrap_or(""));
    // Extension inhabituelle (très longue…) : extension_of n'en voit pas, le
    // nom reste tel quel.
    if !new_ext.is_empty() && new_ext != extension_of(&name) {
        let stem = name
            .rsplit_once('.')
            .map_or(name.as_str(), |(stem, _)| stem)
            .to_owned();
        let taken = document_names(&state.db, current.folder_id, Some(current.id)).await?;
        name = free_name(&clean_name(&format!("{stem}.{new_ext}"), 200)?, &taken);
    }
    let kind = content_type(&name, file.content_type.as_deref(), &file.data);
    let (data, extracted, pending) = read_text(name.clone(), file.data).await?;
    let size = size_of(&data);
    let key = store(state, data, &kind).await?;
    let content = DocumentContent {
        name: &name,
        object_key: &key,
        content_type: &kind,
        size,
        search_text: &extracted.text,
        content_text: &extracted.original,
        content_indexed: extracted.indexed,
        ocr_pending: pending,
    };
    let saved = match Document::replace_content(&state.db, current.id, &content, user.id()).await {
        Ok(saved) => saved,
        Err(error) => {
            drop_objects(state, std::slice::from_ref(&key)).await;
            return Err(name_conflict(error));
        }
    };
    drop_objects(state, &[current.object_key]).await;
    if saved.ocr_pending {
        indexing::schedule(state, vec![saved.id]);
    }
    let names = user_names(
        &state.db,
        [saved.created_by_user_id, saved.updated_by_user_id],
    )
    .await?;
    Ok(DocumentOut::new(&saved, &names))
}

/// Renomme (l'extension est gardée) et range le fichier. `folder_id` à `Null` :
/// à la racine.
pub async fn update_document(
    state: &AppState,
    user: &CurrentUser,
    document_id: i32,
    name: Option<String>,
    folder_id: Patch<i32>,
) -> AppResult<DocumentOut> {
    let current = document(&state.db, document_id).await?;
    let rights = editable_document(state, user, current.folder_id).await?;
    let folder_id = if folder_id.is_set() {
        folder_id.into_value()
    } else {
        current.folder_id
    };
    folder(&state.db, folder_id).await?;
    rights.require_edit_in(folder_id)?;
    let name = match name {
        Some(name) => clean_name(
            &keep_extension(&clean_name(&name, 200)?, &current.name),
            200,
        )?,
        None => current.name.clone(),
    };
    let taken = document_names(&state.db, folder_id, Some(current.id)).await?;
    if taken.iter().any(|existing| same_name(existing, &name)) {
        return Err(AppError::conflict(format!(
            "Un fichier « {name} » existe déjà ici."
        )));
    }
    let saved = Document::rename(&state.db, current.id, &name, folder_id, user.id())
        .await
        .map_err(name_conflict)?;
    let names = user_names(
        &state.db,
        [saved.created_by_user_id, saved.updated_by_user_id],
    )
    .await?;
    Ok(DocumentOut::new(&saved, &names))
}

pub async fn delete_document(
    state: &AppState,
    user: &CurrentUser,
    document_id: i32,
) -> AppResult<()> {
    let current = document(&state.db, document_id).await?;
    editable_document(state, user, current.folder_id).await?;
    Document::delete_many(&state.db, &[current.id]).await?;
    drop_objects(state, &[current.object_key]).await;
    Ok(())
}
