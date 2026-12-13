//! Flotte : lignes de l'encart du Dispatch, catalogue des véhicules et
//! emplacements de stationnement.

use std::collections::{HashMap, HashSet};

use crate::errors::{AppError, AppResult};
use crate::models::dispatch::DispatchState;
use crate::models::fleet::{FleetEntry, FleetRepair, ParkingSpot, Vehicle};
use crate::models::stock::StockCompany;
use crate::services::access::CurrentUser;
use crate::services::dispatch::push_snapshot;
use crate::services::stock::user_name;
use crate::state::AppState;
use crate::utils::patch::Patch;

/// Véhicule importé ou créé.
#[derive(Clone, Debug)]
pub struct VehicleData {
    pub name: String,
    pub plate: Option<String>,
    pub model: Option<String>,
}

pub struct ImportSummary {
    pub created: i32,
    pub updated: i32,
    pub deleted: i32,
    pub vehicles: Vec<Vehicle>,
}

fn entry_not_found() -> AppError {
    AppError::not_found("Ligne de flotte introuvable.")
}

pub async fn create_entry(state: &AppState) -> AppResult<FleetEntry> {
    let entry = FleetEntry::append(&state.db).await?;
    push_snapshot(state).await;
    Ok(entry)
}

pub async fn update_entry(
    state: &AppState,
    entry_id: i32,
    vehicle_id: Patch<i32>,
    location: Patch<String>,
    note: Patch<String>,
) -> AppResult<FleetEntry> {
    let mut entry =
        FleetEntry::find(&state.db, entry_id).await?.ok_or_else(entry_not_found)?;
    if let Some(id) = vehicle_id.value() {
        if Vehicle::find(&state.db, *id).await?.is_none() {
            return Err(AppError::not_found("Véhicule introuvable."));
        }
        if FleetEntry::vehicle_used_elsewhere(&state.db, *id, entry_id).await? {
            return Err(AppError::conflict("Ce véhicule figure déjà dans la flotte."));
        }
    }
    if let Some(value) = vehicle_id.into_option() {
        entry.vehicle_id = value;
    }
    if let Some(value) = location.into_option() {
        entry.location = value.unwrap_or_default();
    }
    if let Some(value) = note.into_option() {
        entry.note = value.unwrap_or_default();
    }
    let entry = entry.save(&state.db).await?;
    push_snapshot(state).await;
    Ok(entry)
}

pub async fn delete_entry(state: &AppState, entry_id: i32) -> AppResult<()> {
    FleetEntry::find(&state.db, entry_id).await?.ok_or_else(entry_not_found)?;
    FleetEntry::delete(&state.db, entry_id).await?;
    push_snapshot(state).await;
    Ok(())
}

/// Répa flotte par une entreprise : vide la flotte du Dispatch, note l'heure
/// et l'entreprise, et l'ajoute à l'historique.
pub async fn repair(
    state: &AppState,
    company_id: i32,
    user: &CurrentUser,
) -> AppResult<FleetRepair> {
    let company = StockCompany::find(&state.db, company_id)
        .await?
        .ok_or_else(|| AppError::not_found("Entreprise introuvable."))?;
    if !company.fleet_repair {
        return Err(AppError::bad_request(
            "Cette entreprise ne fait pas la répa flotte.",
        ));
    }
    let by = user_name(state, user).await?;
    let mut tx = state.db.begin().await?;
    let removed = FleetEntry::delete_all(&mut *tx).await?;
    DispatchState::mark_fleet_repaired(&mut tx, &company.name).await?;
    let repair = FleetRepair::insert(
        &mut *tx,
        company.id,
        &company.name,
        &by,
        i32::try_from(removed).unwrap_or(i32::MAX),
    )
    .await?;
    tx.commit().await?;
    push_snapshot(state).await;
    Ok(repair)
}

/// Supprime une répa de l'historique ; la pastille du Dispatch reprend la
/// précédente.
pub async fn delete_repair(state: &AppState, id: i32) -> AppResult<()> {
    let mut tx = state.db.begin().await?;
    if !FleetRepair::delete(&mut *tx, id).await? {
        return Err(AppError::not_found("Répa introuvable."));
    }
    DispatchState::sync_fleet_repaired(&mut tx).await?;
    tx.commit().await?;
    push_snapshot(state).await;
    Ok(())
}

/// Entreprises proposées pour la répa flotte.
pub async fn repair_companies(state: &AppState) -> AppResult<Vec<StockCompany>> {
    Ok(StockCompany::fleet_repairers(&state.db).await?)
}

