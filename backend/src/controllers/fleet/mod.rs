//! Flotte : lignes de l'encart du Dispatch, véhicules et emplacements (Administration).

pub mod requests;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;

use self::requests::{
    FleetEntryUpdateRequest, FleetRepairRequest, ParkingSpotRequest,
    VehicleCreateRequest, VehicleImportRequest, VehicleUpdateRequest,
};
use crate::errors::{AppResult, ErrorBody};
use crate::extractors::{Path, ValidJson};
use crate::middleware::auth::{Admin, DispatchPage, Require, StockManager, StockPage};
use crate::services::fleet::{self, VehicleData};
use crate::state::AppState;
use crate::views::common::MessageResponse;
use crate::views::dispatch::{
    FleetEntryOut, FleetRepairCompanyOut, FleetRepairOut, ParkingSpotOut,
    VehicleImportResult, VehicleOut,
};

impl From<VehicleCreateRequest> for VehicleData {
    fn from(r: VehicleCreateRequest) -> Self {
        Self {
            name: r.name,
            plate: r.plate,
            model: r.model,
        }
    }
}

/// Nouvelle ligne vide dans la flotte du Dispatch.
#[utoipa::path(post, path = "/api/dispatch/fleet", tag = "fleet", security(("session" = [])),
    responses((status = 201, body = FleetEntryOut), (status = 403, body = ErrorBody)))]
pub async fn create_fleet_entry(
    State(state): State<AppState>,
    _: Require<DispatchPage>,
) -> AppResult<(StatusCode, Json<FleetEntryOut>)> {
    let entry = fleet::create_entry(&state).await?;
    Ok((StatusCode::CREATED, Json(FleetEntryOut::from(&entry))))
}

/// Répa flotte depuis le Dispatch : vide la flotte et note l'entreprise.
#[utoipa::path(post, path = "/api/dispatch/fleet/repair", tag = "fleet", security(("session" = [])),
    request_body = FleetRepairRequest,
    responses((status = 201, body = FleetRepairOut), (status = 400, body = ErrorBody), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn repair_fleet(
    State(state): State<AppState>,
    Require(user, ..): Require<DispatchPage>,
    ValidJson(payload): ValidJson<FleetRepairRequest>,
) -> AppResult<(StatusCode, Json<FleetRepairOut>)> {
    let repair = fleet::repair(&state, payload.company_id, &user).await?;
    Ok((StatusCode::CREATED, Json(FleetRepairOut::from(&repair))))
}

/// Entreprises qui peuvent faire la répa flotte.
#[utoipa::path(get, path = "/api/dispatch/fleet/repair-companies", tag = "fleet", security(("session" = [])),
    responses((status = 200, body = Vec<FleetRepairCompanyOut>), (status = 403, body = ErrorBody)))]
pub async fn list_repair_companies(
    State(state): State<AppState>,
    _: Require<DispatchPage>,
) -> AppResult<Json<Vec<FleetRepairCompanyOut>>> {
    Ok(Json(
        fleet::repair_companies(&state)
            .await?
            .iter()
            .map(|c| FleetRepairCompanyOut {
                id: c.id,
                name: c.name.clone(),
                logo_url: c.logo_url.clone(),
            })
            .collect(),
    ))
}

/// Véhicule, emplacement et note d'une ligne.
#[utoipa::path(patch, path = "/api/dispatch/fleet/{entry_id}", tag = "fleet", security(("session" = [])),
    params(("entry_id" = i32, Path)), request_body = FleetEntryUpdateRequest,
    responses((status = 200, body = FleetEntryOut), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn update_fleet_entry(
    State(state): State<AppState>,
    _: Require<DispatchPage>,
    Path(entry_id): Path<i32>,
    ValidJson(payload): ValidJson<FleetEntryUpdateRequest>,
) -> AppResult<Json<FleetEntryOut>> {
    let entry = fleet::update_entry(
        &state,
        entry_id,
        payload.vehicle_id,
        payload.location,
        payload.note,
    )
    .await?;
    Ok(Json(FleetEntryOut::from(&entry)))
}

#[utoipa::path(delete, path = "/api/dispatch/fleet/{entry_id}", tag = "fleet", security(("session" = [])),
    params(("entry_id" = i32, Path)), responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody)))]
pub async fn delete_fleet_entry(
    State(state): State<AppState>,
    _: Require<DispatchPage>,
    Path(entry_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    fleet::delete_entry(&state, entry_id).await?;
    Ok(Json(MessageResponse::new("Ligne supprimée.")))
}

/// Catalogue des véhicules, par modèle puis plaque.
#[utoipa::path(get, path = "/api/admin/vehicles", tag = "fleet", security(("session" = [])),
    responses((status = 200, body = Vec<VehicleOut>), (status = 403, body = ErrorBody)))]
pub async fn list_vehicles(
    State(state): State<AppState>,
    _: Require<StockPage>,
) -> AppResult<Json<Vec<VehicleOut>>> {
    let vehicles = crate::models::fleet::Vehicle::all_by_model(&state.db).await?;
    Ok(Json(vehicles.iter().map(VehicleOut::from).collect()))
}

