//! Crise : état (code postal, intervention « Primo »), équipe et blessés.

use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgExecutor};

#[derive(Clone, Debug, Default, FromRow)]
pub struct CrisisState {
    pub zip_code: Option<String>,
    pub slot_id: Option<i32>,
}

#[derive(Clone, Debug, FromRow)]
pub struct CrisisMember {
    pub employee_id: i32,
    pub is_primo: bool,
}

#[derive(Clone, Debug, FromRow)]
pub struct CrisisVictim {
    pub id: i32,
    pub full_name: String,
    pub affiliation: String,
    pub coma: bool,
    pub severe: bool,
    pub unconscious: bool,
    pub injuries: String,
    pub repatriating_doctor: String,
    pub treating_doctor: String,
    pub arrived_at: Option<DateTime<Utc>>,
    pub care_done: bool,
    /// Heure où « Soigné » a été coché ; tenue par `save` d'après `care_done`.
    pub cared_at: Option<DateTime<Utc>>,
    pub channel_added: bool,
    pub bed_id: Option<i32>,
    pub created_at: DateTime<Utc>,
}

const VICTIM_COLUMNS: &str = "id, full_name, affiliation, coma, severe, unconscious, injuries, repatriating_doctor, \
    treating_doctor, arrived_at, care_done, cared_at, channel_added, bed_id, created_at";

impl CrisisState {
    /// Ligne `id = 1`, si elle existe.
    pub async fn get(db: impl PgExecutor<'_>) -> sqlx::Result<Option<Self>> {
        sqlx::query_as("SELECT zip_code, slot_id FROM crisis_state WHERE id = 1")
            .fetch_optional(db)
            .await
    }

    pub async fn save(&self, db: impl PgExecutor<'_>) -> sqlx::Result<()> {
        sqlx::query(
            "INSERT INTO crisis_state (id, zip_code, slot_id) VALUES (1, $1, $2) \
             ON CONFLICT (id) DO UPDATE SET zip_code = $1, slot_id = $2",
        )
        .bind(&self.zip_code)
        .bind(self.slot_id)
        .execute(db)
        .await
        .map(|_| ())
    }

    pub async fn delete(db: impl PgExecutor<'_>) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM crisis_state").execute(db).await.map(|_| ())
    }
}

impl CrisisMember {
    /// Membres par ordre d'arrivée dans l'équipe.
    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(
            "SELECT employee_id, is_primo FROM crisis_members ORDER BY created_at",
        )
        .fetch_all(db)
        .await
    }

    pub async fn find(
        db: impl PgExecutor<'_>,
        employee_id: i32,
    ) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(
            "SELECT employee_id, is_primo FROM crisis_members WHERE employee_id = $1",
        )
        .bind(employee_id)
        .fetch_optional(db)
        .await
    }

    pub async fn primo_id(db: impl PgExecutor<'_>) -> sqlx::Result<Option<i32>> {
        sqlx::query_scalar(
            "SELECT employee_id FROM crisis_members WHERE is_primo LIMIT 1",
        )
        .fetch_optional(db)
        .await
    }

    pub async fn insert(
        db: impl PgExecutor<'_>,
        employee_id: i32,
        is_primo: bool,
    ) -> sqlx::Result<()> {
        sqlx::query("INSERT INTO crisis_members (employee_id, is_primo, created_at) VALUES ($1, $2, clock_timestamp())")
            .bind(employee_id)
            .bind(is_primo)
            .execute(db)
            .await
            .map(|_| ())
    }

    pub async fn set_primo(
        db: impl PgExecutor<'_>,
        employee_id: i32,
    ) -> sqlx::Result<()> {
        sqlx::query("UPDATE crisis_members SET is_primo = true WHERE employee_id = $1")
            .bind(employee_id)
            .execute(db)
            .await
            .map(|_| ())
    }

    pub async fn delete(db: impl PgExecutor<'_>, employee_id: i32) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM crisis_members WHERE employee_id = $1")
            .bind(employee_id)
            .execute(db)
            .await
            .map(|_| ())
    }

    pub async fn delete_many(
        db: impl PgExecutor<'_>,
        employee_ids: &[i32],
    ) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM crisis_members WHERE employee_id = ANY($1)")
            .bind(employee_ids)
            .execute(db)
            .await
            .map(|_| ())
    }

    pub async fn delete_all(db: impl PgExecutor<'_>) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM crisis_members").execute(db).await.map(|_| ())
    }
}

