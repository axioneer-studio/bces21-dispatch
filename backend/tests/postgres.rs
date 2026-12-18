//! Tests sur une vraie base PostgreSQL (jetable, voir `TestDb`) : migrations,
//! sessions, validation, écritures et WebSocket. Ignorés sans
//! `TEST_DATABASE_URL`.

mod common;

use std::net::SocketAddr;

use axum::http::{Request, StatusCode};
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
    let user = User::insert_from_discord(
        &db.pool,
        "1000",
        "admin",
        None,
        None,
        true,
        Utc::now(),
    )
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
    database::init(&db.pool).await.expect("première initialisation");
    database::init(&db.pool).await.expect("seconde initialisation : rien à refaire");
    let stages: Vec<(i32, String, String)> = sqlx::query_as(
        "SELECT id, stage, key FROM intern_simulation_criteria ORDER BY id",
    )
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

    let logout =
        call(&router, send_json("POST", "/api/auth/logout", Some(&token), &Value::Null))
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
    assert_eq!(call(&router, get("/api/me", Some(&token))).await.status, StatusCode::OK);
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
    let reply =
        call(&router, send_json("POST", "/api/stock/items", Some(&token), &json!({})))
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
        json!({"id": 1, "name": "Pharma", "logo_url": "", "orderable": true, "fleet_repair": false})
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
        page.json["companies"].as_array().unwrap().iter().any(|c| c["name"] == "Pharma")
    );
    db.drop_database().await;
}

#[tokio::test]
async fn the_websocket_sends_the_dispatch_snapshot_on_connect() {
    let Some((db, token)) = prepared().await else {
        return;
    };
    let router = app::build(state_with(db.pool.clone()));
    let ticket =
        call(&router, get("/api/auth/ws-ticket", Some(&token))).await.json["ticket"]
            .as_str()
            .unwrap()
            .to_owned();

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        axum::serve(listener, router.into_make_service_with_connect_info::<SocketAddr>())
            .await
            .unwrap();
    });

    let refused =
        tokio_tungstenite::connect_async(format!("ws://{addr}/ws/dispatch")).await;
    assert!(refused.is_err(), "connexion sans ticket refusée");

    let (mut socket, _) = tokio_tungstenite::connect_async(format!(
        "ws://{addr}/ws/dispatch?ticket={ticket}"
    ))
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

#[tokio::test]
async fn autopsy_report_draft_preview_and_rights() {
    let Some((db, token)) = prepared().await else {
        return;
    };
    let router = app::build(state_with(db.pool.clone()));
    let entry = call(
        &router,
        send_json(
            "POST",
            "/api/hospital/morgue",
            Some(&token),
            &json!({"death_date": "2026-08-27", "identity": "Wilson Aaron", "cid": "829-10462"}),
        ),
    )
    .await;
    assert_eq!(entry.status, StatusCode::CREATED, "{:?}", entry.json);
    assert_eq!(entry.json["cid"], "829-10462");
    assert_eq!(entry.json["report_document_id"], Value::Null);
    let base = format!(
        "/api/hospital/morgue/{}/autopsy-report",
        entry.json["id"].as_i64().unwrap()
    );

    // Jamais enregistré : pré-rempli d'après la fiche.
    let report = call(&router, get(&base, Some(&token))).await;
    assert_eq!(report.status, StatusCode::OK, "{:?}", report.json);
    assert_eq!(report.json["saved"], false);
    assert_eq!(report.json["data"]["patient_name"], "Wilson Aaron");
    assert_eq!(report.json["data"]["patient_cid"], "829-10462");

    // Champ inconnu refusé, brouillon valide enregistré puis relu.
    let mut data = report.json["data"].clone();
    data["intrus"] = json!(true);
    let refused =
        call(&router, send_json("PUT", &base, Some(&token), &json!({"data": data})))
            .await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    let mut data = report.json["data"].clone();
    data["death_cause"] = json!("Hémorragie");
    data["wounds"] = json!([{"points": [{"x": 0.4, "y": 0.2}], "description": "Plaie"}]);
    let saved =
        call(&router, send_json("PUT", &base, Some(&token), &json!({"data": data})))
            .await;
    assert_eq!(saved.status, StatusCode::OK, "{:?}", saved.json);
    let again = call(&router, get(&base, Some(&token))).await;
    assert_eq!(again.json["saved"], true);
    assert_eq!(again.json["data"]["death_cause"], "Hémorragie");

    // Écritures simultanées sur le même rapport : le verrou les enchaîne.
    let (a, b) = tokio::join!(
        call(
            &router,
            Request::delete(format!("{base}/map"))
                .header("cookie", format!("bces_session={token}"))
                .body(axum::body::Body::empty())
                .unwrap()
        ),
        call(&router, send_json("PUT", &base, Some(&token), &json!({"data": data}))),
    );
    assert_eq!((a.status, b.status), (StatusCode::OK, StatusCode::OK));

    // Aperçu : un PDF, sans rien écrire.
    let preview = call(
        &router,
        send_json(
            "POST",
            &format!("{base}/preview"),
            Some(&token),
            &json!({"data": data}),
        ),
    )
    .await;
    assert_eq!(preview.status, StatusCode::OK);
    assert_eq!(preview.headers["content-type"], "application/pdf");
    assert!(preview.bytes.starts_with(b"%PDF"));

    // Sans S3, la génération échoue proprement et ne déclare pas l'autopsie.
    let generated = call(
        &router,
        send_json(
            "POST",
            &format!("{base}/generate"),
            Some(&token),
            &json!({"data": data}),
        ),
    )
    .await;
    assert_eq!(generated.status, StatusCode::SERVICE_UNAVAILABLE);
    let morgue = call(&router, get("/api/hospital/morgue", Some(&token))).await;
    assert_eq!(morgue.json["entries"][0]["autopsy_done"], false);
    assert_eq!(morgue.json["can_manage_autopsy"], true);

    // Sans session : refusé.
    let anonymous = call(&router, get(&base, None)).await;
    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
    db.drop_database().await;
}

