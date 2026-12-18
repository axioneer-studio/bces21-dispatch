//! Vues des jeux cachés.

use serde::Serialize;
use utoipa::ToSchema;

/// Ligne du classement d'un jeu.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct GameScoreOut {
    pub rank: i64,
    /// Nom RP, sinon pseudo Discord.
    pub name: String,
    /// Points, ou secondes au Démineur.
    pub score: i32,
    /// Ligne du compte connecté.
    pub is_me: bool,
}
