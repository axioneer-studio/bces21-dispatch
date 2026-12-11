//! Tests sur une vraie base PostgreSQL (jetable, voir `TestDb`) : migrations,
//! sessions, validation, écritures et WebSocket. Ignorés sans
//! `TEST_DATABASE_URL`.

mod common;

use std::net::SocketAddr;

use axum::http::StatusCode;
use bces_dispatch::models::user::User;
use bces_dispatch::services::session;
use bces_dispatch::{app, database};
use chrono::Utc;
use common::{TestDb, call, get, send_json, state_with};
use futures::StreamExt;
use serde_json::{Value, json};

/// Base migrée, avec un super-admin et son jeton de session.
async fn prepared() -> Option<(TestDb, String)> {
    let db = TestDb::create().await?;
    database::init(&db.pool).await.expect("migrations");
    let user = User::insert_from_discord(&db.pool, "1000", "admin", None, None, true, Utc::now())
        .await
        .expect("compte");
    let config = bces_dispatch::config::Config::for_tests();
    let (token, _) = session::issue_token(&config, &user).expect("jeton");
    Some((db, token))
}

#[tokio::test]
async fn migrations_are_idempotent_and_seed_the_legacy_defaults() {
    let Some(db) = TestDb::create().await else {
        return;
    };
    database::init(&db.pool)
        .await
        .expect("première initialisation");
    database::init(&db.pool)
        .await
        .expect("seconde initialisation : rien à refaire");
    let stages: Vec<(i32, String, String)> =
        sqlx::query_as("SELECT id, stage, key FROM intern_simulation_criteria ORDER BY id")
            .fetch_all(&db.pool)
            .await
            .unwrap();
    assert_eq!(stages.len(), 11, "critères par défaut, une seule fois");
    assert_eq!(
        (stages[0].1.as_str(), stages[0].2.as_str()),
        ("trial", "on_site"),
        "ordre de l'ancienne API"
    );
    let statuses: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM intervention_statuses")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert!(statuses > 0, "statuts d'intervention par défaut");
    db.drop_database().await;
}

#[tokio::test]
async fn a_session_works_until_logout() {
    let Some((db, token)) = prepared().await else {
        return;
    };
    let router = app::build(state_with(db.pool.clone()));

    let me = call(&router, get("/api/me", Some(&token))).await;
    assert_eq!(me.status, StatusCode::OK, "{:?}", me.json);
    assert_eq!(me.json["discord_id"], "1000");
    assert_eq!(me.json["is_super_admin"], true);

    let logout = call(
        &router,
        send_json("POST", "/api/auth/logout", Some(&token), &Value::Null),
    )
    .await;
    assert_eq!(logout.status, StatusCode::OK);
    let cleared = logout
        .headers
        .get_all("set-cookie")
        .iter()
        .any(|c| c.to_str().unwrap_or("").starts_with("bces_session="));
    assert!(cleared, "cookie effacé");

    let after = call(&router, get("/api/me", Some(&token))).await;
    assert_eq!(after.status, StatusCode::UNAUTHORIZED, "jeton révoqué");
    db.drop_database().await;
}

