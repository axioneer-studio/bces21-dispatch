//! `/ws/dispatch` : écran temps réel du Dispatch et de l'Agenda.
//!
//! Authentification par ticket d'une minute (`?ticket=`, voir
//! `POST /api/auth/ws-ticket`) ou par le cookie de session. Un échec refuse
//! la poignée de main, comme l'ancienne API (fermeture avant acceptation).
//! Une fois connecté, l'écran reçoit l'état du Dispatch et les événements de
//! l'Agenda selon ses pages, puis tous les messages diffusés ; `ping` reçoit
//! `{"type":"pong"}`.

use std::time::Duration;

use axum::extract::ws::{CloseFrame, Message, Utf8Bytes, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum_extra::extract::CookieJar;
use futures::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::json;
use utoipa::IntoParams;

use crate::models::role::Role;
use crate::services::access::pages::user_has_page_access;
use crate::services::access::{CurrentUser, service_chief};
use crate::services::session::{SESSION_TOKEN, WS_TOKEN, authenticate_token};
use crate::services::{agenda, dispatch};
use crate::state::AppState;
use crate::websocket::dumps;
use crate::websocket::hub::{Outgoing, SEND_TIMEOUT};

#[derive(Debug, Deserialize, IntoParams)]
pub struct WsParams {
    /// Ticket d'une minute (`POST /api/auth/ws-ticket`).
    pub ticket: Option<String>,
}

/// Raison d'un refus de connexion (journalisée, la poignée de main est refusée).
fn refuse(reason: &'static str) -> Response {
    tracing::debug!(reason, "connexion WebSocket refusée");
    (StatusCode::FORBIDDEN, reason).into_response()
}

async fn authenticate(
    state: &AppState,
    params: WsParams,
    jar: &CookieJar,
) -> Result<CurrentUser, &'static str> {
    let (token, kind) = match params.ticket.filter(|t| !t.is_empty()) {
        Some(ticket) => (ticket, WS_TOKEN),
        None => match jar
            .get(&state.config.session_cookie_name)
            .map(|c| c.value().to_owned())
            .filter(|v| !v.is_empty())
        {
            Some(token) => (token, SESSION_TOKEN),
            None => return Err("Non authentifié"),
        },
    };
    let user = authenticate_token(&state.db, &state.config, &token, kind)
        .await
        .map_err(|_| "Session invalide")?;
    if user.status() != "active" {
        return Err("Compte non autorisé");
    }
    let roles =
        Role::for_user(&state.db, user.id).await.map_err(|_| "Session invalide")?;
    let is_service_chief = service_chief::is_service_chief(&state.db, user.id)
        .await
        .map_err(|_| "Session invalide")?;
    Ok(CurrentUser {
        user,
        roles,
        is_service_chief,
    })
}

/// Connexion temps réel.
#[utoipa::path(get, path = "/ws/dispatch", tag = "realtime", params(WsParams),
    responses((status = 101, description = "Connexion WebSocket ouverte"), (status = 403, description = "Non authentifié, session invalide ou compte non autorisé")))]
pub async fn dispatch_ws(
    State(state): State<AppState>,
    Query(params): Query<WsParams>,
    jar: CookieJar,
    upgrade: WebSocketUpgrade,
) -> Response {
    let user = match authenticate(&state, params, &jar).await {
        Ok(user) => user,
        Err(reason) => return refuse(reason),
    };
    upgrade.on_upgrade(move |socket| serve(state, user, socket))
}

async fn serve(state: AppState, user: CurrentUser, socket: WebSocket) {
    let hub = &state.realtime.hub;
    let registration = hub.register(Some(user.id())).await;
    let client = registration.id;
    let (mut sink, mut stream) = socket.split();

    // Écriture : la file de l'écran, avec un délai maximal par message.
    let mut receiver = registration.receiver;
    let writer = tokio::spawn(async move {
        while let Some(outgoing) = receiver.recv().await {
            let (message, last) = match outgoing {
                Outgoing::Text(text) => {
                    (Message::Text(Utf8Bytes::from(text.as_ref())), false)
                }
                Outgoing::Close {
                    code,
                    reason,
                } => (
                    Message::Close(Some(CloseFrame {
                        code,
                        reason: Utf8Bytes::from_static(reason),
                    })),
                    true,
                ),
            };
            match tokio::time::timeout(SEND_TIMEOUT, sink.send(message)).await {
                Ok(Ok(())) if !last => {}
                _ => break,
            }
        }
        let _ = tokio::time::timeout(Duration::from_secs(1), sink.close()).await;
    });

    // État initial selon les pages du compte.
    if user_has_page_access(&user, "dispatch") {
        match dispatch::current_snapshot(&state).await {
            Ok(snapshot) => {
                hub.send_to(
                    client,
                    dumps(&json!({"type": "snapshot", "data": snapshot})),
                )
                .await;
            }
            Err(error) => tracing::warn!(%error, "WS error: état initial du Dispatch"),
        }
    }
    if user_has_page_access(&user, "agenda") {
        match agenda::events_message(&state).await {
            Ok(message) => {
                hub.send_to(client, dumps(&message)).await;
            }
            Err(error) => tracing::warn!(%error, "WS error: événements de l'Agenda"),
        }
    }

    // Lecture : `ping` → `pong`, jusqu'à la déconnexion ou l'arrêt.
    let pong = dumps(&json!({"type": "pong"}));
    loop {
        let next = tokio::select! {
            () = state.shutdown.cancelled() => break,
            next = stream.next() => next,
        };
        match next {
            Some(Ok(Message::Text(text))) => {
                if text.as_str() == "ping" && !hub.send_to(client, pong.clone()).await {
                    break;
                }
            }
            Some(Ok(Message::Close(_))) | None => break,
            Some(Ok(_)) => {}
            Some(Err(error)) => {
                tracing::debug!(%error, "WS error");
                break;
            }
        }
    }
    hub.unregister(client).await;
    writer.abort();
}
