//! Révocation du surnom et de l'image de profil d'un employé : Direction et
//! super-admins seulement.

use sqlx::PgPool;

use super::CurrentUser;
use crate::models::employee::Employee;

pub const PROFILE_MODERATOR_DENIED: &str = "Réservé à la Direction et aux super-admins.";

pub async fn user_can_moderate_profiles(db: &PgPool, user: &CurrentUser) -> sqlx::Result<bool> {
    if user.has_super_admin_rights() {
        return Ok(true);
    }
    Ok(Employee::active_for_user(db, user.id())
        .await?
        .is_some_and(|e| e.is_direction()))
}