#[tokio::test]
async fn a_token_signed_like_the_python_api_is_accepted() {
    let Some((db, _)) = prepared().await else {
        return;
    };
    let router = app::build(state_with(db.pool.clone()));
    let user: (i32,) = sqlx::query_as("SELECT id FROM users WHERE discord_id = '1000'")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    // Charge utile de PyJWT (app/auth/session.py) : sub en texte, iat/exp entiers.
    let now = Utc::now().timestamp();
    let claims = json!({"sub": user.0.to_string(), "did": "1000", "iat": now, "exp": now + 600, "type": "session"});
    let secret = bces_dispatch::config::Config::for_tests().session_secret;
    let token = jsonwebtoken::encode(
        &jsonwebtoken::Header::new(jsonwebtoken::Algorithm::HS256),
        &claims,
        &jsonwebtoken::EncodingKey::from_secret(secret.as_bytes()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        call(&router, get("/api/me", Some(&token))).await.status,
        StatusCode::OK
    );
    let other_account = json!({"sub": user.0.to_string(), "did": "9999", "iat": now, "exp": now + 600, "type": "session"});
    let token = jsonwebtoken::encode(
        &jsonwebtoken::Header::new(jsonwebtoken::Algorithm::HS256),
        &other_account,
        &jsonwebtoken::EncodingKey::from_secret(secret.as_bytes()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        call(&router, get("/api/me", Some(&token))).await.status,
        StatusCode::UNAUTHORIZED,
        "autre compte Discord"
    );
    db.drop_database().await;
}

#[tokio::test]
async fn validation_errors_list_every_field_like_pydantic() {
    let Some((db, token)) = prepared().await else {
        return;
    };
    let router = app::build(state_with(db.pool.clone()));
    let reply = call(
        &router,
        send_json("POST", "/api/stock/items", Some(&token), &json!({})),
    )
    .await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        reply.json,
        json!({"detail": [
            {"type": "missing", "loc": ["body", "location"], "msg": "Field required", "input": {}},
            {"type": "missing", "loc": ["body", "name"], "msg": "Field required", "input": {}}
        ]})
    );
    let reply = call(
        &router,
        send_json(
            "POST",
            "/api/admin/groups",
            Some(&token),
            &json!({"name": "G", "color": "red"}),
        ),
    )
    .await;
    assert_eq!(reply.json["detail"][0]["ctx"], json!({"error": {}}));
    db.drop_database().await;
}

#[tokio::test]
async fn creations_answer_201_and_are_listed() {
    let Some((db, token)) = prepared().await else {
        return;
    };
    let router = app::build(state_with(db.pool.clone()));
    let created = call(
        &router,
        send_json(
            "POST",
            "/api/stock/companies",
            Some(&token),
            &json!({"name": "Pharma"}),
        ),
    )
    .await;
    assert_eq!(created.status, StatusCode::CREATED, "{:?}", created.json);
    assert_eq!(
        created.json,
        json!({"id": 1, "name": "Pharma", "logo_url": "", "orderable": true})
    );
    let duplicate = call(
        &router,
        send_json(
            "POST",
            "/api/stock/companies",
            Some(&token),
            &json!({"name": "pharma"}),
        ),
    )
    .await;
    assert_eq!(duplicate.status, StatusCode::CONFLICT);
    let page = call(&router, get("/api/stock", Some(&token))).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(
        page.json["companies"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["name"] == "Pharma")
    );
    db.drop_database().await;
}

#[tokio::test]
async fn the_websocket_sends_the_dispatch_snapshot_on_connect() {
    let Some((db, token)) = prepared().await else {
        return;
    };
    let router = app::build(state_with(db.pool.clone()));
    let ticket = call(&router, get("/api/auth/ws-ticket", Some(&token)))
        .await
        .json["ticket"]
        .as_str()
        .unwrap()
        .to_owned();

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        axum::serve(
            listener,
            router.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .unwrap();
    });

    let refused = tokio_tungstenite::connect_async(format!("ws://{addr}/ws/dispatch")).await;
    assert!(refused.is_err(), "connexion sans ticket refusée");

    let (mut socket, _) =
        tokio_tungstenite::connect_async(format!("ws://{addr}/ws/dispatch?ticket={ticket}"))
            .await
            .expect("connexion");
    let first = tokio::time::timeout(std::time::Duration::from_secs(10), socket.next())
        .await
        .expect("message")
        .expect("flux")
        .expect("trame");
    let message: Value = serde_json::from_str(first.to_text().unwrap()).unwrap();
    assert_eq!(message["type"], "snapshot");
    assert!(message["data"].is_object());

    server.abort();
    db.drop_database().await;
}
