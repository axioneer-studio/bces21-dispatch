//! Vue des groupes d'appartenance.

use serde::Serialize;
use utoipa::ToSchema;

use crate::models::affiliation_group::AffiliationGroup;

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct AffiliationGroupOut {
    pub id: i32,
    pub name: String,
    pub color: Option<String>,
}

impl From<&AffiliationGroup> for AffiliationGroupOut {
    fn from(g: &AffiliationGroup) -> Self {
        Self {
            id: g.id,
            name: g.name.clone(),
            color: g.color.clone(),
        }
    }
}
