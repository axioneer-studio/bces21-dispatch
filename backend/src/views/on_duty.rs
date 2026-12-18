//! Vues de la page « En service » et de la liste des agents.

use chrono::{DateTime, Utc};
use serde::Serialize;
use utoipa::ToSchema;

use crate::models::user::User;
use crate::utils::time;

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct OnDutyPerson {
    pub name: String,
    pub grade: Option<String>,
    pub grade_color: Option<String>,
    pub is_temporary: bool,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct OnDutyGroup {
    /// Case du Dispatch : centrale, intervention, hopital, astreinte, conges,
    /// ipt, astreinte-fin ou pause.
    pub kind: String,
    pub label: String,
    /// Statut de l'intervention, puis ZIP ou salle.
    pub detail: Option<String>,
    pub people: Vec<OnDutyPerson>,
}

/// Statuts du bandeau du Dispatch : hôpital, LSES (et sa centrale) et SAFD.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct OnDutyServices {
    /// `ouvert`, `ferme` ou `nuit`.
    pub hospital: String,
    /// `ouvert`, `ferme` ou `nuit` (Google Sheet).
    pub lses: String,
    /// Qui tient la centrale du LSES, s'il est connu.
    pub lses_central: String,
    /// `disponible` ou `indisponible` (Google Sheet).
    pub safd: String,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct OnDutyOut {
    pub count: usize,
    pub groups: Vec<OnDutyGroup>,
    pub services: OnDutyServices,
}

/// Qui tient la Centrale ; liste vide si personne.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct CentralOut {
    pub people: Vec<OnDutyPerson>,
    /// Statut de la Centrale, puis ZIP ou salle.
    pub detail: Option<String>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct AgentSummary {
    pub id: i32,
    pub discord_id: String,
    pub discord_username: String,
    pub discord_avatar: Option<String>,
    pub prenom_rp: Option<String>,
    pub nom_rp: Option<String>,
    pub phone: Option<String>,
    pub status: Option<String>,
    pub competencies: Vec<String>,
}

impl From<&User> for AgentSummary {
    fn from(u: &User) -> Self {
        Self {
            id: u.id,
            discord_id: u.discord_id.clone(),
            discord_username: u.discord_username.clone(),
            discord_avatar: u.discord_avatar.clone(),
            prenom_rp: u.prenom_rp.clone(),
            nom_rp: u.nom_rp.clone(),
            phone: u.phone.clone(),
            status: Some(u.status().to_owned()),
            competencies: u.competency_list(),
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct AgentListResponse {
    pub agents: Vec<AgentSummary>,
    pub count: usize,
    #[serde(serialize_with = "time::utc")]
    pub generated_at: DateTime<Utc>,
}
