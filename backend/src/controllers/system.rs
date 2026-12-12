//! Racine et santé de l'API.

use axum::Json;
use axum::extract::State;

use crate::state::AppState;
use crate::views::common::{HealthResponse, RootResponse};

/// Nom et version de l'API.
#[utoipa::path(get, path = "/", tag = "system", responses((status = 200, body = RootResponse)))]
pub async fn root(State(state): State<AppState>) -> Json<RootResponse> {
    Json(RootResponse {
        message: state.config.app_name.clone(),
        version: state.config.app_version.clone(),
    })
}

/// Santé de l'API (utilisée par Docker et Coolify).
#[utoipa::path(get, path = "/health", tag = "system", responses((status = 200, body = HealthResponse)))]
pub async fn health(State(state): State<AppState>) -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".into(),
        version: state.config.app_version.clone(),
        timezone: state.config.app_timezone.clone(),
    })
}
