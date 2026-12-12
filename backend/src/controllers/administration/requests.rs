//! Corps de requête de la page Administration.

use chrono::NaiveTime;
use serde::Deserialize;
use utoipa::ToSchema;

use crate::services::administration::roles::RoleChanges;
use crate::services::administration::settings::{BloodSheetChanges, SheetsChanges};
use crate::services::dispatch_settings::AstreinteAlerts;
use crate::utils::checks::{Checks, Input};
use crate::utils::fields::clean_required;
use crate::utils::patch::Patch;

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminUserRolesUpdateRequest {
    #[serde(default)]
    pub role_ids: Vec<i32>,
}

impl Input for AdminUserRolesUpdateRequest {}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AdminUserStatusUpdateRequest {
    pub is_active: bool,
}

impl Input for AdminUserStatusUpdateRequest {}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SuperAdminUpdateRequest {
    pub is_super_admin: bool,
}

impl Input for SuperAdminUpdateRequest {}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RoleCreateRequest {
    pub name: String,
    #[serde(default)]
    pub pages: Vec<String>,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub read_only: bool,
}

impl Input for RoleCreateRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        if checks.length(&["name"], &self.name, 1, 64) {
            clean_required(checks, &["name"], &mut self.name, "Le nom du rôle");
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RoleUpdateRequest {
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub name: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<Vec<String>>)]
    pub pages: Patch<Vec<String>>,
    #[serde(default)]
    #[schema(value_type = Option<Vec<String>>)]
    pub permissions: Patch<Vec<String>>,
    #[serde(default)]
    #[schema(value_type = Option<bool>)]
    pub read_only: Patch<bool>,
}

impl Input for RoleUpdateRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        if let Patch::Value(name) = &mut self.name
            && checks.length(&["name"], name, 1, 64)
        {
            clean_required(checks, &["name"], name, "Le nom du rôle");
        }
    }
}

impl From<RoleUpdateRequest> for RoleChanges {
    fn from(p: RoleUpdateRequest) -> Self {
        Self {
            name: p.name,
            pages: p.pages,
            permissions: p.permissions,
            read_only: p.read_only,
        }
    }
}

fn yes() -> bool {
    true
}

fn fifteen() -> i64 {
    15
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ApplicationSettingsUpdateRequest {
    pub registration_open: bool,
    pub astreinte_alert_delay_minutes: i64,
    pub astreinte_fin_alert_delay_minutes: i64,
    #[serde(default = "fifteen")]
    pub astreinte_to_fin_alert_delay_minutes: i64,
    #[serde(default = "yes")]
    pub astreinte_fin_alert_enabled: bool,
    #[serde(default = "yes")]
    pub astreinte_to_fin_alert_enabled: bool,
    #[serde(default = "yes")]
    pub astreinte_alert_enabled: bool,
}

impl Input for ApplicationSettingsUpdateRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        checks.ge(
            &["astreinte_alert_delay_minutes"],
            self.astreinte_alert_delay_minutes,
            0,
        );
        checks.ge(
            &["astreinte_fin_alert_delay_minutes"],
            self.astreinte_fin_alert_delay_minutes,
            0,
        );
        checks.ge(
            &["astreinte_to_fin_alert_delay_minutes"],
            self.astreinte_to_fin_alert_delay_minutes,
            0,
        );
    }
}

impl ApplicationSettingsUpdateRequest {
    pub fn alerts(&self) -> AstreinteAlerts {
        AstreinteAlerts {
            astreinte_minutes: self.astreinte_alert_delay_minutes,
            astreinte_fin_minutes: self.astreinte_fin_alert_delay_minutes,
            astreinte_to_fin_minutes: self.astreinte_to_fin_alert_delay_minutes,
            astreinte_fin_enabled: self.astreinte_fin_alert_enabled,
            astreinte_to_fin_enabled: self.astreinte_to_fin_alert_enabled,
            astreinte_enabled: self.astreinte_alert_enabled,
        }
    }
}

/// `time` au format `HH:MM`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StormSettingsUpdateRequest {
    pub enabled: bool,
    pub time: String,
}

impl Input for StormSettingsUpdateRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        let valid = NaiveTime::parse_from_str(&self.time, "%H:%M").is_ok() && self.time.len() == 5;
        checks.pattern(&["time"], &self.time, r"^([01]\d|2[0-3]):[0-5]\d$", valid);
    }
}

fn s(value: &str) -> String {
    value.to_owned()
}

macro_rules! default_fn {
    ($($name:ident => $value:literal),* $(,)?) => {
        $(fn $name() -> String { s($value) })*
    };
}

default_fn!(
    b3 => "B3", d3 => "D3", c6 => "C6", a1 => "A1", b1 => "B1", c1 => "C1", d1 => "D1",
    auto_text => "En service : {grade}.",
    d2 => "D2", d4 => "D4", list_range => "D7:E45", d5 => "D5", header_range => "D6:E6",
);

