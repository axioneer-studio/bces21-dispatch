//! Droits de la page Hôpital : « Gérer l'hôpital » (rôle) ou Direction (grade).

use sqlx::PgPool;

use super::CurrentUser;
use super::app_permissions::{MANAGE_HOSPITAL, user_has_app_permission};
use crate::models::employee::Employee;

pub const HOSPITAL_MANAGE_DENIED: &str =
    "Seuls la Direction et les rôles « Gérer l’hôpital » peuvent effectuer cette action.";

/// Employé lié au compte, actif ou non.
pub async fn linked_employee(
    db: &PgPool,
    user: &CurrentUser,
) -> sqlx::Result<Option<Employee>> {
    Employee::for_user(db, user.id()).await
}

pub fn is_direction(employee: Option<&Employee>) -> bool {
    employee.is_some_and(Employee::is_direction)
}

pub async fn user_can_manage_hospital(
    db: &PgPool,
    user: &CurrentUser,
) -> sqlx::Result<bool> {
    if user_has_app_permission(user, MANAGE_HOSPITAL) {
        return Ok(true);
    }
    if user.is_spectator() {
        return Ok(false);
    }
    Ok(is_direction(linked_employee(db, user).await?.as_ref()))
}
