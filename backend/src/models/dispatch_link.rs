//! Liens importants du Dispatch.

use sqlx::{FromRow, PgExecutor};

use crate::services::site_logo::SiteLogos;

#[derive(Clone, Debug, FromRow)]
pub struct DispatchLink {
    pub id: i32,
    pub title: String,
    pub url: String,
    pub has_logo: bool,
    /// Un autre logo sert aux thèmes clairs.
    pub has_light_logo: bool,
    /// Change avec le logo : le navigateur garde l'image en cache jusque-là.
    pub logo_version: i32,
}

const COLUMNS: &str = "id, title, url, logo IS NOT NULL AS has_logo, \
    logo_light IS NOT NULL AS has_light_logo, logo_version";

impl DispatchLink {
    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM dispatch_links ORDER BY \"order\", id"
        )))
        .fetch_all(db)
        .await
    }

    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM dispatch_links WHERE id = $1"
        )))
        .bind(id)
        .fetch_optional(db)
        .await
    }

    /// Image PNG du logo, pour un thème clair ou sombre.
    pub async fn logo(
        db: impl PgExecutor<'_>,
        id: i32,
        light: bool,
    ) -> sqlx::Result<Option<Vec<u8>>> {
        Ok(sqlx::query_scalar::<_, Option<Vec<u8>>>(
            "SELECT CASE WHEN $2 THEN coalesce(logo_light, logo) ELSE logo END \
             FROM dispatch_links WHERE id = $1",
        )
        .bind(id)
        .bind(light)
        .fetch_optional(db)
        .await?
        .flatten())
    }

    /// Ajoute le lien à la fin de la liste.
    pub async fn insert(
        db: impl PgExecutor<'_>,
        title: &str,
        url: &str,
        logos: Option<&SiteLogos>,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "INSERT INTO dispatch_links (title, url, logo, logo_light, \"order\") \
             SELECT $1, $2, $3, $4, coalesce(max(\"order\") + 1, 0) FROM dispatch_links \
             RETURNING {COLUMNS}"
        )))
        .bind(title)
        .bind(url)
        .bind(logos.map(|logos| logos.dark.as_slice()))
        .bind(logos.and_then(|logos| logos.light.as_deref()))
        .fetch_one(db)
        .await
    }

    pub async fn update(
        db: impl PgExecutor<'_>,
        id: i32,
        title: &str,
        url: &str,
    ) -> sqlx::Result<()> {
        sqlx::query("UPDATE dispatch_links SET title = $2, url = $3 WHERE id = $1")
            .bind(id)
            .bind(title)
            .bind(url)
            .execute(db)
            .await?;
        Ok(())
    }

    /// Remplace le logo, si l'adresse est toujours celle dont il vient.
    pub async fn set_logo(
        db: impl PgExecutor<'_>,
        id: i32,
        url: &str,
        logos: Option<&SiteLogos>,
    ) -> sqlx::Result<()> {
        sqlx::query(
            "UPDATE dispatch_links SET logo = $3, logo_light = $4, logo_version = logo_version + 1 \
             WHERE id = $1 AND url = $2",
        )
        .bind(id)
        .bind(url)
        .bind(logos.map(|logos| logos.dark.as_slice()))
        .bind(logos.and_then(|logos| logos.light.as_deref()))
        .execute(db)
        .await?;
        Ok(())
    }

    pub async fn set_order(
        db: impl PgExecutor<'_>,
        id: i32,
        order: i32,
    ) -> sqlx::Result<()> {
        sqlx::query("UPDATE dispatch_links SET \"order\" = $2 WHERE id = $1")
            .bind(id)
            .bind(order)
            .execute(db)
            .await?;
        Ok(())
    }

    /// `false` si le lien n'existe pas.
    pub async fn delete(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<bool> {
        let done = sqlx::query("DELETE FROM dispatch_links WHERE id = $1")
            .bind(id)
            .execute(db)
            .await?;
        Ok(done.rows_affected() > 0)
    }
}
