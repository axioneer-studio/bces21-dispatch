//! Rôles applicatifs : pages, permissions et mode spectateur.

use std::collections::BTreeSet;

use super::{LAST_ADMIN, accounts, ensure_unlocked, is_app_admin};
use crate::errors::{AppError, AppResult, is_unique_violation};
use crate::models::role::Role;
use crate::services::access::CurrentUser;
use crate::services::access::app_permissions::{
    APP_PERMISSION_CATALOG, SPECTATOR_PERMISSIONS, is_app_permission, parse_app_permissions,
};
use crate::services::access::pages::PAGE_KEYS;
use crate::services::access::role_locks::{is_restricted, locked_pages, locked_permissions};
use crate::state::AppState;
use crate::utils::json::py_dumps;
use crate::utils::patch::Patch;
use crate::views::administration::{AppPermissionOut, RoleLocksOut, RoleOut};

const ROLE_EXISTS: &str = "Ce rôle existe déjà.";

/// Changements demandés sur un rôle (champs absents : inchangés).
pub struct RoleChanges {
    pub name: Patch<String>,
    pub pages: Patch<Vec<String>>,
    pub permissions: Patch<Vec<String>>,
    pub read_only: Patch<bool>,
}

fn role_out(role: &Role, users_count: i64) -> RoleOut {
    RoleOut {
        id: role.id,
        name: role.name.clone(),
        pages: role.page_list(),
        permissions: parse_app_permissions(role.permissions.as_deref()),
        read_only: role.read_only,
        users_count,
    }
}

fn dedup(values: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for value in values {
        if !out.contains(value) {
            out.push(value.clone());
        }
    }
    out
}

