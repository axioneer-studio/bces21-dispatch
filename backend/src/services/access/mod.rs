//! Contrôle d'accès : compte connecté, pages, permissions de rôle, de grade
//! et de formation, Direction.

pub mod api_keys;
pub mod app_permissions;
pub mod autopsy;
pub mod grade_permissions;
pub mod hospital;
pub mod pages;
pub mod profile_moderation;
pub mod role_locks;
pub mod service_chief;
pub mod training_rights;

use crate::models::role::Role;
use crate::models::user::User;

/// Compte authentifié de la requête, avec ses rôles et son appartenance à la
/// Direction (calculée à chaque requête, comme avant).
#[derive(Clone, Debug)]
pub struct CurrentUser {
    pub user: User,
    pub roles: Vec<Role>,
    /// Tuile active d'un grade de la Direction.
    pub is_service_chief: bool,
}

impl CurrentUser {
    pub fn id(&self) -> i32 {
        self.user.id
    }

    /// Droits super-admin actifs (super-admin ou Direction, interrupteur allumé) :
    /// à utiliser pour tout contrôle d'accès.
    pub fn has_super_admin_rights(&self) -> bool {
        (self.user.is_super_admin || self.is_service_chief)
            && self.user.super_admin_enabled
    }

    /// Un rôle « Spectateur » : lecture seule, sauf droits super-admin.
    pub fn is_spectator(&self) -> bool {
        !self.has_super_admin_rights() && self.roles.iter().any(|role| role.read_only)
    }

    /// Le super-admin peut rallumer ses droits (statut réel, pas droits actifs).
    pub fn super_admin_available(&self) -> bool {
        self.user.is_super_admin || self.is_service_chief
    }

    /// Nom affiché dans les historiques (« Prénom Nom » RP, sinon pseudo Discord).
    pub fn display_name(&self) -> String {
        let rp: Vec<&str> = [self.user.prenom_rp.as_deref(), self.user.nom_rp.as_deref()]
            .into_iter()
            .flatten()
            .filter(|part| !part.is_empty())
            .collect();
        if rp.is_empty() {
            self.user.discord_username.clone()
        } else {
            rp.join(" ")
        }
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    use chrono::Utc;

    use super::*;

    pub fn user(id: i32) -> User {
        User {
            id,
            discord_id: id.to_string(),
            discord_username: format!("user{id}"),
            discord_avatar: None,
            prenom_rp: Some("Jean".into()),
            nom_rp: Some("Dupont".into()),
            phone: None,
            profile_message: None,
            status: Some("active".into()),
            competencies: Some("[]".into()),
            is_super_admin: false,
            super_admin_enabled: true,
            rp_name_deadline: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
            last_login_at: None,
        }
    }

    pub fn role(name: &str, pages: &str, permissions: &str, read_only: bool) -> Role {
        Role {
            id: 1,
            name: name.into(),
            pages: Some(pages.into()),
            permissions: Some(permissions.into()),
            read_only,
            created_at: Utc::now(),
        }
    }

    pub fn current(roles: Vec<Role>) -> CurrentUser {
        CurrentUser {
            user: user(1),
            roles,
            is_service_chief: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;

    #[test]
    fn super_admin_rights_follow_switch() {
        let mut current = current(vec![]);
        assert!(!current.has_super_admin_rights());
        current.user.is_super_admin = true;
        assert!(current.has_super_admin_rights());
        current.user.super_admin_enabled = false;
        assert!(!current.has_super_admin_rights());
        assert!(current.super_admin_available());
        current.user.is_super_admin = false;
        current.is_service_chief = true;
        current.user.super_admin_enabled = true;
        assert!(current.has_super_admin_rights());
    }

    #[test]
    fn spectator_unless_super_admin() {
        let mut current = current(vec![role("Spectateur", "[]", "[]", true)]);
        assert!(current.is_spectator());
        current.user.is_super_admin = true;
        assert!(!current.is_spectator());
    }
}
