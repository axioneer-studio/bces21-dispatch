//! Comptes (connexion Discord) et leurs rôles applicatifs.

use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgExecutor};

use super::role::Role;
use crate::utils::json::string_list;

#[derive(Clone, Debug, FromRow)]
pub struct User {
    pub id: i32,
    pub discord_id: String,
    pub discord_username: String,
    pub discord_avatar: Option<String>,
    pub prenom_rp: Option<String>,
    pub nom_rp: Option<String>,
    pub phone: Option<String>,
    pub profile_message: Option<String>,
    pub status: Option<String>,
    pub competencies: Option<String>,
    pub is_super_admin: bool,
    pub super_admin_enabled: bool,
    pub rp_name_deadline: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub last_login_at: Option<DateTime<Utc>>,
}

pub const USER_COLUMNS: &str = "id, discord_id, discord_username, discord_avatar, prenom_rp, nom_rp, phone, \
     profile_message, status, competencies, is_super_admin, super_admin_enabled, rp_name_deadline, \
     created_at, updated_at, last_login_at";

impl User {
    /// Statut effectif (`active` si vide).
    pub fn status(&self) -> &str {
        match self.status.as_deref() {
            None | Some("") => "active",
            Some(status) => status,
        }
    }

    pub fn competency_list(&self) -> Vec<String> {
        string_list(self.competencies.as_deref())
    }

    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {USER_COLUMNS} FROM users WHERE id = $1"
        )))
        .bind(id)
        .fetch_optional(db)
        .await
    }

    pub async fn find_by_discord_id(
        db: impl PgExecutor<'_>,
        discord_id: &str,
    ) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {USER_COLUMNS} FROM users WHERE discord_id = $1"
        )))
        .bind(discord_id)
        .fetch_optional(db)
        .await
    }

    pub async fn count(db: impl PgExecutor<'_>) -> sqlx::Result<i64> {
        sqlx::query_scalar("SELECT COUNT(*) FROM users").fetch_one(db).await
    }

    /// Premier compte créé (le fondateur).
    pub async fn founder_id(db: impl PgExecutor<'_>) -> sqlx::Result<Option<i32>> {
        sqlx::query_scalar("SELECT id FROM users ORDER BY created_at ASC, id ASC LIMIT 1")
            .fetch_optional(db)
            .await
    }

    /// Nouveau compte créé à la connexion Discord.
    pub async fn insert_from_discord(
        db: impl PgExecutor<'_>,
        discord_id: &str,
        username: &str,
        avatar: Option<&str>,
        rp_name_deadline: Option<DateTime<Utc>>,
        is_super_admin: bool,
        login_at: DateTime<Utc>,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "INSERT INTO users (discord_id, discord_username, discord_avatar, rp_name_deadline, status, \
             is_super_admin, super_admin_enabled, competencies, created_at, updated_at, last_login_at) \
             VALUES ($1, $2, $3, $4, 'active', $5, true, '[]', now(), now(), $6) RETURNING {USER_COLUMNS}"
        )))
        .bind(discord_id)
        .bind(username)
        .bind(avatar)
        .bind(rp_name_deadline)
        .bind(is_super_admin)
        .bind(login_at)
        .fetch_one(db)
        .await
    }

    /// Profil Discord rafraîchi à chaque connexion.
    pub async fn record_login(
        db: impl PgExecutor<'_>,
        id: i32,
        username: &str,
        avatar: Option<&str>,
        login_at: DateTime<Utc>,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE users SET discord_username = $2, discord_avatar = COALESCE($3, discord_avatar), \
             last_login_at = $4, updated_at = now() WHERE id = $1 RETURNING {USER_COLUMNS}"
        )))
        .bind(id)
        .bind(username)
        .bind(avatar)
        .bind(login_at)
        .fetch_one(db)
        .await
    }

    /// Nom et prénom RP renseignés ; le compte peut passer en attente.
    pub async fn complete_profile(
        db: impl PgExecutor<'_>,
        id: i32,
        prenom_rp: &str,
        nom_rp: &str,
        pending: bool,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE users SET prenom_rp = $2, nom_rp = $3, rp_name_deadline = NULL, \
             status = CASE WHEN $4 THEN 'pending' ELSE status END, updated_at = now() \
             WHERE id = $1 RETURNING {USER_COLUMNS}"
        )))
        .bind(id)
        .bind(prenom_rp)
        .bind(nom_rp)
        .bind(pending)
        .fetch_one(db)
        .await
    }

    /// Comptes actifs, par prénom RP (vides en dernier) puis nom Discord.
    pub async fn active_by_rp_name(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {USER_COLUMNS} FROM users WHERE status = 'active' ORDER BY prenom_rp ASC NULLS LAST, discord_username ASC"
        )))
        .fetch_all(db)
        .await
    }

    /// Agents : comptes actifs (ou sans statut), par prénom puis nom RP.
    pub async fn agents(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {USER_COLUMNS} FROM users WHERE status = 'active' OR status IS NULL \
             ORDER BY prenom_rp ASC NULLS LAST, nom_rp ASC NULLS LAST"
        )))
        .fetch_all(db)
        .await
    }

    /// Comptes en attente de validation, les plus récents d'abord.
    pub async fn pending(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {USER_COLUMNS} FROM users WHERE status = 'pending' ORDER BY created_at DESC"
        )))
        .fetch_all(db)
        .await
    }

    /// Comptes validés.
    pub async fn active(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {USER_COLUMNS} FROM users WHERE status = 'active'"
        )))
        .fetch_all(db)
        .await
    }

    /// Tous les comptes, les plus récents d'abord.
    /// Nom affiché de ces comptes : « Prénom Nom » RP, sinon le pseudo Discord.
    pub async fn display_names(
        db: impl PgExecutor<'_>,
        ids: &[i32],
    ) -> sqlx::Result<std::collections::HashMap<i32, String>> {
        let rows: Vec<(i32, Option<String>, Option<String>, String)> = sqlx::query_as(
            "SELECT id, prenom_rp, nom_rp, discord_username FROM users WHERE id = ANY($1)",
        )
        .bind(ids)
        .fetch_all(db)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, first, last, username)| {
                let name = [first, last]
                    .into_iter()
                    .flatten()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ");
                (
                    id,
                    if name.is_empty() {
                        username
                    } else {
                        name
                    },
                )
            })
            .collect())
    }

    pub async fn all_newest_first(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {USER_COLUMNS} FROM users ORDER BY created_at DESC, id DESC"
        )))
        .fetch_all(db)
        .await
    }

    pub async fn set_status(
        db: impl PgExecutor<'_>,
        id: i32,
        status: &str,
    ) -> sqlx::Result<()> {
        sqlx::query("UPDATE users SET status = $2, updated_at = now() WHERE id = $1")
            .bind(id)
            .bind(status)
            .execute(db)
            .await
            .map(|_| ())
    }

    pub async fn delete(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM users WHERE id = $1")
            .bind(id)
            .execute(db)
            .await
            .map(|_| ())
    }

    /// Donne ou retire le statut super-admin (le donner réactive les droits).
    pub async fn set_super_admin(
        db: impl PgExecutor<'_>,
        id: i32,
        is_super_admin: bool,
        enable: bool,
    ) -> sqlx::Result<()> {
        sqlx::query(
            "UPDATE users SET is_super_admin = $2, super_admin_enabled = super_admin_enabled OR $3, updated_at = now() \
             WHERE id = $1",
        )
        .bind(id)
        .bind(is_super_admin)
        .bind(enable)
        .execute(db)
        .await
        .map(|_| ())
    }

    pub async fn set_super_admin_enabled(
        db: impl PgExecutor<'_>,
        id: i32,
        enabled: bool,
    ) -> sqlx::Result<()> {
        sqlx::query(
            "UPDATE users SET super_admin_enabled = $1, updated_at = $2 WHERE id = $3",
        )
        .bind(enabled)
        .bind(Utc::now())
        .bind(id)
        .execute(db)
        .await?;
        Ok(())
    }
}

/// Compte avec ses rôles (triés par nom), tel que vu par les contrôles d'accès.
#[derive(Clone, Debug)]
pub struct UserWithRoles {
    pub user: User,
    pub roles: Vec<Role>,
}

impl UserWithRoles {
    pub async fn load(db: &sqlx::PgPool, id: i32) -> sqlx::Result<Option<Self>> {
        let Some(user) = User::find(db, id).await? else {
            return Ok(None);
        };
        let roles = Role::for_user(db, id).await?;
        Ok(Some(Self {
            user,
            roles,
        }))
    }
}
