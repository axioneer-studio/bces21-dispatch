//! Page Formation : fiches de période d'essai et de période de formation.
//!
//! Toute la page demande le droit Formateur ; les modules, le questionnaire,
//! les simulations et les seuils demandent en plus la gestion de la page.

pub mod requests;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;

use crate::errors::{AppResult, ErrorBody};
use crate::extractors::{OptionalJson, Path, ValidJson};
use crate::middleware::auth::{FormationManager, Require, Trainer};
use crate::services::formation::{self, catalog, records};
use crate::state::AppState;
use crate::views::common::MessageResponse;
use crate::views::formation::{
    InternModuleOut, InternQuestionOut, InternRecordOut, InternThresholdsOut, InternsPageOut,
    SimulationCriterionOut,
};
use requests::{
    InternAnswerRequest, InternLevelRequest, InternModuleRequest, InternPassageRequest,
    InternQuestionRequest, InternRecordUpdate, InternThresholdsUpdate, SimulationCriterionCreate,
    SimulationCriterionUpdate,
};

#[utoipa::path(get, path = "/api/formation", tag = "formation", security(("session" = [])),
    responses((status = 200, body = InternsPageOut), (status = 403, body = ErrorBody)))]
pub async fn get_page(
    State(state): State<AppState>,
    Require(user, ..): Require<Trainer>,
) -> AppResult<Json<InternsPageOut>> {
    Ok(Json(formation::formation_page(&state, &user).await?))
}

// --- Modules ---

#[utoipa::path(post, path = "/api/formation/modules", tag = "formation", security(("session" = [])),
    request_body = InternModuleRequest,
    responses((status = 201, body = InternModuleOut), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422)))]
pub async fn create_module(
    State(state): State<AppState>,
    _: Require<Trainer>,
    _: Require<FormationManager>,
    ValidJson(p): ValidJson<InternModuleRequest>,
) -> AppResult<(StatusCode, Json<InternModuleOut>)> {
    Ok((
        StatusCode::CREATED,
        Json(catalog::create_module(&state, p.into()).await?),
    ))
}

#[utoipa::path(patch, path = "/api/formation/modules/{module_id}", tag = "formation", security(("session" = [])),
    params(("module_id" = i32, Path)), request_body = InternModuleRequest,
    responses((status = 200, body = InternModuleOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody), (status = 422)))]
pub async fn update_module(
    State(state): State<AppState>,
    _: Require<Trainer>,
    _: Require<FormationManager>,
    Path(module_id): Path<i32>,
    ValidJson(p): ValidJson<InternModuleRequest>,
) -> AppResult<Json<InternModuleOut>> {
    Ok(Json(
        catalog::update_module(&state, module_id, p.into()).await?,
    ))
}

#[utoipa::path(delete, path = "/api/formation/modules/{module_id}", tag = "formation", security(("session" = [])),
    params(("module_id" = i32, Path)),
    responses((status = 200, body = MessageResponse), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn delete_module(
    State(state): State<AppState>,
    _: Require<Trainer>,
    _: Require<FormationManager>,
    Path(module_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    catalog::delete_module(&state, module_id).await?;
    Ok(Json(MessageResponse::new("Module supprimé.")))
}

// --- Questionnaire ---

#[utoipa::path(post, path = "/api/formation/questions", tag = "formation", security(("session" = [])),
    request_body = InternQuestionRequest,
    responses((status = 201, body = InternQuestionOut), (status = 403, body = ErrorBody), (status = 422)))]
pub async fn create_question(
    State(state): State<AppState>,
    _: Require<Trainer>,
    _: Require<FormationManager>,
    ValidJson(p): ValidJson<InternQuestionRequest>,
) -> AppResult<(StatusCode, Json<InternQuestionOut>)> {
    Ok((
        StatusCode::CREATED,
        Json(catalog::create_question(&state, &p.question, &p.answer).await?),
    ))
}

#[utoipa::path(patch, path = "/api/formation/questions/{question_id}", tag = "formation", security(("session" = [])),
    params(("question_id" = i32, Path)), request_body = InternQuestionRequest,
    responses((status = 200, body = InternQuestionOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 422)))]
