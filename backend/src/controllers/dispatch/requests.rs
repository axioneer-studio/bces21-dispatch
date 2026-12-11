//! Corps de requête du Dispatch.

use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;
use utoipa::ToSchema;

use crate::services::dispatch_board::{RadioChanges, SlotChanges};
use crate::utils::checks::{Checks, Input};
use crate::utils::patch::Patch;

#[derive(Debug, Deserialize, ToSchema)]
pub struct DispatchNoteUpdateRequest {
    pub content: String,
}

impl Input for DispatchNoteUpdateRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        checks.max_len(&["content"], &self.content, 10_000);
    }
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct DispatchResetRequest {
    #[serde(default)]
    pub delete_interventions: bool,
}

impl Input for DispatchResetRequest {}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SlotCreateRequest {
    /// `intervention` ou `consultation`.
    pub kind: String,
}

static SLOT_KIND: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(intervention|consultation)$").unwrap());

impl Input for SlotCreateRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        checks.pattern(
            &["kind"],
            &self.kind,
            "^(intervention|consultation)$",
            SLOT_KIND.is_match(&self.kind),
        );
    }
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct SlotUpdateRequest {
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub title: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub status: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub zip_code: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub consultation_room: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub location: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub type_label: Patch<String>,
}

impl Input for SlotUpdateRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        let fields: [(&str, &Patch<String>, usize); 6] = [
            ("title", &self.title, 64),
            ("status", &self.status, 32),
            ("zip_code", &self.zip_code, 16),
            ("consultation_room", &self.consultation_room, 32),
            ("location", &self.location, 64),
            ("type_label", &self.type_label, 32),
        ];
        for (name, value, max) in fields {
            if let Some(value) = value.value() {
                checks.max_len(&[name], value, max);
            }
        }
    }
}

impl From<SlotUpdateRequest> for SlotChanges {
    fn from(r: SlotUpdateRequest) -> Self {
        Self {
            title: r.title,
            status: r.status,
            zip_code: r.zip_code,
            consultation_room: r.consultation_room,
            location: r.location,
            type_label: r.type_label,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AssignRequest {
    pub employee_id: i32,
}

impl Input for AssignRequest {}

/// Porteur et état : ON (`is_on`), Indisponible (`is_loading`) ou OFF.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct RadioUpdateRequest {
    #[serde(default)]
    #[schema(value_type = Option<i32>)]
    pub employee_id: Patch<i32>,
    #[serde(default)]
    #[schema(value_type = Option<bool>)]
    pub is_on: Patch<bool>,
    #[serde(default)]
    #[schema(value_type = Option<bool>)]
    pub is_loading: Patch<bool>,
}

impl Input for RadioUpdateRequest {}

impl From<RadioUpdateRequest> for RadioChanges {
    fn from(r: RadioUpdateRequest) -> Self {
        Self {
            employee_id: r.employee_id,
            is_on: r.is_on,
            is_loading: r.is_loading,
        }
    }
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct StateUpdateRequest {
    /// `ouvert`, `ferme` ou `nuit`.
    #[serde(default)]
    pub hospital_status: Option<String>,
    #[serde(default)]
    pub radio_codes: Option<String>,
}

static HOSPITAL_STATUS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(ouvert|ferme|nuit)$").unwrap());

impl Input for StateUpdateRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        if let Some(status) = &self.hospital_status {
            checks.pattern(
                &["hospital_status"],
                status,
                "^(ouvert|ferme|nuit)$",
                HOSPITAL_STATUS.is_match(status),
            );
        }
        if let Some(codes) = &self.radio_codes {
            checks.max_len(&["radio_codes"], codes, 2000);
        }
    }
}
