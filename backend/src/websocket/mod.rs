//! Temps réel : diffusion aux écrans WebSocket et état du Dispatch en cache.
//!
//! Sans Redis (`REDIS_URL` vide), tout reste en mémoire dans le processus.
//! Avec Redis, chaque message passe par le canal `bces:realtime`, que tous les
//! processus écoutent, et l'état du Dispatch est gardé en cache
//! (`bces:dispatch:snapshot`, versionné par `bces:dispatch:version`). Redis ne
//! garde que des copies : s'il ne répond plus, on repasse en mémoire.

pub mod handler;
pub mod hub;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use futures::StreamExt;
use redis::AsyncCommands;
use serde_json::{Value, json};
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;

use hub::Hub;

pub const CHANNEL: &str = "bces:realtime";
pub const SNAPSHOT_KEY: &str = "bces:dispatch:snapshot";
pub const VERSION_KEY: &str = "bces:dispatch:version";
/// Durée de vie maximale d'une copie oubliée de l'état.
pub const SNAPSHOT_TTL_SECONDS: u64 = 300;

/// JSON compact, caractères non ASCII tels quels (comme `send_json`).
pub fn dumps(message: &Value) -> Arc<str> {
    Arc::from(serde_json::to_string(message).unwrap_or_else(|_| "null".into()))
}

pub struct Realtime {
    pub hub: Hub,
    redis: Option<RedisLink>,
    local_version: AtomicU64,
    local_snapshot: Mutex<Option<(u64, Value)>>,
}

struct RedisLink {
    client: redis::Client,
    connection: redis::aio::ConnectionManager,
}

impl Realtime {
    /// Temps réel en mémoire seulement.
    pub fn in_memory() -> Self {
        Self {
            hub: Hub::new(),
            redis: None,
            local_version: AtomicU64::new(0),
            local_snapshot: Mutex::new(None),
        }
    }

    /// Se branche sur Redis si l'URL est renseignée et que Redis répond.
    pub async fn connect(redis_url: &str) -> Self {
        let mut realtime = Self::in_memory();
        let url = redis_url.trim();
        if url.is_empty() {
            tracing::info!("temps réel en mémoire (REDIS_URL vide)");
            return realtime;
        }
        let link = async {
            let client = redis::Client::open(url)?;
            let mut connection =
                redis::aio::ConnectionManager::new(client.clone()).await?;
            let _: String = redis::cmd("PING").query_async(&mut connection).await?;
            Ok::<_, redis::RedisError>(RedisLink {
                client,
                connection,
            })
        };
        match tokio::time::timeout(Duration::from_secs(5), link).await {
            Ok(Ok(link)) => {
                tracing::info!("temps réel branché sur Redis");
                realtime.redis = Some(link);
            }
            Ok(Err(error)) => {
                tracing::warn!(%error, "Redis injoignable : temps réel en mémoire")
            }
            Err(_) => tracing::warn!("Redis ne répond pas : temps réel en mémoire"),
        }
        realtime
    }

    pub fn using_redis(&self) -> bool {
        self.redis.is_some()
    }

    /// Relaie le canal Redis vers les écrans de ce processus, et se reconnecte.
    pub fn spawn_listener(
        self: &Arc<Self>,
        shutdown: CancellationToken,
    ) -> Option<tokio::task::JoinHandle<()>> {
        let client = self.redis.as_ref()?.client.clone();
        let realtime = Arc::clone(self);
        Some(tokio::spawn(async move {
            let mut delay = Duration::from_secs(1);
            loop {
                let session = async {
                    let mut pubsub = client.get_async_pubsub().await?;
                    pubsub.subscribe(CHANNEL).await?;
                    Ok::<_, redis::RedisError>(pubsub)
                };
                match session.await {
                    Ok(mut pubsub) => {
                        delay = Duration::from_secs(1);
                        let mut stream = pubsub.on_message();
                        loop {
                            tokio::select! {
                                () = shutdown.cancelled() => return,
                                message = stream.next() => match message {
                                    Some(message) => {
                                        if let Ok(payload) = message.get_payload::<String>() {
                                            let realtime = Arc::clone(&realtime);
                                            tokio::spawn(async move { realtime.handle_envelope(&payload).await });
                                        }
                                    }
                                    None => break,
                                },
                            }
                        }
                        tracing::warn!(?delay, "écoute Redis interrompue, reprise");
                    }
                    Err(error) => {
                        tracing::warn!(%error, ?delay, "écoute Redis impossible, reprise")
                    }
                }
                tokio::select! {
                    () = shutdown.cancelled() => return,
                    () = tokio::time::sleep(delay) => {}
                }
                delay = (delay * 2).min(Duration::from_secs(30));
            }
        }))
    }

    async fn handle_envelope(&self, raw: &str) {
        let Ok(envelope) = serde_json::from_str::<Value>(raw) else {
            return;
        };
        match envelope.get("kind").and_then(Value::as_str) {
            Some("broadcast") => {
                if let Some(message) = envelope.get("message").filter(|m| m.is_object()) {
                    self.hub.deliver(dumps(message)).await;
                }
            }
            Some("revoke") => {
                if let Some(user_id) = envelope.get("user_id").and_then(Value::as_i64) {
                    self.revoke_local(user_id as i32).await;
                }
            }
            _ => {}
        }
    }

    /// Publie sur Redis ; faux si Redis est absent ou injoignable.
    async fn publish(&self, envelope: &Value) -> bool {
        let Some(link) = &self.redis else {
            return false;
        };
        let mut connection = link.connection.clone();
        match connection.publish::<_, _, i64>(CHANNEL, dumps(envelope).as_ref()).await {
            Ok(_) => true,
            Err(error) => {
                tracing::warn!(%error, "publication Redis impossible, envoi direct");
                false
            }
        }
    }