fn unknown(values: &[String], known: impl Fn(&str) -> bool) -> Vec<String> {
    values
        .iter()
        .filter(|v| !known(v))
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

pub fn validate_pages(pages: Option<&[String]>) -> AppResult<Vec<String>> {
    let pages = pages.unwrap_or_default();
    let unknown = unknown(pages, |p| PAGE_KEYS.contains(&p));
    if !unknown.is_empty() {
        return Err(AppError::unprocessable(format!(
            "Pages inconnues : {}.",
            unknown.join(", ")
        )));
    }
    Ok(dedup(pages))
}

pub fn validate_permissions(permissions: Option<&[String]>) -> AppResult<Vec<String>> {
    let permissions = permissions.unwrap_or_default();
    let unknown = unknown(permissions, is_app_permission);
    if !unknown.is_empty() {
        return Err(AppError::unprocessable(format!(
            "Permissions inconnues : {}.",
            unknown.join(", ")
        )));
    }
    Ok(dedup(permissions))
}

fn spectator_only(permissions: Vec<String>) -> Vec<String> {
    permissions
        .into_iter()
        .filter(|p| SPECTATOR_PERMISSIONS.contains(&p.as_str()))
        .collect()
}

fn set_of(values: &[String]) -> BTreeSet<String> {
    values.iter().cloned().collect()
}

fn role_not_found() -> AppError {
    AppError::not_found("Rôle introuvable.")
}

pub async fn list_roles(state: &AppState) -> AppResult<Vec<RoleOut>> {
    let counts = Role::user_counts(&state.db).await?;
    Ok(Role::all(&state.db)
        .await?
        .iter()
        .map(|r| role_out(r, counts.get(&r.id).copied().unwrap_or(0)))
        .collect())
}

pub fn list_app_permissions() -> Vec<AppPermissionOut> {
    APP_PERMISSION_CATALOG
        .iter()
        .map(|(key, label)| AppPermissionOut {
            key: (*key).to_owned(),
            label: (*label).to_owned(),
            spectator: SPECTATOR_PERMISSIONS.contains(key),
        })
        .collect()
}

pub fn role_locks(user: &CurrentUser) -> RoleLocksOut {
    RoleLocksOut {
        user_id: user.id(),
        permissions: locked_permissions(user).into_iter().collect(),
        pages: locked_pages(user).into_iter().collect(),
        own_roles: is_restricted(user),
    }
}

pub async fn create_role(
    state: &AppState,
    name: &str,
    pages: &[String],
    permissions: &[String],
    read_only: bool,
    current: &CurrentUser,
) -> AppResult<RoleOut> {
    // Un rôle Spectateur ne donne aucune page, et seulement les permissions
    // qui passent le mode spectateur.
    let pages = if read_only {
        Vec::new()
    } else {
        validate_pages(Some(pages))?
    };
    let mut permissions = validate_permissions(Some(permissions))?;
    if read_only {
        permissions = spectator_only(permissions);
    }
    ensure_unlocked(
        current,
        "donner {} à un rôle",
        &set_of(&permissions),
        &set_of(&pages),
    )?;
    let name = name.trim();
    if Role::name_taken(&state.db, name, None).await? {
        return Err(AppError::conflict(ROLE_EXISTS));
    }
    match Role::insert(
        &state.db,
        name,
        &py_dumps(&pages),
        &py_dumps(&permissions),
        read_only,
    )
    .await
    {
        Ok(role) => Ok(role_out(&role, 0)),
        Err(error) if is_unique_violation(&error) => Err(AppError::conflict(ROLE_EXISTS)),
        Err(error) => Err(error.into()),
    }
}

/// Reste-t-il un administrateur actif sans ce rôle ?
async fn admin_remains_without(
    state: &AppState,
    current: &CurrentUser,
    role_id: i32,
) -> AppResult<(bool, bool)> {
    let all = accounts(state, current).await?;
    let role_has_users = all.iter().any(|u| u.roles.iter().any(|r| r.id == role_id));
    let admin_remains = all.iter().any(|u| {
        u.user.status() == "active"
            && (u.user.is_super_admin
                || u.roles.iter().any(|r| {
                    r.id != role_id && r.page_list().iter().any(|p| p == "administration")
                }))
    });
    Ok((role_has_users, admin_remains))
}

/// Passer un rôle en Spectateur retire Administration à ses comptes : il doit
/// rester un administrateur actif en dehors de ce rôle.
async fn ensure_admin_outside_role(
    state: &AppState,
    current: &CurrentUser,
    role_id: i32,
) -> AppResult<()> {
    let all = accounts(state, current).await?;
    let admins: Vec<&CurrentUser> = all
        .iter()
        .filter(|u| u.user.status() == "active" && is_app_admin(u))
        .collect();
    if !admins.is_empty()
        && admins
            .iter()
            .all(|u| !u.user.is_super_admin && u.roles.iter().any(|r| r.id == role_id))
    {
        return Err(AppError::conflict(LAST_ADMIN));
    }
    Ok(())
}

pub async fn update_role(
    state: &AppState,
    role_id: i32,
    changes: RoleChanges,
    current: &CurrentUser,
) -> AppResult<RoleOut> {
    let mut role = Role::find(&state.db, role_id)
        .await?
        .ok_or_else(role_not_found)?;
    let RoleChanges {
        name,
        mut pages,
        mut permissions,
        read_only,
    } = changes;
    // `read_only: null` ne change rien.
    let read_only = match read_only {
        Patch::Value(value) => Some(value),
        _ => None,
    };
    if read_only.unwrap_or(role.read_only) {
        pages = Patch::Value(Vec::new());
        let base = match &permissions {
            Patch::Value(list) => list.clone(),
            _ => parse_app_permissions(role.permissions.as_deref()),
        };
        permissions = Patch::Value(spectator_only(base));
    }
    if read_only == Some(true) && !role.read_only {
        ensure_admin_outside_role(state, current, role_id).await?;
    }
    match name {
        Patch::Value(name) => {
            let name = name.trim().to_owned();
            if Role::name_taken(&state.db, &name, Some(role_id)).await? {
                return Err(AppError::conflict(ROLE_EXISTS));
            }
            role.name = name;
        }
        // Nom obligatoire en base.
        Patch::Null => return Err(AppError::conflict(ROLE_EXISTS)),
        Patch::Missing => {}
    }
    if pages.is_set() {
        let next_pages = validate_pages(pages.into_value().as_deref())?;
        let previous = role.page_list();
        let changed: BTreeSet<String> = set_of(&next_pages)
            .symmetric_difference(&set_of(&previous))
            .cloned()
            .collect();
        ensure_unlocked(
            current,
            "changer {} sur un rôle",
            &BTreeSet::new(),
            &changed,
        )?;
        if previous.iter().any(|p| p == "administration")
            && !next_pages.iter().any(|p| p == "administration")
        {
            let (role_has_users, admin_remains) =
                admin_remains_without(state, current, role_id).await?;
            if role_has_users && !admin_remains {
                return Err(AppError::conflict(LAST_ADMIN));
            }
        }
        role.pages = Some(py_dumps(&next_pages));
    }
    if permissions.is_set() {
        let next = validate_permissions(permissions.into_value().as_deref())?;
        let previous = parse_app_permissions(role.permissions.as_deref());
        let changed: BTreeSet<String> = set_of(&next)
            .symmetric_difference(&set_of(&previous))
            .cloned()
            .collect();
        ensure_unlocked(
            current,
            "changer {} sur un rôle",
            &changed,
            &BTreeSet::new(),
        )?;
        role.permissions = Some(py_dumps(&next));
    }
    if let Some(value) = read_only {
        role.read_only = value;
    }
    match role.save(&state.db).await {
        Ok(()) => {}
        Err(error) if is_unique_violation(&error) => return Err(AppError::conflict(ROLE_EXISTS)),
        Err(error) => return Err(error.into()),
    }
    let count = Role::user_count(&state.db, role_id).await?;
    Ok(role_out(&role, count))
}

pub async fn delete_role(state: &AppState, role_id: i32, current: &CurrentUser) -> AppResult<()> {
    let role = Role::find(&state.db, role_id)
        .await?
        .ok_or_else(role_not_found)?;
    let pages = role.page_list();
    ensure_unlocked(
        current,
        "supprimer un rôle qui donne {}",
        &set_of(&parse_app_permissions(role.permissions.as_deref())),
        &set_of(&pages),
    )?;
    if pages.iter().any(|p| p == "administration") {
        let (_, admin_remains) = admin_remains_without(state, current, role_id).await?;
        if !admin_remains {
            return Err(AppError::conflict(
                "Impossible de supprimer le dernier rôle administrateur actif.",
            ));
        }
    }
    let mut tx = state.db.begin().await?;
    Role::delete(&mut tx, role_id).await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_pages_are_listed_sorted() {
        let error =
            validate_pages(Some(&["zeta".into(), "direction".into(), "alpha".into()])).unwrap_err();
        assert_eq!(error.detail(), Some("Pages inconnues : alpha, zeta."));
        assert_eq!(
            validate_pages(Some(&["direction".into(), "direction".into()])).unwrap(),
            vec!["direction"]
        );
        assert!(validate_pages(None).unwrap().is_empty());
    }

    #[test]
    fn unknown_permissions_are_refused() {
        let error = validate_permissions(Some(&["nope".into()])).unwrap_err();
        assert_eq!(error.detail(), Some("Permissions inconnues : nope."));
    }

    #[test]
    fn spectator_roles_keep_only_spectator_permissions() {
        assert_eq!(
            spectator_only(vec!["hospital.manage".into(), "patients.admit".into()]),
            vec!["patients.admit"]
        );
    }
}
