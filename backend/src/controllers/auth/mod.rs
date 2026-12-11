//! Authentification : Discord OAuth2, profil RP, déconnexion, comptes en
//! attente, ticket WebSocket et statut du compte.

pub mod requests;

use axum::Json;
use axum::extract::State;
use axum::http::header::{LOCATION, SET_COOKIE};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum_extra::extract::CookieJar;
use serde::Deserialize;
use utoipa::IntoParams;

use self::requests::{DiscordExchangeRequest, ProfileUpdateRequest};
use crate::errors::{AppError, AppResult, ErrorBody};
use crate::extractors::{Query, ValidJson};
use crate::middleware::auth::{Admin, Auth, Require};
use crate::models::user::User;
use crate::services::auth::{
    self as login, LoginError, LoginOutcome, PENDING_TTL_SECONDS, frontend_redirect, new_state,
    state_cookie_name, state_matches, status_target,
};
use crate::services::discord;
use crate::services::session::{
    SESSION_TOKEN, authenticate_token, issue_token, issue_ws_ticket, revoke_token,
};
use crate::state::AppState;
use crate::utils::cookies::{CookieLife, set_cookie};
use crate::utils::time::py_isoformat;
use crate::views::auth::{
    AccountStatus, DiscordAuthorizeUrl, DiscordExchangeResponse, PendingListResponse,
    PendingUserItem, UserResponse, WsTicket,
};
use crate::views::common::MessageResponse;

fn add_cookie(headers: &mut HeaderMap, cookie: String) {
    if let Ok(value) = HeaderValue::from_str(&cookie) {
        headers.append(SET_COOKIE, value);
    }
}

fn redirect(location: &str, cookies: Vec<String>) -> Response {
    let mut headers = HeaderMap::new();
    if let Ok(value) = HeaderValue::from_str(location) {
        headers.insert(LOCATION, value);
    }
    for cookie in cookies {
        add_cookie(&mut headers, cookie);
    }
    (StatusCode::FOUND, headers).into_response()
}

fn session_cookie(state: &AppState, token: &str, expires: chrono::DateTime<chrono::Utc>) -> String {
    set_cookie(
        &state.config,
        &state.config.session_cookie_name,
        token,
        CookieLife::Until(expires),
    )
}

fn clear_session_cookie(state: &AppState) -> String {
    set_cookie(
        &state.config,
        &state.config.session_cookie_name,
        "",
        CookieLife::Delete,
    )
}

fn state_cookie(state: &AppState, value: &str) -> String {
    set_cookie(
        &state.config,
        &state_cookie_name(value),
        value,
        CookieLife::MaxAge(PENDING_TTL_SECONDS),
    )
}

fn clear_state_cookie(state: &AppState, value: &str) -> String {
    set_cookie(
        &state.config,
        &state_cookie_name(value),
        "",
        CookieLife::Delete,
    )
}

fn misconfigured() -> AppError {
    AppError::new(
        StatusCode::INTERNAL_SERVER_ERROR,
        "DISCORD_CLIENT_ID non configuré côté serveur.",
    )
}

/// Redirige vers Discord (cookie d'état OAuth de 10 minutes).
#[utoipa::path(get, path = "/api/auth/discord/start", tag = "auth",
    responses((status = 302, description = "Vers l'autorisation Discord, ou vers le site avec une erreur")))]
pub async fn discord_start(State(state): State<AppState>) -> Response {
    if state.config.discord_client_id.is_empty() {
        return redirect(
            &frontend_redirect(
                &state,
                "/",
                &[
                    ("error", Some("discord_misconfigured")),
                    (
                        "error_description",
                        Some("Identifiants Discord manquants côté serveur."),
                    ),
                ],
            ),
            Vec::new(),
        );
    }
    let value = new_state();
    redirect(
        &discord::authorize_url(&state.config, &value),
        vec![state_cookie(&state, &value)],
    )
}

/// URL d'autorisation Discord, pour une redirection faite par le site.
#[utoipa::path(get, path = "/api/auth/discord/url", tag = "auth",
    responses((status = 200, body = DiscordAuthorizeUrl), (status = 500, body = ErrorBody)))]
