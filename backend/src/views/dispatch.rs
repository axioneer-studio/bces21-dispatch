//! Vues du Dispatch : snapshot diffusé en temps réel et éléments qui le composent.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::Serialize;
use utoipa::ToSchema;

use crate::models::dispatch::{
    DispatchAssignment, DispatchRadio, DispatchState, SlotWithAssignments, mask_serial,
};
use crate::models::dispatch_link::DispatchLink;
use crate::models::fleet::{FleetEntry, FleetRepair, ParkingSpot, Vehicle};
use crate::models::intervention_status::InterventionStatus;
use crate::utils::time;

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct AssignmentOut {
    pub id: i32,
    pub slot_id: i32,
    pub employee_id: i32,
    pub order: i32,
    #[serde(serialize_with = "time::utc")]
    pub created_at: DateTime<Utc>,
    pub astreinte_fin_from_astreinte: bool,
}

impl From<&DispatchAssignment> for AssignmentOut {
    fn from(a: &DispatchAssignment) -> Self {
        Self {
            id: a.id,
            slot_id: a.slot_id,
            employee_id: a.employee_id,
            order: a.order,
            created_at: a.created_at,
            astreinte_fin_from_astreinte: a.astreinte_fin_from_astreinte,
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct SlotOut {
    pub id: i32,
    pub kind: String,
    pub title: Option<String>,
    pub status: Option<String>,
    pub zip_code: Option<String>,
    /// Salle d'une consultation (« room:<id> » ou « bed:<id> »).
    pub consultation_room: Option<String>,
    pub location: Option<String>,
    pub type_label: Option<String>,
    pub order: i32,
    pub assignments: Vec<AssignmentOut>,
    #[serde(serialize_with = "time::utc")]
    pub created_at: DateTime<Utc>,
    #[serde(serialize_with = "time::utc")]
    pub updated_at: DateTime<Utc>,
}

impl From<&SlotWithAssignments> for SlotOut {
    fn from(value: &SlotWithAssignments) -> Self {
        let slot = &value.slot;
        Self {
            id: slot.id,
            kind: slot.kind.clone(),
            title: slot.title.clone(),
            status: slot.status.clone(),
            zip_code: slot.zip_code.clone(),
            consultation_room: slot.consultation_room.clone(),
            location: slot.location.clone(),
            type_label: slot.type_label.clone(),
            order: slot.order,
            assignments: value.assignments.iter().map(AssignmentOut::from).collect(),
            created_at: slot.created_at,
            updated_at: slot.updated_at,
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct RadioOut {
    pub id: i32,
    pub serial: String,
    pub employee_id: Option<i32>,
    pub is_on: bool,
    pub is_loading: bool,
    pub is_direction: bool,
    pub order: i32,
    #[serde(serialize_with = "time::utc")]
    pub updated_at: DateTime<Utc>,
}

impl RadioOut {
    /// Radio telle que la voit le Dispatch : numéro de série masqué.
    pub fn masked(radio: &DispatchRadio) -> Self {
        Self {
            id: radio.id,
            serial: mask_serial(&radio.serial),
            employee_id: radio.employee_id,
            is_on: radio.is_on,
            is_loading: radio.is_loading,
            is_direction: radio.is_direction,
            order: radio.order,
            updated_at: radio.updated_at,
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct StateOut {
    pub hospital_status: String,
    pub lses_status: String,
    /// Centrale du LSES lue dans le Sheet (texte brut, vide si inconnue).
    pub lses_central: String,
    pub safd_status: String,
    /// `null` tant qu'aucune fréquence n'a été réglée ou tirée.
    pub freq_bces: Option<String>,
    pub freq_shared: Option<String>,
    pub radio_codes: String,
    /// Dernière « répa flotte » ; `null` si elle n'a jamais été faite.
    #[serde(serialize_with = "time::opt_utc")]
    pub fleet_repaired_at: Option<DateTime<Utc>>,
    /// Entreprise de la dernière répa flotte.
    pub fleet_repaired_company: Option<String>,
    #[serde(serialize_with = "time::utc")]
    pub updated_at: DateTime<Utc>,
}

impl From<&DispatchState> for StateOut {
    fn from(state: &DispatchState) -> Self {
        Self {
            hospital_status: state.hospital_status.clone(),
            lses_status: state.lses_status.clone(),
            lses_central: state.lses_central.clone(),
            safd_status: state.safd_status.clone(),
            freq_bces: state.freq_bces.clone(),
            freq_shared: state.freq_shared.clone(),
            radio_codes: state.radio_codes.clone(),
            fleet_repaired_at: state.fleet_repaired_at,
            fleet_repaired_company: state.fleet_repaired_company.clone(),
            updated_at: state.updated_at,
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct VehicleOut {
    pub id: i32,
    pub name: String,
    pub plate: Option<String>,
    pub model: Option<String>,
}

impl From<&Vehicle> for VehicleOut {
    fn from(v: &Vehicle) -> Self {
        Self {
            id: v.id,
            name: v.name.clone(),
            plate: v.plate.clone(),
            model: v.model.clone(),
        }
    }
}

/// Répa flotte faite par une entreprise.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct FleetRepairOut {
    pub id: i32,
    pub company_id: Option<i32>,
    pub company_name: String,
    pub repaired_by: String,
    /// Lignes de la flotte retirées par la répa.
    pub removed_entries: i32,
    #[serde(serialize_with = "time::utc")]
    pub repaired_at: DateTime<Utc>,
}

impl From<&FleetRepair> for FleetRepairOut {
    fn from(r: &FleetRepair) -> Self {
        Self {
            id: r.id,
            company_id: r.company_id,
            company_name: r.company_name.clone(),
            repaired_by: r.repaired_by.clone(),
            removed_entries: r.removed_entries,
            repaired_at: r.repaired_at,
        }
    }
}

/// Entreprise proposée pour la répa flotte.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct FleetRepairCompanyOut {
    pub id: i32,
    pub name: String,
    pub logo_url: String,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct VehicleImportResult {
    pub created: i32,
    pub updated: i32,
    pub deleted: i32,
    pub vehicles: Vec<VehicleOut>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct ParkingSpotOut {
    pub id: i32,
    pub name: String,
}

impl From<&ParkingSpot> for ParkingSpotOut {
    fn from(p: &ParkingSpot) -> Self {
        Self {
            id: p.id,
            name: p.name.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct FleetEntryOut {
    pub id: i32,
    pub vehicle_id: Option<i32>,
    pub location: String,
    pub note: String,
    pub order: i32,
}

impl From<&FleetEntry> for FleetEntryOut {
    fn from(f: &FleetEntry) -> Self {
        Self {
            id: f.id,
            vehicle_id: f.vehicle_id,
            location: f.location.clone(),
            note: f.note.clone(),
            order: f.order,
        }
    }
}

/// Statut, lieu, rendez-vous, formation ou consultation proposé aux interventions.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct InterventionStatusOut {
    pub id: i32,
    pub key: String,
    pub label: String,
    pub emoji: String,
    pub color: Option<String>,
    pub is_primo: bool,
    /// `status`, `appointment`, `training`, `place` ou `consultation`.
    pub kind: String,
}

impl From<&InterventionStatus> for InterventionStatusOut {
    fn from(s: &InterventionStatus) -> Self {
        Self {
            id: s.id,
            key: s.key.clone(),
            label: s.label.clone(),
            emoji: s.emoji.clone(),
            color: s.color.clone(),
            is_primo: s.is_primo,
            kind: s.kind.clone(),
        }
    }
}

/// Salle proposée à une intervention en consultation.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct ConsultationRoomOut {
    pub key: String,
    pub label: String,
}

/// Bornes incluses ; `null` tant qu'elles n'ont pas été réglées.
#[derive(Clone, Copy, Debug, Default, Serialize, ToSchema, PartialEq, Eq)]
pub struct FrequencyBounds {
    pub min: Option<i64>,
    pub max: Option<i64>,
}

/// État complet du Dispatch.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct DispatchSnapshot {
    pub slots: Vec<SlotOut>,
    pub radios: Vec<RadioOut>,
    pub state: StateOut,
    pub note: String,
    pub fleet: Vec<FleetEntryOut>,
    pub vehicles: Vec<VehicleOut>,
    pub parking_spots: Vec<ParkingSpotOut>,
    /// Liens importants, gérés dans Administration.
    pub links: Vec<DispatchLinkOut>,
    /// Statuts d'intervention (Administration), puis chambres et lits « Lieu d'intervention ».
    pub statuses: Vec<InterventionStatusOut>,
    pub card_order: Vec<String>,
    pub consultation_rooms: Vec<ConsultationRoomOut>,
    pub frequency_bounds: BTreeMap<String, FrequencyBounds>,
    pub astreinte_alert_delay_minutes: i64,
    pub astreinte_fin_alert_delay_minutes: i64,
    pub astreinte_to_fin_alert_delay_minutes: i64,
    pub astreinte_fin_alert_enabled: bool,
    pub astreinte_to_fin_alert_enabled: bool,
    pub astreinte_alert_enabled: bool,
}

/// Lien important du Dispatch.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct DispatchLinkOut {
    pub id: i32,
    pub title: String,
    pub url: String,
    /// `null` : aucun logo trouvé sur le site.
    pub logo_url: Option<String>,
    /// Logo des thèmes clairs ; `null` : le même.
    pub logo_light_url: Option<String>,
}

impl From<&DispatchLink> for DispatchLinkOut {
    fn from(l: &DispatchLink) -> Self {
        let logo = format!("/api/dispatch/links/{}/logo?v={}", l.id, l.logo_version);
        Self {
            id: l.id,
            title: l.title.clone(),
            url: l.url.clone(),
            logo_light_url: l.has_light_logo.then(|| format!("{logo}&light=true")),
            logo_url: l.has_logo.then_some(logo),
        }
    }
}
