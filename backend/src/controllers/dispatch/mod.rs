//! Dispatch : snapshot, prise de note, Tempête, cases, affectations, radios, état.

pub mod requests;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde_json::Value;

use self::requests::{
    AssignRequest, DispatchNoteUpdateRequest, DispatchResetRequest, RadioUpdateRequest,
    SlotCreateRequest, SlotUpdateRequest, StateUpdateRequest,
};
use crate::errors::{AppError, AppResult, ErrorBody};
use crate::extractors::{Path, ValidJson};
use crate::middleware::auth::{
    DispatchPage, ManageAssignments, ManageNote, ManageRadios, ManageSlots, ManageState,
    Require,
};
use crate::services::access::grade_permissions::{
    MANAGE_ASSIGNMENTS, MANAGE_SLOTS, user_has_grade_permission,
};
use crate::services::{dispatch, dispatch_board};
use crate::state::AppState;
use crate::views::common::MessageResponse;
use crate::views::dispatch::{DispatchSnapshot, RadioOut, SlotOut, StateOut};

/// État complet du Dispatch (depuis le cache s'il est à jour).
#[utoipa::path(get, path = "/api/dispatch/snapshot", tag = "dispatch", security(("session" = [])),
    responses((status = 200, body = DispatchSnapshot), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)))]
pub async fn get_snapshot(
    State(state): State<AppState>,
    _: Require<DispatchPage>,
) -> AppResult<Json<Value>> {
    Ok(Json(dispatch::current_snapshot(&state).await?))
}

/// Prise de note centrale.
#[utoipa::path(put, path = "/api/dispatch/note", tag = "dispatch", security(("session" = [])),
    request_body = DispatchNoteUpdateRequest,
    responses((status = 200, body = DispatchSnapshot), (status = 403, body = ErrorBody), (status = 422)))]
pub async fn update_note(
    State(state): State<AppState>,
    _: Require<ManageNote>,
    _: Require<DispatchPage>,
    ValidJson(payload): ValidJson<DispatchNoteUpdateRequest>,
) -> AppResult<Json<Value>> {
    Ok(Json(dispatch_board::update_note(&state, &payload.content).await?))
}

/// Tempête : retire les affectations, éteint les radios, ferme l'hôpital et,
/// sur demande, supprime les interventions.
#[utoipa::path(post, path = "/api/dispatch/assignments/reset", tag = "dispatch", security(("session" = [])),
    request_body = DispatchResetRequest,
    responses((status = 200, body = DispatchSnapshot), (status = 403, body = ErrorBody), (status = 422)))]
pub async fn reset_assignments(
    State(state): State<AppState>,
    Require(user, ..): Require<DispatchPage>,
    ValidJson(payload): ValidJson<DispatchResetRequest>,
) -> AppResult<Json<Value>> {
    if !user_has_grade_permission(&state.db, &user, MANAGE_ASSIGNMENTS).await? {
        return Err(AppError::forbidden(
            "Votre grade ne vous autorise pas à gérer les affectations.",
        ));
    }
    if payload.delete_interventions
        && !user_has_grade_permission(&state.db, &user, MANAGE_SLOTS).await?
    {
        return Err(AppError::forbidden(
            "Votre grade ne vous autorise pas à supprimer les interventions.",
        ));
    }
    let by = crate::services::stock::user_name(&state, &user).await?;
    Ok(Json(
        dispatch::reset_dispatch(&state, payload.delete_interventions, Some(&by)).await?,
    ))
}

/// Nouvelle intervention ou consultation.
#[utoipa::path(post, path = "/api/dispatch/slots", tag = "dispatch", security(("session" = [])),
    request_body = SlotCreateRequest,
    responses((status = 201, body = SlotOut), (status = 403, body = ErrorBody), (status = 422)))]
pub async fn create_slot(
    State(state): State<AppState>,
    Require(user, ..): Require<ManageSlots>,
    _: Require<DispatchPage>,
    ValidJson(payload): ValidJson<SlotCreateRequest>,
) -> AppResult<(StatusCode, Json<SlotOut>)> {
    let slot = dispatch_board::create_slot(&state, &payload.kind, &user).await?;
    Ok((StatusCode::CREATED, Json(SlotOut::from(&slot))))
}