    /// Envoie à tous les écrans, de tous les processus.
    pub async fn broadcast(&self, message: Value) {
        if self.publish(&json!({"kind": "broadcast", "message": message})).await {
            return;
        }
        self.hub.deliver(dumps(&message)).await;
    }

    async fn revoke_local(&self, user_id: i32) {
        self.hub.revoke(user_id, dumps(&json!({"type": "account_revoked"}))).await;
    }

    /// Déconnecte un compte partout.
    pub async fn revoke_user(&self, user_id: i32) {
        if self.publish(&json!({"kind": "revoke", "user_id": user_id})).await {
            return;
        }
        self.revoke_local(user_id).await;
    }

    /// Changement fait hors requête HTTP : les pages ouvertes se mettent à jour.
    pub async fn notify_data_changed(&self, path: &str) {
        self.invalidate_snapshot().await;
        self.broadcast(json!({"type": "data_changed", "path": path})).await;
    }

    // --- État du Dispatch en cache ---

    /// Une donnée a changé : la copie en cache n'est plus valable.
    pub async fn invalidate_snapshot(&self) {
        self.local_version.fetch_add(1, Ordering::SeqCst);
        *self.local_snapshot.lock().await = None;
        let Some(link) = &self.redis else {
            return;
        };
        let mut connection = link.connection.clone();
        let result: redis::RedisResult<()> = redis::pipe()
            .atomic()
            .incr(VERSION_KEY, 1)
            .ignore()
            .del(SNAPSHOT_KEY)
            .ignore()
            .query_async(&mut connection)
            .await;
        if let Err(error) = result {
            tracing::warn!(%error, "invalidation du cache Redis impossible");
        }
    }

    /// Version à noter AVANT de reconstruire l'état.
    pub async fn snapshot_version(&self) -> u64 {
        if let Some(link) = &self.redis {
            let mut connection = link.connection.clone();
            if let Ok(version) = connection.get::<_, Option<u64>>(VERSION_KEY).await {
                return version.unwrap_or(0);
            }
        }
        self.local_version.load(Ordering::SeqCst)
    }

    /// L'état en cache, s'il correspond à la dernière version.
    pub async fn cached_snapshot(&self) -> Option<Value> {
        if let Some(link) = &self.redis {
            let mut connection = link.connection.clone();
            let result: redis::RedisResult<(Option<u64>, Option<String>)> =
                redis::cmd("MGET")
                    .arg(VERSION_KEY)
                    .arg(SNAPSHOT_KEY)
                    .query_async(&mut connection)
                    .await;
            match result {
                Ok((version, Some(raw))) => {
                    let stored: Value = serde_json::from_str(&raw).ok()?;
                    if stored.get("v").and_then(Value::as_u64)
                        == Some(version.unwrap_or(0))
                    {
                        return stored.get("data").cloned();
                    }
                }
                Ok(_) => {}
                Err(error) => tracing::warn!(%error, "lecture du cache Redis impossible"),
            }
            return None;
        }
        let guard = self.local_snapshot.lock().await;
        match &*guard {
            Some((version, snapshot))
                if *version == self.local_version.load(Ordering::SeqCst) =>
            {
                Some(snapshot.clone())
            }
            _ => None,
        }
    }

    /// Garde l'état construit à `version`, sauf s'il a changé entre-temps.
    pub async fn store_snapshot(&self, version: u64, snapshot: &Value) {
        if let Some(link) = &self.redis {
            let mut connection = link.connection.clone();
            let current = connection.get::<_, Option<u64>>(VERSION_KEY).await;
            match current {
                Ok(current) if current.unwrap_or(0) == version => {
                    let payload = dumps(&json!({"v": version, "data": snapshot}));
                    let result: redis::RedisResult<()> = connection
                        .set_ex(SNAPSHOT_KEY, payload.as_ref(), SNAPSHOT_TTL_SECONDS)
                        .await;
                    if let Err(error) = result {
                        tracing::warn!(%error, "écriture du cache Redis impossible");
                    }
                }
                Ok(_) => {}
                Err(error) => {
                    tracing::warn!(%error, "écriture du cache Redis impossible")
                }
            }
            return;
        }
        if version == self.local_version.load(Ordering::SeqCst) {
            *self.local_snapshot.lock().await = Some((version, snapshot.clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn local_snapshot_cache_respects_versions() {
        let realtime = Realtime::in_memory();
        let version = realtime.snapshot_version().await;
        realtime.store_snapshot(version, &json!({"a": 1})).await;
        assert_eq!(realtime.cached_snapshot().await, Some(json!({"a": 1})));
        realtime.invalidate_snapshot().await;
        assert_eq!(realtime.cached_snapshot().await, None);
        // Construit avant un changement : déjà périmé, pas gardé.
        realtime.store_snapshot(version, &json!({"a": 2})).await;
        assert_eq!(realtime.cached_snapshot().await, None);
    }

    #[tokio::test]
    async fn broadcast_without_redis_is_local() {
        let realtime = Realtime::in_memory();
        let mut client = realtime.hub.register(None).await;
        realtime.broadcast(json!({"type": "data_changed", "path": "/api/x"})).await;
        match client.receiver.recv().await {
            Some(hub::Outgoing::Text(text)) => {
                assert_eq!(&*text, r#"{"type":"data_changed","path":"/api/x"}"#)
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn dumps_is_compact_and_utf8() {
        assert_eq!(&*dumps(&json!({"a": "é", "b": [1, 2]})), r#"{"a":"é","b":[1,2]}"#);
    }
}
