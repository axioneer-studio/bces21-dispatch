//! Agenda : liste des événements (avec les anniversaires des employés),
//! agendas et événements.

use chrono::{DateTime, Datelike, FixedOffset, NaiveDate, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;
use serde_json::{Value, json};

use crate::errors::{AppError, AppResult};
use crate::models::agenda::{AgendaCalendar, AgendaEvent};
use crate::models::employee::Employee;
use crate::state::AppState;
use crate::views::agenda::{AgendaEmployeeOut, AgendaEventOut};

/// Couleur des anniversaires.
pub const BIRTHDAY_COLOR: &str = "#d69e38";

fn days_in_month(year: i32, month: u32) -> u32 {
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    NaiveDate::from_ymd_opt(next_year, next_month, 1)
        .and_then(|first| first.pred_opt())
        .map_or(28, |last| last.day())
}

/// Anniversaires des employés entre deux jours (fin exclue), à 9 h.
pub fn birthdays(
    employees: &[Employee],
    start_day: NaiveDate,
    end_day: NaiveDate,
    tz: Tz,
) -> Vec<AgendaEventOut> {
    let generated_at = Utc::now();
    let mut events = Vec::new();
    for employee in employees {
        let Some(birth) = employee.birth_date else {
            continue;
        };
        let first_year = start_day.year().max(birth.year());
        for year in first_year..=end_day.year() {
            let day = birth.day().min(days_in_month(year, birth.month()));
            let Some(birthday) = NaiveDate::from_ymd_opt(year, birth.month(), day) else {
                continue;
            };
            if birthday < start_day || birthday >= end_day {
                continue;
            }
            let age = year - birth.year();
            let name = format!("{} {}", employee.first_name, employee.last_name)
                .trim()
                .to_owned();
            let Some(starts_at) = tz
                .from_local_datetime(
                    &birthday
                        .and_time(NaiveTime::from_hms_opt(9, 0, 0).unwrap_or_default()),
                )
                .earliest()
            else {
                continue;
            };
            events.push(AgendaEventOut {
                id: -(employee.id * 10_000 + year),
                calendar_id: None,
                employee_id: Some(employee.id),
                title: format!("Anniversaire de {name}"),
                starts_at: starts_at.fixed_offset(),
                ends_at: None,
                all_day: true,
                location: None,
                description: Some(format!("Anniversaire de {name} : {age} ans.")),
                color: BIRTHDAY_COLOR.into(),
                created_at: generated_at,
                updated_at: generated_at,
                is_automatic: true,
            });
        }
    }
    events
}

/// Événements dont le début est dans `[start, end[`, anniversaires compris.
pub async fn list_events(
    state: &AppState,
    start: Option<DateTime<FixedOffset>>,
    end: Option<DateTime<FixedOffset>>,
) -> AppResult<Vec<AgendaEventOut>> {
    let tz = state.config.timezone;
    let events = AgendaEvent::between(
        &state.db,
        start.map(|d| d.with_timezone(&Utc)),
        end.map(|d| d.with_timezone(&Utc)),
    )
    .await?;
    let mut result: Vec<AgendaEventOut> =
        events.iter().map(AgendaEventOut::from).collect();
    let now = Utc::now().with_timezone(&tz);
    let start_day = start.map_or(now.date_naive(), |d| d.with_timezone(&tz).date_naive());
    let end_day = end.map_or_else(
        || NaiveDate::from_ymd_opt(now.year() + 3, 1, 1).unwrap_or(now.date_naive()),
        |d| d.with_timezone(&tz).date_naive(),
    );
    let employees = Employee::list_where(
        &state.db,
        "e.is_active AND e.birth_date IS NOT NULL",
        "e.id",
    )
    .await?;
    result.extend(birthdays(&employees, start_day, end_day, tz));
    result.sort_by_key(|a| (a.starts_at, a.id));
    Ok(result)
}

/// Message `agenda_events` diffusé après une écriture de l'Agenda.
pub async fn events_message(state: &AppState) -> AppResult<Value> {
    let events = list_events(state, None, None).await?;
    Ok(json!({"type": "agenda_events", "data": events}))
}

/// Agenda d'un événement : celui demandé, sinon le premier.
pub async fn check_calendar(
    state: &AppState,
    calendar_id: Option<i32>,
) -> AppResult<AgendaCalendar> {
    let id = match calendar_id {
        Some(id) => id,
        None => AgendaCalendar::first_id(&state.db)
            .await?
            .ok_or_else(|| AppError::unprocessable("Aucun agenda n’existe."))?,
    };
    AgendaCalendar::find(&state.db, id)
        .await?
        .ok_or_else(|| AppError::unprocessable("Agenda introuvable."))
}

/// Employé d'un congé : actif, sinon 422.
pub async fn check_employee(state: &AppState, employee_id: i32) -> AppResult<Employee> {
    Employee::find(&state.db, employee_id)
        .await?
        .filter(|employee| employee.is_active && !employee.is_temporary)
        .ok_or_else(|| {
            AppError::unprocessable("Employé introuvable, inactif ou temporaire.")
        })
}

/// Titre d'un congé sans titre saisi : « Congé de Prénom Nom ».
pub fn leave_title(employee: &Employee) -> String {
    format!("Congé de {}", employee.full_name()).chars().take(120).collect()
}

/// Employés actifs proposés pour un congé : par grade, ancienneté, puis nom.
pub async fn leave_employees(state: &AppState) -> AppResult<Vec<AgendaEmployeeOut>> {
    let employees = Employee::list_where(
        &state.db,
        // Employés actifs, sans les tuiles temporaires.
        "e.is_active IS TRUE AND e.is_temporary IS FALSE",
        "g.level IS NULL, g.level, e.arrival_date IS NULL, e.arrival_date, \
         lower(e.first_name), lower(e.last_name), e.id",
    )
    .await?;
    Ok(employees
        .iter()
        .map(|employee| AgendaEmployeeOut {
            id: employee.id,
            name: employee.full_name(),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn february_29_falls_back_to_28() {
        assert_eq!(days_in_month(2025, 2), 28);
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2024, 12), 31);
    }
}