pub async fn update_question(
    State(state): State<AppState>,
    _: Require<Trainer>,
    _: Require<FormationManager>,
    Path(question_id): Path<i32>,
    ValidJson(p): ValidJson<InternQuestionRequest>,
) -> AppResult<Json<InternQuestionOut>> {
    Ok(Json(
        catalog::update_question(&state, question_id, &p.question, &p.answer).await?,
    ))
}

#[utoipa::path(delete, path = "/api/formation/questions/{question_id}", tag = "formation", security(("session" = [])),
    params(("question_id" = i32, Path)),
    responses((status = 200, body = MessageResponse), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn delete_question(
    State(state): State<AppState>,
    _: Require<Trainer>,
    _: Require<FormationManager>,
    Path(question_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    catalog::delete_question(&state, question_id).await?;
    Ok(Json(MessageResponse::new("Question supprimée.")))
}

// --- Lignes des simulations ---

#[utoipa::path(post, path = "/api/formation/criteria", tag = "formation", security(("session" = [])),
    request_body = SimulationCriterionCreate,
    responses((status = 201, body = SimulationCriterionOut), (status = 403, body = ErrorBody), (status = 422)))]
pub async fn create_criterion(
    State(state): State<AppState>,
    _: Require<Trainer>,
    _: Require<FormationManager>,
    ValidJson(p): ValidJson<SimulationCriterionCreate>,
) -> AppResult<(StatusCode, Json<SimulationCriterionOut>)> {
    Ok((
        StatusCode::CREATED,
        Json(catalog::create_criterion(&state, &p.stage, &p.label).await?),
    ))
}

#[utoipa::path(patch, path = "/api/formation/criteria/{criterion_id}", tag = "formation", security(("session" = [])),
    params(("criterion_id" = i32, Path)), request_body = SimulationCriterionUpdate,
    responses((status = 200, body = SimulationCriterionOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 422)))]
pub async fn update_criterion(
    State(state): State<AppState>,
    _: Require<Trainer>,
    _: Require<FormationManager>,
    Path(criterion_id): Path<i32>,
    ValidJson(p): ValidJson<SimulationCriterionUpdate>,
) -> AppResult<Json<SimulationCriterionOut>> {
    Ok(Json(
        catalog::update_criterion(&state, criterion_id, &p.label).await?,
    ))
}

#[utoipa::path(delete, path = "/api/formation/criteria/{criterion_id}", tag = "formation", security(("session" = [])),
    params(("criterion_id" = i32, Path)),
    responses((status = 200, body = MessageResponse), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody)))]
pub async fn delete_criterion(
    State(state): State<AppState>,
    _: Require<Trainer>,
    _: Require<FormationManager>,
    Path(criterion_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    catalog::delete_criterion(&state, criterion_id).await?;
    Ok(Json(MessageResponse::new("Ligne supprimée.")))
}

#[utoipa::path(put, path = "/api/formation/thresholds", tag = "formation", security(("session" = [])),
    request_body = InternThresholdsUpdate,
    responses((status = 200, body = InternThresholdsOut), (status = 403, body = ErrorBody), (status = 422)))]
pub async fn update_thresholds(
    State(state): State<AppState>,
    _: Require<Trainer>,
    _: Require<FormationManager>,
    ValidJson(p): ValidJson<InternThresholdsUpdate>,
) -> AppResult<Json<InternThresholdsOut>> {
    Ok(Json(catalog::update_thresholds(&state, &p.values()).await?))
}

// --- Fiches ---

#[utoipa::path(patch, path = "/api/formation/{employee_id}", tag = "formation", security(("session" = [])),
    params(("employee_id" = i32, Path)), request_body = InternRecordUpdate,
    responses((status = 200, body = InternRecordOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody), (status = 422)))]
pub async fn update_record(
    State(state): State<AppState>,
    _: Require<Trainer>,
    Path(employee_id): Path<i32>,
    ValidJson(p): ValidJson<InternRecordUpdate>,
) -> AppResult<Json<InternRecordOut>> {
    Ok(Json(
        records::update_record(&state, employee_id, p.into()).await?,
    ))
}