pub async fn discord_authorize_url(State(state): State<AppState>) -> AppResult<Response> {
    if state.config.discord_client_id.is_empty() {
        return Err(misconfigured());
    }
    let value = new_state();
    let body = DiscordAuthorizeUrl {
        authorize_url: discord::authorize_url(&state.config, &value),
    };
    let mut headers = HeaderMap::new();
    add_cookie(&mut headers, state_cookie(&state, &value));
    Ok((headers, Json(body)).into_response())
}

/// Échange le code OAuth contre une session (appelé par le site).
#[utoipa::path(post, path = "/api/auth/discord/exchange", tag = "auth", request_body = DiscordExchangeRequest,
    responses((status = 200, body = DiscordExchangeResponse), (status = 400, body = ErrorBody),
        (status = 403, body = ErrorBody), (status = 429, body = ErrorBody)))]
pub async fn discord_exchange(
    State(state): State<AppState>,
    jar: CookieJar,
    ValidJson(payload): ValidJson<DiscordExchangeRequest>,
) -> AppResult<Response> {
    let cookie = jar
        .get(&state_cookie_name(&payload.state))
        .map(|c| c.value().to_owned());
    if !state_matches(&payload.state, cookie.as_deref()) {
        tracing::warn!("Discord OAuth exchange rejected: state cookie is missing or invalid.");
        return Err(AppError::bad_request("Session OAuth expirée ou invalide."));
    }
    let outcome = match login::login_with_code(&state, &payload.code).await {
        Ok(outcome) => outcome,
        Err(LoginError::Discord(error)) => {
            tracing::warn!(%error, "Discord OAuth error");
            if error.is_rate_limited() {
                return Err(AppError::too_many_requests(
                    "Discord limite temporairement les connexions. Réessaie dans quelques minutes.",
                ));
            }
            return Err(AppError::bad_request("Connexion Discord refusée."));
        }
        Err(LoginError::ProfileUnavailable) => {
            return Err(AppError::bad_request("Profil Discord indisponible."));
        }
        Err(LoginError::App(error)) => return Err(error),
    };
    let mut headers = HeaderMap::new();
    let body = match outcome {
        LoginOutcome::RegistrationClosed => {
            return Err(AppError::forbidden("Inscriptions fermées."));
        }
        LoginOutcome::GuildRequired(message) => return Err(AppError::forbidden(message)),
        LoginOutcome::Refused => {
            add_cookie(&mut headers, clear_session_cookie(&state));
            add_cookie(&mut headers, clear_state_cookie(&state, &payload.state));
            DiscordExchangeResponse {
                message: "Compte refusé ou désactivé.".into(),
                redirect: "/compte-refuse".into(),
                token: None,
                expires: None,
            }
        }
        LoginOutcome::LoggedIn(user) => {
            let (token, expires) = issue_token(&state.config, &user)?;
            add_cookie(&mut headers, session_cookie(&state, &token, expires));
            add_cookie(&mut headers, clear_state_cookie(&state, &payload.state));
            let (path, deadline) = status_target(&state, &user);
            let redirect = match deadline {
                Some(deadline) => format!("{path}?deadline={deadline}"),
                None => path.to_owned(),
            };
            DiscordExchangeResponse {
                message: "Connecté.".into(),
                redirect,
                token: Some(token),
                expires: Some(py_isoformat(&expires)),
            }
        }
    };
    Ok((headers, Json(body)).into_response())
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct CallbackParams {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
    pub error_description: Option<String>,
}

async fn handle_callback(
    state: &AppState,
    code: &str,
    value: &str,
    cookie: Option<&str>,
) -> AppResult<(String, Vec<String>)> {
    let home = |params: &[(&str, Option<&str>)]| frontend_redirect(state, "/", params);
    if !state_matches(value, cookie) {
        tracing::warn!("Discord OAuth callback rejected: state cookie is missing or invalid.");
        return Ok((
            home(&[
                ("error", Some("invalid_state")),
                (
                    "error_description",
                    Some("Session OAuth expirée ou invalide."),
                ),
            ]),
            Vec::new(),
        ));
    }
    let outcome = match login::login_with_code(state, code).await {
        Ok(outcome) => outcome,
        Err(LoginError::Discord(error)) => {
            tracing::warn!(%error, "Discord OAuth error");
            let target = if error.is_rate_limited() {
                home(&[("error", Some("discord_rate_limited"))])
            } else {
                home(&[
                    ("error", Some("discord_failed")),
                    ("error_description", Some("Connexion Discord refusée.")),
                ])
            };
            return Ok((target, Vec::new()));
        }
        Err(LoginError::ProfileUnavailable) => {
            return Ok((
                home(&[("error", Some("discord_profile_unavailable"))]),
                Vec::new(),
            ));
        }
        Err(LoginError::App(error)) => return Err(error),
    };
    Ok(match outcome {
        LoginOutcome::RegistrationClosed => {
            (home(&[("error", Some("registration_closed"))]), Vec::new())
        }
        LoginOutcome::Refused => (
            frontend_redirect(state, "/compte-refuse", &[]),
            vec![clear_session_cookie(state)],
        ),
        LoginOutcome::GuildRequired(message) => (
            home(&[
                ("error", Some("guild_required")),
                ("error_description", Some(message)),
            ]),
            Vec::new(),
        ),
        LoginOutcome::LoggedIn(user) => {
            let (token, expires) = issue_token(&state.config, &user)?;
            let (path, deadline) = status_target(state, &user);
            (
                frontend_redirect(state, path, &[("deadline", deadline.as_deref())]),
                vec![session_cookie(state, &token, expires)],
            )
        }
    })
}

/// Retour de Discord : connexion puis redirection vers le site.
#[utoipa::path(get, path = "/api/auth/discord/callback", tag = "auth", params(CallbackParams),
    responses((status = 302, description = "Vers le site (page selon le statut du compte, ou erreur)")))]
