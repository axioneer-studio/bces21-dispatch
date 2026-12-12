//! Droits d'autopsie : case « Autopsie », choix du légiste et rapport
//! d'autopsie.
//!
//! - Médecins légistes : pôle qui donne le droit « Médecin légiste » (validé ou
//!   « En cours »).
//! - Direction et EM : rôle d'Administration qui donne la page Direction.
//! - Super-admin : tout.

use sqlx::PgPool;

use super::CurrentUser;
use super::pages::user_has_page_access;
use super::training_rights::{FORENSIC, user_has_training_permission};

pub const AUTOPSY_DENIED: &str =
    "Seuls les médecins légistes, la Direction et l’EM peuvent renseigner l’autopsie.";

/// Rôle Direction ou EM (page Direction), ou droits super-admin.
pub fn has_direction_role(user: &CurrentUser) -> bool {
    !user.is_spectator() && user_has_page_access(user, "direction")
}

/// Légiste, Direction, EM ou super-admin.
pub async fn user_can_autopsy(db: &PgPool, user: &CurrentUser) -> sqlx::Result<bool> {
    if user.is_spectator() {
        return Ok(false);
    }
    if has_direction_role(user) {
        return Ok(true);
    }
    user_has_training_permission(db, user, FORENSIC).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::access::test_support::*;

    #[test]
    fn direction_page_role_counts_as_direction() {
        let user = current(vec![role("EM", r#"["direction"]"#, "[]", false)]);
        assert!(has_direction_role(&user));
        let user = current(vec![role("Médecin", "[]", "[]", false)]);
        assert!(!has_direction_role(&user));
    }

    #[test]
    fn spectator_never_counts_as_direction() {
        let user = current(vec![role("S", r#"["direction"]"#, "[]", true)]);
        assert!(!has_direction_role(&user));
    }
}
