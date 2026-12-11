//! Jetons de session révoqués à la déconnexion (empreinte SHA-256 seulement).

use chrono::{DateTime, Utc};
use sqlx::PgExecutor;

pub struct RevokedSession;

impl RevokedSession {
    pub async fn exists(db: impl PgExecutor<'_>, token_hash: &str) -> sqlx::Result<bool> {
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM revoked_sessions WHERE token_hash = $1)")
            .bind(token_hash)
            .fetch_one(db)
            .await
    }

    /// Enregistre la révocation ; un doublon (deux déconnexions simultanées) est ignoré.
    pub async fn insert(
        db: impl PgExecutor<'_>,
        token_hash: &str,
        expires_at: DateTime<Utc>,
    ) -> sqlx::Result<()> {
        sqlx::query(
            "INSERT INTO revoked_sessions (token_hash, expires_at) VALUES ($1, $2) ON CONFLICT (token_hash) DO NOTHING",
        )
        .bind(token_hash)
        .bind(expires_at)
        .execute(db)
        .await?;
        Ok(())
    }

    /// Purge les révocations expirées.
    pub async fn purge_expired(db: impl PgExecutor<'_>, now: DateTime<Utc>) -> sqlx::Result<u64> {
        Ok(
            sqlx::query("DELETE FROM revoked_sessions WHERE expires_at <= $1")
                .bind(now)
                .execute(db)
                .await?
                .rows_affected(),
        )
    }
}
