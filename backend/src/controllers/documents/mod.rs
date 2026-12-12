//! Page Documents : dossiers et fichiers stockés sur le S3.
//!
//! Toute la page demande l'accès « documents » ; les modifications demandent
//! en plus « Gérer l'hôpital » (ou les droits super-admin), vérifié par le
//! service.

pub mod requests;

use axum::Json;
use axum::extract::{RawQuery, State};
use axum::http::StatusCode;
use axum::response::Response;

use crate::errors::{AppError, AppResult, ErrorBody};
use crate::extractors::upload::missing_field;
use crate::extractors::{Form, Path, Query, UploadedFile, ValidJson};
use crate::middleware::auth::{DocumentsPage, Require};
use crate::services::documents::folders::FolderChanges;
use crate::services::documents::{
    MAX_FILES_PER_UPLOAD, MAX_UPLOAD_BYTES, archive, files, folders, reading, selection,
};
use crate::state::AppState;
use crate::views::common::MessageResponse;
use crate::views::documents::{
    DocumentBulkMoveOut, DocumentFolderOut, DocumentOut, DocumentSearchOut, DocumentsPageOut,
};
use requests::{
    ArchiveParams, DocumentBulkMove, DocumentFolderCreate, DocumentFolderUpdate, DocumentSelection,
    DocumentUpdate, DownloadParams, SearchParams, check_search, form_folder_id, query_bool,
};

/// 413 si le fichier dépasse la limite d'envoi.
fn ensure_size(file: &UploadedFile) -> AppResult<()> {
    if file.data.len() > MAX_UPLOAD_BYTES {
        return Err(AppError::payload_too_large(format!(
            "« {} » est trop lourd : {} Mo au plus.",
            file.filename.as_deref().unwrap_or(""),
            MAX_UPLOAD_BYTES / (1024 * 1024)
        )));
    }
    Ok(())
}

#[utoipa::path(get, path = "/api/documents", tag = "documents", security(("session" = [])),
    responses((status = 200, body = DocumentsPageOut), (status = 403, body = ErrorBody)))]
pub async fn get_page(
    State(state): State<AppState>,
    Require(user, ..): Require<DocumentsPage>,
) -> AppResult<Json<DocumentsPageOut>> {
    Ok(Json(reading::page(&state, &user).await?))
}

/// Recherche dans les noms, les dossiers et le contenu des fichiers.
#[utoipa::path(get, path = "/api/documents/search", tag = "documents", security(("session" = [])),
    params(SearchParams),
    responses((status = 200, body = DocumentSearchOut), (status = 403, body = ErrorBody), (status = 422)))]
pub async fn search(
    State(state): State<AppState>,
    Require(user, ..): Require<DocumentsPage>,
    Query(params): Query<SearchParams>,
) -> AppResult<Json<DocumentSearchOut>> {
    check_search(&params)?;
    Ok(Json(reading::search(&state, &user, &params.q).await?))
}

/// Contenu du fichier : téléchargé, ou ouvert dans le navigateur (`inline`).
#[utoipa::path(get, path = "/api/documents/files/{document_id}/download", tag = "documents", security(("session" = [])),
    params(("document_id" = i32, Path), DownloadParams),
    responses((status = 200, description = "Contenu du fichier", content_type = "application/octet-stream"),
        (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 502, body = ErrorBody),
        (status = 503, body = ErrorBody)))]
pub async fn download(
    State(state): State<AppState>,
    Require(user, ..): Require<DocumentsPage>,
    Path(document_id): Path<i32>,
    Query(params): Query<DownloadParams>,
) -> AppResult<Response> {
    let inline = query_bool("inline", params.inline.as_deref())?;
    reading::download(&state, &user, document_id, inline).await
}

/// Sélection multiple dans un ZIP. `check=true` : vérifie seulement la
/// sélection (204), avant de lancer le téléchargement.
#[utoipa::path(get, path = "/api/documents/archive", tag = "documents", security(("session" = [])),
    params(ArchiveParams),
    responses((status = 200, description = "Archive ZIP", content_type = "application/zip"),
        (status = 204, description = "Sélection valide (`check=true`)"),
        (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 413, body = ErrorBody),
        (status = 422), (status = 503, body = ErrorBody)))]
pub async fn download_archive(
    State(state): State<AppState>,
    Require(user, ..): Require<DocumentsPage>,
    RawQuery(raw): RawQuery,
) -> AppResult<Response> {
    let params = ArchiveParams::parse(raw.as_deref())?;
    archive::archive(&state, &user, &params.folders, &params.files, params.check).await
}

#[utoipa::path(post, path = "/api/documents/bulk/move", tag = "documents", security(("session" = [])),
    request_body = DocumentBulkMove,
    responses((status = 200, body = DocumentBulkMoveOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody), (status = 422)))]
pub async fn bulk_move(
    State(state): State<AppState>,
    Require(user, ..): Require<DocumentsPage>,
    ValidJson(p): ValidJson<DocumentBulkMove>,
) -> AppResult<Json<DocumentBulkMoveOut>> {
    Ok(Json(
        selection::bulk_move(
            &state,
            &user,
            &p.folder_ids,
            &p.document_ids,
            p.destination_id,
        )
        .await?,
    ))
}

#[utoipa::path(post, path = "/api/documents/bulk/delete", tag = "documents", security(("session" = [])),
    request_body = DocumentSelection,
    responses((status = 200, body = MessageResponse), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 422)))]
pub async fn bulk_delete(
    State(state): State<AppState>,
    Require(user, ..): Require<DocumentsPage>,
    ValidJson(p): ValidJson<DocumentSelection>,
) -> AppResult<Json<MessageResponse>> {
    Ok(Json(MessageResponse::new(
        selection::bulk_delete(&state, &user, &p.folder_ids, &p.document_ids).await?,
    )))
}

