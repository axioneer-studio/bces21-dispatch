//! Vues de l'Agenda.

use chrono::{DateTime, FixedOffset, Utc};
use serde::Serialize;
use utoipa::ToSchema;

use crate::models::agenda::{AgendaCalendar, AgendaEvent};
use crate::utils::time;

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct AgendaCalendarOut {
    pub id: i32,
    pub name: String,
    pub color: String,
    pub position: i32,
    pub event_count: i64,
    /// Agenda des congés : permanent, ses événements visent un employé.
    pub is_leave: bool,
}

impl AgendaCalendarOut {
    pub fn new(calendar: &AgendaCalendar, event_count: i64) -> Self {
        Self {
            id: calendar.id,
            name: calendar.name.clone(),
            color: calendar.color.clone(),
            position: calendar.position,
            event_count,
            is_leave: calendar.is_leave(),
        }
    }
}

/// Employé proposé pour un congé.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct AgendaEmployeeOut {
    pub id: i32,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct AgendaCalendarList {
    pub calendars: Vec<AgendaCalendarOut>,
    pub can_manage: bool,
}

/// Événement, ou anniversaire généré (`is_automatic`, id négatif).
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct AgendaEventOut {
    pub id: i32,
    pub calendar_id: Option<i32>,
    /// Employé visé (congé, anniversaire).
    pub employee_id: Option<i32>,
    pub title: String,
    #[serde(serialize_with = "time::offset")]
    #[schema(value_type = DateTime<Utc>)]
    pub starts_at: DateTime<FixedOffset>,
    #[serde(serialize_with = "time::opt_offset")]
    #[schema(value_type = Option<DateTime<Utc>>)]
    pub ends_at: Option<DateTime<FixedOffset>>,
    pub all_day: bool,
    pub location: Option<String>,
    pub description: Option<String>,
    pub color: String,
    #[serde(serialize_with = "time::utc")]
    pub created_at: DateTime<Utc>,
    #[serde(serialize_with = "time::utc")]
    pub updated_at: DateTime<Utc>,
    pub is_automatic: bool,
}

impl From<&AgendaEvent> for AgendaEventOut {
    fn from(e: &AgendaEvent) -> Self {
        Self {
            id: e.id,
            calendar_id: e.calendar_id,
            employee_id: e.employee_id,
            title: e.title.clone(),
            starts_at: e.starts_at.fixed_offset(),
            ends_at: e.ends_at.map(|d| d.fixed_offset()),
            all_day: e.all_day,
            location: e.location.clone(),
            description: e.description.clone(),
            color: e.color.clone(),
            created_at: e.created_at,
            updated_at: e.updated_at,
            is_automatic: false,
        }
    }
}
