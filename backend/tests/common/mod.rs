//! Outils communs aux tests d'intégration : application de test, appels
//! HTTP en mémoire et base PostgreSQL jetable.

#![allow(dead_code)]

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use bces_dispatch::config::Config;
use bces_dispatch::state::AppState;
use bces_dispatch::websocket::Realtime;
use http_body_util::BodyExt;
use serde_json::Value;
use sqlx::postgres::PgPoolOptions;
use sqlx::{Connection, PgConnection, PgPool};
use tower::ServiceExt;

/// État sans base joignable : pour les routes qui ne la consultent pas.
pub fn state_without_database() -> AppState {
    let pool = PgPoolOptions::new()
        .acquire_timeout(std::time::Duration::from_millis(200))
        .connect_lazy("postgres://nobody@127.0.0.1:1/none")
        .expect("URL valide");
    AppState::new(Config::for_tests(), pool, Realtime::in_memory())
}

pub fn state_with(pool: PgPool) -> AppState {
    AppState::new(Config::for_tests(), pool, Realtime::in_memory())
}

/// Réponse d'un appel : statut, en-têtes, corps JSON (`Null` si vide ou non JSON).
pub struct Reply {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub json: Value,
    pub bytes: Vec<u8>,
}

pub async fn call(router: &Router, request: Request<Body>) -> Reply {
    let response = router.clone().oneshot(request).await.expect("réponse");
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("corps")
        .to_bytes()
        .to_vec();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    Reply {
        status,
        headers,
        json,
        bytes,
    }
}

pub fn get(uri: &str, cookie: Option<&str>) -> Request<Body> {
    let mut builder = Request::get(uri);
    if let Some(token) = cookie {
        builder = builder.header("cookie", format!("bces_session={token}"));
    }
    builder.body(Body::empty()).expect("requête")
}

pub fn send_json(method: &str, uri: &str, cookie: Option<&str>, body: &Value) -> Request<Body> {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
    if let Some(token) = cookie {
        builder = builder.header("cookie", format!("bces_session={token}"));
    }
    builder.body(Body::from(body.to_string())).expect("requête")
}

/// Base PostgreSQL créée pour un test puis supprimée, sur le serveur de
/// `TEST_DATABASE_URL`. Sans cette variable, `None` : le test est ignoré.
pub struct TestDb {
    pub pool: PgPool,
    server_url: String,
    name: String,
}

impl TestDb {
    pub async fn create() -> Option<Self> {
        let Ok(server_url) = std::env::var("TEST_DATABASE_URL") else {
            eprintln!("TEST_DATABASE_URL absent : test PostgreSQL ignoré");
            return None;
        };
        let name = format!("bces_test_{}", uuid::Uuid::new_v4().simple());
        let mut admin = PgConnection::connect(&server_url)
            .await
            .expect("connexion au serveur de test");
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")))
            .execute(&mut admin)
            .await
            .expect("création de la base");
        admin.close().await.ok();
        let url = with_database(&server_url, &name);
        let pool = PgPoolOptions::new()
            .max_connections(5)
            .connect(&url)
            .await
            .expect("connexion à la base de test");
        Some(Self {
            pool,
            server_url,
            name,
        })
    }

    /// Supprime la base (à appeler en fin de test).
    pub async fn drop_database(self) {
        self.pool.close().await;
        if let Ok(mut admin) = PgConnection::connect(&self.server_url).await {
            let _ = sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
                "DROP DATABASE IF EXISTS {} WITH (FORCE)",
                self.name
            )))
            .execute(&mut admin)
            .await;
        }
    }
}

/// Même serveur, autre base.
fn with_database(url: &str, name: &str) -> String {
    let (base, query) = match url.split_once('?') {
        Some((base, query)) => (base, format!("?{query}")),
        None => (url, String::new()),
    };
    let server = base.rsplit_once('/').map_or(base, |(server, _)| server);
    format!("{server}/{name}{query}")
}