pub async fn discord_callback(
    State(state): State<AppState>,
    jar: CookieJar,
    Query(params): Query<CallbackParams>,
) -> AppResult<Response> {
    let value = params.state.clone().filter(|s| !s.is_empty());
    let cookie = value
        .as_ref()
        .and_then(|v| jar.get(&state_cookie_name(v)))
        .map(|c| c.value().to_owned());
    let (location, mut cookies) =
        if let Some(error) = params.error.as_deref().filter(|e| !e.is_empty()) {
            (
                frontend_redirect(
                    &state,
                    "/",
                    &[
                        ("error", Some(error)),
                        ("error_description", params.error_description.as_deref()),
                    ],
                ),
                Vec::new(),
            )
        } else {
            match (
                params.code.as_deref().filter(|c| !c.is_empty()),
                value.as_deref(),
            ) {
                (Some(code), Some(value)) => {
                    handle_callback(&state, code, value, cookie.as_deref()).await?
                }
                _ => (
                    frontend_redirect(&state, "/", &[("error", Some("missing_code"))]),
                    Vec::new(),
                ),
            }
        };
    if let Some(value) = &value {
        cookies.push(clear_state_cookie(&state, value));
    }
    Ok(redirect(&location, cookies))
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
        login::complete_profile(&state, &current.user, &payload.prenomRP, &payload.nomRP).await?;
    // Réponse lue sur le compte seul, comme l'ancienne API (`response_model`
    // appliqué au modèle) : les accès calculés gardent leur valeur par défaut.
    let mut response = UserResponse::base(&user);
    response.is_service_chief = current.is_service_chief;
    response.is_spectator = current.is_spectator();
    Ok(Json(response))
}

/// Termine la session (jeton révoqué) et retire le cookie.
#[utoipa::path(post, path = "/api/auth/logout", tag = "auth", responses((status = 200, body = MessageResponse)))]
pub async fn logout(State(state): State<AppState>, jar: CookieJar) -> AppResult<Response> {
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
    let user = authenticate_token(&state.db, &state.config, &token, SESSION_TOKEN).await?;
    let user = User::find(&state.db, user.id)
        .await?
        .ok_or_else(|| AppError::unauthorized("Session invalide."))?;
    Ok(Json(AccountStatus {
        status: user.status().to_owned(),
    }))
}