/// Modifie une case (titre, statut, ZIP, salle, lieu, type).
#[utoipa::path(patch, path = "/api/dispatch/slots/{slot_id}", tag = "dispatch", security(("session" = [])),
    params(("slot_id" = i32, Path)), request_body = SlotUpdateRequest,
    responses((status = 200, body = SlotOut), (status = 404, body = ErrorBody), (status = 422)))]
pub async fn update_slot(
    State(state): State<AppState>,
    Require(user, ..): Require<ManageSlots>,
    _: Require<DispatchPage>,
    Path(slot_id): Path<i32>,
    ValidJson(payload): ValidJson<SlotUpdateRequest>,
) -> AppResult<Json<SlotOut>> {
    let slot =
        dispatch_board::update_slot(&state, slot_id, payload.into(), &user).await?;
    Ok(Json(SlotOut::from(&slot)))
}

/// Supprime une intervention (les cases fixes ne se suppriment pas).
#[utoipa::path(delete, path = "/api/dispatch/slots/{slot_id}", tag = "dispatch", security(("session" = [])),
    params(("slot_id" = i32, Path)),
    responses((status = 200, body = MessageResponse), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn delete_slot(
    State(state): State<AppState>,
    Require(user, ..): Require<ManageSlots>,
    _: Require<DispatchPage>,
    Path(slot_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    dispatch_board::delete_slot(&state, slot_id, &user).await?;
    Ok(Json(MessageResponse::new("Supprimé")))
}

/// Affecte un employé à une case (il quitte sa case précédente).
#[utoipa::path(post, path = "/api/dispatch/slots/{slot_id}/assign", tag = "dispatch", security(("session" = [])),
    params(("slot_id" = i32, Path)), request_body = AssignRequest,
    responses((status = 200, body = SlotOut), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn assign_user(
    State(state): State<AppState>,
    Require(user, ..): Require<ManageAssignments>,
    _: Require<DispatchPage>,
    Path(slot_id): Path<i32>,
    ValidJson(payload): ValidJson<AssignRequest>,
) -> AppResult<Json<SlotOut>> {
    let slot =
        dispatch_board::assign(&state, slot_id, payload.employee_id, &user).await?;
    Ok(Json(SlotOut::from(&slot)))
}

/// Retire un employé d'une case (sa radio s'éteint).
#[utoipa::path(delete, path = "/api/dispatch/slots/{slot_id}/assign/{employee_id}", tag = "dispatch",
    security(("session" = [])), params(("slot_id" = i32, Path), ("employee_id" = i32, Path)),
    responses((status = 200, body = SlotOut), (status = 404, body = ErrorBody)))]
pub async fn unassign_user(
    State(state): State<AppState>,
    Require(user, ..): Require<ManageAssignments>,
    _: Require<DispatchPage>,
    Path((slot_id, employee_id)): Path<(i32, i32)>,
) -> AppResult<Json<SlotOut>> {
    let slot = dispatch_board::unassign(&state, slot_id, employee_id, &user).await?;
    Ok(Json(SlotOut::from(&slot)))
}

/// Porteur et état d'une radio.
#[utoipa::path(patch, path = "/api/dispatch/radios/{radio_id}", tag = "dispatch", security(("session" = [])),
    params(("radio_id" = i32, Path)), request_body = RadioUpdateRequest,
    responses((status = 200, body = RadioOut), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422)))]
pub async fn update_radio(
    State(state): State<AppState>,
    _: Require<ManageRadios>,
    _: Require<DispatchPage>,
    Path(radio_id): Path<i32>,
    ValidJson(payload): ValidJson<RadioUpdateRequest>,
) -> AppResult<Json<RadioOut>> {
    let radio = dispatch_board::update_radio(&state, radio_id, payload.into()).await?;
    Ok(Json(RadioOut::masked(&radio)))
}

/// Statut de l'hôpital et codes radio.
#[utoipa::path(patch, path = "/api/dispatch/state", tag = "dispatch", security(("session" = [])),
    request_body = StateUpdateRequest,
    responses((status = 200, body = StateOut), (status = 403, body = ErrorBody), (status = 422)))]
pub async fn update_state(
    State(state): State<AppState>,
    Require(user, ..): Require<ManageState>,
    _: Require<DispatchPage>,
    ValidJson(payload): ValidJson<StateUpdateRequest>,
) -> AppResult<Json<StateOut>> {
    let current = dispatch_board::update_state(
        &state,
        payload.hospital_status,
        payload.radio_codes,
        &user,
    )
    .await?;
    Ok(Json(StateOut::from(&current)))
}
