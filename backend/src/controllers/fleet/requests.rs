//! Corps de requête de la flotte.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::utils::checks::{Checks, Input};
use crate::utils::patch::Patch;

/// Répa flotte : entreprise qui la fait.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct FleetRepairRequest {
    pub company_id: i32,
}

impl Input for FleetRepairRequest {}

/// Texte obligatoire : espaces retirés, vide refusé.
pub fn clean_required(
    checks: &mut Checks,
    path: &[&str],
    value: &mut String,
    label: &str,
) {
    let trimmed = value.trim().to_owned();
    if trimmed.is_empty() {
        checks.error(path, &format!("{label} est obligatoire."), value.as_str());
    }
    *value = trimmed;
}

/// Plaque en majuscules, vide = aucune.
pub fn clean_plate(value: Option<String>) -> Option<String> {
    value.map(|v| v.trim().to_uppercase()).filter(|v| !v.is_empty())
}

pub fn clean_optional(value: Option<String>) -> Option<String> {
    value.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}

#[derive(Clone, Debug, Deserialize, Serialize, ToSchema)]
pub struct VehicleCreateRequest {
    pub name: String,
    #[serde(default)]
    pub plate: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
}

impl VehicleCreateRequest {
    fn check(&mut self, checks: &mut Checks, prefix: &[&str]) {
        let path = |field: &'static str| -> Vec<&str> {
            prefix.iter().copied().chain([field]).collect()
        };
        if checks.length(&path("name"), &self.name, 1, 64) {
            clean_required(checks, &path("name"), &mut self.name, "Le nom du véhicule");
        }
        if let Some(plate) = &self.plate
            && checks.max_len(&path("plate"), plate, 16)
        {
            self.plate = clean_plate(self.plate.take());
        }
        if let Some(model) = &self.model
            && checks.max_len(&path("model"), model, 64)
        {
            self.model = clean_optional(self.model.take());
        }
    }
}

impl Input for VehicleCreateRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        self.check(checks, &[]);
    }
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct VehicleUpdateRequest {
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub name: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub plate: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub model: Patch<String>,
}

impl Input for VehicleUpdateRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        if let Patch::Value(name) = &mut self.name
            && checks.length(&["name"], name, 1, 64)
        {
            clean_required(checks, &["name"], name, "Le nom du véhicule");
        }
        if let Patch::Value(plate) = &self.plate
            && checks.max_len(&["plate"], plate, 16)
        {
            self.plate = match clean_plate(Some(plate.clone())) {
                Some(plate) => Patch::Value(plate),
                None => Patch::Null,
            };
        }
        if let Patch::Value(model) = &self.model
            && checks.max_len(&["model"], model, 64)
        {
            self.model = match clean_optional(Some(model.clone())) {
                Some(model) => Patch::Value(model),
                None => Patch::Null,
            };
        }
    }
}

/// Liste complète du garage : le catalogue devient exactement cette liste.
#[derive(Debug, Deserialize, ToSchema)]
pub struct VehicleImportRequest {
    pub vehicles: Vec<VehicleCreateRequest>,
}

impl Input for VehicleImportRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        if !checks.max_items(&["vehicles"], &self.vehicles, 500) {
            return;
        }
        for (index, vehicle) in self.vehicles.iter_mut().enumerate() {
            let index = index.to_string();
            vehicle.check(checks, &["vehicles", index.as_str()]);
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ParkingSpotRequest {
    pub name: String,
}

impl Input for ParkingSpotRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        if checks.length(&["name"], &self.name, 1, 64) {
            clean_required(checks, &["name"], &mut self.name, "Le nom de l’emplacement");
        }
    }
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct FleetEntryUpdateRequest {
    #[serde(default)]
    #[schema(value_type = Option<i32>)]
    pub vehicle_id: Patch<i32>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub location: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub note: Patch<String>,
}

impl Input for FleetEntryUpdateRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        if let Patch::Value(location) = &mut self.location
            && checks.max_len(&["location"], location, 64)
        {
            *location = location.trim().to_owned();
        }
        if let Patch::Value(note) = &mut self.note
            && checks.max_len(&["note"], note, 500)
        {
            *note = note.trim().to_owned();
        }
    }
}
