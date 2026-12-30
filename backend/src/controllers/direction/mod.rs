//! Page Direction : grades, radios, fréquences, super-admins.

pub mod requests;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;

use self::requests::{
    DirectionRadioCreateRequest, DirectionRadioUpdateRequest,
    FrequencySettingUpdateRequest, GradeCreateRequest, GradeUpdateRequest,
    SuperAdminUpdateRequest,
};
use crate::errors::{AppError, AppResult, ErrorBody, ValidationIssue};
use crate::extractors::{Path, ValidJson};
use crate::middleware::auth::{Auth, DirectionPage, Require, SuperAdminManager};
use crate::services::direction::{self, GradeChanges};
use crate::services::dispatch_settings::FREQUENCY_KINDS;
use crate::state::AppState;
use crate::views::common::MessageResponse;
use crate::views::direction::{
    DirectionRadioOut, DirectionSuperAdminsOut, FrequencySettingOut, GradeColorsOut,
    GradeOut, PermissionOption,
};

/// Permissions de grade proposées.
#[utoipa::path(get, path = "/api/direction/permissions", tag = "direction", security(("session" = [])),
    responses((status = 200, body = Vec<PermissionOption>), (status = 403, body = ErrorBody)))]
pub async fn list_grade_permissions(
    _: Require<DirectionPage>,
) -> Json<Vec<PermissionOption>> {
    Json(
        direction::permission_catalog()
            .into_iter()
            .map(|(key, label)| PermissionOption {
                key: key.into(),
                label: label.into(),
            })
            .collect(),
    )
}

#[utoipa::path(get, path = "/api/direction/grades", tag = "direction", security(("session" = [])),
    responses((status = 200, body = Vec<GradeOut>), (status = 403, body = ErrorBody)))]
pub async fn list_grades(
    State(state): State<AppState>,
    _: Require<DirectionPage>,
) -> AppResult<Json<Vec<GradeOut>>> {
    Ok(Json(direction::list_grades(&state).await?))
}

/// Couleurs des grades, pour les afficher aux daltoniens (tout compte connecté).
#[utoipa::path(get, path = "/api/grade-colors", tag = "direction", security(("session" = [])),
    responses((status = 200, body = Vec<GradeColorsOut>), (status = 401, body = ErrorBody)))]
pub async fn list_grade_colors(
    State(state): State<AppState>,
    _: Auth,
) -> AppResult<Json<Vec<GradeColorsOut>>> {
    Ok(Json(direction::grade_colors(&state).await?))
}

#[utoipa::path(post, path = "/api/direction/grades", tag = "direction", security(("session" = [])),
    request_body = GradeCreateRequest,
    responses((status = 201, body = GradeOut), (status = 409, body = ErrorBody), (status = 422)))]
pub async fn create_grade(
    State(state): State<AppState>,
    _: Require<DirectionPage>,
    ValidJson(p): ValidJson<GradeCreateRequest>,
) -> AppResult<(StatusCode, Json<GradeOut>)> {
    let changes = GradeChanges {
        name: Some(p.name),
        level: Some(p.level),
        color: Some(p.color),
        color_deuteranopia: Some(p.color_deuteranopia),
        color_tritanopia: Some(p.color_tritanopia),
        color_protanopia: Some(p.color_protanopia),
        permissions: Some(p.permissions),
        is_direction: Some(p.is_direction),
        google_sheets_info_enabled: Some(p.google_sheets_info_enabled),
        is_trial: Some(p.is_trial),
        is_training: Some(p.is_training),
    };
    Ok((StatusCode::CREATED, Json(direction::create_grade(&state, changes).await?)))
}

#[utoipa::path(patch, path = "/api/direction/grades/{grade_id}", tag = "direction", security(("session" = [])),
    params(("grade_id" = i32, Path)), request_body = GradeUpdateRequest,
    responses((status = 200, body = GradeOut), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422)))]
pub async fn update_grade(
    State(state): State<AppState>,
    _: Require<DirectionPage>,
    Path(grade_id): Path<i32>,
    ValidJson(p): ValidJson<GradeUpdateRequest>,
) -> AppResult<Json<GradeOut>> {
    if p.has_null_required() {
        // L'ancienne API laissait la base refuser la valeur vide.
        direction_grade_exists(&state, grade_id).await?;
        return Err(AppError::conflict("Ce grade existe déjà."));
    }
    let permissions = match p.permissions {
        crate::utils::patch::Patch::Missing => None,
        other => Some(other.into_value().unwrap_or_default()),
    };
    let changes = GradeChanges {
        name: p.name.into_value(),
        level: p.level.into_value(),
        color: p.color,
        color_deuteranopia: p.color_deuteranopia.into_option(),
        color_tritanopia: p.color_tritanopia.into_option(),
        color_protanopia: p.color_protanopia.into_option(),
        permissions,
        is_direction: p.is_direction.into_value(),
        google_sheets_info_enabled: p.google_sheets_info_enabled.into_value(),
        is_trial: p.is_trial.into_value(),
        is_training: p.is_training.into_value(),
    };
    Ok(Json(direction::update_grade(&state, grade_id, changes).await?))
}

async fn direction_grade_exists(state: &AppState, grade_id: i32) -> AppResult<()> {
    crate::models::grade::Grade::find(&state.db, grade_id)
        .await?
        .map(|_| ())
        .ok_or_else(|| AppError::not_found("Grade introuvable."))
}

