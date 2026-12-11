//! Droits donnés par le grade (Dispatch, Agenda).

use sqlx::PgExecutor;

use super::CurrentUser;
use crate::models::grade::Grade;
use crate::utils::json::string_list;

pub const MANAGE_SLOTS: &str = "dispatch.manage_slots";
pub const MANAGE_ASSIGNMENTS: &str = "dispatch.manage_assignments";
pub const MANAGE_RADIOS: &str = "dispatch.manage_radios";
pub const MANAGE_STATE: &str = "dispatch.manage_state";
pub const MANAGE_FREQUENCIES: &str = "dispatch.manage_frequencies";
pub const MANAGE_NOTE: &str = "dispatch.manage_note";
pub const MANAGE_TEMPORARY: &str = "dispatch.manage_temporary";
pub const MANAGE_AGENDA: &str = "agenda.manage_events";

/// (clé, libellé), dans l'ordre d'affichage.
pub const GRADE_PERMISSION_CATALOG: [(&str, &str); 8] = [
    (
        MANAGE_SLOTS,
        "Gérer les interventions : les créer, les supprimer, leur ZIP et leur statut",
    ),
    (
        MANAGE_ASSIGNMENTS,
        "Déplacer les tuiles (affecter et retirer les employés)",
    ),
    (MANAGE_RADIOS, "Affecter les radios"),
    (MANAGE_STATE, "Changer le statut de l’hôpital"),
    (
        MANAGE_FREQUENCIES,
        "Changer les fréquences radio du service",
    ),
    (MANAGE_NOTE, "Modifier la prise de note centrale"),
    (MANAGE_TEMPORARY, "Gérer les tuiles temporaires (LSES)"),
    (
        MANAGE_AGENDA,
        "Créer, modifier et supprimer les événements de l’agenda",
    ),
];

pub const GRADE_PERMISSION_DENIED: &str =
    "Votre grade ne vous autorise pas à effectuer cette action.";

pub fn is_grade_permission(key: &str) -> bool {
    GRADE_PERMISSION_CATALOG.iter().any(|(k, _)| *k == key)
}

pub fn parse_grade_permissions(value: Option<&str>) -> Vec<String> {
    string_list(value)
        .into_iter()
        .filter(|p| is_grade_permission(p))
        .collect()
}

pub async fn user_has_grade_permission(
    db: impl PgExecutor<'_>,
    user: &CurrentUser,
    permission: &str,
) -> sqlx::Result<bool> {
    if user.has_super_admin_rights() {
        return Ok(true);
    }
    if user.is_spectator() {
        return Ok(false);
    }
    let permissions = Grade::permissions_of_user(db, user.id()).await?;
    Ok(parse_grade_permissions(permissions.as_deref())
        .iter()
        .any(|p| p == permission))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_keeps_catalog_order_of_input() {
        assert_eq!(
            parse_grade_permissions(Some(
                r#"["dispatch.manage_note", "nope", "dispatch.manage_slots"]"#
            )),
            vec!["dispatch.manage_note", "dispatch.manage_slots"]
        );
        assert!(parse_grade_permissions(Some("not json")).is_empty());
    }
}
