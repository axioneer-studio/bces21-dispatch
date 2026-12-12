//! Vue du nom et des images du site.

use serde::Serialize;
use utoipa::ToSchema;

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct BrandingOut {
    pub name: String,
    pub logo_url: String,
    pub logo_custom: bool,
    pub background_url: String,
    pub background_custom: bool,
    /// Le stockage S3 est configuré (les envois sont possibles).
    pub storage_available: bool,
}
