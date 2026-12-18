//! Agenda : agendas (gérés avec « Gérer l'hôpital ») et événements.

pub mod requests;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use utoipa::IntoParams;

use self::requests::{
    AgendaCalendarCreate, AgendaCalendarUpdate, AgendaEventCreate, AgendaEventUpdate,
};
use crate::errors::{AppError, AppResult, ErrorBody, ValidationIssue};
use crate::extractors::{Path, Query, ValidJson};
use crate::middleware::auth::{AgendaPage, HospitalManager, ManageAgenda, Require};
use crate::models::agenda::{AgendaCalendar, AgendaEvent};
use crate::services::access::hospital::user_can_manage_hospital;
use crate::services::agenda;
use crate::services::stock::user_name;
use crate::state::AppState;
use crate::utils::time::parse_datetime;
use crate::views::agenda::{
    AgendaCalendarList, AgendaCalendarOut, AgendaEmployeeOut, AgendaEventOut,
};
use crate::views::common::MessageResponse;

fn calendar_not_found() -> AppError {
    AppError::not_found("Agenda introuvable.")
}

fn event_not_found() -> AppError {
    AppError::not_found("Événement introuvable.")
}

fn title_missing() -> AppError {
    AppError::unprocessable("Donnez un titre à l’événement, ou choisissez un employé.")
}

fn name_taken() -> AppError {
    AppError::conflict("Un agenda porte déjà ce nom.")
}

/// Agendas, avec leur nombre d'événements.
#[utoipa::path(get, path = "/api/agenda/calendars", tag = "agenda", security(("session" = [])),
    responses((status = 200, body = AgendaCalendarList), (status = 403, body = ErrorBody)))]
pub async fn list_calendars(
    State(state): State<AppState>,
    Require(user, ..): Require<AgendaPage>,
) -> AppResult<Json<AgendaCalendarList>> {
    let calendars = AgendaCalendar::all(&state.db).await?;
    let counts = AgendaCalendar::event_counts(&state.db).await?;
    Ok(Json(AgendaCalendarList {
        calendars: calendars
            .iter()
            .map(|c| AgendaCalendarOut::new(c, counts.get(&c.id).copied().unwrap_or(0)))
            .collect(),
        can_manage: user_can_manage_hospital(&state.db, &user).await?,
    }))
}

#[utoipa::path(post, path = "/api/agenda/calendars", tag = "agenda", security(("session" = [])),
    request_body = AgendaCalendarCreate,
    responses((status = 201, body = AgendaCalendarOut), (status = 409, body = ErrorBody), (status = 422)))]
pub async fn create_calendar(
    State(state): State<AppState>,
    _: Require<AgendaPage>,
    _: Require<HospitalManager>,
    ValidJson(payload): ValidJson<AgendaCalendarCreate>,
) -> AppResult<(StatusCode, Json<AgendaCalendarOut>)> {
    if AgendaCalendar::name_taken(&state.db, &payload.name, None).await? {
        return Err(name_taken());
    }
    let calendar =
        AgendaCalendar::insert(&state.db, &payload.name, &payload.color).await?;
    Ok((StatusCode::CREATED, Json(AgendaCalendarOut::new(&calendar, 0))))
}

