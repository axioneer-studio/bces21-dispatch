//! Rôles applicatifs : pages à cocher, permissions et mode spectateur.

use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgExecutor};

use crate::utils::json::string_list;

#[derive(Clone, Debug, FromRow)]
pub struct Role {
    pub id: i32,
    pub name: String,
    pub pages: Option<String>,
    pub permissions: Option<String>,
    pub read_only: bool,
    pub created_at: DateTime<Utc>,
}

pub const ROLE_COLUMNS: &str = "r.id, r.name, r.pages, r.permissions, r.read_only, r.created_at";

impl Role {
    pub fn page_list(&self) -> Vec<String> {
        string_list(self.pages.as_deref())
    }

    pub fn permission_list(&self) -> Vec<String> {
        string_list(self.permissions.as_deref())
    }

    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {ROLE_COLUMNS} FROM roles r WHERE r.id = $1"
        )))
        .bind(id)
        .fetch_optional(db)
        .await
    }

    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {ROLE_COLUMNS} FROM roles r ORDER BY r.name"
        )))
        .fetch_all(db)
        .await
    }

    /// Rôles d'un compte, par nom.
    pub async fn for_user(db: impl PgExecutor<'_>, user_id: i32) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {ROLE_COLUMNS} FROM roles r JOIN user_roles ur ON ur.role_id = r.id \
             WHERE ur.user_id = $1 ORDER BY r.name"
        )))
        .bind(user_id)
        .fetch_all(db)
        .await
    }

    /// Rôles de plusieurs comptes : (compte, rôle), par nom de rôle.
    pub async fn for_users(
        db: impl PgExecutor<'_>,
        user_ids: &[i32],
    ) -> sqlx::Result<Vec<(i32, Self)>> {
        #[derive(FromRow)]
        struct Row {
            user_id: i32,
            #[sqlx(flatten)]
            role: Role,
        }
        let rows: Vec<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT ur.user_id, {ROLE_COLUMNS} FROM roles r JOIN user_roles ur ON ur.role_id = r.id \
             WHERE ur.user_id = ANY($1) ORDER BY r.name"
        )))
        .bind(user_ids)
        .fetch_all(db)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| (row.user_id, row.role))
            .collect())
    }

    pub async fn by_ids(db: impl PgExecutor<'_>, ids: &[i32]) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {ROLE_COLUMNS} FROM roles r WHERE r.id = ANY($1) ORDER BY r.name"
        )))
        .bind(ids)
        .fetch_all(db)
        .await
    }

    /// Nom déjà pris (sans casse), hors `except`.
    pub async fn name_taken(
        db: impl PgExecutor<'_>,
        name: &str,
        except: Option<i32>,
    ) -> sqlx::Result<bool> {
        let found: Option<i32> = sqlx::query_scalar(
            "SELECT id FROM roles WHERE lower(name) = lower($1) AND ($2::int IS NULL OR id <> $2) LIMIT 1",
        )
        .bind(name)
        .bind(except)
        .fetch_optional(db)
        .await?;
        Ok(found.is_some())
    }

    /// Nombre de comptes par rôle.
    pub async fn user_counts(
        db: impl PgExecutor<'_>,
    ) -> sqlx::Result<std::collections::HashMap<i32, i64>> {
        let rows: Vec<(i32, i64)> =
            sqlx::query_as("SELECT role_id, count(*) FROM user_roles GROUP BY role_id")
                .fetch_all(db)
                .await?;
        Ok(rows.into_iter().collect())
    }

    pub async fn user_count(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<i64> {
        sqlx::query_scalar("SELECT count(*) FROM user_roles WHERE role_id = $1")
            .bind(id)
            .fetch_one(db)
            .await
    }

    /// Crée le rôle (`pages` et `permissions` en JSON).
    pub async fn insert(
        db: impl PgExecutor<'_>,
        name: &str,
        pages: &str,
        permissions: &str,
        read_only: bool,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "INSERT INTO roles AS r (name, pages, permissions, read_only, created_at) VALUES ($1, $2, $3, $4, now()) \
             RETURNING {ROLE_COLUMNS}"
        )))
        .bind(name)
        .bind(pages)
        .bind(permissions)
        .bind(read_only)
        .fetch_one(db)
        .await
    }

    pub async fn save(&self, db: impl PgExecutor<'_>) -> sqlx::Result<()> {
        sqlx::query("UPDATE roles SET name = $2, pages = $3, permissions = $4, read_only = $5 WHERE id = $1")
            .bind(self.id)
            .bind(&self.name)
            .bind(&self.pages)
            .bind(&self.permissions)
            .bind(self.read_only)
            .execute(db)
            .await
            .map(|_| ())
    }

    /// Retire le rôle des comptes puis le supprime.
    pub async fn delete(db: &mut sqlx::PgConnection, id: i32) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM user_roles WHERE role_id = $1")
            .bind(id)
            .execute(&mut *db)
            .await?;
        sqlx::query("DELETE FROM roles WHERE id = $1")
            .bind(id)
            .execute(&mut *db)
            .await
            .map(|_| ())
    }

    /// Remplace les rôles d'un compte.
    pub async fn set_for_user(
        db: &mut sqlx::PgConnection,
        user_id: i32,
        role_ids: &[i32],
    ) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM user_roles WHERE user_id = $1")
            .bind(user_id)
            .execute(&mut *db)
            .await?;
        sqlx::query("INSERT INTO user_roles (user_id, role_id) SELECT $1, unnest($2::int[]) ON CONFLICT DO NOTHING")
            .bind(user_id)
            .bind(role_ids)
            .execute(&mut *db)
            .await
            .map(|_| ())
    }
}
