//! Vues de la morgue.

use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;
use utoipa::ToSchema;

use crate::models::morgue::MorgueEntry;
use crate::utils::time;
use crate::views::affiliation::AffiliationGroupOut;

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct MorgueExaminerOut {
    pub id: i32,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct MorgueEntryOut {
    pub id: i32,
    pub death_date: NaiveDate,
    pub identity: String,
    pub cid: String,
    pub affiliation: String,
    pub info_shareable: bool,
    pub autopsy_done: bool,
    pub examiner_id: Option<i32>,
    pub examiner_name: Option<String>,
    pub emergency_contacts: String,
    pub recoverable: bool,
    #[serde(serialize_with = "time::opt_utc")]
    pub incinerated_at: Option<DateTime<Utc>>,
    #[serde(serialize_with = "time::opt_utc")]
    pub coffined_at: Option<DateTime<Utc>>,
    #[serde(serialize_with = "time::utc")]
    pub created_at: DateTime<Utc>,
    #[serde(serialize_with = "time::utc")]
    pub updated_at: DateTime<Utc>,
    /// PDF du rapport d'autopsie (Documents), s'il a été généré.
    pub report_document_id: Option<i32>,
    #[serde(serialize_with = "time::opt_utc")]
    pub report_generated_at: Option<DateTime<Utc>>,
}

impl From<&MorgueEntry> for MorgueEntryOut {
    fn from(m: &MorgueEntry) -> Self {
        Self {
            id: m.id,
            death_date: m.death_date,
            identity: m.identity.clone(),
            cid: m.cid.clone(),
            affiliation: m.affiliation.clone(),
            info_shareable: m.info_shareable,
            autopsy_done: m.autopsy_done,
            examiner_id: m.examiner_id,
            // Légiste présent : son nom, même vide (comme l'ancienne API).
            examiner_name: m
                .has_examiner
                .then(|| m.examiner_name.clone().unwrap_or_default()),
            emergency_contacts: m.emergency_contacts.clone(),
            recoverable: m.recoverable,
            incinerated_at: m.incinerated_at,
            coffined_at: m.coffined_at,
            created_at: m.created_at,
            updated_at: m.updated_at,
            report_document_id: m.report_document_id,
            report_generated_at: m.report_generated_at,
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct MorgueOut {
    pub entries: Vec<MorgueEntryOut>,
    pub examiners: Vec<MorgueExaminerOut>,
    /// Légistes, Direction, EM et super-admins : autopsie, légiste et rapport.
    pub can_manage_autopsy: bool,
    /// Médecin légiste : incinération et mise en cercueil.
    pub is_forensic: bool,
    /// Groupes proposés pour l'appartenance, avec leur couleur.
    pub groups: Vec<AffiliationGroupOut>,
}
