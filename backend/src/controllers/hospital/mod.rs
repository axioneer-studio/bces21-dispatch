//! Chambres et lits de l'hôpital (page Hôpital).

pub mod autopsy;
pub mod morgue;
pub mod requests;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;

use self::requests::{
    HospitalBedFlagsRequest, HospitalBedReasonColorRequest, HospitalBedReasonRequest,
    HospitalBedRenameRequest, HospitalPatientRequest, HospitalRoomRequest,
};
use crate::errors::{AppError, AppResult, ErrorBody};
use crate::extractors::{Path, ValidJson};
use crate::middleware::auth::{Auth, HospitalManager, HospitalPage, Require};
use crate::models::hospital::{HospitalBedReason, RoomWithBeds};
use crate::services::access::CurrentUser;
use crate::services::access::app_permissions::{ADMIT_PATIENTS, user_has_app_permission};
use crate::services::access::hospital::user_can_manage_hospital;
use crate::services::hospital_rooms::{self, PatientData, PlaceSettings};
use crate::state::AppState;
use crate::views::common::MessageResponse;
use crate::views::hospital::{
    HospitalBedOut, HospitalBedReasonOut, HospitalRoomOut, HospitalRoomsOut,
};

/// Patient d'un lit : un spectateur a besoin de « Prendre en charge les blessés ».
pub fn ensure_can_admit(user: &CurrentUser) -> AppResult<()> {
    if user.is_spectator() && !user_has_app_permission(user, ADMIT_PATIENTS) {
        return Err(AppError::forbidden(
            "Compte spectateur : consultation seule.",
        ));
    }
    Ok(())
}

#[utoipa::path(get, path = "/api/hospital/rooms", tag = "hospital", security(("session" = [])),
    responses((status = 200, body = HospitalRoomsOut), (status = 403, body = ErrorBody)))]
pub async fn get_rooms(
    State(state): State<AppState>,
    Require(user, ..): Require<HospitalPage>,
) -> AppResult<Json<HospitalRoomsOut>> {
    let rooms = RoomWithBeds::all(&state.db).await?;
    let reasons = HospitalBedReason::all(&state.db).await?;
    Ok(Json(HospitalRoomsOut {
        rooms: rooms.iter().map(HospitalRoomOut::from).collect(),
        reasons: reasons.iter().map(HospitalBedReasonOut::from).collect(),
        can_manage: user_can_manage_hospital(&state.db, &user).await?,
    }))
}

#[utoipa::path(post, path = "/api/hospital/rooms", tag = "hospital", security(("session" = [])),
    request_body = HospitalRoomRequest, responses((status = 201, body = HospitalRoomOut), (status = 409, body = ErrorBody), (status = 422)))]
pub async fn create_room(
    State(state): State<AppState>,
    _: Require<HospitalPage>,
    _: Require<HospitalManager>,
    ValidJson(p): ValidJson<HospitalRoomRequest>,
) -> AppResult<(StatusCode, Json<HospitalRoomOut>)> {
    let settings = PlaceSettings {
        name: p.name,
        is_place: p.is_place,
        is_consultation: p.is_consultation,
        color: p.color,
    };
    let room = hospital_rooms::create_room(&state, settings).await?;
    Ok((StatusCode::CREATED, Json(HospitalRoomOut::from(&room))))
}

