//! Pages de l'application et accès à chacune.

use super::CurrentUser;

/// Pages ouvertes à tout compte validé par un admin, même sans rôle.
pub const OPEN_PAGES: [&str; 7] = [
    "dispatch",
    "crisis",
    "hospital",
    "agenda",
    "documents",
    "stock",
    "training",
];
/// Pages à cocher dans un rôle (« Pages accessibles »). Ressources humaines
/// n'en fait pas partie : elle suit le droit RH (voir `training_rights`).
pub const PAGE_KEYS: [&str; 2] = ["direction", "administration"];
/// Seules pages d'un compte spectateur, en lecture seule.
pub const SPECTATOR_PAGES: [&str; 3] = ["dispatch", "hospital", "crisis"];

pub fn is_known_page(page: &str) -> bool {
    OPEN_PAGES.contains(&page) || PAGE_KEYS.contains(&page)
}

/// Pages cochées dans l'ensemble des rôles du compte, sans doublon, dans l'ordre.
pub fn user_role_pages(user: &CurrentUser) -> Vec<String> {
    let mut pages: Vec<String> = Vec::new();
    for role in &user.roles {
        for page in role.page_list() {
            if !pages.contains(&page) {
                pages.push(page);
            }
        }
    }
    pages
}

pub fn user_has_page_access(user: &CurrentUser, page: &str) -> bool {
    if user.has_super_admin_rights() {
        return true;
    }
    if user.is_spectator() {
        return SPECTATOR_PAGES.contains(&page);
    }
    if OPEN_PAGES.contains(&page) {
        return user.user.status() == "active";
    }
    user_role_pages(user).iter().any(|p| p == page)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::access::test_support::*;

    #[test]
    fn open_pages_for_active_accounts() {
        let user = current(vec![]);
        assert!(user_has_page_access(&user, "dispatch"));
        assert!(!user_has_page_access(&user, "administration"));
    }

    #[test]
    fn role_pages_are_merged_without_duplicates() {
        let user = current(vec![
            role("A", r#"["direction", "administration"]"#, "[]", false),
            role("B", r#"["administration"]"#, "[]", false),
        ]);
        assert_eq!(user_role_pages(&user), vec!["direction", "administration"]);
        assert!(user_has_page_access(&user, "administration"));
    }

    #[test]
    fn spectator_only_sees_spectator_pages() {
        let user = current(vec![role("S", r#"["administration"]"#, "[]", true)]);
        assert!(user_has_page_access(&user, "hospital"));
        assert!(!user_has_page_access(&user, "agenda"));
        assert!(!user_has_page_access(&user, "administration"));
    }
}
