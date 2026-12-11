//! Pôles & Spé (page Formations générales).

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use utoipa::ToSchema;

use crate::errors::{AppResult, ErrorBody};
use crate::extractors::{OptionalJson, Path, ValidJson};
use crate::middleware::auth::{HospitalManager, Require, TrainingPage};
use crate::services::trainings::{self, TrainingData};
use crate::state::AppState;
use crate::utils::checks::{Checks, Input};
use crate::utils::fields::clean_required;
use crate::views::common::MessageResponse;
use crate::views::training::{TrainingEmployeeOut, TrainingOut, TrainingPageOut};

pub const CATEGORIES: [&str; 2] = ["pole", "specialty"];
pub const MEMBER_STATUSES: [&str; 4] = ["lead", "second", "validated", "in_progress"];

/// Nom (obligatoire) et emoji (facultatif, sans virgule) d'une formation.
pub fn check_training_fields(checks: &mut Checks, name: &mut String, emoji: &mut Option<String>) {
    check_name_and_emoji(checks, name, emoji, "Le nom de la formation");
}

/// Nom obligatoire (`label` dans le message) et emoji facultatif sans virgule.
pub fn check_name_and_emoji(
    checks: &mut Checks,
    name: &mut String,
    emoji: &mut Option<String>,
    label: &str,
) {
    if checks.length(&["name"], name, 1, 64) {
        clean_required(checks, &["name"], name, label);
    }
    if let Some(value) = emoji.as_ref()
        && !checks.max_len(&["emoji"], value, 16)
    {
        return;
    }
    let cleaned = emoji.as_deref().unwrap_or("").trim().to_owned();
    if cleaned.contains(',') {
        checks.error(
            &["emoji"],
            "L’emoji ne peut pas contenir de virgule.",
            emoji.clone(),
        );
    }
    *emoji = (!cleaned.is_empty()).then_some(cleaned);
}

fn default_category() -> String {
    "pole".into()
}

/// Formation générale (Pôles & Spé).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct TrainingRequest {
    pub name: String,
    #[serde(default)]
    pub emoji: Option<String>,
    /// `pole` ou `specialty`.
    #[serde(default = "default_category")]
    #[serde(deserialize_with = "crate::utils::fields::literal")]
    pub category: String,
    #[serde(default)]
    pub permissions: Vec<String>,
}

impl Input for TrainingRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        check_training_fields(checks, &mut self.name, &mut self.emoji);
        checks.one_of(&["category"], &self.category, &CATEGORIES);
        checks.max_items(&["permissions"], &self.permissions, 8);
    }
}

fn default_status() -> String {
    "validated".into()
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct TrainingMemberRequest {
    /// `lead`, `second`, `validated` (défaut) ou `in_progress`.
    #[serde(default = "default_status")]
    #[serde(deserialize_with = "crate::utils::fields::literal")]
    pub status: String,
}

impl Input for TrainingMemberRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        checks.one_of(&["status"], &self.status, &MEMBER_STATUSES);
    }
}

impl From<TrainingRequest> for TrainingData {
    fn from(p: TrainingRequest) -> Self {
        Self {
            name: p.name,
            emoji: p.emoji,
            category: p.category,
            permissions: p.permissions,
        }
    }
}

#[utoipa::path(get, path = "/api/trainings", tag = "trainings", security(("session" = [])),
    responses((status = 200, body = TrainingPageOut), (status = 403, body = ErrorBody)))]
pub async fn training_page(
    State(state): State<AppState>,
    Require(user, ..): Require<TrainingPage>,
) -> AppResult<Json<TrainingPageOut>> {
    Ok(Json(trainings::training_page(&state, &user).await?))
}

#[utoipa::path(post, path = "/api/trainings", tag = "trainings", security(("session" = [])),
    request_body = TrainingRequest, responses((status = 201, body = TrainingOut), (status = 409, body = ErrorBody), (status = 422)))]
pub async fn create_training(
    State(state): State<AppState>,
    _: Require<TrainingPage>,
    _: Require<HospitalManager>,
    ValidJson(p): ValidJson<TrainingRequest>,
) -> AppResult<(StatusCode, Json<TrainingOut>)> {
    Ok((
        StatusCode::CREATED,
        Json(trainings::create_training(&state, p.into()).await?),
    ))
}

/// Modifie la formation sans faire perdre la validation à personne.
#[utoipa::path(patch, path = "/api/trainings/{training_id}", tag = "trainings", security(("session" = [])),
    params(("training_id" = i32, Path)), request_body = TrainingRequest,
    responses((status = 200, body = TrainingOut), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn update_training(
    State(state): State<AppState>,
    _: Require<TrainingPage>,
    _: Require<HospitalManager>,
    Path(training_id): Path<i32>,
    ValidJson(p): ValidJson<TrainingRequest>,
) -> AppResult<Json<TrainingOut>> {
    Ok(Json(
        trainings::update_training(&state, training_id, p.into()).await?,
    ))
}

#[utoipa::path(delete, path = "/api/trainings/{training_id}", tag = "trainings", security(("session" = [])),
    params(("training_id" = i32, Path)), responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody)))]
pub async fn delete_training(
    State(state): State<AppState>,
    _: Require<TrainingPage>,
    _: Require<HospitalManager>,
    Path(training_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    trainings::delete_training(&state, training_id).await?;
    Ok(Json(MessageResponse::new("Formation supprimée.")))
}

/// Donne à l'employé son rôle dans la formation (corps facultatif).
#[utoipa::path(put, path = "/api/trainings/{training_id}/employees/{employee_id}", tag = "trainings",
    security(("session" = [])), params(("training_id" = i32, Path), ("employee_id" = i32, Path)),
    request_body(content = Option<TrainingMemberRequest>),
    responses((status = 200, body = TrainingEmployeeOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody)))]
pub async fn validate_training(
    State(state): State<AppState>,
    Require(user, ..): Require<TrainingPage>,
    Path((training_id, employee_id)): Path<(i32, i32)>,
    OptionalJson(p): OptionalJson<TrainingMemberRequest>,
) -> AppResult<Json<TrainingEmployeeOut>> {
    let status = p.map_or_else(default_status, |p| p.status);
    Ok(Json(
        trainings::validate_training(&state, training_id, employee_id, &status, &user).await?,
    ))
}

/// Retire l'employé de la formation.
#[utoipa::path(delete, path = "/api/trainings/{training_id}/employees/{employee_id}", tag = "trainings",
    security(("session" = [])), params(("training_id" = i32, Path), ("employee_id" = i32, Path)),
    responses((status = 200, body = TrainingEmployeeOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn unvalidate_training(
    State(state): State<AppState>,
    Require(user, ..): Require<TrainingPage>,
    Path((training_id, employee_id)): Path<(i32, i32)>,
) -> AppResult<Json<TrainingEmployeeOut>> {
    Ok(Json(
        trainings::unvalidate_training(&state, training_id, employee_id, &user).await?,
    ))
}
