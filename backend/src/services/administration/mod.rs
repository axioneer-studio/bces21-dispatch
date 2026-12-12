//! Administration : comptes, rôles, paramètres et Google Sheets.

pub mod roles;
pub mod settings;
pub mod users;

use std::collections::{BTreeSet, HashMap};

use crate::errors::{AppError, AppResult};
use crate::models::role::Role;
use crate::models::user::User;
use crate::services::access::CurrentUser;
use crate::services::access::pages::user_has_page_access;
use crate::services::access::role_locks::locked_labels;
use crate::state::AppState;

pub const LAST_ADMIN: &str = "Impossible de retirer le dernier administrateur actif.";

/// Administrateur de l'application : super-admin ou page Administration.
pub fn is_app_admin(user: &CurrentUser) -> bool {
    user.user.is_super_admin || user_has_page_access(user, "administration")
}

/// Tous les comptes avec leurs rôles. Seul le compte connecté garde son
/// appartenance à la Direction (calculée à la requête).
pub async fn accounts(
    state: &AppState,
    current: &CurrentUser,
) -> AppResult<Vec<CurrentUser>> {
    let users = User::all_newest_first(&state.db).await?;
    let ids: Vec<i32> = users.iter().map(|u| u.id).collect();
    let mut roles: HashMap<i32, Vec<Role>> = HashMap::new();
    for (user_id, role) in Role::for_users(&state.db, &ids).await? {
        roles.entry(user_id).or_default().push(role);
    }
    Ok(users
        .into_iter()
        .map(|user| CurrentUser {
            is_service_chief: user.id == current.id() && current.is_service_chief,
            roles: roles.remove(&user.id).unwrap_or_default(),
            user,
        })
        .collect())
}

/// Le compte `target` doit laisser au moins un autre administrateur actif.
pub fn ensure_another_admin_remains(
    all: &[CurrentUser],
    target: &CurrentUser,
) -> AppResult<()> {
    if !is_app_admin(target) {
        return Ok(());
    }
    if all
        .iter()
        .any(|u| u.id() != target.id() && is_app_admin(u) && u.user.status() == "active")
    {
        return Ok(());
    }
    Err(AppError::conflict(LAST_ADMIN))
}

pub fn refuse_locked(action: &str) -> AppError {
    AppError::forbidden(format!(
        "Vous avez « Gérer l’hôpital » : vous ne pouvez pas {action}."
    ))
}

/// Refuse de changer ce que le compte ne peut pas toucher ; `{}` dans
/// `action` reçoit les libellés concernés.
pub fn ensure_unlocked(
    current: &CurrentUser,
    action: &str,
    permissions: &BTreeSet<String>,
    pages: &BTreeSet<String>,
) -> AppResult<()> {
    let labels = locked_labels(current, permissions, pages);
    if labels.is_empty() {
        return Ok(());
    }
    Err(refuse_locked(&action.replace("{}", &labels.join(" et "))))
}
