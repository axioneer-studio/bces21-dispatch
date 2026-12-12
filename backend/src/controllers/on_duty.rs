//! Page « En service » et liste des agents.

use axum::Json;
use axum::extract::State;
use chrono::Utc;

use crate::errors::{AppResult, ErrorBody};
use crate::middleware::auth::{Auth, DispatchPage, Require};
use crate::models::user::User;
use crate::services::on_duty;
use crate::state::AppState;
use crate::views::on_duty::{AgentListResponse, AgentSummary, OnDutyOut};

/// Qui est en service et où (comptes connectés seulement).
#[utoipa::path(get, path = "/api/on-duty/details", tag = "on-duty", security(("session" = [])),
    responses((status = 200, body = OnDutyOut), (status = 401, body = ErrorBody)))]
pub async fn on_duty_details(
    State(state): State<AppState>,
    _: Auth,
) -> AppResult<Json<OnDutyOut>> {
    Ok(Json(on_duty::on_duty(&state).await?))
}

/// Comptes actifs, par prénom puis nom RP.
#[utoipa::path(get, path = "/api/users", tag = "agents", security(("session" = [])),
    responses((status = 200, body = AgentListResponse), (status = 403, body = ErrorBody)))]
pub async fn list_users(
    State(state): State<AppState>,
    _: Require<DispatchPage>,
) -> AppResult<Json<AgentListResponse>> {
    let users = User::agents(&state.db).await?;
    let agents: Vec<AgentSummary> = users.iter().map(AgentSummary::from).collect();
    Ok(Json(AgentListResponse {
        count: agents.len(),
        agents,
        generated_at: Utc::now(),
    }))
}
