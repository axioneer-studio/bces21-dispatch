//! Permissions applicatives données par les rôles.

use super::CurrentUser;
use crate::utils::json::string_list;

pub const MANAGE_HOSPITAL: &str = "hospital.manage";
/// « Prendre en charge les blessés » : seule permission qui passe le mode spectateur.
pub const ADMIT_PATIENTS: &str = "patients.admit";

/// (clé, libellé), dans l'ordre d'affichage.
pub const APP_PERMISSION_CATALOG: [(&str, &str); 2] = [
    (MANAGE_HOSPITAL, "Gérer l’hôpital"),
    (ADMIT_PATIENTS, "Prendre en charge les blessés"),
];

pub const SPECTATOR_PERMISSIONS: [&str; 1] = [ADMIT_PATIENTS];

pub fn is_app_permission(key: &str) -> bool {
    APP_PERMISSION_CATALOG.iter().any(|(k, _)| *k == key)
}

pub fn app_permission_label(key: &str) -> Option<&'static str> {
    APP_PERMISSION_CATALOG
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, label)| *label)
}

/// Permissions connues d'une colonne JSON.
pub fn parse_app_permissions(value: Option<&str>) -> Vec<String> {
    string_list(value)
        .into_iter()
        .filter(|p| is_app_permission(p))
        .collect()
}

/// Permissions de l'ensemble des rôles du compte, sans doublon.
pub fn user_role_permissions(user: &CurrentUser) -> Vec<String> {
    let mut permissions: Vec<String> = Vec::new();
    for role in &user.roles {
        for permission in parse_app_permissions(role.permissions.as_deref()) {
            if !permissions.contains(&permission) {
                permissions.push(permission);
            }
        }
    }
    permissions
}

pub fn user_has_app_permission(user: &CurrentUser, permission: &str) -> bool {
    if user.has_super_admin_rights() {
        return true;
    }
    if user.is_spectator() && !SPECTATOR_PERMISSIONS.contains(&permission) {
        return false;
    }
    user_role_permissions(user).iter().any(|p| p == permission)
}

/// Permissions d'un compte spectateur : celles qui passent le mode spectateur.
pub fn spectator_permissions(user: &CurrentUser) -> Vec<String> {
    user_role_permissions(user)
        .into_iter()
        .filter(|p| SPECTATOR_PERMISSIONS.contains(&p.as_str()))
        .collect()
}

pub const APP_PERMISSION_DENIED: &str =
    "Votre rôle applicatif ne vous autorise pas à effectuer cette action.";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::access::test_support::*;

    #[test]
    fn unknown_permissions_are_ignored() {
        assert_eq!(
            parse_app_permissions(Some(r#"["hospital.manage", "x"]"#)),
            vec!["hospital.manage"]
        );
    }

    #[test]
    fn spectator_keeps_only_admit() {
        let user = current(vec![role(
            "S",
            "[]",
            r#"["hospital.manage", "patients.admit"]"#,
            true,
        )]);
        assert!(!user_has_app_permission(&user, MANAGE_HOSPITAL));
        assert!(user_has_app_permission(&user, ADMIT_PATIENTS));
        assert_eq!(spectator_permissions(&user), vec![ADMIT_PATIENTS]);
    }
}
