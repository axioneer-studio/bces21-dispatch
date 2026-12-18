//! Clés API.

use chrono::{DateTime, Utc};
use sqlx::types::Json;
use sqlx::{FromRow, PgExecutor};

#[derive(Clone, Debug, FromRow)]
pub struct ApiKey {
    pub id: i32,
    pub name: String,
    /// Début de la clé, pour la reconnaître.
    pub prefix: String,
    /// Parties du site, ou `*` pour tout.
    pub scopes: Json<Vec<String>>,
    pub created_by: String,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

pub struct NewApiKey<'a> {
    pub name: &'a str,
    pub prefix: &'a str,
    pub digest: &'a str,
    pub scopes: &'a [String],
    pub created_by: &'a str,
}

const COLUMNS: &str = "id, name, prefix, scopes, created_by, created_at, last_used_at";

impl ApiKey {
    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM api_keys ORDER BY created_at DESC, id DESC"
        )))
        .fetch_all(db)
        .await
    }

    pub async fn find_by_digest(
        db: impl PgExecutor<'_>,
        digest: &str,
    ) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM api_keys WHERE digest = $1"
        )))
        .bind(digest)
        .fetch_optional(db)
        .await
    }

    pub async fn insert(
        db: impl PgExecutor<'_>,
        new: NewApiKey<'_>,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "INSERT INTO api_keys (name, prefix, digest, scopes, created_by) \
             VALUES ($1, $2, $3, $4, $5) RETURNING {COLUMNS}"
        )))
        .bind(new.name)
        .bind(new.prefix)
        .bind(new.digest)
        .bind(Json(new.scopes))
        .bind(new.created_by)
        .fetch_one(db)
        .await
    }

    /// `None` si la clé n'existe pas.
    pub async fn update(
        db: impl PgExecutor<'_>,
        id: i32,
        name: &str,
        scopes: &[String],
    ) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE api_keys SET name = $2, scopes = $3 WHERE id = $1 RETURNING {COLUMNS}"
        )))
        .bind(id)
        .bind(name)
        .bind(Json(scopes))
        .fetch_optional(db)
        .await
    }

    /// Dernière utilisation, à la minute près.
    pub async fn touch(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<()> {
        sqlx::query(
            "UPDATE api_keys SET last_used_at = now() WHERE id = $1 \
             AND (last_used_at IS NULL OR last_used_at < now() - interval '1 minute')",
        )
        .bind(id)
        .execute(db)
        .await?;
        Ok(())
    }

    /// `false` si la clé n'existe pas.
    pub async fn delete(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<bool> {
        let done = sqlx::query("DELETE FROM api_keys WHERE id = $1")
            .bind(id)
            .execute(db)
            .await?;
        Ok(done.rows_affected() > 0)
    }
}
