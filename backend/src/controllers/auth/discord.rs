//! Connexion Discord OAuth2 : départ vers Discord, URL d'autorisation, échange
//! du code (appelé par le site) et retour de Discord.

use axum::Json;
use axum::extract::State;
use axum::http::header::LOCATION;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum_extra::extract::CookieJar;
use serde::Deserialize;
use utoipa::IntoParams;

use super::requests::DiscordExchangeRequest;
use super::{add_cookie, clear_session_cookie};
use crate::errors::{AppError, AppResult, ErrorBody};
use crate::extractors::{Query, ValidJson};
use crate::services::auth::{
    self as login, LoginError, LoginOutcome, PENDING_TTL_SECONDS, frontend_redirect, new_state,
    state_cookie_name, state_matches, status_target,
};
use crate::services::discord;
use crate::services::session::issue_token;
use crate::state::AppState;
use crate::utils::cookies::{CookieLife, set_cookie};
use crate::utils::time::py_isoformat;
use crate::views::auth::{DiscordAuthorizeUrl, DiscordExchangeResponse};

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
