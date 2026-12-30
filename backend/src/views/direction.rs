//! Vues de la page Direction.

use serde::Serialize;
use utoipa::ToSchema;

use crate::models::grade::Grade;
use crate::services::access::grade_permissions::parse_grade_permissions;

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct PermissionOption {
    pub key: String,
    pub label: String,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct GradeOut {
    pub id: i32,
    pub name: String,
    pub level: i32,
    pub color: String,
    /// Couleur pour la deutéranopie ; `null` : automatique.
    pub color_deuteranopia: Option<String>,
    /// Couleur pour la tritanopie ; `null` : automatique.
    pub color_tritanopia: Option<String>,
    /// Couleur pour la protanopie ; `null` : automatique.
    pub color_protanopia: Option<String>,
    pub permissions: Vec<String>,
    pub is_direction: bool,
    pub google_sheets_info_enabled: bool,
    pub is_trial: bool,
    pub is_training: bool,
    pub employees_count: i64,
    /// Grade de la Direction : super-admin par son grade.
    pub is_service_chief: bool,
}

impl GradeOut {
    pub fn new(grade: &Grade, employees_count: i64) -> Self {
        Self {
            id: grade.id,
            name: grade.name.clone(),
            level: grade.level,
            color: grade.color.clone(),
            color_deuteranopia: grade.color_deuteranopia.clone(),
            color_tritanopia: grade.color_tritanopia.clone(),
            color_protanopia: grade.color_protanopia.clone(),
            permissions: parse_grade_permissions(grade.permissions.as_deref()),
            is_direction: grade.is_direction,
            google_sheets_info_enabled: grade.google_sheets_info_enabled,
            is_trial: grade.is_trial,
            is_training: grade.is_training,
            employees_count,
            is_service_chief: grade.is_direction,
        }
    }
}

/// Couleurs d'un grade, pour les apparences daltoniens.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct GradeColorsOut {
    /// Unique : les autres réponses donnent le nom du grade, pas toujours son id.
    pub name: String,
    pub color: String,
    /// `null` : automatique.
    pub color_deuteranopia: Option<String>,
    /// `null` : automatique.
    pub color_tritanopia: Option<String>,
    /// `null` : automatique.
    pub color_protanopia: Option<String>,
}

impl From<Grade> for GradeColorsOut {
    fn from(grade: Grade) -> Self {
        Self {
            name: grade.name,
            color: grade.color,
            color_deuteranopia: grade.color_deuteranopia,
            color_tritanopia: grade.color_tritanopia,
            color_protanopia: grade.color_protanopia,
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct DirectionRadioOut {
    pub id: i32,
    pub serial: String,
    pub employee_id: Option<i32>,
    pub employee_name: Option<String>,
    pub is_on: bool,
    pub is_loading: bool,
    /// Porteur membre de la Direction (selon son grade).
    pub is_direction: bool,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct FrequencySettingOut {
    pub min: Option<i64>,
    pub max: Option<i64>,
    /// `radio` ou `shared`.
    pub kind: String,
    /// `None` tant qu'aucune fréquence n'a été réglée ou tirée.
    pub current: Option<String>,
}

/// Compte de l'onglet Super-admins.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct SuperAdminAccountOut {
    pub id: i32,
    pub name: String,
    pub discord_username: String,
    pub discord_avatar: Option<String>,
    pub employee_name: Option<String>,
    pub grade_name: Option<String>,
    pub grade_color: Option<String>,
    pub is_super_admin: bool,
    /// Direction : super-admin par son grade, même sans le statut.
    pub is_service_chief: bool,
    pub is_self: bool,
    pub is_dev: bool,
    pub is_staff_21: bool,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct DirectionSuperAdminsOut {
    pub accounts: Vec<SuperAdminAccountOut>,
    pub direction_grade_names: Vec<String>,
    pub chief_count: usize,
}
