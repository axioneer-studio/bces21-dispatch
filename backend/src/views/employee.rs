//! Vues des employés (tuiles et fiches RH).

use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;
use utoipa::ToSchema;

use crate::models::employee::Employee;
use crate::models::grade::Grade;
use crate::services::access::grade_permissions::parse_grade_permissions;
use crate::utils::time;

/// Employé ; les détails RH (e-mail, naissance, permis…) seulement pour le droit RH.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct EmployeeOut {
    pub id: i32,
    pub first_name: String,
    pub last_name: String,
    pub display_name: Option<String>,
    pub astreinte_validated: bool,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub arrival_date: Option<NaiveDate>,
    pub gender: Option<String>,
    pub birth_date: Option<NaiveDate>,
    pub diploma: bool,
    pub boat_license: bool,
    pub boat_license_date: Option<NaiveDate>,
    pub helicopter_license: bool,
    pub helicopter_license_date: Option<NaiveDate>,
    pub competencies: Vec<String>,
    pub is_active: bool,
    pub is_temporary: bool,
    pub account_user_id: Option<i32>,
    pub account_username: Option<String>,
    pub grade_id: Option<i32>,
    pub grade_name: Option<String>,
    pub grade_level: Option<i32>,
    pub grade_color: Option<String>,
    pub grade_is_direction: bool,
    pub grade_permissions: Vec<String>,
    #[serde(serialize_with = "time::utc")]
    pub created_at: DateTime<Utc>,
    #[serde(serialize_with = "time::utc")]
    pub updated_at: DateTime<Utc>,
}

impl EmployeeOut {
    pub fn new(e: &Employee, include_hr_details: bool) -> Self {
        let hr = include_hr_details;
        let grade = e.grade.as_ref();
        Self {
            id: e.id,
            first_name: e.first_name.clone(),
            last_name: e.last_name.clone(),
            display_name: e.display_name.clone(),
            astreinte_validated: e.astreinte_validated,
            phone: e.phone.clone(),
            email: if hr {
                e.email.clone()
            } else {
                None
            },
            arrival_date: e.arrival_date,
            gender: if hr {
                e.gender.clone()
            } else {
                None
            },
            birth_date: if hr {
                e.birth_date
            } else {
                None
            },
            diploma: hr && e.diploma,
            boat_license: hr && e.boat_license,
            boat_license_date: if hr {
                e.boat_license_date
            } else {
                None
            },
            helicopter_license: hr && e.helicopter_license,
            helicopter_license_date: if hr {
                e.helicopter_license_date
            } else {
                None
            },
            competencies: e.competency_list(),
            is_active: e.is_active,
            is_temporary: e.is_temporary,
            account_user_id: e.account_user_id,
            account_username: e.account_username.clone(),
            grade_id: e.grade_id,
            grade_name: grade.map(|g| g.name.clone()),
            grade_level: grade.map(|g| g.level),
            grade_color: grade.map(|g| g.color.clone()),
            grade_is_direction: grade.is_some_and(|g| g.is_direction),
            grade_permissions: parse_grade_permissions(
                grade.and_then(|g| g.permissions.as_deref()),
            ),
            created_at: e.created_at,
            updated_at: e.updated_at,
        }
    }
}

/// Formation de Pôles & Spé tenue par l'employé.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct ProfileTrainingOut {
    pub id: i32,
    pub name: String,
    pub emoji: Option<String>,
    /// `pole` ou `specialty`.
    pub category: String,
    /// `lead`, `second`, `validated` ou `in_progress`.
    pub status: String,
}

/// Fenêtre « Détail » d'une tuile.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct EmployeeProfileOut {
    pub id: i32,
    pub first_name: String,
    pub last_name: String,
    pub display_name: Option<String>,
    pub phone: Option<String>,
    pub birth_date: Option<NaiveDate>,
    pub age: Option<i32>,
    pub grade_name: Option<String>,
    pub grade_color: Option<String>,
    pub competencies: Vec<String>,
    pub avatar_url: Option<String>,
    pub profile_message: Option<String>,
    pub trainings: Vec<ProfileTrainingOut>,
    pub astreinte_validated: bool,
    pub can_validate_astreinte: bool,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct GradeOption {
    pub id: i32,
    pub name: String,
    pub level: i32,
    pub color: String,
}

impl From<&Grade> for GradeOption {
    fn from(g: &Grade) -> Self {
        Self {
            id: g.id,
            name: g.name.clone(),
            level: g.level,
            color: g.color.clone(),
        }
    }
}

/// Compte actif proposé à la liaison avec une fiche.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct EmployeeAccountOut {
    pub id: i32,
    pub name: String,
    pub discord_username: String,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct ProfileMessageOut {
    pub profile_message: Option<String>,
}
