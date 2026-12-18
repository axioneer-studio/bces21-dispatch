//! Clés API (Administration › Clés API). Réservé aux super-admins : une clé
//! peut tout lire.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use utoipa::ToSchema;

use crate::errors::{AppError, AppResult, ErrorBody};
use crate::extractors::{Path, ValidJson};
use crate::middleware::auth::{Require, SuperAdmin};
use crate::models::api_key::{ApiKey, NewApiKey};
use crate::services::access::api_keys::{SCOPES, generate, normalize_scopes};
use crate::services::api_docs::DOCS;
use crate::services::session::token_digest;
use crate::state::AppState;
use crate::utils::checks::{Checks, Input};
use crate::utils::fields::clean_required;
use crate::views::api_keys::{
    ApiDocsOut, ApiKeyCreatedOut, ApiKeyOut, ApiKeysOut, ApiScopeOut,
};
use crate::views::common::MessageResponse;

const MAX_KEYS: usize = 50;

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ApiKeyRequest {
    pub name: String,
    /// `stock` (catégorie), `stock.commandes` (partie), ou `["*"]` pour tout.
    pub scopes: Vec<String>,
}

impl Input for ApiKeyRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        if checks.length(&["name"], &self.name, 1, 64) {
            clean_required(checks, &["name"], &mut self.name, "Le nom");
        }
        match normalize_scopes(&self.scopes) {
            Some(scopes) => self.scopes = scopes,
            None => checks.error(
                &["scopes"],
                "Choisissez au moins un accès de la liste.",
                &self.scopes,
            ),
        }
    }
}

fn not_found() -> AppError {
    AppError::not_found("Clé API introuvable.")
}

#[utoipa::path(get, path = "/api/admin/api-keys", tag = "administration", security(("session" = [])),
    responses((status = 200, body = ApiKeysOut), (status = 403, body = ErrorBody)))]
pub async fn list_api_keys(
    State(state): State<AppState>,
    _: Require<SuperAdmin>,
) -> AppResult<Json<ApiKeysOut>> {
    let keys = ApiKey::all(&state.db).await?;
    Ok(Json(ApiKeysOut {
        keys: keys.iter().map(ApiKeyOut::from).collect(),
        scopes: SCOPES.iter().map(ApiScopeOut::from).collect(),
    }))
}

/// Crée une clé. Elle n'est renvoyée qu'ici : seule son empreinte est gardée.
#[utoipa::path(post, path = "/api/admin/api-keys", tag = "administration", security(("session" = [])),
    request_body = ApiKeyRequest,
    responses((status = 201, body = ApiKeyCreatedOut), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422)))]
pub async fn create_api_key(
    State(state): State<AppState>,
    Require(user, ..): Require<SuperAdmin>,
    ValidJson(p): ValidJson<ApiKeyRequest>,
) -> AppResult<(StatusCode, Json<ApiKeyCreatedOut>)> {
    if ApiKey::all(&state.db).await?.len() >= MAX_KEYS {
        return Err(AppError::conflict(format!("{MAX_KEYS} clés API au plus.")));
    }
    let (token, prefix) = generate();
    let new = NewApiKey {
        name: &p.name,
        prefix: &prefix,
        digest: &token_digest(&token),
        scopes: &p.scopes,
        created_by: &user.display_name(),
    };
    let key = ApiKey::insert(&state.db, new).await?;
    let created = ApiKeyCreatedOut {
        key: ApiKeyOut::from(&key),
        token,
    };
    Ok((StatusCode::CREATED, Json(created)))
}

/// Nom et accès ; la clé elle-même ne change pas.
#[utoipa::path(patch, path = "/api/admin/api-keys/{key_id}", tag = "administration", security(("session" = [])),
    params(("key_id" = i32, Path)), request_body = ApiKeyRequest,
    responses((status = 200, body = ApiKeyOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 422)))]
pub async fn update_api_key(
    State(state): State<AppState>,
    _: Require<SuperAdmin>,
    Path(key_id): Path<i32>,
    ValidJson(p): ValidJson<ApiKeyRequest>,
) -> AppResult<Json<ApiKeyOut>> {
    let key = ApiKey::update(&state.db, key_id, &p.name, &p.scopes)
        .await?
        .ok_or_else(not_found)?;
    Ok(Json(ApiKeyOut::from(&key)))
}

/// Supprime la clé : elle est refusée aussitôt.
#[utoipa::path(delete, path = "/api/admin/api-keys/{key_id}", tag = "administration", security(("session" = [])),
    params(("key_id" = i32, Path)),
    responses((status = 200, body = MessageResponse), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn delete_api_key(
    State(state): State<AppState>,
    _: Require<SuperAdmin>,
    Path(key_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    if !ApiKey::delete(&state.db, key_id).await? {
        return Err(not_found());
    }
    Ok(Json(MessageResponse::new("Clé API supprimée.")))
}

/// Publique : documentation à partager avec qui utilise une clé. Adresses et
/// exemples inventés, aucune donnée du site.
#[utoipa::path(get, path = "/api/api-docs", tag = "system", responses((status = 200, body = ApiDocsOut)))]
pub async fn api_docs() -> Json<&'static ApiDocsOut> {
    Json(&DOCS)
}