#[utoipa::path(patch, path = "/api/agenda/calendars/{calendar_id}", tag = "agenda", security(("session" = [])),
    params(("calendar_id" = i32, Path)), request_body = AgendaCalendarUpdate,
    responses((status = 200, body = AgendaCalendarOut), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn update_calendar(
    State(state): State<AppState>,
    _: Require<AgendaPage>,
    _: Require<HospitalManager>,
    Path(calendar_id): Path<i32>,
    ValidJson(payload): ValidJson<AgendaCalendarUpdate>,
) -> AppResult<Json<AgendaCalendarOut>> {
    let mut calendar = AgendaCalendar::find(&state.db, calendar_id)
        .await?
        .ok_or_else(calendar_not_found)?;
    if let Some(name) = payload.name {
        if AgendaCalendar::name_taken(&state.db, &name, Some(calendar_id)).await? {
            return Err(name_taken());
        }
        calendar.name = name;
    }
    if let Some(color) = payload.color {
        calendar.color = color;
    }
    let calendar = calendar.save(&state.db).await?;
    // Comme l'ancienne API : le nombre d'événements n'est pas recompté ici.
    Ok(Json(AgendaCalendarOut::new(&calendar, 0)))
}

/// Supprime l'agenda et ses événements ; le dernier agenda reste.
#[utoipa::path(delete, path = "/api/agenda/calendars/{calendar_id}", tag = "agenda", security(("session" = [])),
    params(("calendar_id" = i32, Path)),
    responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn delete_calendar(
    State(state): State<AppState>,
    Require(user, ..): Require<AgendaPage>,
    _: Require<HospitalManager>,
    Path(calendar_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    let calendar = AgendaCalendar::find(&state.db, calendar_id)
        .await?
        .ok_or_else(calendar_not_found)?;
    if calendar.is_leave() {
        return Err(AppError::conflict(
            "L’agenda des congés est permanent : il ne peut pas être supprimé.",
        ));
    }
    if AgendaCalendar::count(&state.db).await? <= 1 {
        return Err(AppError::conflict("Gardez au moins un agenda pour les événements."));
    }
    // Ses événements partent avec lui : une ligne de log chacun.
    let logged_by = user_name(&state, &user).await?;
    let mut tx = state.db.begin().await?;
    for event in AgendaEvent::of_calendar(&mut *tx, calendar_id).await? {
        agenda::log_event(&mut tx, &logged_by, "deleted", &event, state.config.timezone)
            .await?;
    }
    AgendaCalendar::delete(&mut *tx, calendar_id).await?;
    tx.commit().await?;
    Ok(Json(MessageResponse::new("Agenda supprimé.")))
}

/// Employés actifs proposés pour un congé.
#[utoipa::path(get, path = "/api/agenda/employees", tag = "agenda", security(("session" = [])),
    responses((status = 200, body = Vec<AgendaEmployeeOut>), (status = 403, body = ErrorBody)))]
pub async fn list_employees(
    State(state): State<AppState>,
    _: Require<AgendaPage>,
    _: Require<ManageAgenda>,
) -> AppResult<Json<Vec<AgendaEmployeeOut>>> {
    Ok(Json(agenda::leave_employees(&state).await?))
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct EventRange {
    /// Début de la période (inclus), ISO 8601.
    pub start: Option<String>,
    /// Fin de la période (exclue), ISO 8601.
    pub end: Option<String>,
}

fn query_datetime(
    name: &str,
    value: Option<&str>,
) -> AppResult<Option<chrono::DateTime<chrono::FixedOffset>>> {
    match value {
        None => Ok(None),
        Some(text) => parse_datetime(text).map(Some).ok_or_else(|| {
            AppError::Validation(vec![ValidationIssue::new(
                "datetime_from_date_parsing",
                vec!["query".into(), name.into()],
                "Input should be a valid datetime or date, invalid character in year",
                text.into(),
            )])
        }),
    }
}

/// Événements de la période, anniversaires des employés compris.
#[utoipa::path(get, path = "/api/agenda/events", tag = "agenda", security(("session" = [])),
    params(EventRange), responses((status = 200, body = Vec<AgendaEventOut>), (status = 422)))]
pub async fn list_events(
    State(state): State<AppState>,
    _: Require<AgendaPage>,
    Query(range): Query<EventRange>,
) -> AppResult<Json<Vec<AgendaEventOut>>> {
    let start = query_datetime("start", range.start.as_deref())?;
    let end = query_datetime("end", range.end.as_deref())?;
    Ok(Json(agenda::list_events(&state, start, end).await?))
}

fn ends_before_start() -> AppError {
    AppError::unprocessable("La fin doit être après le début.")
}

#[utoipa::path(post, path = "/api/agenda/events", tag = "agenda", security(("session" = [])),
    request_body = AgendaEventCreate,
    responses((status = 201, body = AgendaEventOut), (status = 403, body = ErrorBody), (status = 422)))]
