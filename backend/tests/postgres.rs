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
async fn hospital_status_changes_are_logged_once() {
    let Some((db, token)) = prepared().await else {
        return;
    };
    let router = app::build(state_with(db.pool.clone()));
    let set = async |status: &str| {
        let body = json!({"hospital_status": status});
        let path = "/api/dispatch/state";
        let reply = call(&router, send_json("PATCH", path, Some(&token), &body)).await;
        assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.json);
    };
    set("ferme").await;
    call(&router, send_json("DELETE", "/api/logs/hospital", Some(&token), &json!({})))
        .await;

    set("nuit").await;
    set("nuit").await; // Inchangé : pas de ligne.
    // Plusieurs pages ouvertes ferment en même temps, sans personne en service.
    tokio::join!(set("ferme"), set("ferme"), set("ferme"));
    set("ouvert").await;
    let storm = json!({"delete_interventions": false});
    let path = "/api/dispatch/assignments/reset";
    let reply = call(&router, send_json("POST", path, Some(&token), &storm)).await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.json);

    let logs = call(&router, get("/api/logs/interventions", Some(&token))).await;
    let lines: Vec<Value> = logs
        .json
        .as_array()
        .expect("logs")
        .iter()
        .map(|log| {
            assert_eq!(log["target"], "hopital");
            let change = &log["changes"][0];
            json!([log["logged_by"], change["from"], change["to"]])
        })
        .collect();
    assert_eq!(
        json!(lines),
        json!([
            ["admin", "Ouvert", "Fermé"],
            ["admin", "Fermé", "Ouvert"],
            ["Automatique", "Mode nuit", "Fermé"],
            ["admin", "Fermé", "Mode nuit"],
        ])
    );

    // Comptés et effacés à part des interventions.
    let summary = call(&router, get("/api/logs/summary", Some(&token))).await;
    assert_eq!(summary.json["hospital"]["count"], 4);
    assert_eq!(summary.json["interventions"]["count"], 0);
    let clear = async |kind: &str| {
        let path = format!("/api/logs/{kind}");
        call(&router, send_json("DELETE", &path, Some(&token), &json!({}))).await.json
    };
    assert_eq!(clear("interventions").await, json!({"deleted": 0}));
    assert_eq!(clear("hospital").await, json!({"deleted": 4}));
    db.drop_database().await;
}

