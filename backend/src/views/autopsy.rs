//! Vue du rapport d'autopsie d'un défunt.

use chrono::{DateTime, Utc};
use serde::Serialize;
use utoipa::ToSchema;

use crate::models::autopsy::AutopsyReportData;
use crate::utils::time;

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct AutopsyReportOut {
    pub entry_id: i32,
    /// Brouillon enregistré, sinon formulaire pré-rempli.
    pub data: AutopsyReportData,
    /// Un brouillon existe en base.
    pub saved: bool,
    /// Capture de la carte présente.
    pub has_map: bool,
    /// PDF dans les Documents.
    pub document_id: Option<i32>,
    pub document_name: Option<String>,
    #[serde(serialize_with = "time::opt_utc")]
    pub generated_at: Option<DateTime<Utc>>,
    pub generated_by: Option<String>,
    #[serde(serialize_with = "time::opt_utc")]
    pub updated_at: Option<DateTime<Utc>>,
    pub updated_by: Option<String>,
}
