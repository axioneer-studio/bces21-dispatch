//! Corps de requête de l'Agenda.

use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;
use utoipa::ToSchema;

use crate::utils::checks::{Checks, Input};
use crate::utils::patch::Patch;
use crate::utils::time::InputDateTime;

const COLOR_PATTERN: &str = "^#[0-9A-Fa-f]{6}$";
static COLOR: LazyLock<Regex> = LazyLock::new(|| Regex::new(COLOR_PATTERN).unwrap());

fn check_color(checks: &mut Checks, field: &str, value: &str) {
    checks.pattern(&[field], value, COLOR_PATTERN, COLOR.is_match(value));
}

fn calendar_name(checks: &mut Checks, name: &mut String) {
    if checks.length(&["name"], name, 1, 60) {
        let trimmed = name.trim().to_owned();
        if trimmed.is_empty() {
            checks.error(&["name"], "Donnez un nom à l’agenda.", name.as_str());
        }
        *name = trimmed;
    }
}

fn default_calendar_color() -> String {
    "#58ad7b".into()
}

fn default_event_color() -> String {
    "#46996d".into()
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AgendaCalendarCreate {
    pub name: String,
    #[serde(default = "default_calendar_color")]
    pub color: String,
}

impl Input for AgendaCalendarCreate {
    fn prepare(&mut self, checks: &mut Checks) {
        calendar_name(checks, &mut self.name);
        check_color(checks, "color", &self.color);
    }
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct AgendaCalendarUpdate {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
}

impl Input for AgendaCalendarUpdate {
    fn prepare(&mut self, checks: &mut Checks) {
        if let Some(name) = &mut self.name {
            calendar_name(checks, name);
        }
        if let Some(color) = &self.color {
            check_color(checks, "color", color);
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AgendaEventCreate {
    /// Vide avec `employee_id` : « Congé de Prénom Nom ».
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub calendar_id: Option<i32>,
    /// Employé visé (congé).
    #[serde(default)]
    pub employee_id: Option<i32>,
    pub starts_at: InputDateTime,
    #[serde(default)]
    pub ends_at: Option<InputDateTime>,
    #[serde(default)]
    pub all_day: bool,
    #[serde(default)]
    pub location: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default = "default_event_color")]
    pub color: String,
}

impl Input for AgendaEventCreate {
    fn prepare(&mut self, checks: &mut Checks) {
        if self.employee_id.is_some() {
            checks.max_len(&["title"], &self.title, 120);
        } else {
            checks.length(&["title"], &self.title, 1, 120);
        }
        if let Some(location) = &self.location {
            checks.max_len(&["location"], location, 255);
        }
        if let Some(description) = &self.description {
            checks.max_len(&["description"], description, 2000);
        }
        check_color(checks, "color", &self.color);
    }
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct AgendaEventUpdate {
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub title: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<i32>)]
    pub calendar_id: Patch<i32>,
    /// Employé visé (congé) ; `null` : aucun.
    #[serde(default)]
    #[schema(value_type = Option<i32>)]
    pub employee_id: Patch<i32>,
    #[serde(default)]
    #[schema(value_type = Option<chrono::DateTime<chrono::Utc>>)]
    pub starts_at: Patch<InputDateTime>,
    #[serde(default)]
    #[schema(value_type = Option<chrono::DateTime<chrono::Utc>>)]
    pub ends_at: Patch<InputDateTime>,
    #[serde(default)]
    #[schema(value_type = Option<bool>)]
    pub all_day: Patch<bool>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub location: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub description: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub color: Patch<String>,
}

impl Input for AgendaEventUpdate {
    fn prepare(&mut self, checks: &mut Checks) {
        if let Some(title) = self.title.value() {
            checks.max_len(&["title"], title, 120);
        }
        if let Some(location) = self.location.value() {
            checks.max_len(&["location"], location, 255);
        }
        if let Some(description) = self.description.value() {
            checks.max_len(&["description"], description, 2000);
        }
        if let Some(color) = self.color.value() {
            check_color(checks, "color", color);
        }
    }
}
