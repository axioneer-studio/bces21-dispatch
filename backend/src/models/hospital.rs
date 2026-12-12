//! Hôpital : chambres, lits (et leur patient) et raisons d'hospitalisation.

use std::collections::HashMap;

use chrono::NaiveDate;
use sqlx::{FromRow, PgExecutor};

#[derive(Clone, Debug, FromRow)]
pub struct HospitalRoom {
    pub id: i32,
    pub name: String,
    pub order: i32,
    pub is_place: bool,
    pub is_consultation: bool,
    pub color: Option<String>,
}

#[derive(Clone, Debug, FromRow)]
pub struct HospitalBed {
    pub id: i32,
    pub room_id: i32,
    pub label: String,
    pub is_place: bool,
    pub is_consultation: bool,
    pub color: Option<String>,
    pub patient_name: Option<String>,
    pub assigned_by: Option<String>,
    pub accident: String,
    pub arrival_date: Option<NaiveDate>,
    pub care_done: bool,
    pub police_status: String,
    pub reason: String,
}

#[derive(Clone, Debug, FromRow)]
pub struct HospitalBedReason {
    pub id: i32,
    pub name: String,
    pub color: Option<String>,
}

/// Chambre et ses lits (par id).
#[derive(Clone, Debug)]
pub struct RoomWithBeds {
    pub room: HospitalRoom,
    pub beds: Vec<HospitalBed>,
}

const ROOM_COLUMNS: &str = "id, name, \"order\", is_place, is_consultation, color";
const BED_COLUMNS: &str = "id, room_id, label, is_place, is_consultation, color, patient_name, assigned_by, \
    accident, arrival_date, care_done, police_status, reason";

impl HospitalRoom {
    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {ROOM_COLUMNS} FROM hospital_rooms WHERE id = $1"
        )))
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
            "SELECT id FROM hospital_rooms WHERE lower(name) = lower($1) AND ($2::int IS NULL OR id <> $2) LIMIT 1",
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
        is_place: bool,
        is_consultation: bool,
        color: Option<&str>,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "INSERT INTO hospital_rooms (name, \"order\", is_place, is_consultation, color, created_at) \
             VALUES ($1, COALESCE((SELECT max(\"order\") FROM hospital_rooms), 0) + 1, $2, $3, $4, now()) \
             RETURNING {ROOM_COLUMNS}"
        )))
        .bind(name)
        .bind(is_place)
        .bind(is_consultation)
        .bind(color)
        .fetch_one(db)
        .await
    }

    pub async fn save(&self, db: impl PgExecutor<'_>) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE hospital_rooms SET name = $2, is_place = $3, is_consultation = $4, color = $5 \
             WHERE id = $1 RETURNING {ROOM_COLUMNS}"
        )))
        .bind(self.id)
        .bind(&self.name)
        .bind(self.is_place)
        .bind(self.is_consultation)
        .bind(&self.color)
        .fetch_one(db)
        .await
    }

    /// Supprime la chambre et ses lits.
    pub async fn delete(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<()> {
        sqlx::query("WITH beds AS (DELETE FROM hospital_beds WHERE room_id = $1) DELETE FROM hospital_rooms WHERE id = $1")
            .bind(id)
            .execute(db)
            .await
            .map(|_| ())
    }
}

impl RoomWithBeds {
    /// Chambres dans l'ordre de la page Hôpital, chacune avec ses lits.
    pub async fn all<'c, E>(db: E) -> sqlx::Result<Vec<Self>>
    where
        E: PgExecutor<'c> + Copy,
    {
        let rooms: Vec<HospitalRoom> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {ROOM_COLUMNS} FROM hospital_rooms ORDER BY \"order\", id"
        )))
        .fetch_all(db)
        .await?;
        let beds: Vec<HospitalBed> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {BED_COLUMNS} FROM hospital_beds ORDER BY id"
        )))
        .fetch_all(db)
        .await?;
        let mut by_room: HashMap<i32, Vec<HospitalBed>> = HashMap::new();
        for bed in beds {
            by_room.entry(bed.room_id).or_default().push(bed);
        }
        Ok(rooms
            .into_iter()
            .map(|room| {
                let beds = by_room.remove(&room.id).unwrap_or_default();
                Self {
                    room,
                    beds,
                }
            })
            .collect())
    }

    pub async fn find<'c, E>(db: E, id: i32) -> sqlx::Result<Option<Self>>
    where
        E: PgExecutor<'c> + Copy,
    {
        let Some(room) = HospitalRoom::find(db, id).await? else {
            return Ok(None);
        };
        let beds = HospitalBed::of_room(db, id).await?;
        Ok(Some(Self {
            room,
            beds,
        }))
    }
}

