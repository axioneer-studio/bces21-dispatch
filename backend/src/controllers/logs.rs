//! Logs : réservés à « Gérer l'hôpital » et aux super-admins.

use axum::Json;
use axum::extract::State;
use chrono::{DateTime, Utc};
use serde::Deserialize;
use utoipa::IntoParams;

use crate::errors::{AppError, AppResult, ErrorBody, ValidationIssue};
use crate::extractors::Query;
use crate::middleware::auth::{LogsAccess, Require};
use crate::models::logs::{AgendaLog, SlotLog, StormLog, TileMove};
use crate::state::AppState;
use crate::utils::time::parse_datetime;
use crate::views::logs::{
    AgendaLogOut, LogsClearedOut, LogsKindSummary, LogsSummaryOut, SlotLogOut,
    StormLogOut, TileMoveOut,
};

/// Nombre de déplacements renvoyés, du plus récent au plus ancien.
const TILE_MOVES_LIMIT: i64 = 500;
/// Nombre de Tempêtes renvoyées.
const STORMS_LIMIT: i64 = 200;
/// Nombre de lignes d'interventions et de Centrale renvoyées.
const SLOT_LOGS_LIMIT: i64 = 500;
/// Nombre de lignes de l'Agenda renvoyées.
const AGENDA_LOGS_LIMIT: i64 = 500;

/// Derniers déplacements des tuiles du Dispatch.
#[utoipa::path(get, path = "/api/logs/tile-moves", tag = "logs", security(("session" = [])),
    responses((status = 200, body = [TileMoveOut]), (status = 403, body = ErrorBody)))]
pub async fn list_tile_moves(
    State(state): State<AppState>,
    _: Require<LogsAccess>,
) -> AppResult<Json<Vec<TileMoveOut>>> {
    let moves = TileMove::latest(&state.db, TILE_MOVES_LIMIT).await?;
    Ok(Json(moves.iter().map(TileMoveOut::from).collect()))
}

/// Volume de chaque type de logs.
#[utoipa::path(get, path = "/api/logs/summary", tag = "logs", security(("session" = [])),
    responses((status = 200, body = LogsSummaryOut), (status = 403, body = ErrorBody)))]
pub async fn logs_summary(
    State(state): State<AppState>,
    _: Require<LogsAccess>,
) -> AppResult<Json<LogsSummaryOut>> {
    let (count, oldest) = TileMove::summary(&state.db).await?;
    let (storm_count, storm_oldest) = StormLog::summary(&state.db).await?;
    let interventions = SlotLog::summary(&state.db).await?;
    let agenda = AgendaLog::summary(&state.db).await?;
    Ok(Json(LogsSummaryOut {
        agenda: LogsKindSummary {
            count: agenda.0,
            oldest: agenda.1,
        },
        interventions: LogsKindSummary {
            count: interventions.0,
            oldest: interventions.1,
        },
        tile_moves: LogsKindSummary {
            count,
            oldest,
        },
        storms: LogsKindSummary {
            count: storm_count,
            oldest: storm_oldest,
        },
    }))
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct ClearParams {
    /// N'efface que les lignes antérieures à cet instant (ISO 8601) ; absent = tout.
    pub before: Option<String>,
}

/// `before` de la requête, en UTC ; absent = tout effacer.
fn parse_before(value: Option<&str>) -> AppResult<Option<DateTime<Utc>>> {
    let Some(text) = value else {
        return Ok(None);
    };
    parse_datetime(text).map(|value| Some(value.with_timezone(&Utc))).ok_or_else(|| {
        AppError::Validation(vec![ValidationIssue::new(
            "datetime_from_date_parsing",
            vec!["query".into(), "before".into()],
            "Input should be a valid datetime or date, invalid character in year",
            text.into(),
        )])
    })
}

/// Efface les déplacements des tuiles (tous, ou ceux d'avant `before`).
#[utoipa::path(delete, path = "/api/logs/tile-moves", tag = "logs", security(("session" = [])),
    params(ClearParams),
    responses((status = 200, body = LogsClearedOut), (status = 403, body = ErrorBody), (status = 422)))]
