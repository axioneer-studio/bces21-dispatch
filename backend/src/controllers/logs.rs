//! Logs : réservés à « Gérer l'hôpital » et aux super-admins.

use axum::Json;
use axum::extract::State;
use chrono::{DateTime, Utc};
use serde::Deserialize;
use utoipa::IntoParams;

use crate::errors::{AppError, AppResult, ErrorBody, ValidationIssue};
use crate::extractors::{Path, Query};
use crate::middleware::auth::{LogsAccess, Require};
use crate::models::logs::{ActivityLog, AgendaLog, SlotLog, StormLog, TileMove};
use crate::services::activity::rules::kind_label;
use crate::state::AppState;
use crate::utils::time::parse_datetime;
use crate::views::logs::{
    ActivityLogOut, AgendaLogOut, LogsClearedOut, LogsKindSummary, LogsSummaryOut,
    SlotLogOut, StormLogOut, TileMoveOut,
};

/// Nombre de déplacements renvoyés, du plus récent au plus ancien.
const TILE_MOVES_LIMIT: i64 = 500;
/// Nombre de Tempêtes renvoyées.
const STORMS_LIMIT: i64 = 200;
/// Nombre de lignes d'interventions et de Centrale renvoyées.
const SLOT_LOGS_LIMIT: i64 = 500;
/// Nombre de lignes de l'Agenda renvoyées.
const AGENDA_LOGS_LIMIT: i64 = 500;
/// Nombre de lignes renvoyées pour chaque autre type de logs.
const ACTIVITY_LOGS_PER_KIND: i64 = 300;
/// Type des calendriers, montré et effacé avec les événements de l'Agenda.
const AGENDA_KIND: &str = "agenda";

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
    let interventions = SlotLog::summary(&state.db, false).await?;
    let hospital = SlotLog::summary(&state.db, true).await?;
    let agenda = AgendaLog::summary(&state.db).await?;
    let activity = ActivityLog::summary(&state.db)
        .await?
        .into_iter()
        .map(|(kind, count, oldest)| {
            let summary = LogsKindSummary {
                count,
                oldest,
            };
            (kind, summary)
        })
        .collect();
    Ok(Json(LogsSummaryOut {
        activity,
        agenda: LogsKindSummary {
            count: agenda.0,
            oldest: agenda.1,
        },
        interventions: LogsKindSummary {
            count: interventions.0,
            oldest: interventions.1,
        },
        hospital: LogsKindSummary {
            count: hospital.0,
            oldest: hospital.1,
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

/// Interventions créées, modifiées ou supprimées, et changements de la Centrale et du
/// statut de l'hôpital.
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
        SlotLog::clear(&state.db, false, parse_before(params.before.as_deref())?).await?;
    Ok(Json(LogsClearedOut {
        deleted,
    }))
}

/// Efface les logs du statut de l'hôpital (tous, ou ceux d'avant `before`).
#[utoipa::path(delete, path = "/api/logs/hospital", tag = "logs", security(("session" = [])),
    params(ClearParams),
    responses((status = 200, body = LogsClearedOut), (status = 403, body = ErrorBody), (status = 422)))]
pub async fn clear_hospital_logs(
    State(state): State<AppState>,
    _: Require<LogsAccess>,
    Query(params): Query<ClearParams>,
) -> AppResult<Json<LogsClearedOut>> {
    let deleted =
        SlotLog::clear(&state.db, true, parse_before(params.before.as_deref())?).await?;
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
    let before = parse_before(params.before.as_deref())?;
    let deleted = AgendaLog::clear(&state.db, before).await?
        + ActivityLog::clear(&state.db, AGENDA_KIND, before).await?;
    Ok(Json(LogsClearedOut {
        deleted,
    }))
}

/// Autres actions du site : radios, flotte, hôpital, documents, stock…
#[utoipa::path(get, path = "/api/logs/activity", tag = "logs", security(("session" = [])),
    responses((status = 200, body = [ActivityLogOut]), (status = 403, body = ErrorBody)))]
pub async fn list_activity_logs(
    State(state): State<AppState>,
    _: Require<LogsAccess>,
) -> AppResult<Json<Vec<ActivityLogOut>>> {
    let logs = ActivityLog::latest(&state.db, ACTIVITY_LOGS_PER_KIND).await?;
    Ok(Json(logs.iter().map(ActivityLogOut::from).collect()))
}

/// Efface les logs d'un de ces types (tous, ou ceux d'avant `before`).
#[utoipa::path(delete, path = "/api/logs/activity/{kind}", tag = "logs", security(("session" = [])),
    params(("kind" = String, Path), ClearParams),
    responses((status = 200, body = LogsClearedOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 422)))]
pub async fn clear_activity_logs(
    State(state): State<AppState>,
    _: Require<LogsAccess>,
    Path(kind): Path<String>,
    Query(params): Query<ClearParams>,
) -> AppResult<Json<LogsClearedOut>> {
    if kind_label(&kind).is_none() {
        return Err(AppError::not_found("Type de logs introuvable."));
    }
    let before = parse_before(params.before.as_deref())?;
    let deleted = ActivityLog::clear(&state.db, &kind, before).await?;
    Ok(Json(LogsClearedOut {
        deleted,
    }))
}
