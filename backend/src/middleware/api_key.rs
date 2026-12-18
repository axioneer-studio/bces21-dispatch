//! Clés API (`Authorization: Bearer bces_…`, voir `services::access::api_keys`) :
//! pose le compte fictif de la clé, puis réduit la réponse à ses accès.

use axum::body::{Body, to_bytes};
use axum::extract::{MatchedPath, Request, State};
use axum::http::header;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde_json::Value;

use crate::errors::{AppError, AppResult};
use crate::services::access::api_keys::{View, authenticate, bearer};
use crate::state::AppState;

pub async fn api_key_layer(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Response {
    let Some(token) = bearer(request.headers()) else {
        return next.run(request).await;
    };
    let route = request.extensions().get::<MatchedPath>().map_or("", |r| r.as_str());
    let (user, view) = match authenticate(&state.db, token, request.method(), route).await
    {
        Ok(allowed) => allowed,
        Err(error) => return error.into_response(),
    };
    // À la place d'une session : le cookie, s'il y en a un, n'est pas lu.
    request.extensions_mut().insert(user);
    let response = next.run(request).await;
    match view {
        View::Only(fields) if response.status().is_success() => {
            keep_fields(response, &fields).await.unwrap_or_else(|e| e.into_response())
        }
        _ => response,
    }
}

/// Ne garde que ces champs ; une réponse illisible n'est jamais renvoyée telle quelle.
async fn keep_fields(response: Response, fields: &[&str]) -> AppResult<Response> {
    let (mut parts, body) = response.into_parts();
    let bytes = to_bytes(body, usize::MAX).await.map_err(AppError::internal)?;
    parts.headers.remove(header::CONTENT_LENGTH);
    // Réponse à HEAD : pas de corps.
    if bytes.is_empty() {
        return Ok(Response::from_parts(parts, Body::empty()));
    }
    let mut json: serde_json::Map<String, Value> =
        serde_json::from_slice(&bytes).map_err(AppError::internal)?;
    json.retain(|key, _| fields.contains(&key.as_str()));
    let bytes = serde_json::to_vec(&json).map_err(AppError::internal)?;
    Ok(Response::from_parts(parts, Body::from(bytes)))
}
