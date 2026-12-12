//! Corps de requête de l'authentification.

use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;
use utoipa::ToSchema;

use crate::utils::checks::{Checks, Input};

static NAME_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-zÀ-ÖØ-öø-ÿ' \-]+$").unwrap());
pub const NAME_CHARACTERS: &str =
    "Caractères autorisés : lettres, espaces, tirets, apostrophes.";

/// Nom RP : 2 à 120 caractères, puis espaces retirés et caractères vérifiés.
pub fn rp_name(checks: &mut Checks, field: &str, value: &mut String) {
    if checks.length(&[field], value, 2, 120) {
        let trimmed = value.trim().to_owned();
        if !NAME_PATTERN.is_match(&trimmed) {
            checks.error(&[field], NAME_CHARACTERS, value.as_str());
        }
        *value = trimmed;
    }
}

#[derive(Debug, Deserialize, ToSchema)]
#[allow(non_snake_case)]
pub struct ProfileUpdateRequest {
    pub prenomRP: String,
    pub nomRP: String,
}

impl Input for ProfileUpdateRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        rp_name(checks, "prenomRP", &mut self.prenomRP);
        rp_name(checks, "nomRP", &mut self.nomRP);
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DiscordExchangeRequest {
    pub code: String,
    pub state: String,
}

impl Input for DiscordExchangeRequest {}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SuperAdminToggleRequest {
    pub enabled: bool,
}

impl Input for SuperAdminToggleRequest {}