#[tokio::test]
async fn game_scores_keep_the_best_and_rank_players() {
    let Some((db, token)) = prepared().await else {
        return;
    };
    let other = User::insert_from_discord(
        &db.pool,
        "2000",
        "rival",
        None,
        None,
        true,
        Utc::now(),
    )
    .await
    .expect("compte");
    let config = bces_dispatch::config::Config::for_tests();
    let (rival, _) = session::issue_token(&config, &other).expect("jeton");
    let router = app::build(state_with(db.pool.clone()));
    let play = async |game: &str, token: &str, score: i64| {
        let path = format!("/api/games/{game}/scores");
        call(&router, send_json("PUT", &path, Some(token), &json!({"score": score})))
            .await
    };
    let line = |rank: i64, name: &str, score: i64, is_me: bool| json!({"rank": rank, "name": name, "score": score, "is_me": is_me});

    // Aux points : le plus grand gagne, un moins bon score ne remplace rien.
    play("cargo", &token, 300).await;
    play("cargo", &rival, 500).await;
    let worse = play("cargo", &token, 200).await;
    assert_eq!(worse.status, StatusCode::OK, "{:?}", worse.json);
    let expected = json!([line(1, "rival", 500, false), line(2, "admin", 300, true)]);
    assert_eq!(worse.json, expected);
    let better = play("cargo", &token, 900).await;
    assert_eq!(better.json[0], line(1, "admin", 900, true));

    // Au temps : le plus petit gagne.
    play("mines-small", &token, 40).await;
    play("mines-small", &rival, 25).await;
    let slower = play("mines-small", &rival, 60).await;
    let expected = json!([line(1, "rival", 25, true), line(2, "admin", 40, false)]);
    assert_eq!(slower.json, expected);

    let snake = call(&router, get("/api/games/snake/scores", Some(&token))).await;
    assert_eq!(snake.json, json!([]), "un classement par jeu");
    assert_eq!(play("poker", &token, 5).await.status, StatusCode::NOT_FOUND);
    let zero = play("cargo", &token, 0).await;
    assert_eq!(zero.status, StatusCode::UNPROCESSABLE_ENTITY);
    db.drop_database().await;
}

#[tokio::test]
async fn dispatch_links_are_managed_and_sent_with_the_snapshot() {
    let Some((db, token)) = prepared().await else {
        return;
    };
    let router = app::build(state_with(db.pool.clone()));
    let send = async |method: &str, path: &str, body: Value| {
        call(&router, send_json(method, path, Some(&token), &body)).await
    };
    const PATH: &str = "/api/admin/dispatch-links";
    // Adresses locales : jamais contactées, donc sans logo.
    let local = "http://127.0.0.1:1/";
    let first =
        send("POST", PATH, json!({"title": " Doc ", "url": "127.0.0.1:1/a"})).await;
    assert_eq!(first.status, StatusCode::CREATED, "{:?}", first.json);
    assert_eq!(
        first.json,
        json!({"id": 1, "title": "Doc", "url": "https://127.0.0.1:1/a", "logo_url": null, "logo_light_url": null})
    );
    send("POST", PATH, json!({"title": "Carte", "url": local})).await;
    let bad =
        send("POST", PATH, json!({"title": "X", "url": "javascript:alert(1)"})).await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);

    let moved = send("POST", &format!("{PATH}/2/move?direction=-1"), Value::Null).await;
    assert_eq!(moved.status, StatusCode::OK, "{:?}", moved.json);
    let one = format!("{PATH}/1");
    let renamed = send("PATCH", &one, json!({"title": "Wiki", "url": local})).await;
    assert_eq!(renamed.json["title"], "Wiki");

    sqlx::query("UPDATE dispatch_links SET logo = 'png' WHERE id = 1")
        .execute(&db.pool)
        .await
        .unwrap();
    let lost = send("POST", &format!("{one}/logo"), Value::Null).await;
    assert_eq!(lost.status, StatusCode::BAD_GATEWAY, "l'ancien logo reste");
    send("PATCH", &format!("{PATH}/2"), json!({"title": "Plan", "url": local})).await;

    let snapshot = call(&router, get("/api/dispatch/snapshot", Some(&token))).await;
    let links = snapshot.json["links"].as_array().expect("liens");
    assert_eq!(
        (&links[0]["title"], &links[1]["title"]),
        (&json!("Plan"), &json!("Wiki"))
    );
    let logo = links[1]["logo_url"].as_str().expect("logo");
    let image = call(&router, get(logo, Some(&token))).await;
    assert_eq!(&image.bytes[..], b"png");
    // Sans logo clair, le même sert aux deux thèmes.
    assert_eq!(links[1]["logo_light_url"], Value::Null);
    let light = format!("{logo}&light=true");
    let image = call(&router, get(&light, Some(&token))).await;
    assert_eq!(&image.bytes[..], b"png");
    sqlx::query("UPDATE dispatch_links SET logo_light = 'clair' WHERE id = 1")
        .execute(&db.pool)
        .await
        .unwrap();
    let image = call(&router, get(&light, Some(&token))).await;
    assert_eq!(&image.bytes[..], b"clair");
    assert_eq!(call(&router, get(logo, None)).await.status, StatusCode::UNAUTHORIZED);

    assert_eq!(send("DELETE", &one, Value::Null).await.status, StatusCode::OK);
    assert_eq!(send("DELETE", &one, Value::Null).await.status, StatusCode::NOT_FOUND);
    db.drop_database().await;
}
