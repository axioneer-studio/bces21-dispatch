//! Écrans WebSocket connectés à ce processus.
//!
//! Chaque connexion a sa file d'envoi ; une tâche par connexion écrit dans le
//! socket avec un délai maximal. Un écran qui ne lit plus ses messages est
//! déconnecté (code 1011) au lieu de retarder les autres : il se reconnecte
//! et reçoit l'état complet.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tokio::sync::{RwLock, mpsc};

/// Délai d'envoi d'un message à un écran.
pub const SEND_TIMEOUT: Duration = Duration::from_secs(5);
/// Messages en attente pour un écran avant de le considérer bloqué.
const QUEUE_CAPACITY: usize = 256;

#[derive(Clone, Debug, PartialEq)]
pub enum Outgoing {
    Text(Arc<str>),
    Close {
        code: u16,
        reason: &'static str,
    },
}

struct Client {
    sender: mpsc::Sender<Outgoing>,
    user_id: Option<i32>,
}

#[derive(Default)]
pub struct Hub {
    clients: RwLock<HashMap<u64, Client>>,
    next_id: AtomicU64,
}

/// Inscription d'un écran : sa file de messages et son identifiant.
pub struct Registration {
    pub id: u64,
    pub receiver: mpsc::Receiver<Outgoing>,
}

impl Hub {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn register(&self, user_id: Option<i32>) -> Registration {
        let (sender, receiver) = mpsc::channel(QUEUE_CAPACITY);
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.clients.write().await.insert(
            id,
            Client {
                sender,
                user_id,
            },
        );
        Registration {
            id,
            receiver,
        }
    }

    pub async fn unregister(&self, id: u64) {
        self.clients.write().await.remove(&id);
    }

    pub async fn len(&self) -> usize {
        self.clients.read().await.len()
    }

    pub async fn is_empty(&self) -> bool {
        self.len().await == 0
    }

    /// Un message pour un seul écran (état initial, pong).
    pub async fn send_to(&self, id: u64, text: Arc<str>) -> bool {
        let sender = self.clients.read().await.get(&id).map(|c| c.sender.clone());
        match sender {
            Some(sender) => self.push(id, &sender, Outgoing::Text(text)).await,
            None => false,
        }
    }

    async fn push(
        &self,
        id: u64,
        sender: &mpsc::Sender<Outgoing>,
        message: Outgoing,
    ) -> bool {
        match sender.try_send(message) {
            Ok(()) => true,
            Err(mpsc::error::TrySendError::Full(_)) => {
                // Écran bloqué : on le déconnecte.
                tracing::debug!(client = id, "écran WebSocket bloqué, déconnexion");
                self.unregister(id).await;
                let _ = sender.try_send(Outgoing::Close {
                    code: 1011,
                    reason: "Envoi WebSocket impossible",
                });
                false
            }
            Err(mpsc::error::TrySendError::Closed(_)) => {
                self.unregister(id).await;
                false
            }
        }
    }

    /// Envoie à tous les écrans de ce processus.
    pub async fn deliver(&self, text: Arc<str>) {
        let clients: Vec<(u64, mpsc::Sender<Outgoing>)> = self
            .clients
            .read()
            .await
            .iter()
            .map(|(id, c)| (*id, c.sender.clone()))
            .collect();
        for (id, sender) in clients {
            self.push(id, &sender, Outgoing::Text(text.clone())).await;
        }
    }

    /// Déconnecte les écrans d'un compte : `account_revoked` puis code 4403.
    pub async fn revoke(&self, user_id: i32, notice: Arc<str>) {
        let clients: Vec<(u64, mpsc::Sender<Outgoing>)> = self
            .clients
            .read()
            .await
            .iter()
            .filter(|(_, c)| c.user_id == Some(user_id))
            .map(|(id, c)| (*id, c.sender.clone()))
            .collect();
        for (id, sender) in clients {
            if self.push(id, &sender, Outgoing::Text(notice.clone())).await {
                let _ = sender.try_send(Outgoing::Close {
                    code: 4403,
                    reason: "Compte désactivé ou supprimé",
                });
            }
            self.unregister(id).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn deliver_reaches_every_client() {
        let hub = Hub::new();
        let mut a = hub.register(Some(1)).await;
        let mut b = hub.register(None).await;
        hub.deliver(Arc::from("{\"type\":\"pong\"}")).await;
        assert_eq!(
            a.receiver.recv().await,
            Some(Outgoing::Text(Arc::from("{\"type\":\"pong\"}")))
        );
        assert_eq!(
            b.receiver.recv().await,
            Some(Outgoing::Text(Arc::from("{\"type\":\"pong\"}")))
        );
    }

    #[tokio::test]
    async fn revoke_closes_only_that_account() {
        let hub = Hub::new();
        let mut a = hub.register(Some(1)).await;
        let mut b = hub.register(Some(2)).await;
        hub.revoke(1, Arc::from("{\"type\":\"account_revoked\"}")).await;
        assert_eq!(
            a.receiver.recv().await,
            Some(Outgoing::Text(Arc::from("{\"type\":\"account_revoked\"}")))
        );
        assert_eq!(
            a.receiver.recv().await,
            Some(Outgoing::Close {
                code: 4403,
                reason: "Compte désactivé ou supprimé"
            })
        );
        assert_eq!(hub.len().await, 1);
        assert!(b.receiver.try_recv().is_err());
    }

    #[tokio::test]
    async fn blocked_client_is_dropped() {
        let hub = Hub::new();
        let _slow = hub.register(None).await;
        for _ in 0..QUEUE_CAPACITY {
            hub.deliver(Arc::from("x")).await;
        }
        assert_eq!(hub.len().await, 1);
        hub.deliver(Arc::from("x")).await;
        assert_eq!(hub.len().await, 0);
    }
}
