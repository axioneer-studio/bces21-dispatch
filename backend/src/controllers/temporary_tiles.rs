//! Tuiles temporaires du Dispatch et fréquences tirées au hasard.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use rand::Rng;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::errors::{AppError, AppResult, ErrorBody, ValidationIssue};
use crate::extractors::{Path, ValidJson};
use crate::middleware::auth::{DispatchPage, ManageFrequencies, ManageTemporary, Require};
use crate::models::dispatch::DispatchState;
use crate::services::dispatch::push_snapshot;
use crate::services::dispatch_settings::{FREQUENCY_KINDS, frequency_label, read_all_bounds};
use crate::services::temporary_tiles::{self, TileData};
use crate::state::AppState;
use crate::utils::checks::{Checks, Input};
use crate::views::common::MessageResponse;
use crate::views::employee::EmployeeOut;

/// Tuile temporaire : nom, téléphone et emojis affichés.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct TemporaryTileRequest {
    pub first_name: String,
    #[serde(default)]
    pub last_name: String,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub emojis: Vec<String>,
}

impl Input for TemporaryTileRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        checks.length(&["first_name"], &self.first_name, 1, 64);
        checks.max_len(&["last_name"], &self.last_name, 64);
        if let Some(phone) = &self.phone {
            checks.max_len(&["phone"], phone, 20);
        }
        checks.max_items(&["emojis"], &self.emojis, 24);
    }
}

impl From<TemporaryTileRequest> for TileData {
    fn from(r: TemporaryTileRequest) -> Self {
        Self {
            first_name: r.first_name,
            last_name: r.last_name,
            phone: r.phone,
            emojis: r.emojis,
        }
    }
}

/// Emojis proposés en un clic pour les tuiles temporaires.
#[derive(Debug, Deserialize, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct TemporaryTileEmojis {
    #[serde(default)]
    pub emojis: Vec<String>,
}

impl Input for TemporaryTileEmojis {
    fn prepare(&mut self, checks: &mut Checks) {
        checks.max_items(&["emojis"], &self.emojis, 40);
    }
}

#[utoipa::path(post, path = "/api/dispatch/temporary-tiles", tag = "dispatch", security(("session" = [])),
    request_body = TemporaryTileRequest, responses((status = 201, body = EmployeeOut), (status = 403, body = ErrorBody), (status = 422)))]
pub async fn create_tile(
    State(state): State<AppState>,
    _: Require<ManageTemporary>,
    ValidJson(payload): ValidJson<TemporaryTileRequest>,
) -> AppResult<(StatusCode, Json<EmployeeOut>)> {
    let employee = temporary_tiles::create_tile(&state, payload.into()).await?;
    Ok((
        StatusCode::CREATED,
        Json(EmployeeOut::new(&employee, false)),
    ))
}

#[utoipa::path(get, path = "/api/dispatch/temporary-tiles/emojis", tag = "dispatch", security(("session" = [])),
    responses((status = 200, body = TemporaryTileEmojis), (status = 403, body = ErrorBody)))]
pub async fn get_emojis(
    State(state): State<AppState>,
    _: Require<DispatchPage>,
) -> AppResult<Json<TemporaryTileEmojis>> {
    Ok(Json(TemporaryTileEmojis {
        emojis: temporary_tiles::get_emojis(&state).await?,
    }))
}

#[utoipa::path(put, path = "/api/dispatch/temporary-tiles/emojis", tag = "dispatch", security(("session" = [])),
    request_body = TemporaryTileEmojis, responses((status = 200, body = TemporaryTileEmojis), (status = 403, body = ErrorBody)))]
pub async fn set_emojis(
    State(state): State<AppState>,
    _: Require<ManageTemporary>,
    ValidJson(payload): ValidJson<TemporaryTileEmojis>,
) -> AppResult<Json<TemporaryTileEmojis>> {
    Ok(Json(TemporaryTileEmojis {
        emojis: temporary_tiles::set_emojis(&state, &payload.emojis).await?,
    }))
}