pub async fn clear_tile_moves(
    State(state): State<AppState>,
    _: Require<LogsAccess>,
    Query(params): Query<ClearParams>,
) -> AppResult<Json<LogsClearedOut>> {
    let deleted =
        TileMove::clear(&state.db, parse_before(params.before.as_deref())?).await?;
    Ok(Json(LogsClearedOut {
        deleted,
    }))
}

/// Dernières Tempêtes du Dispatch.
#[utoipa::path(get, path = "/api/logs/storms", tag = "logs", security(("session" = [])),
    responses((status = 200, body = [StormLogOut]), (status = 403, body = ErrorBody)))]
pub async fn list_storms(
    State(state): State<AppState>,
    _: Require<LogsAccess>,
) -> AppResult<Json<Vec<StormLogOut>>> {
    let storms = StormLog::latest(&state.db, STORMS_LIMIT).await?;
    Ok(Json(storms.iter().map(StormLogOut::from).collect()))
}

/// Efface les Tempêtes (toutes, ou celles d'avant `before`).
#[utoipa::path(delete, path = "/api/logs/storms", tag = "logs", security(("session" = [])),
    params(ClearParams),
    responses((status = 200, body = LogsClearedOut), (status = 403, body = ErrorBody), (status = 422)))]
pub async fn clear_storms(
    State(state): State<AppState>,
    _: Require<LogsAccess>,
    Query(params): Query<ClearParams>,
) -> AppResult<Json<LogsClearedOut>> {
    let deleted =
        StormLog::clear(&state.db, parse_before(params.before.as_deref())?).await?;
    Ok(Json(LogsClearedOut {
        deleted,
    }))
}

/// Interventions créées, modifiées ou supprimées, et changements de la Centrale.
#[utoipa::path(get, path = "/api/logs/interventions", tag = "logs", security(("session" = [])),
    responses((status = 200, body = [SlotLogOut]), (status = 403, body = ErrorBody)))]
pub async fn list_intervention_logs(
    State(state): State<AppState>,
    _: Require<LogsAccess>,
) -> AppResult<Json<Vec<SlotLogOut>>> {
    let logs = SlotLog::latest(&state.db, SLOT_LOGS_LIMIT).await?;
    Ok(Json(logs.iter().map(SlotLogOut::from).collect()))
}

/// Efface les logs des interventions et de la Centrale (tous, ou ceux d'avant `before`).
#[utoipa::path(delete, path = "/api/logs/interventions", tag = "logs", security(("session" = [])),
    params(ClearParams),
    responses((status = 200, body = LogsClearedOut), (status = 403, body = ErrorBody), (status = 422)))]
pub async fn clear_intervention_logs(
    State(state): State<AppState>,
    _: Require<LogsAccess>,
    Query(params): Query<ClearParams>,
) -> AppResult<Json<LogsClearedOut>> {
    let deleted =
        SlotLog::clear(&state.db, parse_before(params.before.as_deref())?).await?;
    Ok(Json(LogsClearedOut {
        deleted,
    }))
}

/// Événements de l'Agenda créés, modifiés ou supprimés (sans les anniversaires).
#[utoipa::path(get, path = "/api/logs/agenda", tag = "logs", security(("session" = [])),
    responses((status = 200, body = [AgendaLogOut]), (status = 403, body = ErrorBody)))]
pub async fn list_agenda_logs(
    State(state): State<AppState>,
    _: Require<LogsAccess>,
) -> AppResult<Json<Vec<AgendaLogOut>>> {
    let logs = AgendaLog::latest(&state.db, AGENDA_LOGS_LIMIT).await?;
    Ok(Json(logs.iter().map(AgendaLogOut::from).collect()))
}

/// Efface les logs de l'Agenda (tous, ou ceux d'avant `before`).
#[utoipa::path(delete, path = "/api/logs/agenda", tag = "logs", security(("session" = [])),
    params(ClearParams),
    responses((status = 200, body = LogsClearedOut), (status = 403, body = ErrorBody), (status = 422)))]
pub async fn clear_agenda_logs(
    State(state): State<AppState>,
    _: Require<LogsAccess>,
    Query(params): Query<ClearParams>,
) -> AppResult<Json<LogsClearedOut>> {
    let deleted =
        AgendaLog::clear(&state.db, parse_before(params.before.as_deref())?).await?;
    Ok(Json(LogsClearedOut {
        deleted,
    }))
}