pub async fn create_event(
    State(state): State<AppState>,
    _: Require<AgendaPage>,
    Require(user, ..): Require<ManageAgenda>,
    _: Require<AgendaPage>,
    ValidJson(payload): ValidJson<AgendaEventCreate>,
) -> AppResult<(StatusCode, Json<AgendaEventOut>)> {
    if payload.ends_at.is_some_and(|end| end.0 < payload.starts_at.0) {
        return Err(ends_before_start());
    }
    let calendar = agenda::check_calendar(&state, payload.calendar_id).await?;
    let employee = match payload.employee_id {
        Some(id) => Some(agenda::check_employee(&state, id).await?),
        None => None,
    };
    let title = match (payload.title.trim(), &employee) {
        ("", Some(employee)) => agenda::leave_title(employee),
        ("", None) => return Err(title_missing()),
        (title, _) => title.to_owned(),
    };
    let now = chrono::Utc::now();
    let logged_by = user_name(&state, &user).await?;
    let mut tx = state.db.begin().await?;
    let event = AgendaEvent::insert(
        &mut *tx,
        &AgendaEvent {
            id: 0,
            calendar_id: Some(calendar.id),
            employee_id: employee.map(|employee| employee.id),
            title,
            starts_at: payload.starts_at.0,
            ends_at: payload.ends_at.map(|d| d.0),
            all_day: payload.all_day,
            location: payload.location,
            description: payload.description,
            color: payload.color,
            created_at: now,
            updated_at: now,
        },
    )
    .await?;
    agenda::log_event(&mut tx, &logged_by, "created", &event, state.config.timezone)
        .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(AgendaEventOut::from(&event))))
}

#[utoipa::path(patch, path = "/api/agenda/events/{event_id}", tag = "agenda", security(("session" = [])),
    params(("event_id" = i32, Path)), request_body = AgendaEventUpdate,
    responses((status = 200, body = AgendaEventOut), (status = 404, body = ErrorBody), (status = 422)))]
pub async fn update_event(
    State(state): State<AppState>,
    _: Require<AgendaPage>,
    Require(user, ..): Require<ManageAgenda>,
    _: Require<AgendaPage>,
    Path(event_id): Path<i32>,
    ValidJson(payload): ValidJson<AgendaEventUpdate>,
) -> AppResult<Json<AgendaEventOut>> {
    let mut event =
        AgendaEvent::find(&state.db, event_id).await?.ok_or_else(event_not_found)?;
    let before = event.clone();
    if let Some(calendar_id) = payload.calendar_id.into_option() {
        event.calendar_id = Some(agenda::check_calendar(&state, calendar_id).await?.id);
    }
    let mut employee = None;
    if let Some(employee_id) = payload.employee_id.into_option() {
        employee = match employee_id {
            Some(id) => Some(agenda::check_employee(&state, id).await?),
            None => None,
        };
        event.employee_id = employee.as_ref().map(|employee| employee.id);
    }
    if let Some(title) = payload.title.into_value() {
        event.title = title.trim().to_owned();
    }
    if event.title.is_empty() {
        let employee = match (employee, event.employee_id) {
            (Some(employee), _) => employee,
            (None, Some(id)) => agenda::check_employee(&state, id).await?,
            (None, None) => return Err(title_missing()),
        };
        event.title = agenda::leave_title(&employee);
    }
    if let Some(starts_at) = payload.starts_at.into_value() {
        event.starts_at = starts_at.0;
    }
    if let Some(ends_at) = payload.ends_at.into_option() {
        event.ends_at = ends_at.map(|d| d.0);
    }
    if let Some(all_day) = payload.all_day.into_value() {
        event.all_day = all_day;
    }
    if let Some(location) = payload.location.into_option() {
        event.location = location;
    }
    if let Some(description) = payload.description.into_option() {
        event.description = description;
    }
    if let Some(color) = payload.color.into_value() {
        event.color = color;
    }
    if event.ends_at.is_some_and(|end| end < event.starts_at) {
        return Err(ends_before_start());
    }
    let logged_by = user_name(&state, &user).await?;
    let mut tx = state.db.begin().await?;
    let event = event.save(&mut *tx).await?;
    agenda::log_event_update(&mut tx, &logged_by, &before, &event, state.config.timezone)
        .await?;
    tx.commit().await?;
    Ok(Json(AgendaEventOut::from(&event)))
}

#[utoipa::path(delete, path = "/api/agenda/events/{event_id}", tag = "agenda", security(("session" = [])),
    params(("event_id" = i32, Path)), responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody)))]
pub async fn delete_event(
    State(state): State<AppState>,
    _: Require<AgendaPage>,
    Require(user, ..): Require<ManageAgenda>,
    _: Require<AgendaPage>,
    Path(event_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    let event =
        AgendaEvent::find(&state.db, event_id).await?.ok_or_else(event_not_found)?;
    let logged_by = user_name(&state, &user).await?;
    let mut tx = state.db.begin().await?;
    AgendaEvent::delete(&mut *tx, event_id).await?;
    agenda::log_event(&mut tx, &logged_by, "deleted", &event, state.config.timezone)
        .await?;
    tx.commit().await?;
    Ok(Json(MessageResponse::new("Événement supprimé.")))
}