#[utoipa::path(delete, path = "/api/direction/grades/{grade_id}", tag = "direction", security(("session" = [])),
    params(("grade_id" = i32, Path)),
    responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn delete_grade(
    State(state): State<AppState>,
    _: Require<DirectionPage>,
    Path(grade_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    direction::delete_grade(&state, grade_id).await?;
    Ok(Json(MessageResponse::new("Grade supprimé.")))
}

/// Radios : Direction d'abord, puis portées, puis libres.
#[utoipa::path(get, path = "/api/direction/radios", tag = "direction", security(("session" = [])),
    responses((status = 200, body = Vec<DirectionRadioOut>), (status = 403, body = ErrorBody)))]
pub async fn list_radios(
    State(state): State<AppState>,
    _: Require<DirectionPage>,
) -> AppResult<Json<Vec<DirectionRadioOut>>> {
    Ok(Json(direction::list_radios(&state).await?))
}

#[utoipa::path(post, path = "/api/direction/radios", tag = "direction", security(("session" = [])),
    request_body = DirectionRadioCreateRequest,
    responses((status = 201, body = DirectionRadioOut), (status = 409, body = ErrorBody), (status = 422)))]
pub async fn create_radio(
    State(state): State<AppState>,
    _: Require<DirectionPage>,
    ValidJson(p): ValidJson<DirectionRadioCreateRequest>,
) -> AppResult<(StatusCode, Json<DirectionRadioOut>)> {
    Ok((StatusCode::CREATED, Json(direction::create_radio(&state, &p.serial).await?)))
}

#[utoipa::path(patch, path = "/api/direction/radios/{radio_id}", tag = "direction", security(("session" = [])),
    params(("radio_id" = i32, Path)), request_body = DirectionRadioUpdateRequest,
    responses((status = 200, body = DirectionRadioOut), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn update_radio(
    State(state): State<AppState>,
    _: Require<DirectionPage>,
    Path(radio_id): Path<i32>,
    ValidJson(p): ValidJson<DirectionRadioUpdateRequest>,
) -> AppResult<Json<DirectionRadioOut>> {
    Ok(Json(direction::update_radio(&state, radio_id, p.serial).await?))
}

#[utoipa::path(delete, path = "/api/direction/radios/{radio_id}", tag = "direction", security(("session" = [])),
    params(("radio_id" = i32, Path)), responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody)))]
pub async fn delete_radio(
    State(state): State<AppState>,
    _: Require<DirectionPage>,
    Path(radio_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    direction::delete_radio(&state, radio_id).await?;
    Ok(Json(MessageResponse::new("Radio supprimée.")))
}

#[utoipa::path(get, path = "/api/direction/frequencies", tag = "direction", security(("session" = [])),
    responses((status = 200, body = Vec<FrequencySettingOut>), (status = 403, body = ErrorBody)))]
pub async fn list_frequencies(
    State(state): State<AppState>,
    _: Require<DirectionPage>,
) -> AppResult<Json<Vec<FrequencySettingOut>>> {
    Ok(Json(direction::list_frequencies(&state).await?))
}

/// Bornes et fréquence actuelle (`radio` ou `shared`).
#[utoipa::path(put, path = "/api/direction/frequencies/{kind}", tag = "direction", security(("session" = [])),
    params(("kind" = String, Path, description = "`radio` ou `shared`")), request_body = FrequencySettingUpdateRequest,
    responses((status = 200, body = FrequencySettingOut), (status = 422)))]
pub async fn update_frequency(
    State(state): State<AppState>,
    _: Require<DirectionPage>,
    Path(kind): Path<String>,
    ValidJson(p): ValidJson<FrequencySettingUpdateRequest>,
) -> AppResult<Json<FrequencySettingOut>> {
    if !FREQUENCY_KINDS.contains(&kind.as_str()) {
        return Err(AppError::Validation(vec![ValidationIssue::new(
            "literal_error",
            vec!["path".into(), "kind".into()],
            "Input should be 'radio' or 'shared'",
            kind.into(),
        )]));
    }
    Ok(Json(direction::update_frequency(&state, &kind, p.min, p.max, p.current).await?))
}

/// Comptes validés et leur statut super-admin (Direction et super-admins).
#[utoipa::path(get, path = "/api/direction/super-admins", tag = "direction", security(("session" = [])),
    responses((status = 200, body = DirectionSuperAdminsOut), (status = 403, body = ErrorBody)))]
pub async fn list_super_admins(
    State(state): State<AppState>,
    Require(user, ..): Require<SuperAdminManager>,
) -> AppResult<Json<DirectionSuperAdminsOut>> {
    Ok(Json(direction::list_super_admins(&state, &user).await?))
}

/// Donne ou retire le statut super-admin d'un autre compte.
#[utoipa::path(put, path = "/api/direction/super-admins/{user_id}", tag = "direction", security(("session" = [])),
    params(("user_id" = i32, Path)), request_body = SuperAdminUpdateRequest,
    responses((status = 200, body = DirectionSuperAdminsOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn update_super_admin_status(
    State(state): State<AppState>,
    Require(user, ..): Require<SuperAdminManager>,
    Path(user_id): Path<i32>,
    ValidJson(p): ValidJson<SuperAdminUpdateRequest>,
) -> AppResult<Json<DirectionSuperAdminsOut>> {
    Ok(Json(
        direction::update_super_admin(&state, user_id, p.is_super_admin, &user).await?,
    ))
}
