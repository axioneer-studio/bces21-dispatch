//! Groupes d'appartenance proposés dans la Crise et la Morgue (liste non
//! exhaustive : on peut saisir un autre groupe).

use sqlx::{FromRow, PgExecutor};

#[derive(Clone, Debug, FromRow)]
pub struct AffiliationGroup {
    pub id: i32,
    pub name: String,
    /// Couleur `#rrggbb`, ou aucune.
    pub color: Option<String>,
}

impl AffiliationGroup {
    /// Groupes triés par nom (sans tenir compte de la casse).
    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(
            "SELECT id, name, color FROM affiliation_groups ORDER BY lower(name)",
        )
        .fetch_all(db)
        .await
    }

    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as("SELECT id, name, color FROM affiliation_groups WHERE id = $1")
            .bind(id)
            .fetch_optional(db)
            .await
    }

    pub async fn name_taken(
        db: impl PgExecutor<'_>,
        name: &str,
        except_id: Option<i32>,
    ) -> sqlx::Result<bool> {
        let found: Option<i32> = sqlx::query_scalar(
            "SELECT id FROM affiliation_groups WHERE lower(name) = lower($1) AND ($2::int IS NULL OR id <> $2) LIMIT 1",
        )
        .bind(name)
        .bind(except_id)
        .fetch_optional(db)
        .await?;
        Ok(found.is_some())
    }

    pub async fn insert(
        db: impl PgExecutor<'_>,
        name: &str,
        color: Option<&str>,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(
            "INSERT INTO affiliation_groups (name, color, created_at) VALUES ($1, $2, now()) RETURNING id, name, color",
        )
        .bind(name)
        .bind(color)
        .fetch_one(db)
        .await
    }

    pub async fn update(
        db: impl PgExecutor<'_>,
        id: i32,
        name: &str,
        color: Option<&str>,
    ) -> sqlx::Result<Self> {
        sqlx::query_as("UPDATE affiliation_groups SET name = $2, color = $3 WHERE id = $1 RETURNING id, name, color")
            .bind(id)
            .bind(name)
            .bind(color)
            .fetch_one(db)
            .await
    }

    pub async fn delete(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM affiliation_groups WHERE id = $1")
            .bind(id)
            .execute(db)
            .await
            .map(|_| ())
    }
}
