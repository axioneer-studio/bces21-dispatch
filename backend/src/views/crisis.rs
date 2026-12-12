//! Vues de la gestion de crise.

use chrono::{DateTime, Utc};
use serde::Serialize;
use utoipa::ToSchema;

use crate::models::crisis::CrisisVictim;
use crate::models::employee::Employee;
use crate::utils::time;
use crate::views::affiliation::AffiliationGroupOut;

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct CrisisEmployeeOut {
    pub id: i32,
    pub name: String,
}

impl From<&Employee> for CrisisEmployeeOut {
    fn from(e: &Employee) -> Self {
        Self {
            id: e.id,
            name: format!("{} {}", e.first_name, e.last_name).trim().to_owned(),
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct CrisisBedOut {
    pub id: i32,
    /// `Chambre · Lit`.
    pub label: String,
    pub patient_name: Option<String>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct CrisisVictimOut {
    pub id: i32,
    pub full_name: String,
    pub affiliation: String,
    pub coma: bool,
    pub severe: bool,
    pub unconscious: bool,
    pub injuries: String,
    pub repatriating_doctor: String,
    pub treating_doctor: String,
    #[serde(serialize_with = "time::opt_utc")]
    pub arrived_at: Option<DateTime<Utc>>,
    pub care_done: bool,
    /// Heure où « Soigné » a été coché ; `null` tant qu'il ne l'est pas.
    #[serde(serialize_with = "time::opt_utc")]
    pub cared_at: Option<DateTime<Utc>>,
    pub channel_added: bool,
    pub bed_id: Option<i32>,
    #[serde(serialize_with = "time::utc")]
    pub created_at: DateTime<Utc>,
}

impl From<&CrisisVictim> for CrisisVictimOut {
    fn from(v: &CrisisVictim) -> Self {
        Self {
            id: v.id,
            full_name: v.full_name.clone(),
            affiliation: v.affiliation.clone(),
            coma: v.coma,
            severe: v.severe,
            unconscious: v.unconscious,
            injuries: v.injuries.clone(),
            repatriating_doctor: v.repatriating_doctor.clone(),
            treating_doctor: v.treating_doctor.clone(),
            arrived_at: v.arrived_at,
            care_done: v.care_done,
            cared_at: v.cared_at,
            channel_added: v.channel_added,
            bed_id: v.bed_id,
            created_at: v.created_at,
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct CrisisOut {
    /// Code postal de la crise : celui de l'intervention « Primo » quand elle existe.
    pub zip_code: Option<String>,
    pub primo: Option<CrisisEmployeeOut>,
    pub helpers: Vec<CrisisEmployeeOut>,
    pub victims: Vec<CrisisVictimOut>,
    /// Employés actifs proposés (Primo, assistants, médecins).
    pub employees: Vec<CrisisEmployeeOut>,
    pub beds: Vec<CrisisBedOut>,
    pub groups: Vec<AffiliationGroupOut>,
}

/// Pastille « Crise » du menu, vue par tous les comptes connectés.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct CrisisLiveOut {
    /// Au moins un blessé pas encore soigné.
    pub live: bool,
}
