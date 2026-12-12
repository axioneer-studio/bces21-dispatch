//! Formations générales (Pôles & Spé) et rôle des employés dans chacune.

use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgExecutor};

use crate::utils::json::string_list;

#[derive(Clone, Debug, FromRow)]
pub struct Training {
    pub id: i32,
    pub name: String,
    pub emoji: Option<String>,
    pub kind: String,
    pub category: String,
    pub permissions: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Clone, Debug, FromRow)]
pub struct TrainingMember {
    pub training_id: i32,
    pub employee_id: i32,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

pub const TRAINING_COLUMNS: &str =
    "id, name, emoji, kind, category, permissions, created_at";

impl Training {
    pub fn permission_list(&self) -> Vec<String> {
        string_list(self.permissions.as_deref())
    }

    pub async fn general(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {TRAINING_COLUMNS} FROM trainings WHERE kind = 'general' ORDER BY id"
        )))
        .fetch_all(db)
        .await
    }

    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {TRAINING_COLUMNS} FROM trainings ORDER BY id"
        )))
        .fetch_all(db)
        .await
    }

    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {TRAINING_COLUMNS} FROM trainings WHERE id = $1"
        )))
        .bind(id)
        .fetch_optional(db)
        .await
    }

    pub async fn insert(
        db: impl PgExecutor<'_>,
        name: &str,
        emoji: Option<&str>,
        kind: &str,
        category: &str,
        permissions: &str,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "INSERT INTO trainings (name, emoji, kind, category, permissions, created_at) \
             VALUES ($1, $2, $3, $4, $5, now()) RETURNING {TRAINING_COLUMNS}"
        )))
        .bind(name)
        .bind(emoji)
        .bind(kind)
        .bind(category)
        .bind(permissions)
        .fetch_one(db)
        .await
    }

    pub async fn save(&self, db: impl PgExecutor<'_>) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE trainings SET name = $2, emoji = $3, category = $4, permissions = $5 WHERE id = $1 \
             RETURNING {TRAINING_COLUMNS}"
        )))
        .bind(self.id)
        .bind(&self.name)
        .bind(&self.emoji)
        .bind(&self.category)
        .bind(&self.permissions)
        .fetch_one(db)
        .await
    }

    /// Supprime la formation et son équipe.
    pub async fn delete(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<()> {
        sqlx::query("WITH members AS (DELETE FROM training_members WHERE training_id = $1) DELETE FROM trainings WHERE id = $1")
            .bind(id)
            .execute(db)
            .await
            .map(|_| ())
    }

    /// Formations où l'employé a le statut donné (ex. `lead`).
    pub async fn where_member_status(
        db: impl PgExecutor<'_>,
        employee_id: i32,
        status: &str,
    ) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(
            "SELECT t.id, t.name, t.emoji, t.kind, t.category, t.permissions, t.created_at \
             FROM trainings t JOIN training_members m ON m.training_id = t.id \
             WHERE m.employee_id = $1 AND m.status = $2 ORDER BY t.id"
                .to_string(),
        ))
        .bind(employee_id)
        .bind(status)
        .fetch_all(db)
        .await
    }
}

impl TrainingMember {
    pub async fn with_status(
        db: impl PgExecutor<'_>,
        status: &str,
        employee_id: Option<i32>,
    ) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(
            "SELECT training_id, employee_id, status, created_at FROM training_members \
             WHERE status = $1 AND ($2::int IS NULL OR employee_id = $2)",
        )
        .bind(status)
        .bind(employee_id)
        .fetch_all(db)
        .await
    }

    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(
            "SELECT training_id, employee_id, status, created_at FROM training_members",
        )
        .fetch_all(db)
        .await
    }

    /// Par ordre d'arrivée dans l'équipe.
    pub async fn all_by_arrival(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as("SELECT training_id, employee_id, status, created_at FROM training_members ORDER BY created_at")
            .fetch_all(db)
            .await
    }

    pub async fn of_training(
        db: impl PgExecutor<'_>,
        training_id: i32,
    ) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as("SELECT training_id, employee_id, status, created_at FROM training_members WHERE training_id = $1")
            .bind(training_id)
            .fetch_all(db)
            .await
    }

    pub async fn find(
        db: impl PgExecutor<'_>,
        training_id: i32,
        employee_id: i32,
    ) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(
            "SELECT training_id, employee_id, status, created_at FROM training_members \
             WHERE training_id = $1 AND employee_id = $2",
        )
        .bind(training_id)
        .bind(employee_id)
        .fetch_optional(db)
        .await
    }

    /// Donne le rôle (ligne créée au besoin).
    pub async fn upsert(
        db: impl PgExecutor<'_>,
        training_id: i32,
        employee_id: i32,
        status: &str,
    ) -> sqlx::Result<()> {
        sqlx::query(
            "INSERT INTO training_members (training_id, employee_id, status, created_at) VALUES ($1, $2, $3, clock_timestamp()) \
             ON CONFLICT (training_id, employee_id) DO UPDATE SET status = EXCLUDED.status",
        )
        .bind(training_id)
        .bind(employee_id)
        .bind(status)
        .execute(db)
        .await
        .map(|_| ())
    }

    pub async fn delete(
        db: impl PgExecutor<'_>,
        training_id: i32,
        employee_id: i32,
    ) -> sqlx::Result<()> {
        sqlx::query(
            "DELETE FROM training_members WHERE training_id = $1 AND employee_id = $2",
        )
        .bind(training_id)
        .bind(employee_id)
        .execute(db)
        .await
        .map(|_| ())
    }

    pub async fn delete_with_status(
        db: impl PgExecutor<'_>,
        training_id: i32,
        status: &str,
    ) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM training_members WHERE training_id = $1 AND status = $2")
            .bind(training_id)
            .bind(status)
            .execute(db)
            .await
            .map(|_| ())
    }
}