#[utoipa::path(put, path = "/api/formation/{employee_id}/modules/{module_id}", tag = "formation", security(("session" = [])),
    params(("employee_id" = i32, Path), ("module_id" = i32, Path)), request_body = InternLevelRequest,
    responses((status = 200, body = InternRecordOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody), (status = 422)))]
pub async fn set_module_level(
    State(state): State<AppState>,
    _: Require<Trainer>,
    Path((employee_id, module_id)): Path<(i32, i32)>,
    ValidJson(p): ValidJson<InternLevelRequest>,
) -> AppResult<Json<InternRecordOut>> {
    Ok(Json(
        records::set_module_level(&state, employee_id, module_id, p.level).await?,
    ))
}

#[utoipa::path(put, path = "/api/formation/{employee_id}/questions/{question_id}", tag = "formation", security(("session" = [])),
    params(("employee_id" = i32, Path), ("question_id" = i32, Path)), request_body = InternAnswerRequest,
    responses((status = 200, body = InternRecordOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody)))]
pub async fn set_answer(
    State(state): State<AppState>,
    _: Require<Trainer>,
    Path((employee_id, question_id)): Path<(i32, i32)>,
    ValidJson(p): ValidJson<InternAnswerRequest>,
) -> AppResult<Json<InternRecordOut>> {
    Ok(Json(
        records::set_answer(&state, employee_id, question_id, p.correct).await?,
    ))
}

// --- Passages de grade ---

#[utoipa::path(post, path = "/api/formation/{employee_id}/resident", tag = "formation", security(("session" = [])),
    params(("employee_id" = i32, Path)), request_body(content = Option<InternPassageRequest>),
    responses((status = 200, body = InternRecordOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody)))]
pub async fn pass_training_grade(
    State(state): State<AppState>,
    Require(user, ..): Require<Trainer>,
    Path(employee_id): Path<i32>,
    OptionalJson(p): OptionalJson<InternPassageRequest>,
) -> AppResult<Json<InternRecordOut>> {
    let force = p.is_some_and(|p| p.force);
    Ok(Json(
        records::pass_training_grade(&state, employee_id, force, &user).await?,
    ))
}

#[utoipa::path(delete, path = "/api/formation/{employee_id}/resident", tag = "formation", security(("session" = [])),
    params(("employee_id" = i32, Path)),
    responses((status = 200, body = InternRecordOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody)))]
pub async fn cancel_training_grade(
    State(state): State<AppState>,
    _: Require<Trainer>,
    Path(employee_id): Path<i32>,
) -> AppResult<Json<InternRecordOut>> {
    Ok(Json(
        records::cancel_training_grade(&state, employee_id).await?,
    ))
}

#[utoipa::path(post, path = "/api/formation/{employee_id}/complete", tag = "formation", security(("session" = [])),
    params(("employee_id" = i32, Path)), request_body(content = Option<InternPassageRequest>),
    responses((status = 200, body = InternRecordOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody)))]
pub async fn complete_formation(
    State(state): State<AppState>,
    Require(user, ..): Require<Trainer>,
    Path(employee_id): Path<i32>,
    OptionalJson(p): OptionalJson<InternPassageRequest>,
) -> AppResult<Json<InternRecordOut>> {
    let force = p.is_some_and(|p| p.force);
    Ok(Json(
        records::complete_formation(&state, employee_id, force, &user).await?,
    ))
}

#[utoipa::path(delete, path = "/api/formation/{employee_id}/complete", tag = "formation", security(("session" = [])),
    params(("employee_id" = i32, Path)),
    responses((status = 200, body = InternRecordOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody)))]
pub async fn cancel_completion(
    State(state): State<AppState>,
    _: Require<Trainer>,
    Path(employee_id): Path<i32>,
) -> AppResult<Json<InternRecordOut>> {
    Ok(Json(records::cancel_completion(&state, employee_id).await?))
}