#[derive(Debug, Deserialize, ToSchema)]
pub struct GoogleSheetsConfigUpdateRequest {
    #[serde(default)]
    pub spreadsheet_id: String,
    #[serde(default)]
    pub sheet_name: String,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "fifteen")]
    pub timeout_seconds: i64,
    #[serde(default)]
    pub read_spreadsheet_id: String,
    #[serde(default)]
    pub read_sheet_name: String,
    #[serde(default = "b3")]
    pub read_lses_cell: String,
    #[serde(default = "d3")]
    pub read_safd_cell: String,
    /// Centrale du LSES ; vide : non lue.
    #[serde(default = "c6")]
    pub read_lses_central_cell: String,
    #[serde(default)]
    pub read_enabled: bool,
    #[serde(default = "a1")]
    pub write_name_cell: String,
    #[serde(default = "b1")]
    pub write_phone_cell: String,
    #[serde(default = "c1")]
    pub write_hospital_cell: String,
    #[serde(default = "d1")]
    pub write_info_cell: String,
    #[serde(default)]
    pub write_info_text: String,
    #[serde(default = "auto_text")]
    pub write_info_auto_text: String,
}

impl Input for GoogleSheetsConfigUpdateRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        checks.max_len(&["write_info_auto_text"], &self.write_info_auto_text, 500);
        checks.max_len(
            &["read_lses_central_cell"],
            &self.read_lses_central_cell,
            32,
        );
    }
}

impl From<GoogleSheetsConfigUpdateRequest> for SheetsChanges {
    fn from(p: GoogleSheetsConfigUpdateRequest) -> Self {
        Self {
            spreadsheet_id: p.spreadsheet_id,
            sheet_name: p.sheet_name,
            enabled: p.enabled,
            timeout_seconds: p.timeout_seconds,
            read_spreadsheet_id: p.read_spreadsheet_id,
            read_sheet_name: p.read_sheet_name,
            read_lses_cell: p.read_lses_cell,
            read_safd_cell: p.read_safd_cell,
            read_lses_central_cell: p.read_lses_central_cell,
            read_enabled: p.read_enabled,
            write_name_cell: p.write_name_cell,
            write_phone_cell: p.write_phone_cell,
            write_hospital_cell: p.write_hospital_cell,
            write_info_cell: p.write_info_cell,
            write_info_text: p.write_info_text,
            write_info_auto_text: p.write_info_auto_text,
        }
    }
}

/// Poches de sang → Google Sheets (même compte de service que le reste).
#[derive(Debug, Deserialize, ToSchema)]
pub struct BloodSheetConfigUpdateRequest {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub spreadsheet_id: String,
    #[serde(default)]
    pub sheet_name: String,
    #[serde(default = "d2")]
    pub updated_cell: String,
    #[serde(default = "d4")]
    pub usable_cell: String,
    #[serde(default = "list_range")]
    pub list_range: String,
    #[serde(default = "d1")]
    pub updated_label_cell: String,
    #[serde(default = "d3")]
    pub usable_label_cell: String,
    #[serde(default = "d5")]
    pub title_cell: String,
    #[serde(default = "header_range")]
    pub header_range: String,
}

impl Input for BloodSheetConfigUpdateRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        checks.max_len(&["spreadsheet_id"], &self.spreadsheet_id, 200);
        checks.max_len(&["sheet_name"], &self.sheet_name, 100);
        checks.max_len(&["updated_cell"], &self.updated_cell, 12);
        checks.max_len(&["usable_cell"], &self.usable_cell, 12);
        checks.max_len(&["list_range"], &self.list_range, 25);
        checks.max_len(&["updated_label_cell"], &self.updated_label_cell, 12);
        checks.max_len(&["usable_label_cell"], &self.usable_label_cell, 12);
        checks.max_len(&["title_cell"], &self.title_cell, 12);
        checks.max_len(&["header_range"], &self.header_range, 25);
    }
}

impl From<BloodSheetConfigUpdateRequest> for BloodSheetChanges {
    fn from(p: BloodSheetConfigUpdateRequest) -> Self {
        Self {
            enabled: p.enabled,
            spreadsheet_id: p.spreadsheet_id,
            sheet_name: p.sheet_name,
            updated_cell: p.updated_cell,
            usable_cell: p.usable_cell,
            list_range: p.list_range,
            updated_label_cell: p.updated_label_cell,
            usable_label_cell: p.usable_label_cell,
            title_cell: p.title_cell,
            header_range: p.header_range,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storm_time_must_be_hh_mm() {
        for (value, ok) in [
            ("03:00", true),
            ("23:59", true),
            ("24:00", false),
            ("3:00", false),
            ("03:00:00", false),
        ] {
            let mut checks = Checks::new();
            let mut request = StormSettingsUpdateRequest {
                enabled: true,
                time: value.into(),
            };
            request.prepare(&mut checks);
            assert_eq!(checks.is_ok(), ok, "{value}");
        }
    }
}