#[tokio::test]
async fn site_actions_are_logged_as_sentences() {
    let Some((db, token)) = prepared().await else {
        return;
    };
    bces_dispatch::services::activity::check_queries(&db.pool).await.expect("requêtes");
    let router = app::build(state_with(db.pool.clone()));
    let send = async |method: &str, path: &str, body: Value| {
        let reply = call(&router, send_json(method, path, Some(&token), &body)).await;
        assert!(reply.status.is_success(), "{method} {path} : {}", reply.status);
        reply.json
    };
    // Dernières phrases d'un type, la plus récente d'abord.
    let sentences = async |kind: &str| -> Vec<String> {
        let logs = call(&router, get("/api/logs/activity", Some(&token))).await.json;
        let logs = logs.as_array().expect("logs").clone();
        logs.iter()
            .filter(|log| log["kind"] == kind)
            .map(|log| {
                let changes = log["changes"].as_array().expect("changements");
                let changes: Vec<String> = changes
                    .iter()
                    .map(|c| {
                        let side = |v: &Value| v.as_str().unwrap_or("vide").to_owned();
                        format!(
                            "{} {}>{}",
                            side(&c["field"]),
                            side(&c["from"]),
                            side(&c["to"])
                        )
                    })
                    .collect();
                let text = |key: &str| log[key].as_str().expect("texte").to_owned();
                let line =
                    format!("{} {} {}", text("logged_by"), text("verb"), text("label"));
                format!("{line} [{}]", changes.join(", "))
            })
            .collect()
    };

    let vehicle =
        send("POST", "/api/admin/vehicles", json!({"name": "Ambulance", "plate": "AB1"}))
            .await;
    let path = format!("/api/admin/vehicles/{}", vehicle["id"]);
    send("PATCH", &path, json!({"name": "Ambulance", "plate": "AB2"})).await;
    // Tout de suite après, par la même personne : la ligne est complétée.
    send("PATCH", &path, json!({"name": "Ambulance", "plate": "AB3"})).await;
    // Retour à la valeur de départ : l'aller-retour reste visible.
    send("PATCH", &path, json!({"name": "Ambulance", "plate": "AB1"})).await;
    send("DELETE", &path, json!({})).await;
    assert_eq!(
        sentences("flotte").await,
        [
            "admin a supprimé le véhicule Ambulance · AB1 []",
            "admin a modifié le véhicule Ambulance · AB1 [Plaque AB3>AB1]",
            "admin a modifié le véhicule Ambulance · AB3 [Plaque AB1>AB3]",
            "admin a ajouté le véhicule Ambulance · AB1 []",
        ]
    );

    send("PUT", "/api/dispatch/note", json!({"content": "RAS"})).await;
    send("PUT", "/api/dispatch/note", json!({"content": "RAS"})).await;
    let note = sentences("note").await;
    assert_eq!(note, ["admin a modifié la prise de note centrale [Note vide>RAS]"]);

    let person = json!({"first_name": "Mike", "last_name": "Ross"});
    let id = send("POST", "/api/employees", person).await["id"].clone();
    let path = format!("/api/employees/{id}");
    send("PATCH", &path, json!({"phone": "555-123456"})).await;
    let rh = sentences("rh").await;
    assert_eq!(rh[0], "admin a modifié l’employé Mike Ross [Téléphone •••>•••]");
    assert_eq!(rh[1], "admin a ajouté l’employé Mike Ross []");

    let pole =
        send("POST", "/api/trainings", json!({"name": "Chirurgie", "emoji": "🔪"}));
    let member = format!("/api/trainings/{}/employees/{id}", pole.await["id"]);
    send("PUT", &member, json!({"status": "in_progress"})).await;
    send("PUT", &member, json!({"status": "lead"})).await;
    let poles = sentences("poles").await;
    assert_eq!(
        poles,
        [
            "admin a changé le rôle de Mike Ross · Chirurgie [Rôle En cours>Responsable]",
            "admin a ajouté Mike Ross · Chirurgie [Rôle vide>En cours]",
            "admin a créé le pôle Chirurgie []",
        ]
    );

    let victim = json!({"full_name": "Bill", "affiliation": "", "injuries": "Bras"});
    let victim = send("POST", "/api/crisis/victims", victim).await["id"].clone();
    let path = format!("/api/crisis/victims/{victim}");
    send("PATCH", &path, json!({"coma": true})).await;
    let crisis = sentences("crise").await;
    assert_eq!(crisis[0], "admin a modifié le blessé Bill [Coma Non>Oui]");
    assert_eq!(crisis[1], "admin a ajouté le blessé Bill []");

    let room = send("POST", "/api/hospital/rooms", json!({"name": "Test 9"})).await;
    let bed = format!("/api/hospital/rooms/{}/beds", room["id"]);
    let bed = send("POST", &bed, json!({"label": "Lit 1"})).await["id"].clone();
    let path = format!("/api/hospital/beds/{bed}/patient");
    send(
        "PUT",
        &path,
        json!({"patient_name": "Bill", "reason": "Repos", "arrival_date": "2026-12-18"}),
    )
    .await;
    send("DELETE", &path, json!({})).await;
    let dead = json!({"death_date": "2026-12-18", "identity": "John"});
    send("POST", "/api/hospital/morgue", dead).await;
    let patients = sentences("patients").await;
    assert_eq!(patients[0], "admin a ajouté le défunt John []");
    assert_eq!(patients[1], "admin a sorti de chambre Bill []");
    let entered = &patients[2];
    assert!(entered.starts_with("admin a mis en chambre Bill [Lit vide>Test 9 · Lit 1"));

    send("POST", "/api/documents/folders", json!({"name": "Notes"})).await;
    let documents = sentences("documents").await;
    assert_eq!(documents, ["admin a créé le dossier Notes []"]);

    // Les statuts LSES et SAFD, ou une demande refusée : aucune ligne.
    let refused = send_json("POST", "/api/admin/vehicles", Some(&token), &json!({}));
    assert_eq!(call(&router, refused).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(sentences("flotte").await.len(), 4);

    // Effacer un type se voit aussi.
    let cleared = send("DELETE", "/api/logs/activity/flotte", json!({})).await;
    assert_eq!(cleared, json!({"deleted": 4}));
    let admin = sentences("administration").await;
    assert_eq!(admin, ["admin a effacé les logs Flotte []"]);
    let summary = call(&router, get("/api/logs/summary", Some(&token))).await;
    assert_eq!(summary.json["activity"]["note"]["count"], 1);
    db.drop_database().await;
}

#[tokio::test]
async fn api_keys_read_only_their_parts() {
    use bces_dispatch::services::access::api_keys::SCOPES;
    let Some((db, token)) = prepared().await else {
        return;
    };
    let router = app::build(state_with(db.pool.clone()));
    let with_key = |method: &str, path: &str, key: &str| {
        Request::builder()
            .method(method)
            .uri(path)
            .header("authorization", format!("Bearer {key}"))
            .header("content-type", "application/json")
            .body(axum::body::Body::from("{}"))
            .expect("requête")
    };
    let path = "/api/admin/api-keys";
    let create = async |name: &str, scopes: Value| {
        let body = json!({"name": name, "scopes": scopes});
        call(&router, send_json("POST", path, Some(&token), &body)).await
    };
    for scopes in [json!([]), json!(["inconnu"])] {
        assert_eq!(create("X", scopes).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    }

    let stock = create("Bot", json!(["stock"])).await;
    assert_eq!(stock.status, StatusCode::CREATED, "{:?}", stock.json);
    let key = stock.json["token"].as_str().expect("clé").to_owned();
    let status = async |method: &str, path: &str, key: &str| {
        call(&router, with_key(method, path, key)).await.status
    };
    assert_eq!(status("GET", "/api/stock", &key).await, StatusCode::OK);
    assert_eq!(status("GET", "/api/employees", &key).await, StatusCode::FORBIDDEN);
    assert_eq!(status("POST", "/api/stock/items", &key).await, StatusCode::FORBIDDEN);
    assert_eq!(status("GET", "/api/stock", "bces_faux").await, StatusCode::UNAUTHORIZED);

    // « Tout » : chaque lecture sans paramètre répond, rien ne s'écrit.
    let all: Vec<&str> = SCOPES.iter().map(|scope| scope.key).collect();
    let full = create("Tout", json!(all)).await.json;
    assert_eq!(full["scopes"], json!(["*"]));
    let full = full["token"].as_str().expect("clé").to_owned();
    let reads = SCOPES.iter().flat_map(|scope| scope.parts).flat_map(|part| part.reads);
    for route in reads.map(|read| read.route) {
        // Ces deux-là demandent une recherche ou une sélection.
        if route.contains('{')
            || route.ends_with("/search")
            || route.ends_with("/archive")
        {
            continue;
        }
        let reply = call(&router, with_key("GET", route, &full)).await;
        assert_eq!(reply.status, StatusCode::OK, "{route} : {:?}", reply.json);
    }
    let search = "/api/documents/search?q=test";
    assert_eq!(status("GET", search, &full).await, StatusCode::OK);
    for closed in [path, "/api/me", "/api/auth/ws-ticket"] {
        assert_eq!(status("GET", closed, &full).await, StatusCode::FORBIDDEN, "{closed}");
    }
    assert_eq!(status("POST", path, &full).await, StatusCode::FORBIDDEN);

    // La liste ne montre jamais la clé complète.
    let list = call(&router, get(path, Some(&token))).await;
    assert_eq!(list.json["keys"].as_array().map(Vec::len), Some(2));
    assert!(!String::from_utf8_lossy(&list.bytes).contains(&key));
    assert!(list.json["keys"][1]["last_used_at"].is_string());

    // Sous-catégories : seule leur part de la réponse sort.
    let fields = async |key: &str, path: &str| -> Vec<String> {
        let reply = call(&router, with_key("GET", path, key)).await;
        assert_eq!(reply.status, StatusCode::OK, "{path} : {:?}", reply.json);
        reply.json.as_object().expect("objet").keys().cloned().collect()
    };
    assert!(fields(&key, "/api/stock").await.len() > 5);
    let parts = create("Parties", json!(["stock.commandes", "crise.zip"])).await.json;
    assert_eq!(parts["scopes"], json!(["crise.zip", "stock.commandes"]));
    let parts = parts["token"].as_str().expect("clé").to_owned();
    assert_eq!(fields(&parts, "/api/stock").await, ["orders"]);
    assert_eq!(fields(&parts, "/api/crisis").await, ["zip_code"]);
    assert_eq!(status("GET", "/api/stock/stale", &parts).await, StatusCode::FORBIDDEN);
    let snapshot = "/api/dispatch/snapshot";
    assert_eq!(status("GET", snapshot, &parts).await, StatusCode::FORBIDDEN);

    // Centrale : vide, puis le nom de la personne placée dessus.
    let central = create("Centrale", json!(["dispatch.centrale"])).await.json;
    let central = central["token"].as_str().expect("clé").to_owned();
    let people = async || {
        let reply =
            call(&router, with_key("GET", "/api/on-duty/central", &central)).await;
        assert_eq!(reply.status, StatusCode::OK);
        reply.json["people"].clone()
    };
    assert_eq!(people().await, json!([]));
    let person = json!({"first_name": "Mike", "last_name": "Ross"});
    let employee =
        call(&router, send_json("POST", "/api/employees", Some(&token), &person)).await;
    let slot: i32 =
        sqlx::query_scalar("SELECT id FROM dispatch_slots WHERE kind = 'centrale'")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    let assign = format!("/api/dispatch/slots/{slot}/assign");
    let body = json!({"employee_id": employee.json["id"]});
    let placed = call(&router, send_json("POST", &assign, Some(&token), &body)).await;
    assert_eq!(placed.status, StatusCode::OK);
    assert_eq!(people().await[0]["name"], "Mike Ross");
    let details = "/api/on-duty/details";
    assert_eq!(status("GET", details, &central).await, StatusCode::FORBIDDEN);

    let state = async |scope: &str| -> Vec<String> {
        let key = create(scope, json!([scope])).await.json;
        let key = key["token"].as_str().expect("clé").to_owned();
        let reply = call(&router, with_key("GET", snapshot, &key)).await;
        reply.json["state"].as_object().expect("état").keys().cloned().collect()
    };
    assert_eq!(state("dispatch.freq-bces").await, ["freq_bces"]);
    assert_eq!(state("dispatch.safd").await, ["safd_status"]);

    // Téléphones : avec le nom, sans le reste de la fiche.
    let phones = create("Téléphones", json!(["rh.telephones"])).await.json;
    let phones = phones["token"].as_str().expect("clé").to_owned();
    let reply = call(&router, with_key("GET", "/api/employees", &phones)).await;
    let row = reply.json[0].as_object().expect("employé");
    let mut names: Vec<&str> = row.keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(names, ["display_name", "first_name", "id", "last_name", "phone"]);

    // Une clé d'avant le découpage garde ce qu'elle lisait.
    sqlx::query(
        r#"UPDATE api_keys SET scopes = '["crise", "rh.employes", "rh.profils"]'
           WHERE name = 'Téléphones'"#,
    )
    .execute(&db.pool)
    .await
    .unwrap();
    sqlx::raw_sql(include_str!("../migrations/20261218110000_api_key_split_parts.sql"))
        .execute(&db.pool)
        .await
        .unwrap();
    let reply = call(&router, with_key("GET", "/api/employees", &phones)).await;
    assert!(reply.json[0].as_object().expect("employé").len() > 25);
    assert_eq!(status("GET", "/api/crisis", &phones).await, StatusCode::OK);

    // Changer les accès ou supprimer la clé compte aussitôt.
    let one = format!("{path}/{}", stock.json["id"]);
    let body = json!({"name": "Bot", "scopes": ["rh"]});
    let changed = call(&router, send_json("PATCH", &one, Some(&token), &body)).await;
    assert_eq!(changed.status, StatusCode::OK, "{:?}", changed.json);
    assert_eq!(status("GET", "/api/stock", &key).await, StatusCode::FORBIDDEN);
    assert_eq!(status("GET", "/api/employees", &key).await, StatusCode::OK);
    let gone = call(&router, send_json("DELETE", &one, Some(&token), &Value::Null)).await;
    assert_eq!(gone.status, StatusCode::OK);
    assert_eq!(status("GET", "/api/employees", &key).await, StatusCode::UNAUTHORIZED);

    // Un compte sans droits super-admin ne gère pas les clés.
    sqlx::query("UPDATE users SET super_admin_enabled = false")
        .execute(&db.pool)
        .await
        .unwrap();
    let refused = call(&router, get(path, Some(&token))).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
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

#[tokio::test]
async fn grade_vision_colors_are_optional_and_can_return_to_automatic() {
    let Some((db, token)) = prepared().await else {
        return;
    };
    let router = app::build(state_with(db.pool.clone()));
    let send = |method: &'static str, path: String, body: serde_json::Value| {
        let request = send_json(method, &path, Some(&token), &body);
        let router = router.clone();
        async move { call(&router, request).await }
    };
    const PATH: &str = "/api/direction/grades";
    let created = send(
        "POST",
        PATH.into(),
        json!({"name": "Test couleurs", "level": 1, "color": "#ff0000", "color_deuteranopia": "#0055ff"}),
    )
    .await;
    assert_eq!(created.status, StatusCode::CREATED, "{:?}", created.json);
    assert_eq!(created.json["color_deuteranopia"], "#0055ff");
    assert!(created.json["color_tritanopia"].is_null());
    let one = format!("{PATH}/{}", created.json["id"]);

    // Champ absent : rien ne change ; `null` : retour à l'automatique.
    let changed =
        send("PATCH", one.clone(), json!({"color_tritanopia": "#00aa88"})).await;
    assert_eq!(changed.json["color_deuteranopia"], "#0055ff");
    assert_eq!(changed.json["color_tritanopia"], "#00aa88");
    let reset = send("PATCH", one.clone(), json!({"color_deuteranopia": null})).await;
    assert_eq!(reset.status, StatusCode::OK, "{:?}", reset.json);
    assert!(reset.json["color_deuteranopia"].is_null());
    let invalid = send("PATCH", one, json!({"color_tritanopia": "bleu"})).await;
    assert_eq!(invalid.status, StatusCode::UNPROCESSABLE_ENTITY);

    let colors = call(&router, get("/api/grade-colors", Some(&token))).await;
    assert_eq!(colors.status, StatusCode::OK);
    assert!(colors.json.as_array().unwrap().contains(&json!({
        "name": "Test couleurs",
        "color": "#ff0000",
        "color_deuteranopia": null,
        "color_tritanopia": "#00aa88",
        "color_protanopia": null,
    })));
    let anonymous = call(&router, get("/api/grade-colors", None)).await;
    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
    db.drop_database().await;
}