/// Renomme la chambre et règle ses cases de lieu.
#[utoipa::path(patch, path = "/api/hospital/rooms/{room_id}", tag = "hospital", security(("session" = [])),
    params(("room_id" = i32, Path)), request_body = HospitalRoomRequest,
    responses((status = 200, body = HospitalRoomOut), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn rename_room(
    State(state): State<AppState>,
    _: Require<HospitalPage>,
    _: Require<HospitalManager>,
    Path(room_id): Path<i32>,
    ValidJson(p): ValidJson<HospitalRoomRequest>,
) -> AppResult<Json<HospitalRoomOut>> {
    let settings = PlaceSettings {
        name: p.name,
        is_place: p.is_place,
        is_consultation: p.is_consultation,
        color: p.color,
    };
    let room = hospital_rooms::update_room(&state, room_id, settings).await?;
    Ok(Json(HospitalRoomOut::from(&room)))
}

#[utoipa::path(delete, path = "/api/hospital/rooms/{room_id}", tag = "hospital", security(("session" = [])),
    params(("room_id" = i32, Path)),
    responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn delete_room(
    State(state): State<AppState>,
    _: Require<HospitalPage>,
    _: Require<HospitalManager>,
    Path(room_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    hospital_rooms::delete_room(&state, room_id).await?;
    Ok(Json(MessageResponse::new("Chambre supprimée.")))
}

#[utoipa::path(post, path = "/api/hospital/rooms/{room_id}/beds", tag = "hospital", security(("session" = [])),
    params(("room_id" = i32, Path)), responses((status = 201, body = HospitalBedOut), (status = 404, body = ErrorBody)))]
pub async fn create_bed(
    State(state): State<AppState>,
    _: Require<HospitalPage>,
    _: Require<HospitalManager>,
    Path(room_id): Path<i32>,
) -> AppResult<(StatusCode, Json<HospitalBedOut>)> {
    let bed = hospital_rooms::create_bed(&state, room_id).await?;
    Ok((StatusCode::CREATED, Json(HospitalBedOut::from(&bed))))
}

#[utoipa::path(patch, path = "/api/hospital/beds/{bed_id}", tag = "hospital", security(("session" = [])),
    params(("bed_id" = i32, Path)), request_body = HospitalBedRenameRequest,
    responses((status = 200, body = HospitalBedOut), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn rename_bed(
    State(state): State<AppState>,
    _: Require<HospitalPage>,
    _: Require<HospitalManager>,
    Path(bed_id): Path<i32>,
    ValidJson(p): ValidJson<HospitalBedRenameRequest>,
) -> AppResult<Json<HospitalBedOut>> {
    let settings = PlaceSettings {
        name: p.label,
        is_place: p.is_place,
        is_consultation: p.is_consultation,
        color: p.color,
    };
    let bed = hospital_rooms::update_bed(&state, bed_id, settings).await?;
    Ok(Json(HospitalBedOut::from(&bed)))
}

#[utoipa::path(delete, path = "/api/hospital/beds/{bed_id}", tag = "hospital", security(("session" = [])),
    params(("bed_id" = i32, Path)),
    responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn delete_bed(
    State(state): State<AppState>,
    _: Require<HospitalPage>,
    _: Require<HospitalManager>,
    Path(bed_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    hospital_rooms::delete_bed(&state, bed_id).await?;
    Ok(Json(MessageResponse::new("Lit supprimé.")))
}

/// Affecte un patient au lit, ou met à jour sa fiche.
#[utoipa::path(put, path = "/api/hospital/beds/{bed_id}/patient", tag = "hospital", security(("session" = [])),
    params(("bed_id" = i32, Path)), request_body = HospitalPatientRequest,
    responses((status = 200, body = HospitalBedOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 422)))]
pub async fn set_patient(
    State(state): State<AppState>,
    _: Require<HospitalPage>,
    Auth(user): Auth,
    Path(bed_id): Path<i32>,
    ValidJson(p): ValidJson<HospitalPatientRequest>,
) -> AppResult<Json<HospitalBedOut>> {
    ensure_can_admit(&user)?;
    let data = PatientData {
        patient_name: p.patient_name,
        assigned_by: p.assigned_by,
        accident: p.accident,
        arrival_date: p.arrival_date.0,
        police_status: p.police_status,
        reason: p.reason,
    };
    let bed = hospital_rooms::set_patient(&state, bed_id, data, &user).await?;
    Ok(Json(HospitalBedOut::from(&bed)))
}

