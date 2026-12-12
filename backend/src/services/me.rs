//! Compte connecté : réponse de `/api/me` avec tous ses accès.

use crate::errors::AppResult;
use crate::models::avatar::UserAvatar;
use crate::services::access::CurrentUser;
use crate::services::access::app_permissions::{
    spectator_permissions, user_role_permissions,
};
use crate::services::access::grade_permissions::parse_grade_permissions;
use crate::services::access::pages::user_role_pages;
use crate::services::access::profile_moderation::user_can_moderate_profiles;
use crate::services::access::training_rights::{
    user_has_hr_access, user_training_permissions,
};
use crate::state::AppState;
use crate::views::auth::UserResponse;

pub async fn me_response(
    state: &AppState,
    current: &CurrentUser,
) -> AppResult<UserResponse> {
    let db = &state.db;
    let user = &current.user;
    let mut response = UserResponse::base(user);
    let mut grade_permissions: Option<String> = sqlx::query_scalar(
        "SELECT g.permissions FROM grades g JOIN employees e ON e.grade_id = g.id WHERE e.account_user_id = $1 LIMIT 1",
    )
    .bind(user.id)
    .fetch_optional(db)
    .await?
    .flatten();
    // Ressources humaines ne se coche pas dans un rôle : elle suit les droits RH.
    let mut page_access: Vec<String> = user_role_pages(current)
        .into_iter()
        .filter(|page| page != "human-resources")
        .collect();
    if user_has_hr_access(db, current).await? {
        page_access.push("human-resources".into());
    }
    if current.is_spectator() {
        page_access.clear();
        grade_permissions = None;
    }
    let has_tile: Option<i32> = sqlx::query_scalar(
        "SELECT id FROM employees WHERE account_user_id = $1 AND is_active LIMIT 1",
    )
    .bind(user.id)
    .fetch_optional(db)
    .await?;
    response.role_names = current.roles.iter().map(|role| role.name.clone()).collect();
    response.needs_rp_name = state.config.requires_rp_name(
        &user.discord_id,
        user.prenom_rp.as_deref(),
        user.nom_rp.as_deref(),
    );
    response.is_super_admin = current.has_super_admin_rights();
    response.super_admin_available = current.super_admin_available();
    response.is_service_chief = current.is_service_chief;
    response.has_tile = has_tile.is_some();
    response.avatar_url =
        UserAvatar::key_of(db, user.id).await?.map(|key| state.storage.public_url(&key));
    response.can_moderate_profiles = user_can_moderate_profiles(db, current).await?;
    response.super_admin_enabled = user.super_admin_enabled;
    response.page_access = page_access;
    response.is_spectator = current.is_spectator();
    response.app_permissions = if current.is_spectator() {
        spectator_permissions(current)
    } else {
        user_role_permissions(current)
    };
    response.grade_permissions = parse_grade_permissions(grade_permissions.as_deref());
    response.training_permissions = user_training_permissions(db, current).await?;
    Ok(response)
}
