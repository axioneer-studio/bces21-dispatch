//! Authentification : profil RP, déconnexion, comptes en attente, ticket
//! WebSocket et statut du compte. La connexion Discord est dans [`discord`].

pub mod discord;
pub mod requests;

use axum::Json;
use axum::extract::State;
use axum::http::header::SET_COOKIE;
use axum::http::{HeaderMap, HeaderValue};
use axum::response::{IntoResponse, Response};
use axum_extra::extract::CookieJar;

use self::requests::ProfileUpdateRequest;
use crate::errors::{AppError, AppResult, ErrorBody};
use crate::extractors::ValidJson;
use crate::middleware::auth::{Admin, Auth, Require};
use crate::models::user::User;
use crate::services::auth as login;
use crate::services::session::{
    SESSION_TOKEN, authenticate_token, issue_ws_ticket, revoke_token,
};
use crate::state::AppState;
use crate::utils::cookies::{CookieLife, set_cookie};
use crate::views::auth::{
    AccountStatus, PendingListResponse, PendingUserItem, UserResponse, WsTicket,
};
use crate::views::common::MessageResponse;

fn add_cookie(headers: &mut HeaderMap, cookie: String) {
    if let Ok(value) = HeaderValue::from_str(&cookie) {
        headers.append(SET_COOKIE, value);
    }
}

fn clear_session_cookie(state: &AppState) -> String {
    set_cookie(&state.config, &state.config.session_cookie_name, "", CookieLife::Delete)
}

/// Nom et prénom RP ; le compte passe ensuite en attente de validation.
#[utoipa::path(post, path = "/api/auth/profile", tag = "auth", security(("session" = [])),
    request_body = ProfileUpdateRequest,
    responses((status = 200, body = UserResponse), (status = 401, body = ErrorBody), (status = 422)))]
pub async fn complete_profile(
    State(state): State<AppState>,
    Auth(current): Auth,
    ValidJson(payload): ValidJson<ProfileUpdateRequest>,
) -> AppResult<Json<UserResponse>> {
    let user =
        login::complete_profile(&state, &current.user, &payload.prenomRP, &payload.nomRP)
            .await?;
    // Réponse lue sur le compte seul, comme l'ancienne API (`response_model`
    // appliqué au modèle) : les accès calculés gardent leur valeur par défaut.
    let mut response = UserResponse::base(&user);
    response.is_service_chief = current.is_service_chief;
    response.is_spectator = current.is_spectator();
    Ok(Json(response))
}

/// Termine la session (jeton révoqué) et retire le cookie.
#[utoipa::path(post, path = "/api/auth/logout", tag = "auth", responses((status = 200, body = MessageResponse)))]
pub async fn logout(
    State(state): State<AppState>,
    jar: CookieJar,
) -> AppResult<Response> {
    if let Some(token) = jar
        .get(&state.config.session_cookie_name)
        .map(|c| c.value().to_owned())
        .filter(|t| !t.is_empty())
    {
        revoke_token(&state.db, &state.config, &token).await?;
    }
    let mut headers = HeaderMap::new();
    add_cookie(&mut headers, clear_session_cookie(&state));
    Ok((headers, Json(MessageResponse::new("Déconnecté."))).into_response())
}

/// Comptes en attente de validation.
#[utoipa::path(get, path = "/api/auth/pending", tag = "auth", security(("session" = [])),
    responses((status = 200, body = PendingListResponse), (status = 403, body = ErrorBody)))]
pub async fn list_pending(
    State(state): State<AppState>,
    _: Require<Admin>,
) -> AppResult<Json<PendingListResponse>> {
    let users = User::pending(&state.db).await?;
    Ok(Json(PendingListResponse {
        count: users.len(),
        users: users.iter().map(PendingUserItem::from).collect(),
    }))
}

/// Ticket d'une minute pour ouvrir le WebSocket depuis un autre domaine.
#[utoipa::path(get, path = "/api/auth/ws-ticket", tag = "auth", security(("session" = [])),
    responses((status = 200, body = WsTicket), (status = 401, body = ErrorBody)))]
pub async fn ws_ticket(
    State(state): State<AppState>,
    Auth(current): Auth,
) -> AppResult<Json<WsTicket>> {
    Ok(Json(WsTicket {
        ticket: issue_ws_ticket(&state.config, &current.user)?,
    }))
}

/// Statut du compte connecté, même en attente ou refusé.
#[utoipa::path(get, path = "/api/auth/account-status", tag = "auth", security(("session" = [])),
    responses((status = 200, body = AccountStatus), (status = 401, body = ErrorBody)))]
pub async fn account_status(
    State(state): State<AppState>,
    jar: CookieJar,
) -> AppResult<Json<AccountStatus>> {
    let token = jar
        .get(&state.config.session_cookie_name)
        .map(|c| c.value().to_owned())
        .filter(|t| !t.is_empty())
        .ok_or_else(|| AppError::unauthorized("Non authentifié."))?;
    let user =
        authenticate_token(&state.db, &state.config, &token, SESSION_TOKEN).await?;
    let user = User::find(&state.db, user.id)
        .await?
        .ok_or_else(|| AppError::unauthorized("Session invalide."))?;
    Ok(Json(AccountStatus {
        status: user.status().to_owned(),
    }))
}
