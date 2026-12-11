//! Diffusion entre processus par Redis (canal `bces:realtime`) et repli en
//! mémoire. Le test Redis est ignoré sans `TEST_REDIS_URL`.

use std::sync::Arc;
use std::time::Duration;

use bces_dispatch::websocket::Realtime;
use bces_dispatch::websocket::hub::Outgoing;
use serde_json::json;
use tokio_util::sync::CancellationToken;

async fn next_text(receiver: &mut tokio::sync::mpsc::Receiver<Outgoing>) -> String {
    match tokio::time::timeout(Duration::from_secs(5), receiver.recv()).await {
        Ok(Some(Outgoing::Text(text))) => text.to_string(),
        other => panic!("message attendu, reçu {:?}", other.map(|o| o.map(|_| ()))),
    }
}

#[tokio::test]
async fn without_redis_messages_stay_in_the_process() {
    let realtime = Realtime::connect("").await;
    assert!(!realtime.using_redis());
    let mut screen = realtime.hub.register(Some(1)).await;
    realtime
        .broadcast(json!({"type": "data_changed", "path": "/api/stock"}))
        .await;
    assert_eq!(
        next_text(&mut screen.receiver).await,
        r#"{"type":"data_changed","path":"/api/stock"}"#
    );
}

#[tokio::test]
async fn an_unreachable_redis_falls_back_to_memory() {
    let realtime = Realtime::connect("redis://127.0.0.1:1/0").await;
    assert!(!realtime.using_redis());
}

#[tokio::test]
async fn messages_reach_screens_of_another_process_through_redis() {
    let Ok(url) = std::env::var("TEST_REDIS_URL") else {
        eprintln!("TEST_REDIS_URL absent : test Redis ignoré");
        return;
    };
    let shutdown = CancellationToken::new();
    let sender = Arc::new(Realtime::connect(&url).await);
    let receiver = Arc::new(Realtime::connect(&url).await);
    assert!(sender.using_redis() && receiver.using_redis());
    receiver.spawn_listener(shutdown.clone());
    let mut screen = receiver.hub.register(Some(7)).await;
    // L'abonnement au canal prend un instant.
    tokio::time::sleep(Duration::from_millis(500)).await;

    sender
        .broadcast(json!({"type": "data_changed", "path": "/api/agenda"}))
        .await;
    assert_eq!(
        next_text(&mut screen.receiver).await,
        r#"{"type":"data_changed","path":"/api/agenda"}"#
    );

    sender.revoke_user(7).await;
    assert_eq!(
        next_text(&mut screen.receiver).await,
        r#"{"type":"account_revoked"}"#
    );
    shutdown.cancel();
}