#[utoipa::path(put, path = "/api/dispatch/temporary-tiles/{employee_id}", tag = "dispatch", security(("session" = [])),
    params(("employee_id" = i32, Path)), request_body = TemporaryTileRequest,
    responses((status = 200, body = EmployeeOut), (status = 404, body = ErrorBody)))]
pub async fn update_tile(
    State(state): State<AppState>,
    _: Require<ManageTemporary>,
    Path(employee_id): Path<i32>,
    ValidJson(payload): ValidJson<TemporaryTileRequest>,
) -> AppResult<Json<EmployeeOut>> {
    let employee = temporary_tiles::update_tile(&state, employee_id, payload.into()).await?;
    Ok(Json(EmployeeOut::new(&employee, false)))
}

#[utoipa::path(delete, path = "/api/dispatch/temporary-tiles/{employee_id}", tag = "dispatch", security(("session" = [])),
    params(("employee_id" = i32, Path)), responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody)))]
pub async fn delete_tile(
    State(state): State<AppState>,
    _: Require<ManageTemporary>,
    Path(employee_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    temporary_tiles::delete_tile(&state, employee_id).await?;
    Ok(Json(MessageResponse::new("Tuile temporaire supprimée.")))
}

/// Fréquence et ses bornes.
#[derive(Debug, Serialize, ToSchema)]
pub struct FrequencySettingOut {
    pub min: Option<i64>,
    pub max: Option<i64>,
    /// `radio` ou `shared`.
    pub kind: String,
    pub current: Option<String>,
}

/// Nombre entre les bornes (incluses), différent de l'actuel s'il y a le choix.
pub fn random_frequency(low: i64, high: i64, current: Option<&str>) -> i64 {
    let mut rng = rand::thread_rng();
    let current = current.and_then(|c| c.trim().parse::<i64>().ok());
    match current {
        Some(value) if high != low && (low..=high).contains(&value) => {
            let drawn = rng.gen_range(low..high);
            if drawn >= value { drawn + 1 } else { drawn }
        }
        _ => rng.gen_range(low..=high),
    }
}

/// Tire une nouvelle fréquence entre les bornes réglées par la Direction.
#[utoipa::path(post, path = "/api/dispatch/frequencies/{kind}/random", tag = "frequencies", security(("session" = [])),
    params(("kind" = String, Path, description = "`radio` ou `shared`")),
    responses((status = 200, body = FrequencySettingOut), (status = 409, body = ErrorBody), (status = 422)))]
pub async fn randomize_frequency(
    State(state): State<AppState>,
    _: Require<DispatchPage>,
    _: Require<ManageFrequencies>,
    Path(kind): Path<String>,
) -> AppResult<Json<FrequencySettingOut>> {
    if !FREQUENCY_KINDS.contains(&kind.as_str()) {
        return Err(AppError::Validation(vec![ValidationIssue::new(
            "literal_error",
            vec!["path".into(), "kind".into()],
            "Input should be 'radio' or 'shared'",
            kind.into(),
        )]));
    }
    let bounds = read_all_bounds(&state.db)
        .await?
        .remove(&kind)
        .unwrap_or_default();
    let (Some(low), Some(high)) = (bounds.min, bounds.max) else {
        return Err(AppError::conflict(format!(
            "Réglez d’abord les bornes de la « {} » dans Direction → Fréquences.",
            frequency_label(&kind)
        )));
    };
    let mut current = DispatchState::get(&state.db).await?;
    let value = random_frequency(low, high, current.frequency(&kind).map(String::as_str));
    current.set_frequency(&kind, Some(value));
    let current = current.save(&state.db).await?;
    push_snapshot(&state).await;
    Ok(Json(FrequencySettingOut {
        min: bounds.min,
        max: bounds.max,
        current: current.frequency(&kind).cloned(),
        kind,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_frequency_avoids_current() {
        for _ in 0..200 {
            let value = random_frequency(1, 3, Some("2"));
            assert!(value == 1 || value == 3);
        }
        assert_eq!(random_frequency(5, 5, Some("5")), 5);
        for _ in 0..50 {
            assert!((1..=3).contains(&random_frequency(1, 3, Some("x"))));
        }
    }
}
