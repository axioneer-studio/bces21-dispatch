//! Comptes : rôles, super-admin, activation, suppression et inscriptions.

use std::collections::{BTreeSet, HashSet};

use super::{
    accounts, ensure_another_admin_remains, ensure_unlocked, is_app_admin, refuse_locked,
};
use crate::errors::{AppError, AppResult};
use crate::models::employee::Employee;
use crate::models::role::Role;
use crate::models::user::{User, UserWithRoles};
use crate::services::access::CurrentUser;
use crate::services::access::pages::user_has_page_access;
use crate::services::access::role_locks::is_restricted;
use crate::services::access::service_chief::chief_employees;
use crate::services::account_cleanup::detach_accounts;
use crate::services::background::delete_stored_object;
use crate::services::dispatch::push_employees_changed;
use crate::state::AppState;
use crate::views::administration::AdminUserOut;

fn user_not_found() -> AppError {
    AppError::not_found("Utilisateur introuvable.")
}

fn admin_user_out(
    state: &AppState,
    account: &CurrentUser,
    chiefs: &HashSet<i32>,
) -> AdminUserOut {
    let u = &account.user;
    AdminUserOut {
        id: u.id,
        discord_username: u.discord_username.clone(),
        first_name: u.prenom_rp.clone(),
        last_name: u.nom_rp.clone(),
        status: u.status().to_owned(),
        role_ids: account.roles.iter().map(|r| r.id).collect(),
        role_names: account.roles.iter().map(|r| r.name.clone()).collect(),
        is_super_admin: u.is_super_admin,
        super_admin_enabled: u.super_admin_enabled,
        is_service_chief: chiefs.contains(&u.id),
        is_dev: state.config.discord_dev_user_ids.contains(&u.discord_id),
        is_staff_21: state.config.discord_staff_21_user_ids.contains(&u.discord_id),
        created_at: u.created_at,
    }
}

/// Compte cible tel que vu par les contrôles (Direction : seulement le compte connecté).
async fn target(
    state: &AppState,
    current: &CurrentUser,
    id: i32,
) -> AppResult<CurrentUser> {
    let loaded = UserWithRoles::load(&state.db, id).await?.ok_or_else(user_not_found)?;
    Ok(CurrentUser {
        is_service_chief: id == current.id() && current.is_service_chief,
        user: loaded.user,
        roles: loaded.roles,
    })
}

pub async fn list_users(
    state: &AppState,
    current: &CurrentUser,
) -> AppResult<Vec<AdminUserOut>> {
    let chiefs: HashSet<i32> = chief_employees(&state.db)
        .await?
        .into_iter()
        .filter_map(|e| e.account_user_id)
        .collect();
    Ok(accounts(state, current)
        .await?
        .iter()
        .map(|a| admin_user_out(state, a, &chiefs))
        .collect())
}

/// Remplace les rôles du compte : il cumule les pages et permissions de chacun.
pub async fn update_user_roles(
    state: &AppState,
    user_id: i32,
    role_ids: &[i32],
    current: &CurrentUser,
) -> AppResult<AdminUserOut> {
    let target = target(state, current, user_id).await?;
    let mut ids: Vec<i32> = Vec::new();
    for id in role_ids {
        if !ids.contains(id) {
            ids.push(*id);
        }
    }
    let next_roles = if ids.is_empty() {
        Vec::new()
    } else {
        Role::by_ids(&state.db, &ids).await?
    };
    if next_roles.len() != ids.len() {
        return Err(AppError::not_found("Rôle introuvable."));
    }
    let current_ids: HashSet<i32> = target.roles.iter().map(|r| r.id).collect();
    let changed: Vec<&Role> = next_roles
        .iter()
        .filter(|r| !current_ids.contains(&r.id))
        .chain(target.roles.iter().filter(|r| !ids.contains(&r.id)))
        .collect();
    if !changed.is_empty() && target.id() == current.id() && is_restricted(current) {
        return Err(refuse_locked("changer vos propres rôles"));
    }
    for role in &changed {
        let pages: BTreeSet<String> = role.page_list().into_iter().collect();
        ensure_unlocked(
            current,
            "donner ou retirer un rôle qui donne {}",
            &BTreeSet::new(),
            &pages,
        )?;
    }
    // Un rôle Spectateur l'emporte sur les autres : il retire Administration.
    let keeps_admin = target.user.is_super_admin
        || (!next_roles.iter().any(|r| r.read_only)
            && next_roles
                .iter()
                .any(|r| r.page_list().iter().any(|p| p == "administration")));
    if is_app_admin(&target) && !keeps_admin {
        ensure_another_admin_remains(&accounts(state, current).await?, &target)?;
    }
    let mut tx = state.db.begin().await?;
    Role::set_for_user(&mut tx, user_id, &ids).await?;
    tx.commit().await?;
    let reloaded = self::target(state, current, user_id).await?;
    Ok(admin_user_out(state, &reloaded, &HashSet::new()))
}

