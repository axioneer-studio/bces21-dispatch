//! Vues de Pôles & Spé (formations générales).

use chrono::NaiveDate;
use serde::Serialize;
use utoipa::ToSchema;

use crate::models::employee::Employee;
use crate::models::training::{Training, TrainingMember};
use crate::services::access::training_rights::{parse_training_permissions, pole_competencies};
use crate::services::formation::stages::ModuleEmojis;

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct TrainingOut {
    pub id: i32,
    pub name: String,
    pub emoji: Option<String>,
    /// Toujours `general`.
    pub kind: String,
    /// `pole` ou `specialty`.
    pub category: String,
    /// Droits donnés à ceux qui l'ont validée.
    pub permissions: Vec<String>,
}

impl From<&Training> for TrainingOut {
    fn from(t: &Training) -> Self {
        Self {
            id: t.id,
            name: t.name.clone(),
            emoji: t.emoji.clone(),
            kind: t.kind.clone(),
            category: t.category.clone(),
            permissions: parse_training_permissions(t.permissions.as_deref()),
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct TrainingEmployeeOut {
    pub id: i32,
    pub name: String,
    pub phone: Option<String>,
    pub grade_id: Option<i32>,
    pub grade_name: Option<String>,
    pub grade_level: Option<i32>,
    pub grade_color: Option<String>,
    /// Ancienneté : tri des équipes à grade égal.
    pub arrival_date: Option<NaiveDate>,
    /// « Période d'essai » ou « En formation » : ni pôle ni spécialité.
    pub in_formation: bool,
    pub competencies: Vec<String>,
}

/// Grade « Période d'essai » ou « En formation ».
pub fn in_formation(employee: &Employee) -> bool {
    employee
        .grade
        .as_ref()
        .is_some_and(|g| g.is_trial || g.is_training)
}

impl TrainingEmployeeOut {
    pub fn new(e: &Employee, modules: &ModuleEmojis) -> Self {
        let grade = e.grade.as_ref();
        Self {
            id: e.id,
            name: e.full_name(),
            phone: e.phone.clone(),
            grade_id: e.grade_id,
            grade_name: grade.map(|g| g.name.clone()),
            grade_level: grade.map(|g| g.level),
            grade_color: grade.map(|g| g.color.clone()),
            arrival_date: e.arrival_date,
            in_formation: in_formation(e),
            competencies: pole_competencies(e, modules),
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct TrainingMemberOut {
    pub training_id: i32,
    pub employee_id: i32,
    /// `lead`, `second`, `validated` ou `in_progress`.
    pub status: String,
}

impl From<&TrainingMember> for TrainingMemberOut {
    fn from(m: &TrainingMember) -> Self {
        Self {
            training_id: m.training_id,
            employee_id: m.employee_id,
            status: m.status.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct TrainingPermissionOption {
    pub key: String,
    pub label: String,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct TrainingPageOut {
    pub trainings: Vec<TrainingOut>,
    /// Employés actifs, du plus haut grade au plus bas.
    pub employees: Vec<TrainingEmployeeOut>,
    /// Responsables, Seconds et En cours (un « Validé » a seulement l'emoji).
    pub members: Vec<TrainingMemberOut>,
    pub permission_options: Vec<TrainingPermissionOption>,
    pub can_manage: bool,
    pub can_assign_lead: bool,
    /// Tuile liée au compte connecté.
    pub employee_id: Option<i32>,
}
