//! Rapport d'autopsie d'un défunt (médecins légistes, Direction, EM,
//! super-admins) : brouillon, capture de la carte, aperçu et génération du
//! PDF rangé dans les Documents.

use axum::Json;
use axum::extract::State;
use axum::response::Response;

use crate::errors::{AppResult, ErrorBody};
use crate::extractors::{Form, Path, ValidJson};
use crate::middleware::auth::{AutopsyAccess, HospitalPage, Require};
use crate::models::autopsy::AutopsyReportRequest;
use crate::services::autopsy::{self, MAX_MAP_BYTES};
use crate::state::AppState;
use crate::views::autopsy::AutopsyReportOut;

/// Brouillon enregistré, sinon formulaire pré-rempli d'après la fiche.
#[utoipa::path(get, path = "/api/hospital/morgue/{entry_id}/autopsy-report", tag = "hospital", security(("session" = [])),
    params(("entry_id" = i32, Path)),
    responses((status = 200, body = AutopsyReportOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn get_report(
    State(state): State<AppState>,
    _: Require<HospitalPage>,
    Require(user, ..): Require<AutopsyAccess>,
    Path(entry_id): Path<i32>,
) -> AppResult<Json<AutopsyReportOut>> {
    Ok(Json(autopsy::report(&state, &user, entry_id).await?))
}

/// Enregistre le brouillon.
#[utoipa::path(put, path = "/api/hospital/morgue/{entry_id}/autopsy-report", tag = "hospital", security(("session" = [])),
    params(("entry_id" = i32, Path)), request_body = AutopsyReportRequest,
    responses((status = 200, body = AutopsyReportOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 422)))]
pub async fn save_report(
    State(state): State<AppState>,
    _: Require<HospitalPage>,
    Require(user, ..): Require<AutopsyAccess>,
    Path(entry_id): Path<i32>,
    ValidJson(p): ValidJson<AutopsyReportRequest>,
) -> AppResult<Json<AutopsyReportOut>> {
    Ok(Json(autopsy::save(&state, &user, entry_id, p.data).await?))
}

/// Capture de la carte (`image/png`, `image/jpeg` ou `image/webp`).
#[utoipa::path(get, path = "/api/hospital/morgue/{entry_id}/autopsy-report/map", tag = "hospital", security(("session" = [])),
    params(("entry_id" = i32, Path)),
    responses((status = 200, description = "Image de la carte", content_type = "image/png"),
        (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 502, body = ErrorBody),
        (status = 503, body = ErrorBody)))]
pub async fn get_map(
    State(state): State<AppState>,
    _: Require<HospitalPage>,
    _: Require<AutopsyAccess>,
    Path(entry_id): Path<i32>,
) -> AppResult<Response> {
    autopsy::map(&state, entry_id).await
}

/// Remplace la capture de la carte (champ `file` : PNG, JPEG ou WebP, 10 Mo
/// au plus).
#[utoipa::path(put, path = "/api/hospital/morgue/{entry_id}/autopsy-report/map", tag = "hospital", security(("session" = [])),
    params(("entry_id" = i32, Path)),
    request_body(content_type = "multipart/form-data", description = "Champ `file` : PNG, JPEG ou WebP, 10 Mo au plus."),
    responses((status = 200, body = AutopsyReportOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 413, body = ErrorBody), (status = 415, body = ErrorBody), (status = 422), (status = 502, body = ErrorBody),
        (status = 503, body = ErrorBody)))]
pub async fn set_map(
    State(state): State<AppState>,
    _: Require<HospitalPage>,
    Require(user, ..): Require<AutopsyAccess>,
    Path(entry_id): Path<i32>,
    form: Form,
) -> AppResult<Json<AutopsyReportOut>> {
    let file = form.file("file", MAX_MAP_BYTES).await?;
    Ok(Json(autopsy::set_map(&state, &user, entry_id, file).await?))
}

/// Retire la capture de la carte.
#[utoipa::path(delete, path = "/api/hospital/morgue/{entry_id}/autopsy-report/map", tag = "hospital", security(("session" = [])),
    params(("entry_id" = i32, Path)),
    responses((status = 200, body = AutopsyReportOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn delete_map(
    State(state): State<AppState>,
    _: Require<HospitalPage>,
    Require(user, ..): Require<AutopsyAccess>,
    Path(entry_id): Path<i32>,
) -> AppResult<Json<AutopsyReportOut>> {
    Ok(Json(autopsy::delete_map(&state, &user, entry_id).await?))
}

/// Aperçu du PDF (rien n'est enregistré).
#[utoipa::path(post, path = "/api/hospital/morgue/{entry_id}/autopsy-report/preview", tag = "hospital", security(("session" = [])),
    params(("entry_id" = i32, Path)), request_body = AutopsyReportRequest,
    responses((status = 200, description = "Rapport en PDF", content_type = "application/pdf"),
        (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 422), (status = 502, body = ErrorBody)))]
pub async fn preview(
    State(state): State<AppState>,
    _: Require<HospitalPage>,
    _: Require<AutopsyAccess>,
    Path(entry_id): Path<i32>,
    ValidJson(p): ValidJson<AutopsyReportRequest>,
) -> AppResult<Response> {
    let (name, bytes) = autopsy::preview(&state, entry_id, p.data).await?;
    autopsy::pdf_response(&name, bytes)
}

/// Enregistre le brouillon, génère le PDF et le range dans les Documents
/// (dossier « Rapports d'autopsie ») ; l'autopsie est déclarée faite.
#[utoipa::path(post, path = "/api/hospital/morgue/{entry_id}/autopsy-report/generate", tag = "hospital", security(("session" = [])),
    params(("entry_id" = i32, Path)), request_body = AutopsyReportRequest,
    responses((status = 200, body = AutopsyReportOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody), (status = 422), (status = 502, body = ErrorBody), (status = 503, body = ErrorBody)))]
pub async fn generate(
    State(state): State<AppState>,
    _: Require<HospitalPage>,
    Require(user, ..): Require<AutopsyAccess>,
    Path(entry_id): Path<i32>,
    ValidJson(p): ValidJson<AutopsyReportRequest>,
) -> AppResult<Json<AutopsyReportOut>> {
    Ok(Json(
        autopsy::generate(&state, &user, entry_id, p.data).await?,
    ))
}