/// Soins et forces de l'ordre.
#[utoipa::path(patch, path = "/api/hospital/beds/{bed_id}/flags", tag = "hospital", security(("session" = [])),
    params(("bed_id" = i32, Path)), request_body = HospitalBedFlagsRequest,
    responses((status = 200, body = HospitalBedOut), (status = 409, body = ErrorBody), (status = 422)))]
pub async fn set_bed_flags(
    State(state): State<AppState>,
    _: Require<HospitalPage>,
    Auth(user): Auth,
    Path(bed_id): Path<i32>,
    ValidJson(p): ValidJson<HospitalBedFlagsRequest>,
) -> AppResult<Json<HospitalBedOut>> {
    ensure_can_admit(&user)?;
    let bed = hospital_rooms::set_flags(
        &state,
        bed_id,
        p.care_done.into_value(),
        p.police_status.into_value(),
    )
    .await?;
    Ok(Json(HospitalBedOut::from(&bed)))
}

/// Libère le lit.
#[utoipa::path(delete, path = "/api/hospital/beds/{bed_id}/patient", tag = "hospital", security(("session" = [])),
    params(("bed_id" = i32, Path)), responses((status = 200, body = HospitalBedOut), (status = 404, body = ErrorBody)))]
pub async fn release_bed(
    State(state): State<AppState>,
    _: Require<HospitalPage>,
    Auth(user): Auth,
    Path(bed_id): Path<i32>,
) -> AppResult<Json<HospitalBedOut>> {
    ensure_can_admit(&user)?;
    let bed = hospital_rooms::release_bed(&state, bed_id).await?;
    Ok(Json(HospitalBedOut::from(&bed)))
}

#[utoipa::path(post, path = "/api/hospital/bed-reasons", tag = "hospital", security(("session" = [])),
    request_body = HospitalBedReasonRequest,
    responses((status = 201, body = HospitalBedReasonOut), (status = 409, body = ErrorBody), (status = 422)))]
pub async fn create_reason(
    State(state): State<AppState>,
    _: Require<HospitalPage>,
    _: Require<HospitalManager>,
    ValidJson(p): ValidJson<HospitalBedReasonRequest>,
) -> AppResult<(StatusCode, Json<HospitalBedReasonOut>)> {
    let reason = hospital_rooms::create_reason(&state, &p.name).await?;
    Ok((
        StatusCode::CREATED,
        Json(HospitalBedReasonOut::from(&reason)),
    ))
}

/// Supprime une raison (comme l'ancienne API : la page Hôpital suffit).
#[utoipa::path(delete, path = "/api/hospital/bed-reasons/{reason_id}", tag = "hospital", security(("session" = [])),
    params(("reason_id" = i32, Path)), responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody)))]
pub async fn delete_reason(
    State(state): State<AppState>,
    _: Require<HospitalPage>,
    Path(reason_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    hospital_rooms::delete_reason(&state, reason_id).await?;
    Ok(Json(MessageResponse::new("Raison supprimée.")))
}

#[utoipa::path(patch, path = "/api/hospital/bed-reasons/{reason_id}", tag = "hospital", security(("session" = [])),
    params(("reason_id" = i32, Path)), request_body = HospitalBedReasonColorRequest,
    responses((status = 200, body = HospitalBedReasonOut), (status = 404, body = ErrorBody)))]
pub async fn update_reason_color(
    State(state): State<AppState>,
    _: Require<HospitalPage>,
    _: Require<HospitalManager>,
    Path(reason_id): Path<i32>,
    ValidJson(p): ValidJson<HospitalBedReasonColorRequest>,
) -> AppResult<Json<HospitalBedReasonOut>> {
    let reason = hospital_rooms::set_reason_color(&state, reason_id, p.color).await?;
    Ok(Json(HospitalBedReasonOut::from(&reason)))
}
