//! Compte connecté : `/api/me`, super-admin, image de profil.

use axum::Json;
use axum::body::Body;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::http::header::CONTENT_LENGTH;
use axum::response::{IntoResponse, Redirect, Response};
use futures::StreamExt;

use crate::controllers::auth::requests::SuperAdminToggleRequest;
use crate::errors::{AppError, AppResult, ErrorBody};
use crate::extractors::{Path, ValidJson};
use crate::middleware::auth::Auth;
use crate::models::avatar::UserAvatar;
use crate::models::user::User;
use crate::services::access::CurrentUser;
use crate::services::avatars::{self, MAX_AVATAR_BYTES, TOO_LARGE};
use crate::services::me::me_response;
use crate::state::AppState;
use crate::views::auth::{AvatarOut, UserResponse};

/// Compte connecté et tous ses accès.
#[utoipa::path(get, path = "/api/me", tag = "me", security(("session" = [])),
    responses((status = 200, body = UserResponse), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)))]
pub async fn me(
    State(state): State<AppState>,
    Auth(current): Auth,
) -> AppResult<Json<UserResponse>> {
    Ok(Json(me_response(&state, &current).await?))
}

/// Active ou désactive ses propres droits super-admin.
#[utoipa::path(patch, path = "/api/me/super-admin", tag = "me", security(("session" = [])),
    request_body = SuperAdminToggleRequest,
    responses((status = 200, body = UserResponse), (status = 403, body = ErrorBody)))]
pub async fn toggle_own_super_admin(
    State(state): State<AppState>,
    Auth(current): Auth,
    ValidJson(payload): ValidJson<SuperAdminToggleRequest>,
) -> AppResult<Json<UserResponse>> {
    // Statut réel, pas les droits actifs : un super-admin désactivé doit
    // toujours pouvoir se réactiver. La Direction a les mêmes droits.
    if !current.super_admin_available() {
        return Err(AppError::forbidden("Réservé aux super-admins."));
    }
    User::set_super_admin_enabled(&state.db, current.id(), payload.enabled).await?;
    let user = User::find(&state.db, current.id())
        .await?
        .ok_or_else(|| AppError::unauthorized("Session invalide."))?;
    let current = CurrentUser {
        user,
        ..current
    };
    Ok(Json(me_response(&state, &current).await?))
}

async fn read_limited(headers: &HeaderMap, body: Body) -> AppResult<Vec<u8>> {
    let declared = headers
        .get(CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<usize>().ok());
    if declared.is_some_and(|size| size > MAX_AVATAR_BYTES) {
        return Err(AppError::payload_too_large(TOO_LARGE));
    }
    let mut data = Vec::new();
    let mut stream = body.into_data_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|error| {
            AppError::bad_request(format!("Corps de requête illisible : {error}"))
        })?;
        if data.len() + chunk.len() > MAX_AVATAR_BYTES {
            return Err(AppError::payload_too_large(TOO_LARGE));
        }
        data.extend_from_slice(&chunk);
    }
    Ok(data)
}

/// Nouvelle image de profil : le corps est l'image (PNG, JPEG ou WebP, 512 Ko au plus).
#[utoipa::path(put, path = "/api/me/avatar", tag = "me", security(("session" = [])),
    request_body(content = Vec<u8>, content_type = "image/png"),
    responses((status = 200, body = AvatarOut), (status = 413, body = ErrorBody), (status = 415, body = ErrorBody),
        (status = 422, body = ErrorBody), (status = 502, body = ErrorBody), (status = 503, body = ErrorBody)))]
pub async fn upload_my_avatar(
    State(state): State<AppState>,
    Auth(current): Auth,
    headers: HeaderMap,
    body: Body,
) -> AppResult<Json<AvatarOut>> {
    avatars::ensure_storage(&state)?;
    let data = read_limited(&headers, body).await?;
    let url = avatars::save_avatar(&state, current.id(), data).await?;
    Ok(Json(AvatarOut {
        avatar_url: Some(url),
    }))
}

#[utoipa::path(delete, path = "/api/me/avatar", tag = "me", security(("session" = [])),
    responses((status = 200, body = AvatarOut)))]
pub async fn delete_my_avatar(
    State(state): State<AppState>,
    Auth(current): Auth,
) -> AppResult<Json<AvatarOut>> {
    avatars::delete_user_avatar(&state, current.id()).await?;
    Ok(Json(AvatarOut {
        avatar_url: None,
    }))
}

/// Ancienne adresse : renvoie vers l'objet sur le S3.
#[utoipa::path(get, path = "/api/users/{user_id}/avatar", tag = "me", security(("session" = [])),
    params(("user_id" = i32, Path)),
    responses((status = 302, description = "Vers l'image sur le S3"), (status = 404, body = ErrorBody)))]
pub async fn user_avatar(
    State(state): State<AppState>,
    _: Auth,
    Path(user_id): Path<i32>,
) -> AppResult<Response> {
    let key = UserAvatar::key_of(&state.db, user_id)
        .await?
        .ok_or_else(|| AppError::not_found("Aucune image de profil."))?;
    let mut response = Redirect::to(&state.storage.public_url(&key)).into_response();
    *response.status_mut() = axum::http::StatusCode::FOUND;
    Ok(response)
}
