//! Agenda : agendas (Événements, Congés…) et leurs événements.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgExecutor};

#[derive(Clone, Debug, FromRow)]
pub struct AgendaCalendar {
    pub id: i32,
    pub name: String,
    pub color: String,
    pub position: i32,
    /// `leave` : l'agenda des congés, permanent (jamais supprimé).
    pub kind: Option<String>,
}

/// Agenda des congés : permanent, ses événements visent un employé.
pub const LEAVE_KIND: &str = "leave";

#[derive(Clone, Debug, FromRow)]
pub struct AgendaEvent {
    pub id: i32,
    pub calendar_id: Option<i32>,
    /// Employé visé (congé).
    pub employee_id: Option<i32>,
    pub title: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: Option<DateTime<Utc>>,
    pub all_day: bool,
    pub location: Option<String>,
    pub description: Option<String>,
    pub color: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

const EVENT_COLUMNS: &str = "id, calendar_id, employee_id, title, starts_at, ends_at, all_day, location, description, color, created_at, updated_at";

impl AgendaCalendar {
    pub fn is_leave(&self) -> bool {
        self.kind.as_deref() == Some(LEAVE_KIND)
    }

    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(
            "SELECT id, name, color, position, kind FROM agenda_calendars ORDER BY position, id",
        )
        .fetch_all(db)
        .await
    }

    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(
            "SELECT id, name, color, position, kind FROM agenda_calendars WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(db)
        .await
    }

    pub async fn first_id(db: impl PgExecutor<'_>) -> sqlx::Result<Option<i32>> {
        sqlx::query_scalar(
            "SELECT id FROM agenda_calendars ORDER BY position, id LIMIT 1",
        )
        .fetch_optional(db)
        .await
    }

    pub async fn count(db: impl PgExecutor<'_>) -> sqlx::Result<i64> {
        sqlx::query_scalar("SELECT count(*) FROM agenda_calendars").fetch_one(db).await
    }

    pub async fn name_taken(
        db: impl PgExecutor<'_>,
        name: &str,
        except_id: Option<i32>,
    ) -> sqlx::Result<bool> {
        let found: Option<i32> = sqlx::query_scalar(
            "SELECT id FROM agenda_calendars WHERE lower(name) = lower($1) AND ($2::int IS NULL OR id <> $2) LIMIT 1",
        )
        .bind(name)
        .bind(except_id)
        .fetch_optional(db)
        .await?;
        Ok(found.is_some())
    }

    /// Nombre d'événements par agenda.
    pub async fn event_counts(
        db: impl PgExecutor<'_>,
    ) -> sqlx::Result<HashMap<i32, i64>> {
        let rows: Vec<(Option<i32>, i64)> = sqlx::query_as(
            "SELECT calendar_id, count(*) FROM agenda_events GROUP BY calendar_id",
        )
        .fetch_all(db)
        .await?;
        Ok(rows.into_iter().filter_map(|(id, count)| id.map(|id| (id, count))).collect())
    }

    pub async fn insert(
        db: impl PgExecutor<'_>,
        name: &str,
        color: &str,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(
            "INSERT INTO agenda_calendars (name, color, position, created_at) \
             VALUES ($1, $2, COALESCE((SELECT max(position) FROM agenda_calendars), 0) + 1, now()) \
             RETURNING id, name, color, position, kind",
        )
        .bind(name)
        .bind(color)
        .fetch_one(db)
        .await
    }

    pub async fn save(&self, db: impl PgExecutor<'_>) -> sqlx::Result<Self> {
        sqlx::query_as("UPDATE agenda_calendars SET name = $2, color = $3 WHERE id = $1 RETURNING id, name, color, position, kind")
            .bind(self.id)
            .bind(&self.name)
            .bind(&self.color)
            .fetch_one(db)
            .await
    }

    /// Supprime l'agenda et ses événements.
    pub async fn delete(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<()> {
        sqlx::query("WITH events AS (DELETE FROM agenda_events WHERE calendar_id = $1) DELETE FROM agenda_calendars WHERE id = $1")
            .bind(id)
            .execute(db)
            .await
            .map(|_| ())
    }
}

impl AgendaEvent {
    /// Événements dont le début est dans `[start, end[`, par date de début.
    pub async fn between(
        db: impl PgExecutor<'_>,
        start: Option<DateTime<Utc>>,
        end: Option<DateTime<Utc>>,
    ) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {EVENT_COLUMNS} FROM agenda_events \
             WHERE ($1::timestamptz IS NULL OR starts_at >= $1) AND ($2::timestamptz IS NULL OR starts_at < $2) \
             ORDER BY starts_at"
        )))
        .bind(start)
        .bind(end)
        .fetch_all(db)
        .await
    }

    /// Événements d'un agenda, par date de début.
    pub async fn of_calendar(
        db: impl PgExecutor<'_>,
        calendar_id: i32,
    ) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {EVENT_COLUMNS} FROM agenda_events WHERE calendar_id = $1 ORDER BY starts_at, id"
        )))
        .bind(calendar_id)
        .fetch_all(db)
        .await
    }

    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {EVENT_COLUMNS} FROM agenda_events WHERE id = $1"
        )))
        .bind(id)
        .fetch_optional(db)
        .await
    }

    pub async fn insert(db: impl PgExecutor<'_>, event: &Self) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "INSERT INTO agenda_events (calendar_id, title, starts_at, ends_at, all_day, location, description, color, \
             employee_id, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, now(), now()) \
             RETURNING {EVENT_COLUMNS}"
        )))
        .bind(event.calendar_id)
        .bind(&event.title)
        .bind(event.starts_at)
        .bind(event.ends_at)
        .bind(event.all_day)
        .bind(&event.location)
        .bind(&event.description)
        .bind(&event.color)
        .bind(event.employee_id)
        .fetch_one(db)
        .await
    }

    pub async fn save(&self, db: impl PgExecutor<'_>) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE agenda_events SET calendar_id = $2, title = $3, starts_at = $4, ends_at = $5, all_day = $6, \
             location = $7, description = $8, color = $9, employee_id = $10, updated_at = now() \
             WHERE id = $1 RETURNING {EVENT_COLUMNS}"
        )))
        .bind(self.id)
        .bind(self.calendar_id)
        .bind(&self.title)
        .bind(self.starts_at)
        .bind(self.ends_at)
        .bind(self.all_day)
        .bind(&self.location)
        .bind(&self.description)
        .bind(&self.color)
        .bind(self.employee_id)
        .fetch_one(db)
        .await
    }

    pub async fn delete(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM agenda_events WHERE id = $1")
            .bind(id)
            .execute(db)
            .await
            .map(|_| ())
    }
}
