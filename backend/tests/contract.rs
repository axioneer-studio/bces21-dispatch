//! Contrat HTTP de l'API, sans base de données : routes de l'ancienne API,
//! documentation, santé, CORS et format des erreurs d'authentification.

mod common;

use std::collections::BTreeSet;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use bces_dispatch::app;
use common::{call, get, state_without_database};

/// `GET /api/x/{id}` → `GET /api/x/{}` : les noms des paramètres ne font pas
/// partie du contrat.
fn normalize(route: &str) -> String {
    let mut out = String::new();
    let mut in_param = false;
    for c in route.chars() {
        match c {
            '{' => {
                in_param = true;
                out.push_str("{}");
            }
            '}' => in_param = false,
            _ if in_param => {}
            _ => out.push(c),
        }
    }
    out
}

#[tokio::test]
async fn every_legacy_route_is_served() {
    let router = app::build(state_without_database());
    let spec = call(&router, get("/openapi.json", None)).await;
    assert_eq!(spec.status, StatusCode::OK);
    let mut served = BTreeSet::new();
    for (path, item) in spec.json["paths"].as_object().expect("paths") {
        for method in item.as_object().expect("opérations").keys() {
            served.insert(normalize(&format!("{} {path}", method.to_uppercase())));
        }
    }
    let legacy = include_str!("fixtures/legacy_routes.txt");
    let missing: Vec<&str> = legacy
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter(|route| !served.contains(&normalize(route)))
        .collect();
    assert!(
        missing.is_empty(),
        "routes de l'ancienne API absentes : {missing:#?}"
    );
}

#[tokio::test]
async fn every_operation_is_documented() {
    let router = app::build(state_without_database());
    let spec = call(&router, get("/openapi.json", None)).await.json;
    for (path, item) in spec["paths"].as_object().unwrap() {
        for (method, operation) in item.as_object().unwrap() {
            assert!(
                operation["responses"]
                    .as_object()
                    .is_some_and(|r| !r.is_empty()),
                "{method} {path} : aucune réponse documentée"
            );
            assert!(
                operation["tags"].as_array().is_some_and(|t| !t.is_empty()),
                "{method} {path} : aucun tag"
            );
        }
    }
    assert!(
        spec["components"]["securitySchemes"]["session"].is_object(),
        "cookie de session documenté"
    );
}

#[tokio::test]
async fn swagger_ui_is_served_at_docs() {
    let router = app::build(state_without_database());
    let reply = call(&router, get("/docs/", None)).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert!(
        String::from_utf8_lossy(&reply.bytes).contains("swagger"),
        "page Swagger UI"
    );
}

#[tokio::test]
async fn health_and_root_keep_their_shape() {
    let router = app::build(state_without_database());
    let health = call(&router, get("/health", None)).await;
    assert_eq!(health.status, StatusCode::OK);
    assert_eq!(health.json["status"], "ok");
    assert_eq!(health.json["timezone"], "Europe/Paris");
    assert!(health.json["version"].is_string());
    let root = call(&router, get("/", None)).await;
    assert_eq!(root.json["message"], "BCES Dispatch API");
    assert!(
        health.headers.contains_key("x-request-id"),
        "identifiant de requête"
    );
}

#[tokio::test]
async fn protected_routes_answer_401_with_a_detail_message() {
    let router = app::build(state_without_database());
    for uri in [
        "/api/me",
        "/api/dispatch/snapshot",
        "/api/admin/users",
        "/api/documents",
    ] {
        let reply = call(&router, get(uri, None)).await;
        assert_eq!(reply.status, StatusCode::UNAUTHORIZED, "{uri}");
        assert!(reply.json["detail"].is_string(), "{uri} : {:?}", reply.json);
    }
}

#[tokio::test]
async fn a_forged_session_is_refused() {
    let router = app::build(state_without_database());
    let reply = call(
        &router,
        get("/api/me", Some("eyJhbGciOiJIUzI1NiJ9.e30.invalid")),
    )
    .await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn cors_allows_the_frontend_with_credentials_only() {
    let router = app::build(state_without_database());
    let preflight = |origin: &str| {
        Request::options("/api/me")
            .header("origin", origin)
            .header("access-control-request-method", "PATCH")
            .header("access-control-request-headers", "content-type")
            .body(Body::empty())
            .unwrap()
    };
    let allowed = call(&router, preflight("http://localhost:3000")).await;
    assert_eq!(
        allowed.headers["access-control-allow-origin"],
        "http://localhost:3000"
    );
    assert_eq!(allowed.headers["access-control-allow-credentials"], "true");
    let refused = call(&router, preflight("https://evil.example")).await;
    assert!(!refused.headers.contains_key("access-control-allow-origin"));
}

#[tokio::test]
async fn unknown_routes_answer_404_json() {
    let router = app::build(state_without_database());
    let reply = call(&router, get("/api/does-not-exist", None)).await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);
    assert_eq!(reply.json["detail"], "Not Found");
    let reply = call(
        &router,
        common::send_json("DELETE", "/health", None, &serde_json::Value::Null),
    )
    .await;
    assert_eq!(reply.status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(reply.json["detail"], "Method Not Allowed");
}

/// Routes accessibles sans session : santé, connexion Discord, déconnexion,
/// image de marque de la page de connexion et WebSocket (qui vérifie son ticket).
const PUBLIC_ROUTES: &[&str] = &[
    "GET /",
    "GET /health",
    "GET /api/auth/discord/url",
    "GET /api/auth/discord/start",
    "GET /api/auth/discord/callback",
    "POST /api/auth/discord/exchange",
    "POST /api/auth/logout",
    "GET /api/branding",
    "GET /api/branding/icon/{}.png",
    "GET /ws/dispatch",
];

#[tokio::test]
async fn every_other_route_requires_a_session() {
    let router = app::build(state_without_database());
    let spec = call(&router, get("/openapi.json", None)).await.json;
    let mut open = Vec::new();
    let mut checked = 0;
    for (path, item) in spec["paths"].as_object().expect("paths") {
        let route_path = normalize(path);
        for method in item.as_object().expect("opérations").keys() {
            let method = method.to_uppercase();
            if PUBLIC_ROUTES.contains(&format!("{method} {route_path}").as_str()) {
                continue;
            }
            let request = Request::builder()
                .method(method.as_str())
                .uri(route_path.replace("{}", "1"))
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .expect("requête");
            checked += 1;
            if call(&router, request).await.status != StatusCode::UNAUTHORIZED {
                open.push(format!("{method} {path}"));
            }
        }
    }
    assert!(checked > 200, "seulement {checked} routes vérifiées");
    assert!(open.is_empty(), "routes ouvertes sans session : {open:#?}");
}