async fn ensure_plate_available(
    state: &AppState,
    plate: Option<&str>,
    vehicle_id: Option<i32>,
) -> AppResult<()> {
    match plate {
        Some(plate) if !plate.is_empty() => {
            if Vehicle::plate_taken(&state.db, plate, vehicle_id).await? {
                return Err(AppError::conflict("Un véhicule porte déjà cette plaque."));
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Remplace le catalogue par la liste importée.
pub async fn import_vehicles(
    state: &AppState,
    items: Vec<VehicleData>,
) -> AppResult<ImportSummary> {
    let mut seen = HashSet::new();
    for item in &items {
        if let Some(plate) = &item.plate
            && !seen.insert(plate.clone())
        {
            return Err(AppError::unprocessable(format!(
                "La plaque {plate} apparaît plusieurs fois dans le fichier."
            )));
        }
    }
    let mut tx = state.db.begin().await?;
    let existing = Vehicle::all_by_model(&mut *tx).await?;
    let by_plate: HashMap<String, &Vehicle> = existing
        .iter()
        .filter_map(|v| {
            v.plate.as_ref().filter(|p| !p.is_empty()).map(|p| (p.to_uppercase(), v))
        })
        .collect();
    let mut without_plate: HashMap<&str, Vec<&Vehicle>> = HashMap::new();
    for vehicle in &existing {
        if vehicle.plate.as_deref().is_none_or(str::is_empty) {
            without_plate.entry(vehicle.name.as_str()).or_default().push(vehicle);
        }
    }
    let mut kept = HashSet::new();
    let (mut created, mut updated) = (0, 0);
    for item in &items {
        let found = match &item.plate {
            Some(plate) => by_plate.get(plate).copied(),
            None => without_plate
                .get_mut(item.name.as_str())
                .and_then(|list| (!list.is_empty()).then(|| list.remove(0))),
        };
        let Some(vehicle) = found else {
            Vehicle::insert(
                &mut *tx,
                &item.name,
                item.plate.as_deref(),
                item.model.as_deref(),
            )
            .await?;
            created += 1;
            continue;
        };
        kept.insert(vehicle.id);
        if (vehicle.name.as_str(), vehicle.plate.as_deref(), vehicle.model.as_deref())
            != (item.name.as_str(), item.plate.as_deref(), item.model.as_deref())
        {
            Vehicle {
                id: vehicle.id,
                name: item.name.clone(),
                plate: item.plate.clone(),
                model: item.model.clone(),
            }
            .save(&mut *tx)
            .await?;
            updated += 1;
        }
    }
    let removed: Vec<i32> =
        existing.iter().filter(|v| !kept.contains(&v.id)).map(|v| v.id).collect();
    if !removed.is_empty() {
        FleetEntry::clear_vehicles(&mut *tx, &removed).await?;
        Vehicle::delete_many(&mut *tx, &removed).await?;
    }
    tx.commit().await?;
    push_snapshot(state).await;
    Ok(ImportSummary {
        created,
        updated,
        deleted: removed.len() as i32,
        vehicles: Vehicle::all_by_model(&state.db).await?,
    })
}

pub async fn create_vehicle(state: &AppState, data: VehicleData) -> AppResult<Vehicle> {
    ensure_plate_available(state, data.plate.as_deref(), None).await?;
    let vehicle = Vehicle::insert(
        &state.db,
        &data.name,
        data.plate.as_deref(),
        data.model.as_deref(),
    )
    .await?;
    push_snapshot(state).await;
    Ok(vehicle)
}

pub async fn update_vehicle(
    state: &AppState,
    vehicle_id: i32,
    name: Patch<String>,
    plate: Patch<String>,
    model: Patch<String>,
) -> AppResult<Vehicle> {
    let mut vehicle = Vehicle::find(&state.db, vehicle_id)
        .await?
        .ok_or_else(|| AppError::not_found("Véhicule introuvable."))?;
    if plate.is_set() {
        ensure_plate_available(
            state,
            plate.value().map(String::as_str),
            Some(vehicle.id),
        )
        .await?;
    }
    if let Some(name) = name.into_value() {
        vehicle.name = name;
    }
    if let Some(plate) = plate.into_option() {
        vehicle.plate = plate;
    }
    if let Some(model) = model.into_option() {
        vehicle.model = model;
    }
    let vehicle = vehicle.save(&state.db).await?;
    push_snapshot(state).await;
    Ok(vehicle)
}

pub async fn delete_vehicle(state: &AppState, vehicle_id: i32) -> AppResult<()> {
    Vehicle::find(&state.db, vehicle_id)
        .await?
        .ok_or_else(|| AppError::not_found("Véhicule introuvable."))?;
    let mut tx = state.db.begin().await?;
    FleetEntry::clear_vehicles(&mut *tx, &[vehicle_id]).await?;
    Vehicle::delete_many(&mut *tx, &[vehicle_id]).await?;
    tx.commit().await?;
    push_snapshot(state).await;
    Ok(())
}

async fn ensure_spot_name_available(
    state: &AppState,
    name: &str,
    spot_id: Option<i32>,
) -> AppResult<()> {
    if ParkingSpot::name_taken(&state.db, name, spot_id).await? {
        return Err(AppError::conflict("Cet emplacement existe déjà."));
    }
    Ok(())
}

pub async fn create_spot(state: &AppState, name: &str) -> AppResult<ParkingSpot> {
    ensure_spot_name_available(state, name, None).await?;
    let spot = ParkingSpot::insert(&state.db, name).await?;
    push_snapshot(state).await;
    Ok(spot)
}

fn spot_not_found() -> AppError {
    AppError::not_found("Emplacement introuvable.")
}

pub async fn rename_spot(
    state: &AppState,
    spot_id: i32,
    name: &str,
) -> AppResult<ParkingSpot> {
    ParkingSpot::find(&state.db, spot_id).await?.ok_or_else(spot_not_found)?;
    ensure_spot_name_available(state, name, Some(spot_id)).await?;
    let spot = ParkingSpot::rename(&state.db, spot_id, name).await?;
    push_snapshot(state).await;
    Ok(spot)
}

pub async fn delete_spot(state: &AppState, spot_id: i32) -> AppResult<()> {
    ParkingSpot::find(&state.db, spot_id).await?.ok_or_else(spot_not_found)?;
    ParkingSpot::delete(&state.db, spot_id).await?;
    push_snapshot(state).await;
    Ok(())
}
