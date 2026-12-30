//! Grades du service (page Direction).

use chrono::{DateTime, Utc};
use sqlx::postgres::PgRow;
use sqlx::{FromRow, PgExecutor, Row};

use crate::utils::json::string_list;

#[derive(Clone, Debug, FromRow)]
pub struct Grade {
    pub id: i32,
    pub name: String,
    pub level: i32,
    pub color: String,
    /// Deutéranopie ; `None` : calculée par le site.
    pub color_deuteranopia: Option<String>,
    /// Tritanopie ; `None` : calculée par le site.
    pub color_tritanopia: Option<String>,
    /// Protanopie ; `None` : calculée par le site.
    pub color_protanopia: Option<String>,
    pub permissions: Option<String>,
    pub is_direction: bool,
    pub google_sheets_info_enabled: bool,
    pub is_trial: bool,
    pub is_training: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub const GRADE_COLUMNS: &str = "id, name, level, color, color_deuteranopia, color_tritanopia, color_protanopia, permissions, \
     is_direction, google_sheets_info_enabled, is_trial, is_training, created_at, updated_at";

/// Colonnes d'un grade joint (préfixe `g_`), pour [`Grade::from_prefixed`].
pub const JOINED_GRADE_COLUMNS: &str = "g.id AS g_id, g.name AS g_name, g.level AS g_level, g.color AS g_color, \
     g.color_deuteranopia AS g_color_deuteranopia, g.color_tritanopia AS g_color_tritanopia, \
     g.color_protanopia AS g_color_protanopia, \
     g.permissions AS g_permissions, g.is_direction AS g_is_direction, \
     g.google_sheets_info_enabled AS g_google_sheets_info_enabled, g.is_trial AS g_is_trial, \
     g.is_training AS g_is_training, g.created_at AS g_created_at, g.updated_at AS g_updated_at";

impl Grade {
    pub fn permission_list(&self) -> Vec<String> {
        string_list(self.permissions.as_deref())
    }

    /// Grade lu dans une jointure gauche : `None` sans grade.
    pub fn from_prefixed(row: &PgRow) -> sqlx::Result<Option<Self>> {
        let Some(id) = row.try_get::<Option<i32>, _>("g_id")? else {
            return Ok(None);
        };
        Ok(Some(Self {
            id,
            name: row.try_get("g_name")?,
            level: row.try_get("g_level")?,
            color: row.try_get("g_color")?,
            color_deuteranopia: row.try_get("g_color_deuteranopia")?,
            color_tritanopia: row.try_get("g_color_tritanopia")?,
            color_protanopia: row.try_get("g_color_protanopia")?,
            permissions: row.try_get("g_permissions")?,
            is_direction: row.try_get("g_is_direction")?,
            google_sheets_info_enabled: row.try_get("g_google_sheets_info_enabled")?,
            is_trial: row.try_get("g_is_trial")?,
            is_training: row.try_get("g_is_training")?,
            created_at: row.try_get("g_created_at")?,
            updated_at: row.try_get("g_updated_at")?,
        }))
    }

    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {GRADE_COLUMNS} FROM grades WHERE id = $1"
        )))
        .bind(id)
        .fetch_optional(db)
        .await
    }

    /// Grades du plus haut (niveau le plus petit) au plus bas, puis par nom.
    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {GRADE_COLUMNS} FROM grades ORDER BY level ASC, name ASC"
        )))
        .fetch_all(db)
        .await
    }

    /// Droits du grade de l'employé lié au compte (le premier trouvé).
    pub async fn permissions_of_user(
        db: impl PgExecutor<'_>,
        user_id: i32,
    ) -> sqlx::Result<Option<String>> {
        sqlx::query_scalar::<_, Option<String>>(
            "SELECT g.permissions FROM grades g JOIN employees e ON e.grade_id = g.id \
             WHERE e.account_user_id = $1 LIMIT 1",
        )
        .bind(user_id)
        .fetch_optional(db)
        .await
        .map(Option::flatten)
    }

    /// Nombre d'employés par grade.
    pub async fn employee_counts(
        db: impl PgExecutor<'_>,
    ) -> sqlx::Result<std::collections::HashMap<i32, i64>> {
        let rows: Vec<(i32, i64)> = sqlx::query_as(
            "SELECT grade_id, count(*) FROM employees WHERE grade_id IS NOT NULL GROUP BY grade_id",
        )
        .fetch_all(db)
        .await?;
        Ok(rows.into_iter().collect())
    }

    pub async fn employee_count(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<i64> {
        sqlx::query_scalar("SELECT count(*) FROM employees WHERE grade_id = $1")
            .bind(id)
            .fetch_one(db)
            .await
    }

    pub async fn name_taken(
        db: impl PgExecutor<'_>,
        name: &str,
        except_id: Option<i32>,
    ) -> sqlx::Result<bool> {
        let found: Option<i32> = sqlx::query_scalar(
            "SELECT id FROM grades WHERE lower(name) = lower($1) AND ($2::int IS NULL OR id <> $2) LIMIT 1",
        )
        .bind(name)
        .bind(except_id)
        .fetch_optional(db)
        .await?;
        Ok(found.is_some())
    }

    /// Enregistre un nouveau grade (`id` ignoré) ; `None` si le nom est pris.
    pub async fn insert(
        db: impl PgExecutor<'_>,
        grade: &Self,
    ) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "INSERT INTO grades (name, level, color, permissions, is_direction, google_sheets_info_enabled, is_trial, \
             is_training, color_deuteranopia, color_tritanopia, color_protanopia, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, now(), now()) \
             ON CONFLICT (name) DO NOTHING RETURNING {GRADE_COLUMNS}"
        )))
        .bind(&grade.name)
        .bind(grade.level)
        .bind(&grade.color)
        .bind(&grade.permissions)
        .bind(grade.is_direction)
        .bind(grade.google_sheets_info_enabled)
        .bind(grade.is_trial)
        .bind(grade.is_training)
        .bind(&grade.color_deuteranopia)
        .bind(&grade.color_tritanopia)
        .bind(&grade.color_protanopia)
        .fetch_optional(db)
        .await
    }

    pub async fn save(&self, db: impl PgExecutor<'_>) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE grades SET name = $2, level = $3, color = $4, permissions = $5, is_direction = $6, \
             google_sheets_info_enabled = $7, is_trial = $8, is_training = $9, \
             color_deuteranopia = $10, color_tritanopia = $11, color_protanopia = $12, updated_at = now() \
             WHERE id = $1 RETURNING {GRADE_COLUMNS}"
        )))
        .bind(self.id)
        .bind(&self.name)
        .bind(self.level)
        .bind(&self.color)
        .bind(&self.permissions)
        .bind(self.is_direction)
        .bind(self.google_sheets_info_enabled)
        .bind(self.is_trial)
        .bind(self.is_training)
        .bind(&self.color_deuteranopia)
        .bind(&self.color_tritanopia)
        .bind(&self.color_protanopia)
        .fetch_one(db)
        .await
    }

    pub async fn delete(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM grades WHERE id = $1")
            .bind(id)
            .execute(db)
            .await
            .map(|_| ())
    }

    /// Noms des grades de la Direction, du plus haut au plus bas.
    pub async fn direction_names(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<String>> {
        sqlx::query_scalar(
            "SELECT name FROM grades WHERE is_direction IS TRUE ORDER BY level ASC, name ASC",
        )
        .fetch_all(db)
        .await
    }
}
