//! Réglages clé/valeur (`application_settings`) : seuils, fréquences,
//! marques des migrations ponctuelles, image de marque…

use chrono::Utc;
use sqlx::PgExecutor;

pub struct ApplicationSetting;

impl ApplicationSetting {
    pub async fn get(db: impl PgExecutor<'_>, key: &str) -> sqlx::Result<Option<String>> {
        sqlx::query_scalar("SELECT value FROM application_settings WHERE key = $1")
            .bind(key)
            .fetch_optional(db)
            .await
    }

    /// Valeurs de plusieurs clés : (clé, valeur).
    pub async fn get_many(
        db: impl PgExecutor<'_>,
        keys: &[&str],
    ) -> sqlx::Result<Vec<(String, String)>> {
        let keys: Vec<String> = keys.iter().map(|k| (*k).to_owned()).collect();
        sqlx::query_as("SELECT key, value FROM application_settings WHERE key = ANY($1)")
            .bind(keys)
            .fetch_all(db)
            .await
    }

    /// Réglages dont la clé commence par `prefix` : (clé, valeur).
    pub async fn with_prefix(
        db: impl PgExecutor<'_>,
        prefix: &str,
    ) -> sqlx::Result<Vec<(String, String)>> {
        sqlx::query_as(
            "SELECT key, value FROM application_settings WHERE starts_with(key, $1)",
        )
        .bind(prefix)
        .fetch_all(db)
        .await
    }

    pub async fn set(
        db: impl PgExecutor<'_>,
        key: &str,
        value: &str,
    ) -> sqlx::Result<()> {
        sqlx::query(
            "INSERT INTO application_settings (key, value, updated_at) VALUES ($1, $2, $3) \
             ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = EXCLUDED.updated_at",
        )
        .bind(key)
        .bind(value)
        .bind(Utc::now())
        .execute(db)
        .await?;
        Ok(())
    }

    pub async fn delete(db: impl PgExecutor<'_>, key: &str) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM application_settings WHERE key = $1")
            .bind(key)
            .execute(db)
            .await?;
        Ok(())
    }
}