impl CrisisVictim {
    /// Crise en cours : au moins un blessé pas encore soigné (même règle que le
    /// chrono de la page Crise, qui s'arrête quand tout le monde est soigné).
    pub async fn any_uncared(db: impl PgExecutor<'_>) -> sqlx::Result<bool> {
        sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM crisis_victims WHERE NOT care_done)",
        )
        .fetch_one(db)
        .await
    }

    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {VICTIM_COLUMNS} FROM crisis_victims ORDER BY created_at, id"
        )))
        .fetch_all(db)
        .await
    }

    pub async fn in_beds(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {VICTIM_COLUMNS} FROM crisis_victims WHERE bed_id IS NOT NULL"
        )))
        .fetch_all(db)
        .await
    }

    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {VICTIM_COLUMNS} FROM crisis_victims WHERE id = $1"
        )))
        .bind(id)
        .fetch_optional(db)
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn insert(
        db: impl PgExecutor<'_>,
        full_name: &str,
        affiliation: &str,
        coma: bool,
        severe: bool,
        unconscious: bool,
        injuries: &str,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "INSERT INTO crisis_victims (full_name, affiliation, coma, severe, unconscious, injuries, repatriating_doctor, \
             treating_doctor, care_done, channel_added, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, $5, $6, '', '', false, false, now(), now()) RETURNING {VICTIM_COLUMNS}"
        )))
        .bind(full_name)
        .bind(affiliation)
        .bind(coma)
        .bind(severe)
        .bind(unconscious)
        .bind(injuries)
        .fetch_one(db)
        .await
    }

    pub async fn save(&self, db: impl PgExecutor<'_>) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE crisis_victims SET full_name = $2, affiliation = $3, coma = $4, severe = $5, unconscious = $6, \
             injuries = $7, repatriating_doctor = $8, treating_doctor = $9, arrived_at = $10, care_done = $11, \
             cared_at = CASE WHEN $11 THEN COALESCE(cared_at, now()) END, channel_added = $12, bed_id = $13, updated_at = now() WHERE id = $1 RETURNING {VICTIM_COLUMNS}"
        )))
        .bind(self.id)
        .bind(&self.full_name)
        .bind(&self.affiliation)
        .bind(self.coma)
        .bind(self.severe)
        .bind(self.unconscious)
        .bind(&self.injuries)
        .bind(&self.repatriating_doctor)
        .bind(&self.treating_doctor)
        .bind(self.arrived_at)
        .bind(self.care_done)
        .bind(self.channel_added)
        .bind(self.bed_id)
        .fetch_one(db)
        .await
    }

    pub async fn delete(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM crisis_victims WHERE id = $1")
            .bind(id)
            .execute(db)
            .await
            .map(|_| ())
    }

    pub async fn delete_all(db: impl PgExecutor<'_>) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM crisis_victims").execute(db).await.map(|_| ())
    }

    /// Le lit est libéré : les blessés qui y étaient n'ont plus de lit.
    pub async fn unlink_bed(db: impl PgExecutor<'_>, bed_id: i32) -> sqlx::Result<()> {
        sqlx::query("UPDATE crisis_victims SET bed_id = NULL, updated_at = now() WHERE bed_id = $1")
            .bind(bed_id)
            .execute(db)
            .await
            .map(|_| ())
    }
}
