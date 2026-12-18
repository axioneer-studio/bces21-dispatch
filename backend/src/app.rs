//! Assemblage de l'application : routes, documentation, middlewares.

use std::collections::BTreeSet;
use std::time::Duration;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::http::{HeaderName, HeaderValue, Request, Response, StatusCode};
use tower_http::cors::{AllowHeaders, AllowMethods, AllowOrigin, CorsLayer};
use tower_http::request_id::{
    MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer,
};
use tower_http::trace::TraceLayer;
use tracing::Span;
use utoipa::openapi::security::{
    ApiKey, ApiKeyValue, HttpAuthScheme, HttpBuilder, SecurityRequirement, SecurityScheme,
};
use utoipa::{Modify, OpenApi};
use utoipa_swagger_ui::SwaggerUi;

use crate::errors::AppError;
use crate::services::access::api_keys::SCOPES;
use crate::state::AppState;

const REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");

/// Cookie de session et clés API, décrits dans la documentation.
struct SessionCookie;

impl Modify for SessionCookie {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "session",
            SecurityScheme::ApiKey(ApiKey::Cookie(ApiKeyValue::with_description(
                "bces_session",
                "Cookie de session posé par la connexion Discord (/api/auth/discord/login).",
            ))),
        );
        components.add_security_scheme(
            "api_key",
            SecurityScheme::Http(
                HttpBuilder::new()
                    .scheme(HttpAuthScheme::Bearer)
                    .description(Some(
                        "Clé API (Administration › Clés API), en lecture seule.",
                    ))
                    .build(),
            ),
        );
    }
}

#[derive(OpenApi)]
#[openapi(
    info(title = "BCES21 Dispatch API", description = "API du Dispatch du BCES21 (Rust, Axum)."),
    // Routes servies hors `OpenApiRouter` (segment `{size}.png`, que le
    // routeur Axum ne sait pas découper).
    paths(crate::controllers::branding::get_app_icon),
    modifiers(&SessionCookie)
)]
struct ApiDoc;

/// CORS : origines de `CORS_ALLOW_ORIGINS`, cookies autorisés.
pub fn cors(origins: &[String]) -> CorsLayer {
    let origins: Vec<HeaderValue> =
        origins.iter().filter_map(|origin| origin.parse().ok()).collect();
    CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
        .allow_credentials(true)
        .allow_methods(AllowMethods::mirror_request())
        .allow_headers(AllowHeaders::mirror_request())
        .max_age(Duration::from_secs(600))
}

/// Une ligne par réponse, même hors mode debug (le `TraceLayer` par défaut
/// écrit au niveau `debug`, invisible en production) : statut et durée, dans le
/// span de la requête (méthode, chemin, identifiant). Erreur serveur en `error`,
/// requête refusée en `warn`, sauf les refus courants (non connecté, interdit,
/// introuvable) qui restent en `info`.
fn log_response<B>(response: &Response<B>, latency: Duration, _span: &Span) {
    let status = response.status().as_u16();
    let latency_ms = latency.as_millis();
    match status {
        500.. => tracing::error!(status, latency_ms, "réponse en erreur"),
        401 | 403 | 404 => tracing::info!(status, latency_ms, "réponse"),
        400.. => tracing::warn!(status, latency_ms, "requête refusée"),
        _ => tracing::info!(status, latency_ms, "réponse"),
    }
}

/// Application complète, prête à servir.
pub fn build(state: AppState) -> Router {
    let (router, mut openapi) = crate::routes::router().split_for_parts();
    let doc = ApiDoc::openapi();
    openapi.info = doc.info;
    openapi.paths.paths.extend(doc.paths.paths);
    openapi.info.version = state.config.app_version.clone();
    openapi.info.title = state.config.app_name.clone();
    if let Some(components) = doc.components {
        let target = openapi.components.get_or_insert_with(Default::default);
        target.security_schemes.extend(components.security_schemes);
    }
    let reads = SCOPES.iter().flat_map(|scope| scope.parts).flat_map(|part| part.reads);
    let routes: BTreeSet<&str> = reads.map(|read| read.route).collect();
    for route in routes {
        if let Some(get) =
            openapi.paths.paths.get_mut(route).and_then(|item| item.get.as_mut())
        {
            get.security
                .get_or_insert_with(Vec::new)
                .push(SecurityRequirement::new("api_key", Vec::<String>::new()));
        }
    }
    let cors = cors(&state.config.cors_allow_origins);
    router
        .merge(SwaggerUi::new("/docs").url("/openapi.json", openapi))
        // Réponses de Starlette pour une route inconnue ou une méthode non servie.
        .fallback(|| async { AppError::not_found("Not Found") })
        .method_not_allowed_fallback(|| async { AppError::new(StatusCode::METHOD_NOT_ALLOWED, "Method Not Allowed") })
        .layer(axum::middleware::from_fn_with_state(state.clone(), crate::middleware::api_key::api_key_layer))
        // Avant la diffusion de `api_layer` : les pages rechargées voient déjà le log.
        .layer(axum::middleware::from_fn_with_state(state.clone(), crate::middleware::activity::activity_layer))
        .layer(axum::middleware::from_fn_with_state(state.clone(), crate::middleware::api::api_layer))
        .layer(DefaultBodyLimit::disable())
        .layer(cors)
        .layer(PropagateRequestIdLayer::new(REQUEST_ID))
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(|request: &Request<_>| {
                    let id = request.headers().get(REQUEST_ID).and_then(|v| v.to_str().ok()).unwrap_or("-");
                    tracing::info_span!("http", method = %request.method(), path = %request.uri().path(), request_id = %id)
                })
                // La ligne de réponse suffit ; l'échec (5xx) y est déjà écrit en `error`.
                .on_request(())
                .on_response(log_response)
                .on_failure(()),
        )
        .layer(SetRequestIdLayer::new(REQUEST_ID, MakeRequestUuid))
        .with_state(state)
}