impl HospitalBed {
    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {BED_COLUMNS} FROM hospital_beds WHERE id = $1"
        )))
        .bind(id)
        .fetch_optional(db)
        .await
    }

    pub async fn of_room(
        db: impl PgExecutor<'_>,
        room_id: i32,
    ) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {BED_COLUMNS} FROM hospital_beds WHERE room_id = $1 ORDER BY id"
        )))
        .bind(room_id)
        .fetch_all(db)
        .await
    }

    /// Lits par id (pour la Crise).
    pub async fn by_ids(db: impl PgExecutor<'_>, ids: &[i32]) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {BED_COLUMNS} FROM hospital_beds WHERE id = ANY($1)"
        )))
        .bind(ids)
        .fetch_all(db)
        .await
    }

    pub async fn label_taken(
        db: impl PgExecutor<'_>,
        room_id: i32,
        label: &str,
        except_id: i32,
    ) -> sqlx::Result<bool> {
        let found: Option<i32> = sqlx::query_scalar(
            "SELECT id FROM hospital_beds WHERE room_id = $1 AND id <> $3 AND lower(label) = lower($2) LIMIT 1",
        )
        .bind(room_id)
        .bind(label)
        .bind(except_id)
        .fetch_optional(db)
        .await?;
        Ok(found.is_some())
    }

    pub async fn insert(
        db: impl PgExecutor<'_>,
        room_id: i32,
        label: &str,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "INSERT INTO hospital_beds (room_id, label, is_place, is_consultation, accident, care_done, police_status, \
             reason, created_at, updated_at) VALUES ($1, $2, false, false, '', false, 'none', '', now(), now()) \
             RETURNING {BED_COLUMNS}"
        )))
        .bind(room_id)
        .bind(label)
        .fetch_one(db)
        .await
    }

    pub async fn save(&self, db: impl PgExecutor<'_>) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE hospital_beds SET label = $2, is_place = $3, is_consultation = $4, color = $5, patient_name = $6, \
             assigned_by = $7, accident = $8, arrival_date = $9, care_done = $10, police_status = $11, reason = $12, \
             updated_at = now() WHERE id = $1 RETURNING {BED_COLUMNS}"
        )))
        .bind(self.id)
        .bind(&self.label)
        .bind(self.is_place)
        .bind(self.is_consultation)
        .bind(&self.color)
        .bind(&self.patient_name)
        .bind(&self.assigned_by)
        .bind(&self.accident)
        .bind(self.arrival_date)
        .bind(self.care_done)
        .bind(&self.police_status)
        .bind(&self.reason)
        .fetch_one(db)
        .await
    }

    pub async fn delete(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM hospital_beds WHERE id = $1")
            .bind(id)
            .execute(db)
            .await
            .map(|_| ())
    }

    /// Retire le patient (lit libéré).
    pub fn clear_patient(&mut self) {
        self.patient_name = None;
        self.assigned_by = None;
        self.accident = String::new();
        self.arrival_date = None;
        self.care_done = false;
        self.police_status = "none".into();
        self.reason = String::new();
    }

    /// Le Dispatch l'affiche (lieu d'intervention ou salle de consultation).
    pub fn shown_in_dispatch(&self) -> bool {
        self.is_place || self.is_consultation
    }
}

impl HospitalRoom {
    pub fn shown_in_dispatch(&self) -> bool {
        self.is_place || self.is_consultation
    }
}

impl HospitalBedReason {
    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as("SELECT id, name, color FROM hospital_bed_reasons ORDER BY name")
            .fetch_all(db)
            .await
    }

    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as("SELECT id, name, color FROM hospital_bed_reasons WHERE id = $1")
            .bind(id)
            .fetch_optional(db)
            .await
    }

    pub async fn name_exists(db: impl PgExecutor<'_>, name: &str) -> sqlx::Result<bool> {
        let found: Option<i32> = sqlx::query_scalar(
            "SELECT id FROM hospital_bed_reasons WHERE lower(name) = lower($1) LIMIT 1",
        )
        .bind(name)
        .fetch_optional(db)
        .await?;
        Ok(found.is_some())
    }

    /// Première raison dont le nom (sans casse) est l'un de `names`.
    pub async fn find_named(
        db: impl PgExecutor<'_>,
        names: &[String],
    ) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(
            "SELECT id, name, color FROM hospital_bed_reasons WHERE lower(name) = ANY($1) LIMIT 1",
        )
        .bind(names)
        .fetch_optional(db)
        .await
    }

    pub async fn insert(db: impl PgExecutor<'_>, name: &str) -> sqlx::Result<Self> {
        sqlx::query_as("INSERT INTO hospital_bed_reasons (name, created_at) VALUES ($1, now()) RETURNING id, name, color")
            .bind(name)
            .fetch_one(db)
            .await
    }

    pub async fn set_color(
        db: impl PgExecutor<'_>,
        id: i32,
        color: Option<&str>,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(
            "UPDATE hospital_bed_reasons SET color = $2 WHERE id = $1 RETURNING id, name, color",
        )
        .bind(id)
        .bind(color)
        .fetch_one(db)
        .await
    }

    pub async fn delete(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM hospital_bed_reasons WHERE id = $1")
            .bind(id)
            .execute(db)
            .await
            .map(|_| ())
    }
}
