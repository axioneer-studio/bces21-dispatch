//! Nom, logo et image de fond du site ; icônes de l'application installée.

use axum::Json;
use axum::extract::State;
use axum::http::header;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use utoipa::ToSchema;

use crate::errors::{AppError, AppResult, ErrorBody, ValidationIssue};
use crate::extractors::{Form, Path, ValidJson};
use crate::middleware::auth::{Admin, Require};
use crate::services::branding::{self, KINDS, MAX_UPLOAD_BYTES};
use crate::state::AppState;
use crate::utils::checks::Input;
use crate::views::branding::BrandingOut;

#[derive(Debug, Deserialize, ToSchema)]
pub struct BrandingNameRequest {
    pub name: String,
}

impl Input for BrandingNameRequest {}

fn check_kind(kind: &str) -> AppResult<()> {
    if KINDS.contains(&kind) {
        return Ok(());
    }
    Err(AppError::Validation(vec![ValidationIssue::new(
        "literal_error",
        vec!["path".into(), "kind".into()],
        "Input should be 'logo' or 'background'",
        kind.into(),
    )]))
}

/// Publique : la page de connexion la lit sans session.
#[utoipa::path(get, path = "/api/branding", tag = "branding", responses((status = 200, body = BrandingOut)))]
pub async fn get_branding(State(state): State<AppState>) -> AppResult<Json<BrandingOut>> {
    Ok(Json(branding::branding(&state).await?))
}

/// Publique : icône PNG de l'application installée (180, 192 ou 512 px).
#[utoipa::path(get, path = "/api/branding/icon/{size}.png", tag = "branding",
    params(("size" = u32, Path, description = "180, 192 ou 512")),
    responses((status = 200, content_type = "image/png", body = Vec<u8>), (status = 404, body = ErrorBody), (status = 422)))]
pub async fn get_app_icon(
    State(state): State<AppState>,
    Path(file): Path<String>,
) -> AppResult<Response> {
    let Some(size) = file.strip_suffix(".png") else {
        return Err(AppError::not_found("Not Found"));
    };
    let size: u32 = size.parse().map_err(|_| {
        AppError::Validation(vec![ValidationIssue::new(
            "int_parsing",
            vec!["path".into(), "size".into()],
            "Input should be a valid integer, unable to parse string as an integer",
            size.into(),
        )])
    })?;
    let icon = branding::app_icon(&state, size).await?;
    Ok((
        [
            (header::CONTENT_TYPE, "image/png"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
        ],
        icon,
    )
        .into_response())
}

/// Nom court du site (vide : le nom par défaut).
#[utoipa::path(put, path = "/api/admin/settings/branding/name", tag = "branding", security(("session" = [])),
    request_body = BrandingNameRequest, responses((status = 200, body = BrandingOut), (status = 422, body = ErrorBody)))]
pub async fn update_branding_name(
    State(state): State<AppState>,
    _: Require<Admin>,
    ValidJson(p): ValidJson<BrandingNameRequest>,
) -> AppResult<Json<BrandingOut>> {
    Ok(Json(branding::update_name(&state, &p.name).await?))
}

/// Envoie le logo ou l'image de fond (champ `file`, PNG, JPEG ou WebP).
#[utoipa::path(post, path = "/api/admin/settings/branding/{kind}", tag = "branding", security(("session" = [])),
    params(("kind" = String, Path, description = "`logo` ou `background`")),
    request_body(content_type = "multipart/form-data", description = "Champ `file` : l'image."),
    responses((status = 200, body = BrandingOut), (status = 413, body = ErrorBody), (status = 415, body = ErrorBody),
        (status = 502, body = ErrorBody), (status = 503, body = ErrorBody)))]
pub async fn upload_branding(
    State(state): State<AppState>,
    _: Require<Admin>,
    Path(kind): Path<String>,
    form: Form,
) -> AppResult<Json<BrandingOut>> {
    check_kind(&kind)?;
    let file = form.file("file", MAX_UPLOAD_BYTES).await?;
    Ok(Json(branding::upload(&state, &kind, file.data).await?))
}

/// Revient à l'image par défaut.
#[utoipa::path(delete, path = "/api/admin/settings/branding/{kind}", tag = "branding", security(("session" = [])),
    params(("kind" = String, Path, description = "`logo` ou `background`")), responses((status = 200, body = BrandingOut)))]
pub async fn reset_branding(
    State(state): State<AppState>,
    _: Require<Admin>,
    Path(kind): Path<String>,
) -> AppResult<Json<BrandingOut>> {
    check_kind(&kind)?;
    Ok(Json(branding::reset(&state, &kind).await?))
}
