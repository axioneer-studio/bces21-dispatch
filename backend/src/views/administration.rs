//! Vues de la page Administration.

use chrono::{DateTime, FixedOffset, Utc};
use serde::Serialize;
use utoipa::ToSchema;

use crate::services::blood_sheet::BloodSheetConfig;
use crate::utils::time;

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct AdminUserOut {
    pub id: i32,
    pub discord_username: String,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub status: String,
    pub role_ids: Vec<i32>,
    pub role_names: Vec<String>,
    pub is_super_admin: bool,
    pub super_admin_enabled: bool,
    /// Direction (grade « Fait partie de la Direction ») : super-admin par son grade.
    pub is_service_chief: bool,
    /// Rôles Discord spéciaux : super-admin automatique via la configuration.
    pub is_dev: bool,
    pub is_staff_21: bool,
    #[serde(serialize_with = "time::utc")]
    pub created_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct RoleOut {
    pub id: i32,
    pub name: String,
    pub pages: Vec<String>,
    pub permissions: Vec<String>,
    /// « Spectateur » : Dispatch et Hôpital en lecture seule.
    pub read_only: bool,
    pub users_count: i64,
}

/// Permission applicative proposée dans les rôles.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct AppPermissionOut {
    pub key: String,
    pub label: String,
    /// Passe le mode spectateur.
    pub spectator: bool,
}

/// Ce que le compte ne peut pas changer dans Administration.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct RoleLocksOut {
    pub user_id: i32,
    pub permissions: Vec<String>,
    pub pages: Vec<String>,
    pub own_roles: bool,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct ApplicationSettingsOut {
    pub registration_open: bool,
    pub astreinte_alert_delay_minutes: i64,
    pub astreinte_fin_alert_delay_minutes: i64,
    pub astreinte_to_fin_alert_delay_minutes: i64,
    pub astreinte_fin_alert_enabled: bool,
    pub astreinte_to_fin_alert_enabled: bool,
    pub astreinte_alert_enabled: bool,
}

/// Tempête automatique du Dispatch : `time` (HH:MM) dans le fuseau `timezone`.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct StormSettingsOut {
    pub enabled: bool,
    pub time: String,
    pub timezone: String,
    #[serde(serialize_with = "time::opt_offset")]
    pub next_storm_at: Option<DateTime<FixedOffset>>,
}

/// Configuration Google Sheets (sans données sensibles).
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct GoogleSheetsConfigOut {
    pub configured: bool,
    pub enabled: bool,
    pub spreadsheet_id: String,
    pub sheet_name: String,
    pub timeout_seconds: i64,
    pub service_account_configured: bool,
    /// `connecté`, `erreur` ou `non_configuré`.
    pub connection_status: String,
    pub connection_error: Option<String>,
    pub read_enabled: bool,
    pub read_spreadsheet_id: String,
    pub read_sheet_name: String,
    pub read_lses_cell: String,
    pub read_safd_cell: String,
    /// Centrale du LSES ; vide : non lue.
    pub read_lses_central_cell: String,
    pub write_name_cell: String,
    pub write_phone_cell: String,
    pub write_hospital_cell: String,
    pub write_info_cell: String,
    pub write_info_text: String,
    pub write_info_auto_text: String,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct GoogleSheetsTestResponse {
    pub connected: bool,
    pub error: Option<String>,
    pub spreadsheet_title: Option<String>,
    pub sheet_names: Vec<String>,
    pub target_sheet_found: bool,
}

/// Poches de sang → Google Sheets.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct BloodSheetConfigOut {
    pub enabled: bool,
    pub spreadsheet_id: String,
    pub sheet_name: String,
    pub updated_cell: String,
    pub usable_cell: String,
    pub list_range: String,
    pub updated_label_cell: String,
    pub usable_label_cell: String,
    pub title_cell: String,
    pub header_range: String,
    #[serde(serialize_with = "time::opt_utc")]
    pub last_synced_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
    /// Lots non périmés qui ne tenaient pas dans la plage de la liste.
    pub truncated: usize,
}

impl BloodSheetConfigOut {
    pub fn new(
        config: BloodSheetConfig,
        last_synced_at: Option<DateTime<Utc>>,
        last_error: Option<String>,
        truncated: usize,
    ) -> Self {
        let enabled = config.enabled;
        Self {
            enabled,
            spreadsheet_id: config.spreadsheet_id,
            sheet_name: config.sheet_name,
            updated_cell: config.updated_cell,
            usable_cell: config.usable_cell,
            list_range: config.list_range,
            updated_label_cell: config.updated_label_cell,
            usable_label_cell: config.usable_label_cell,
            title_cell: config.title_cell,
            header_range: config.header_range,
            last_synced_at,
            last_error: if enabled {
                last_error
            } else {
                None
            },
            truncated: if enabled {
                truncated
            } else {
                0
            },
        }
    }
}
