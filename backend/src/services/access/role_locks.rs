//! Ce qu'un compte qui tient « Gérer l'hôpital » d'un rôle (hors super-admin)
//! ne peut pas changer dans Administration : cette permission et la page
//! Direction sur les rôles, les rôles qui donnent la Direction, ses propres rôles.

use std::collections::BTreeSet;

use super::CurrentUser;
use super::app_permissions::{MANAGE_HOSPITAL, app_permission_label, user_role_permissions};

pub const LOCKED_PERMISSIONS: [&str; 1] = [MANAGE_HOSPITAL];
pub const LOCKED_PAGES: [(&str, &str); 1] = [("direction", "la page Direction")];

pub fn is_restricted(user: &CurrentUser) -> bool {
    !user.has_super_admin_rights()
        && user_role_permissions(user)
            .iter()
            .any(|p| p == MANAGE_HOSPITAL)
}

pub fn locked_permissions(user: &CurrentUser) -> BTreeSet<String> {
    if is_restricted(user) {
        LOCKED_PERMISSIONS.iter().map(|p| (*p).to_owned()).collect()
    } else {
        BTreeSet::new()
    }
}

pub fn locked_pages(user: &CurrentUser) -> BTreeSet<String> {
    if is_restricted(user) {
        LOCKED_PAGES.iter().map(|(p, _)| (*p).to_owned()).collect()
    } else {
        BTreeSet::new()
    }
}

/// Libellés de ce que le compte ne peut pas changer parmi ces permissions et pages.
pub fn locked_labels(
    user: &CurrentUser,
    permissions: &BTreeSet<String>,
    pages: &BTreeSet<String>,
) -> Vec<String> {
    let mut labels: Vec<String> = permissions
        .intersection(&locked_permissions(user))
        .filter_map(|key| app_permission_label(key))
        .map(|label| format!("« {label} »"))
        .collect();
    labels.extend(pages.intersection(&locked_pages(user)).filter_map(|key| {
        LOCKED_PAGES
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, label)| (*label).to_owned())
    }));
    labels
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::access::test_support::*;

    #[test]
    fn hospital_managers_are_restricted() {
        let user = current(vec![role("Cadre", "[]", r#"["hospital.manage"]"#, false)]);
        assert!(is_restricted(&user));
        let labels = locked_labels(
            &user,
            &["hospital.manage".to_owned()].into(),
            &["direction".to_owned(), "administration".to_owned()].into(),
        );
        assert_eq!(labels, vec!["« Gérer l’hôpital »", "la page Direction"]);
    }

    #[test]
    fn super_admins_are_not_restricted() {
        let mut user = current(vec![role("Cadre", "[]", r#"["hospital.manage"]"#, false)]);
        user.user.is_super_admin = true;
        assert!(!is_restricted(&user));
    }
}