pub async fn update_super_admin(
    state: &AppState,
    user_id: i32,
    is_super_admin: bool,
    current: &CurrentUser,
) -> AppResult<()> {
    let target = target(state, current, user_id).await?;
    if target.user.is_super_admin
        && !is_super_admin
        && !user_has_page_access(&target, "administration")
    {
        ensure_another_admin_remains(&accounts(state, current).await?, &target)?;
    }
    User::set_super_admin(
        &state.db,
        user_id,
        is_super_admin,
        is_super_admin && !target.user.is_super_admin,
    )
    .await?;
    Ok(())
}

/// Active ou désactive le compte ; renvoie le message de réponse.
pub async fn set_user_activation(
    state: &AppState,
    user_id: i32,
    is_active: bool,
    current: &CurrentUser,
) -> AppResult<&'static str> {
    let target = target(state, current, user_id).await?;
    if target.id() == current.id() && !is_active {
        return Err(AppError::conflict(
            "Vous ne pouvez pas désactiver votre propre compte.",
        ));
    }
    let status = target.user.status.as_deref();
    if status == Some("pending") {
        return Err(AppError::conflict(
            "Validez ou refusez d’abord la demande d’inscription.",
        ));
    }
    if !is_active && status == Some("active") {
        ensure_another_admin_remains(&accounts(state, current).await?, &target)?;
    }
    User::set_status(
        &state.db,
        user_id,
        if is_active {
            "active"
        } else {
            "disabled"
        },
    )
    .await?;
    if !is_active {
        state.realtime.revoke_user(user_id).await;
    }
    Ok(if is_active {
        "Compte activé."
    } else {
        "Compte désactivé."
    })
}

pub async fn delete_user(
    state: &AppState,
    user_id: i32,
    current: &CurrentUser,
) -> AppResult<()> {
    let target = target(state, current, user_id).await?;
    if target.id() == current.id() {
        return Err(AppError::conflict(
            "Vous ne pouvez pas supprimer votre propre compte.",
        ));
    }
    ensure_another_admin_remains(&accounts(state, current).await?, &target)?;
    let mut tx = state.db.begin().await?;
    let (avatar_keys, tile_unlinked) = detach_accounts(&mut tx, &[user_id]).await?;
    User::delete(&mut *tx, user_id).await?;
    tx.commit().await?;
    for key in avatar_keys {
        delete_stored_object(state, &key).await;
    }
    state.realtime.revoke_user(user_id).await;
    if tile_unlinked {
        push_employees_changed(state).await;
    }
    Ok(())
}

async fn pending_target(state: &AppState, user_id: i32) -> AppResult<User> {
    match User::find(&state.db, user_id).await? {
        Some(user) if user.status.as_deref() == Some("pending") => Ok(user),
        _ => Err(AppError::not_found("Demande en attente introuvable.")),
    }
}

/// Valide (ou refuse) l'inscription ; la tuile liée suit.
pub async fn decide_registration(
    state: &AppState,
    user_id: i32,
    approve: bool,
) -> AppResult<String> {
    let target = pending_target(state, user_id).await?;
    let mut tx = state.db.begin().await?;
    User::set_status(
        &mut *tx,
        user_id,
        if approve {
            "active"
        } else {
            "rejected"
        },
    )
    .await?;
    let has_tile = Employee::set_active_for_account(&mut *tx, user_id, approve).await?;
    tx.commit().await?;
    if has_tile {
        push_employees_changed(state).await;
    }
    Ok(if approve {
        format!("{} validé.", target.discord_username)
    } else {
        format!("Demande de {} refusée.", target.discord_username)
    })
}
