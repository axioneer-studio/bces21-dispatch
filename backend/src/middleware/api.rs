//! Couche commune aux routes `/api/*`.
//!
//! - Réponses propres au compte : `Cache-Control: private, no-store` si la
//!   route n'en a pas posé.
//! - Après une écriture réussie (POST, PUT, PATCH, DELETE, statut < 400) :
//!   l'état du Dispatch en cache est invalidé, puis, en tâche de fond,
//!   `data_changed` est diffusé (avec le chemin, pour que chaque page ne
//!   recharge que ce qui la concerne), les événements de l'agenda après une
//!   écriture de l'Agenda, et la feuille des poches de sang après une
//!   écriture du Stock.

use axum::extract::{Request, State};
use axum::http::{HeaderValue, Method, header};
use axum::middleware::Next;
use axum::response::Response;
use serde_json::json;

use crate::services::agenda as agenda_service;
use crate::state::AppState;

pub fn is_write(method: &Method) -> bool {
    matches!(
        *method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    )
}

/// POST qui ne modifie rien (aperçu d'un PDF) : ni invalidation ni diffusion.
pub fn is_read_only_post(method: &Method, path: &str) -> bool {
    *method == Method::POST && path.ends_with("/autopsy-report/preview")
}

pub async fn api_layer(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let path = request.uri().path().to_owned();
    let method = request.method().clone();
    let mut response = next.run(request).await;
    if !path.starts_with("/api/") {
        return response;
    }
    if !response.headers().contains_key(header::CACHE_CONTROL) {
        response.headers_mut().insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("private, no-store"),
        );
    }
    if is_write(&method) && !is_read_only_post(&method, &path) && response.status().as_u16() < 400 {
        state.realtime.invalidate_snapshot().await;
        let background = state.clone();
        let changed = path.clone();
        state.spawn(async move { notify_data_changed(background, changed).await });
        if path.starts_with("/api/stock/") {
            state.blood_sheet.request_sync(false);
        }
    }
    response
}

async fn notify_data_changed(state: AppState, path: String) {
    state
        .realtime
        .broadcast(json!({"type": "data_changed", "path": path}))
        .await;
    if path.starts_with("/api/agenda/") {
        match agenda_service::events_message(&state).await {
            Ok(message) => state.realtime.broadcast(message).await,
            Err(error) => tracing::warn!(%error, "diffusion agenda_events échouée"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_is_not_a_write() {
        let preview = "/api/hospital/morgue/3/autopsy-report/preview";
        assert!(is_read_only_post(&Method::POST, preview));
        assert!(!is_read_only_post(
            &Method::POST,
            "/api/hospital/morgue/3/autopsy-report/generate"
        ));
        assert!(!is_read_only_post(&Method::PUT, preview));
    }
}
