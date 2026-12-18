//! Enregistre chaque action réussie dans les Logs (voir `services::activity`).
//! Un souci ici est écrit dans le journal du serveur, jamais renvoyé : l'action
//! de la personne passe toujours.

use axum::body::{Body, to_bytes};
use axum::extract::{FromRequestParts, MatchedPath, Request, State};
use axum::middleware::Next;
use axum::response::Response;

use crate::middleware::auth::Auth;
use crate::services::activity::{Pending, path_params, rule_for};
use crate::state::AppState;

pub async fn activity_layer(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let Some(route) = request.extensions().get::<MatchedPath>().cloned() else {
        return next.run(request).await;
    };
    let Some(rule) = rule_for(request.method().as_str(), route.as_str()) else {
        return next.run(request).await;
    };
    let (mut parts, body) = request.into_parts();
    // Le compte reste dans la requête : l'action ne le recharge pas.
    let user = Auth::from_request_parts(&mut parts, &state).await;
    let path = parts.uri.path().to_owned();
    let request = Request::from_parts(parts, body);
    let Ok(Auth(user)) = user else {
        return next.run(request).await;
    };
    let params = path_params(route.as_str(), &path);
    let pending = match Pending::start(&state.db, rule, &params).await {
        Ok(pending) => pending,
        Err(error) => {
            tracing::warn!(%error, path, "lecture pour les Logs impossible");
            return next.run(request).await;
        }
    };

    let response = next.run(request).await;
    if !response.status().is_success() {
        return response;
    }
    let (response, json) = if pending.needs_body() {
        let (parts, body) = response.into_parts();
        match to_bytes(body, usize::MAX).await {
            Ok(bytes) => {
                let json = serde_json::from_slice(&bytes).ok();
                (Response::from_parts(parts, Body::from(bytes)), json)
            }
            Err(error) => {
                tracing::error!(%error, path, "réponse illisible");
                (Response::from_parts(parts, Body::empty()), None)
            }
        }
    } else {
        (response, None)
    };
    if let Err(error) = pending.finish(&state, &user, json.as_ref()).await {
        tracing::warn!(?error, path, "action absente des Logs");
    }
    response
}