/// Remplace le catalogue par la liste importée.
#[utoipa::path(put, path = "/api/admin/vehicles/import", tag = "fleet", security(("session" = [])),
    request_body = VehicleImportRequest,
    responses((status = 200, body = VehicleImportResult), (status = 422)))]
pub async fn import_vehicles(
    State(state): State<AppState>,
    _: Require<StockPage>,
    _: Require<StockManager>,
    ValidJson(payload): ValidJson<VehicleImportRequest>,
) -> AppResult<Json<VehicleImportResult>> {
    let summary = fleet::import_vehicles(
        &state,
        payload.vehicles.into_iter().map(VehicleData::from).collect(),
    )
    .await?;
    Ok(Json(VehicleImportResult {
        created: summary.created,
        updated: summary.updated,
        deleted: summary.deleted,
        vehicles: summary.vehicles.iter().map(VehicleOut::from).collect(),
    }))
}

#[utoipa::path(post, path = "/api/admin/vehicles", tag = "fleet", security(("session" = [])),
    request_body = VehicleCreateRequest,
    responses((status = 201, body = VehicleOut), (status = 409, body = ErrorBody), (status = 422)))]
pub async fn create_vehicle(
    State(state): State<AppState>,
    _: Require<StockPage>,
    _: Require<StockManager>,
    ValidJson(payload): ValidJson<VehicleCreateRequest>,
) -> AppResult<(StatusCode, Json<VehicleOut>)> {
    let vehicle = fleet::create_vehicle(&state, payload.into()).await?;
    Ok((StatusCode::CREATED, Json(VehicleOut::from(&vehicle))))
}

#[utoipa::path(patch, path = "/api/admin/vehicles/{vehicle_id}", tag = "fleet", security(("session" = [])),
    params(("vehicle_id" = i32, Path)), request_body = VehicleUpdateRequest,
    responses((status = 200, body = VehicleOut), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn update_vehicle(
    State(state): State<AppState>,
    _: Require<StockPage>,
    _: Require<StockManager>,
    Path(vehicle_id): Path<i32>,
    ValidJson(payload): ValidJson<VehicleUpdateRequest>,
) -> AppResult<Json<VehicleOut>> {
    let vehicle = fleet::update_vehicle(
        &state,
        vehicle_id,
        payload.name,
        payload.plate,
        payload.model,
    )
    .await?;
    Ok(Json(VehicleOut::from(&vehicle)))
}

#[utoipa::path(delete, path = "/api/admin/vehicles/{vehicle_id}", tag = "fleet", security(("session" = [])),
    params(("vehicle_id" = i32, Path)), responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody)))]
pub async fn delete_vehicle(
    State(state): State<AppState>,
    _: Require<StockPage>,
    _: Require<StockManager>,
    Path(vehicle_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    fleet::delete_vehicle(&state, vehicle_id).await?;
    Ok(Json(MessageResponse::new("Véhicule supprimé.")))
}

#[utoipa::path(get, path = "/api/admin/parking-spots", tag = "fleet", security(("session" = [])),
    responses((status = 200, body = Vec<ParkingSpotOut>)))]
pub async fn list_parking_spots(
    State(state): State<AppState>,
    _: Require<Admin>,
) -> AppResult<Json<Vec<ParkingSpotOut>>> {
    let spots = crate::models::fleet::ParkingSpot::all(&state.db).await?;
    Ok(Json(spots.iter().map(ParkingSpotOut::from).collect()))
}

#[utoipa::path(post, path = "/api/admin/parking-spots", tag = "fleet", security(("session" = [])),
    request_body = ParkingSpotRequest,
    responses((status = 201, body = ParkingSpotOut), (status = 409, body = ErrorBody), (status = 422)))]
pub async fn create_parking_spot(
    State(state): State<AppState>,
    _: Require<Admin>,
    ValidJson(payload): ValidJson<ParkingSpotRequest>,
) -> AppResult<(StatusCode, Json<ParkingSpotOut>)> {
    let spot = fleet::create_spot(&state, &payload.name).await?;
    Ok((StatusCode::CREATED, Json(ParkingSpotOut::from(&spot))))
}

#[utoipa::path(patch, path = "/api/admin/parking-spots/{spot_id}", tag = "fleet", security(("session" = [])),
    params(("spot_id" = i32, Path)), request_body = ParkingSpotRequest,
    responses((status = 200, body = ParkingSpotOut), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn update_parking_spot(
    State(state): State<AppState>,
    _: Require<Admin>,
    Path(spot_id): Path<i32>,
    ValidJson(payload): ValidJson<ParkingSpotRequest>,
) -> AppResult<Json<ParkingSpotOut>> {
    let spot = fleet::rename_spot(&state, spot_id, &payload.name).await?;
    Ok(Json(ParkingSpotOut::from(&spot)))
}

#[utoipa::path(delete, path = "/api/admin/parking-spots/{spot_id}", tag = "fleet", security(("session" = [])),
    params(("spot_id" = i32, Path)), responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody)))]
pub async fn delete_parking_spot(
    State(state): State<AppState>,
    _: Require<Admin>,
    Path(spot_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    fleet::delete_spot(&state, spot_id).await?;
    Ok(Json(MessageResponse::new("Emplacement supprimé.")))
}
