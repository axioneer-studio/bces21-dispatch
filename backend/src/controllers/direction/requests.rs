//! Corps de requête de la page Direction (champs inconnus ignorés, comme
//! l'ancienne API).

use serde::Deserialize;
use utoipa::ToSchema;

use crate::utils::checks::{Checks, Input};
use crate::utils::patch::Patch;

const COLOR_PATTERN: &str = "^#[0-9A-Fa-f]{6}$";

fn default_color() -> String {
    "#46996d".into()
}

fn is_hex_color(value: &str) -> bool {
    value.len() == 7
        && value.starts_with('#')
        && value[1..].chars().all(|c| c.is_ascii_hexdigit())
}

fn check_grade_name(checks: &mut Checks, name: &mut String) {
    if checks.length(&["name"], name, 1, 64) {
        let trimmed = name.trim().to_owned();
        if trimmed.is_empty() {
            checks.error(&["name"], "Le nom du grade est obligatoire.", name.as_str());
        }
        *name = trimmed;
    }
}

fn check_color(checks: &mut Checks, field: &str, color: &str) {
    checks.pattern(&[field], color, COLOR_PATTERN, is_hex_color(color));
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct GradeCreateRequest {
    pub name: String,
    /// 1 = le plus haut.
    pub level: i32,
    #[serde(default = "default_color")]
    pub color: String,
    /// Couleurs pour les daltoniens ; absentes ou `null` : automatiques.
    #[serde(default)]
    pub color_deuteranopia: Option<String>,
    #[serde(default)]
    pub color_tritanopia: Option<String>,
    #[serde(default)]
    pub color_protanopia: Option<String>,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub is_direction: bool,
    #[serde(default)]
    pub google_sheets_info_enabled: bool,
    #[serde(default)]
    pub is_trial: bool,
    #[serde(default)]
    pub is_training: bool,
}

impl Input for GradeCreateRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        check_grade_name(checks, &mut self.name);
        checks.ge(&["level"], self.level, 1);
        check_color(checks, "color", &self.color);
        if let Some(color) = &self.color_deuteranopia {
            check_color(checks, "color_deuteranopia", color);
        }
        if let Some(color) = &self.color_tritanopia {
            check_color(checks, "color_tritanopia", color);
        }
        if let Some(color) = &self.color_protanopia {
            check_color(checks, "color_protanopia", color);
        }
        checks.max_items(&["permissions"], &self.permissions, 32);
    }
}

/// Champs facultatifs : seuls ceux envoyés changent.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct GradeUpdateRequest {
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub name: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<i32>)]
    pub level: Patch<i32>,
    #[serde(default, deserialize_with = "crate::utils::patch::non_null")]
    pub color: Option<String>,
    /// `null` : retour à la couleur automatique.
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub color_deuteranopia: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub color_tritanopia: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub color_protanopia: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<Vec<String>>)]
    pub permissions: Patch<Vec<String>>,
    #[serde(default)]
    #[schema(value_type = Option<bool>)]
    pub is_direction: Patch<bool>,
    #[serde(default)]
    #[schema(value_type = Option<bool>)]
    pub google_sheets_info_enabled: Patch<bool>,
    #[serde(default)]
    #[schema(value_type = Option<bool>)]
    pub is_trial: Patch<bool>,
    #[serde(default)]
    #[schema(value_type = Option<bool>)]
    pub is_training: Patch<bool>,
}

impl GradeUpdateRequest {
    /// Un champ obligatoire envoyé à `null` (refusé par la base dans l'ancienne API).
    pub fn has_null_required(&self) -> bool {
        matches!(self.name, Patch::Null)
            || matches!(self.level, Patch::Null)
            || matches!(self.is_direction, Patch::Null)
            || matches!(self.google_sheets_info_enabled, Patch::Null)
            || matches!(self.is_trial, Patch::Null)
            || matches!(self.is_training, Patch::Null)
    }
}

impl Input for GradeUpdateRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        if let Patch::Value(name) = &mut self.name {
            check_grade_name(checks, name);
        }
        if let Patch::Value(level) = self.level {
            checks.ge(&["level"], level, 1);
        }
        if let Some(color) = &self.color {
            check_color(checks, "color", color);
        }
        if let Patch::Value(color) = &self.color_deuteranopia {
            check_color(checks, "color_deuteranopia", color);
        }
        if let Patch::Value(color) = &self.color_tritanopia {
            check_color(checks, "color_tritanopia", color);
        }
        if let Patch::Value(color) = &self.color_protanopia {
            check_color(checks, "color_protanopia", color);
        }
        if let Patch::Value(permissions) = &self.permissions {
            checks.max_items(&["permissions"], permissions, 32);
        }
    }
}

fn clean_serial(checks: &mut Checks, serial: &mut String) {
    let trimmed = serial.trim().to_owned();
    if trimmed.is_empty() {
        checks.error(&["serial"], "Le numéro de série est obligatoire.", serial.as_str());
    }
    *serial = trimmed;
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DirectionRadioCreateRequest {
    pub serial: String,
}

impl Input for DirectionRadioCreateRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        if checks.length(&["serial"], &self.serial, 1, 16) {
            clean_serial(checks, &mut self.serial);
        }
    }
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct DirectionRadioUpdateRequest {
    #[serde(default)]
    pub serial: Option<String>,
}

impl Input for DirectionRadioUpdateRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        if let Some(serial) = &mut self.serial
            && checks.max_len(&["serial"], serial, 16)
        {
            clean_serial(checks, serial);
        }
    }
}

/// Bornes facultatives (absentes : conservées) et fréquence actuelle.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct FrequencySettingUpdateRequest {
    #[serde(default)]
    pub min: Option<i64>,
    /// Vide : « Aucune » jusqu'au premier tirage.
    #[serde(default)]
    pub current: Option<i64>,
    #[serde(default)]
    pub max: Option<i64>,
}

impl Input for FrequencySettingUpdateRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        let mut ok = true;
        for (field, value) in
            [("min", self.min), ("current", self.current), ("max", self.max)]
        {
            if let Some(value) = value {
                ok &= checks.range(&[field], value, 0, 99999);
            }
        }
        if !ok {
            return;
        }
        if let (Some(low), Some(high)) = (self.min, self.max) {
            if low > high {
                checks.model_error(
                    "La borne basse doit être inférieure ou égale à la borne haute.",
                    self.as_input(),
                );
            } else if let Some(current) = self.current
                && !(low..=high).contains(&current)
            {
                checks.model_error(
                    "La fréquence doit être comprise entre les deux bornes.",
                    self.as_input(),
                );
            }
        }
    }
}

impl FrequencySettingUpdateRequest {
    fn as_input(&self) -> serde_json::Value {
        serde_json::json!({"min": self.min, "current": self.current, "max": self.max})
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SuperAdminUpdateRequest {
    pub is_super_admin: bool,
}

impl Input for SuperAdminUpdateRequest {}
