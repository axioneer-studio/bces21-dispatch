//! Corps de requête des chambres, lits et patients.

use serde::Deserialize;
use utoipa::ToSchema;

use crate::utils::checks::{Checks, Input};
use crate::utils::fields::{clean_required, optional_color};
use crate::utils::patch::Patch;
use crate::utils::time::InputDate;

pub const POLICE_STATUSES: [&str; 3] = ["none", "to_notify", "notified"];

fn color_patch(checks: &mut Checks, color: &mut Patch<String>) {
    if let Patch::Value(value) = color {
        let mut cleaned = Some(value.clone());
        optional_color(checks, &["color"], &mut cleaned);
        *color = cleaned.map_or(Patch::Null, Patch::Value);
    }
}

/// Chambre : nom, cases « Lieu d'intervention » / « Lieu de consultation »
/// (absentes : inchangées) et couleur du lieu.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct HospitalRoomRequest {
    pub name: String,
    #[serde(default)]
    pub is_place: Option<bool>,
    #[serde(default)]
    pub is_consultation: Option<bool>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub color: Patch<String>,
}

impl Input for HospitalRoomRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        if checks.length(&["name"], &self.name, 1, 64) {
            clean_required(checks, &["name"], &mut self.name, "Le nom de la chambre");
        }
        color_patch(checks, &mut self.color);
    }
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct HospitalBedRenameRequest {
    pub label: String,
    #[serde(default)]
    pub is_place: Option<bool>,
    #[serde(default)]
    pub is_consultation: Option<bool>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub color: Patch<String>,
}

impl Input for HospitalBedRenameRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        if checks.length(&["label"], &self.label, 1, 32) {
            clean_required(checks, &["label"], &mut self.label, "Le nom du lit");
        }
        color_patch(checks, &mut self.color);
    }
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct HospitalBedReasonRequest {
    pub name: String,
}

impl Input for HospitalBedReasonRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        if checks.length(&["name"], &self.name, 1, 64) {
            clean_required(checks, &["name"], &mut self.name, "La raison");
        }
    }
}

#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct HospitalBedReasonColorRequest {
    #[serde(default)]
    pub color: Option<String>,
}

impl Input for HospitalBedReasonColorRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        optional_color(checks, &["color"], &mut self.color);
    }
}

fn default_police() -> String {
    "none".into()
}

/// Affectation d'un patient à un lit, ou mise à jour de sa fiche.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct HospitalPatientRequest {
    pub patient_name: String,
    #[serde(default)]
    pub assigned_by: Option<String>,
    #[serde(default)]
    pub accident: String,
    pub arrival_date: InputDate,
    /// `none`, `to_notify` ou `notified`.
    #[serde(default = "default_police")]
    #[serde(deserialize_with = "crate::utils::fields::literal")]
    pub police_status: String,
    #[serde(default)]
    pub reason: String,
}

impl Input for HospitalPatientRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        if checks.length(&["patient_name"], &self.patient_name, 1, 120) {
            clean_required(
                checks,
                &["patient_name"],
                &mut self.patient_name,
                "Le nom du patient",
            );
        }
        if let Some(assigned_by) = &self.assigned_by {
            checks.max_len(&["assigned_by"], assigned_by, 120);
        }
        if checks.max_len(&["accident"], &self.accident, 200) {
            self.accident = self.accident.trim().to_owned();
        }
        checks.one_of(&["police_status"], &self.police_status, &POLICE_STATUSES);
        if checks.max_len(&["reason"], &self.reason, 64) {
            self.reason = self.reason.trim().to_owned();
        }
    }
}

/// Soins et forces de l'ordre, changés d'un clic sur la case du lit.
#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct HospitalBedFlagsRequest {
    #[serde(default)]
    #[schema(value_type = Option<bool>)]
    pub care_done: Patch<bool>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub police_status: Patch<String>,
}

impl Input for HospitalBedFlagsRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        if matches!(self.care_done, Patch::Null) {
            checks.error(
                &["care_done"],
                "Le champ care_done ne peut pas être vide.",
                serde_json::Value::Null,
            );
        }
        match &self.police_status {
            Patch::Null => checks.error(
                &["police_status"],
                "Le champ police_status ne peut pas être vide.",
                serde_json::Value::Null,
            ),
            Patch::Value(status) => {
                checks.one_of(&["police_status"], status, &POLICE_STATUSES);
            }
            Patch::Missing => {}
        }
    }
}
