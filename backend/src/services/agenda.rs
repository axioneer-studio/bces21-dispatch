//! Agenda : liste des événements (avec les anniversaires des employés),
//! agendas et événements.

use chrono::{DateTime, Datelike, FixedOffset, NaiveDate, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;
use serde_json::{Value, json};
use sqlx::PgConnection;

use crate::errors::{AppError, AppResult};
use crate::models::agenda::{AgendaCalendar, AgendaEvent};
use crate::models::employee::Employee;
use crate::models::logs::{AgendaLog, NewAgendaLog, SlotChange};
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

/// Date d'un log : le jour seul si l'événement dure toute la journée.
fn log_date(at: DateTime<Utc>, all_day: bool, tz: Tz) -> String {
    let format = if all_day {
        "%d/%m/%Y"
    } else {
        "%d/%m/%Y %H:%M"
    };
    at.with_timezone(&tz).format(format).to_string()
}

/// Dates d'un événement dans les Logs : « 18/12/2026 09:00 → 10:00 ».
fn log_period(event: &AgendaEvent, tz: Tz) -> String {
    let start = log_date(event.starts_at, event.all_day, tz);
    let Some(ends_at) = event.ends_at else {
        return start;
    };
    let same_day = event.starts_at.with_timezone(&tz).date_naive()
        == ends_at.with_timezone(&tz).date_naive();
    match (same_day, event.all_day) {
        (true, true) => start,
        (true, false) => {
            format!("{start} → {}", ends_at.with_timezone(&tz).format("%H:%M"))
        }
        (false, all_day) => format!("{start} → {}", log_date(ends_at, all_day, tz)),
    }
}

async fn calendar_name(
    conn: &mut PgConnection,
    calendar_id: Option<i32>,
) -> sqlx::Result<Option<String>> {
    Ok(match calendar_id {
        Some(id) => AgendaCalendar::find(conn, id).await?.map(|calendar| calendar.name),
        None => None,
    })
}

async fn employee_name(
    conn: &mut PgConnection,
    employee_id: Option<i32>,
) -> sqlx::Result<Option<String>> {
    Ok(match employee_id {
        Some(id) => Employee::find(conn, id).await?.map(|employee| employee.full_name()),
        None => None,
    })
}

/// Logs : événement créé ou supprimé.
pub async fn log_event(
    conn: &mut PgConnection,
    logged_by: &str,
    action: &str,
    event: &AgendaEvent,
    tz: Tz,
) -> sqlx::Result<()> {
    let calendar = calendar_name(conn, event.calendar_id).await?;
    AgendaLog::insert(
        conn,
        NewAgendaLog {
            logged_by,
            action,
            event_id: event.id,
            event_title: &event.title,
            calendar_name: calendar.as_deref(),
            period: &log_period(event, tz),
            changes: &[],
        },
    )
    .await
}

/// Logs : événement modifié, avec ses champs changés ; rien si rien n'a changé.
pub async fn log_event_update(
    conn: &mut PgConnection,
    logged_by: &str,
    before: &AgendaEvent,
    after: &AgendaEvent,
    tz: Tz,
) -> sqlx::Result<()> {
    let calendar = calendar_name(conn, after.calendar_id).await?;
    let mut changes = event_changes(before, after, tz);
    if before.calendar_id != after.calendar_id {
        changes.push(SlotChange {
            field: "Agenda".into(),
            from: calendar_name(conn, before.calendar_id).await?,
            to: calendar.clone(),
        });
    }
    if before.employee_id != after.employee_id {
        changes.push(SlotChange {
            field: "Employé".into(),
            from: employee_name(conn, before.employee_id).await?,
            to: employee_name(conn, after.employee_id).await?,
        });
    }
    if changes.is_empty() {
        return Ok(());
    }
    AgendaLog::insert(
        conn,
        NewAgendaLog {
            logged_by,
            action: "updated",
            event_id: after.id,
            event_title: &after.title,
            calendar_name: calendar.as_deref(),
            period: &log_period(after, tz),
            changes: &changes,
        },
    )
    .await
}

/// Champs changés d'un événement (hors agenda et employé, lus en base).
fn event_changes(before: &AgendaEvent, after: &AgendaEvent, tz: Tz) -> Vec<SlotChange> {
    let clean = |value: &Option<String>| {
        value.as_deref().map(str::trim).filter(|text| !text.is_empty()).map(str::to_owned)
    };
    let yes_no = |value: bool| {
        Some(
            if value {
                "Oui"
            } else {
                "Non"
            }
            .to_owned(),
        )
    };
    let start = |event: &AgendaEvent| Some(log_date(event.starts_at, event.all_day, tz));
    let end =
        |event: &AgendaEvent| event.ends_at.map(|at| log_date(at, event.all_day, tz));
    [
        ("Titre", Some(before.title.clone()), Some(after.title.clone())),
        ("Début", start(before), start(after)),
        ("Fin", end(before), end(after)),
        ("Toute la journée", yes_no(before.all_day), yes_no(after.all_day)),
        ("Lieu", clean(&before.location), clean(&after.location)),
        ("Description", clean(&before.description), clean(&after.description)),
        ("Couleur", Some(before.color.clone()), Some(after.color.clone())),
    ]
    .into_iter()
    .filter(|(_, from, to)| from != to)
    .map(|(field, from, to)| SlotChange {
        field: field.to_owned(),
        from,
        to,
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(start: &str, end: Option<&str>, all_day: bool) -> AgendaEvent {
        let at = |text: &str| text.parse::<DateTime<Utc>>().unwrap();
        AgendaEvent {
            id: 1,
            calendar_id: Some(1),
            employee_id: None,
            title: "Réunion".into(),
            starts_at: at(start),
            ends_at: end.map(at),
            all_day,
            location: None,
            description: None,
            color: "#58ad7b".into(),
            created_at: at(start),
            updated_at: at(start),
        }
    }

    #[test]
    fn log_periods_are_local_and_short() {
        let tz = chrono_tz::Europe::Paris;
        let period = |start, end, all_day| log_period(&event(start, end, all_day), tz);
        let nine = "2026-12-18T08:00:00Z";
        assert_eq!(period(nine, None, false), "18/12/2026 09:00");
        assert_eq!(
            period(nine, Some("2026-12-18T09:00:00Z"), false),
            "18/12/2026 09:00 → 10:00"
        );
        let midnight = "2026-12-17T23:00:00Z";
        assert_eq!(period(midnight, Some("2026-12-18T22:59:59Z"), true), "18/12/2026");
        assert_eq!(
            period(midnight, Some("2026-12-20T22:59:59Z"), true),
            "18/12/2026 → 20/12/2026"
        );
    }

    #[test]
    fn only_changed_fields_are_logged() {
        let tz = chrono_tz::Europe::Paris;
        let before = event("2026-12-18T08:00:00Z", None, false);
        assert!(event_changes(&before, &before, tz).is_empty());
        let mut after = before.clone();
        after.location = Some("Hôpital".into());
        after.description = Some("  ".into());
        assert_eq!(
            event_changes(&before, &after, tz),
            vec![SlotChange {
                field: "Lieu".into(),
                from: None,
                to: Some("Hôpital".into()),
            }]
        );
    }

    #[test]
    fn february_29_falls_back_to_28() {
        assert_eq!(days_in_month(2025, 2), 28);
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2024, 12), 31);
    }
}
