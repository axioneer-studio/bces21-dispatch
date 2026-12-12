//! Statuts et lieux proposés pour les interventions du Dispatch (Administration).

use sqlx::{FromRow, PgExecutor};

#[derive(Clone, Debug, FromRow)]
pub struct InterventionStatus {
    pub id: i32,
    pub key: String,
    pub label: String,
    pub emoji: String,
    pub color: Option<String>,
    pub is_primo: bool,
    pub kind: String,
    pub order: i32,
}

const COLUMNS: &str = "id, key, label, emoji, color, is_primo, kind, \"order\"";

/// Tri : statuts, rendez-vous, formations, consultations, puis lieux ; chacun dans son ordre.
pub const STATUS_ORDER: &str = "CASE kind WHEN 'appointment' THEN 1 WHEN 'training' THEN 2 \
    WHEN 'consultation' THEN 3 WHEN 'place' THEN 4 ELSE 0 END, \"order\", id";

impl InterventionStatus {
    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM intervention_statuses ORDER BY {STATUS_ORDER}"
        )))
        .fetch_all(db)
        .await
    }

    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM intervention_statuses WHERE id = $1"
        )))
        .bind(id)
        .fetch_optional(db)
        .await
    }

    pub async fn kind_of(
        db: impl PgExecutor<'_>,
        key: &str,
    ) -> sqlx::Result<Option<String>> {
        sqlx::query_scalar("SELECT kind FROM intervention_statuses WHERE key = $1")
            .bind(key)
            .fetch_optional(db)
            .await
    }

    /// Clés des statuts « Primo Inter », dans l'ordre de la liste.
    pub async fn primo_keys(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<String>> {
        sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT key FROM intervention_statuses WHERE is_primo ORDER BY {STATUS_ORDER}"
        )))
        .fetch_all(db)
        .await
    }

    pub async fn key_exists(db: impl PgExecutor<'_>, key: &str) -> sqlx::Result<bool> {
        let found: Option<i32> =
            sqlx::query_scalar("SELECT id FROM intervention_statuses WHERE key = $1")
                .bind(key)
                .fetch_optional(db)
                .await?;
        Ok(found.is_some())
    }

    pub async fn next_order(db: impl PgExecutor<'_>, kind: &str) -> sqlx::Result<i32> {
        let max: Option<i32> = sqlx::query_scalar(
            "SELECT max(\"order\") FROM intervention_statuses WHERE kind = $1",
        )
        .bind(kind)
        .fetch_one(db)
        .await?;
        Ok(max.map_or(0, |order| order + 1))
    }

    pub async fn insert(db: impl PgExecutor<'_>, status: &Self) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "INSERT INTO intervention_statuses (key, label, emoji, color, is_primo, kind, \"order\", created_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, now()) RETURNING {COLUMNS}"
        )))
        .bind(&status.key)
        .bind(&status.label)
        .bind(&status.emoji)
        .bind(&status.color)
        .bind(status.is_primo)
        .bind(&status.kind)
        .bind(status.order)
        .fetch_one(db)
        .await
    }

    pub async fn save(&self, db: impl PgExecutor<'_>) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE intervention_statuses SET label = $2, emoji = $3, color = $4, is_primo = $5, kind = $6, \"order\" = $7 \
             WHERE id = $1 RETURNING {COLUMNS}"
        )))
        .bind(self.id)
        .bind(&self.label)
        .bind(&self.emoji)
        .bind(&self.color)
        .bind(self.is_primo)
        .bind(&self.kind)
        .bind(self.order)
        .fetch_one(db)
        .await
    }

    pub async fn delete(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM intervention_statuses WHERE id = $1")
            .bind(id)
            .execute(db)
            .await
            .map(|_| ())
    }

    pub async fn set_order(
        db: impl PgExecutor<'_>,
        id: i32,
        order: i32,
    ) -> sqlx::Result<()> {
        sqlx::query("UPDATE intervention_statuses SET \"order\" = $2 WHERE id = $1")
            .bind(id)
            .bind(order)
            .execute(db)
            .await
            .map(|_| ())
    }
}