#[utoipa::path(post, path = "/api/documents/folders", tag = "documents", security(("session" = [])),
    request_body = DocumentFolderCreate,
    responses((status = 201, body = DocumentFolderOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody), (status = 422)))]
pub async fn create_folder(
    State(state): State<AppState>,
    Require(user, ..): Require<DocumentsPage>,
    ValidJson(p): ValidJson<DocumentFolderCreate>,
) -> AppResult<(StatusCode, Json<DocumentFolderOut>)> {
    Ok((
        StatusCode::CREATED,
        Json(folders::create_folder(&state, &user, &p.name, p.parent_id).await?),
    ))
}

/// Renomme, déplace ou règle l'accès d'un dossier (`grade_ids`, `role_ids`,
/// `pole_ids` : réservé à ceux qui ont un des grades, rôles ou pôles cochés).
#[utoipa::path(patch, path = "/api/documents/folders/{folder_id}", tag = "documents", security(("session" = [])),
    params(("folder_id" = i32, Path)), request_body = DocumentFolderUpdate,
    responses((status = 200, body = DocumentFolderOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody), (status = 422)))]
pub async fn update_folder(
    State(state): State<AppState>,
    Require(user, ..): Require<DocumentsPage>,
    Path(folder_id): Path<i32>,
    ValidJson(p): ValidJson<DocumentFolderUpdate>,
) -> AppResult<Json<DocumentFolderOut>> {
    let changes = FolderChanges {
        name: p.name,
        parent_id: p.parent_id,
        grade_ids: p.grade_ids,
        role_ids: p.role_ids,
        pole_ids: p.pole_ids,
        members_can_edit: p.members_can_edit,
    };
    Ok(Json(
        folders::update_folder(&state, &user, folder_id, changes).await?,
    ))
}

#[utoipa::path(delete, path = "/api/documents/folders/{folder_id}", tag = "documents", security(("session" = [])),
    params(("folder_id" = i32, Path)),
    responses((status = 200, body = MessageResponse), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn delete_folder(
    State(state): State<AppState>,
    Require(user, ..): Require<DocumentsPage>,
    Path(folder_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    Ok(Json(MessageResponse::new(
        folders::delete_folder(&state, &user, folder_id).await?,
    )))
}

/// Envoi de fichiers (`multipart/form-data` : `files` répété, `folder_id`
/// facultatif). 20 fichiers et 50 Mo par fichier au plus.
#[utoipa::path(post, path = "/api/documents/files", tag = "documents", security(("session" = [])),
    request_body(content_type = "multipart/form-data", description = "Champs `files` (plusieurs) et `folder_id` (facultatif)."),
    responses((status = 201, body = Vec<DocumentOut>), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody), (status = 413, body = ErrorBody), (status = 422), (status = 502, body = ErrorBody),
        (status = 503, body = ErrorBody)))]
pub async fn upload(
    State(state): State<AppState>,
    Require(user, ..): Require<DocumentsPage>,
    form: Form,
) -> AppResult<(StatusCode, Json<Vec<DocumentOut>>)> {
    let (uploaded, texts) = form
        .read_many("files", MAX_UPLOAD_BYTES, MAX_FILES_PER_UPLOAD)
        .await?;
    if uploaded.is_empty() {
        return Err(missing_field("files"));
    }
    let folder_id = form_folder_id(&texts)?;
    if uploaded.len() <= MAX_FILES_PER_UPLOAD {
        for file in &uploaded {
            ensure_size(file)?;
        }
    }
    Ok((
        StatusCode::CREATED,
        Json(files::upload(&state, &user, folder_id, uploaded).await?),
    ))
}

/// Nouvelle version du fichier (champ `file`) : même nom et même dossier.
#[utoipa::path(put, path = "/api/documents/files/{document_id}/content", tag = "documents", security(("session" = [])),
    params(("document_id" = i32, Path)),
    request_body(content_type = "multipart/form-data", description = "Champ `file`."),
    responses((status = 200, body = DocumentOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody), (status = 413, body = ErrorBody), (status = 422), (status = 502, body = ErrorBody),
        (status = 503, body = ErrorBody)))]
pub async fn replace_content(
    State(state): State<AppState>,
    Require(user, ..): Require<DocumentsPage>,
    Path(document_id): Path<i32>,
    form: Form,
) -> AppResult<Json<DocumentOut>> {
    let file = form.file("file", MAX_UPLOAD_BYTES).await?;
    ensure_size(&file)?;
    Ok(Json(
        files::replace_content(&state, &user, document_id, file).await?,
    ))
}

#[utoipa::path(patch, path = "/api/documents/files/{document_id}", tag = "documents", security(("session" = [])),
    params(("document_id" = i32, Path)), request_body = DocumentUpdate,
    responses((status = 200, body = DocumentOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody), (status = 422)))]
pub async fn update_document(
    State(state): State<AppState>,
    Require(user, ..): Require<DocumentsPage>,
    Path(document_id): Path<i32>,
    ValidJson(p): ValidJson<DocumentUpdate>,
) -> AppResult<Json<DocumentOut>> {
    Ok(Json(
        files::update_document(&state, &user, document_id, p.name, p.folder_id).await?,
    ))
}

#[utoipa::path(delete, path = "/api/documents/files/{document_id}", tag = "documents", security(("session" = [])),
    params(("document_id" = i32, Path)),
    responses((status = 200, body = MessageResponse), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn delete_document(
    State(state): State<AppState>,
    Require(user, ..): Require<DocumentsPage>,
    Path(document_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    files::delete_document(&state, &user, document_id).await?;
    Ok(Json(MessageResponse::new("Document supprimé.")))
}
