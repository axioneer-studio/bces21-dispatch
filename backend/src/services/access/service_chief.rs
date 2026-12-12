//! Direction : employés actifs dont le grade « Fait partie de la Direction ».
//! Le compte lié à leur tuile a les droits super-admin tant qu'il a ce grade.

use sqlx::PgExecutor;

use crate::models::employee::Employee;

/// Le compte a une tuile active d'un grade de la Direction.
pub async fn is_service_chief(
    db: impl PgExecutor<'_>,
    user_id: i32,
) -> sqlx::Result<bool> {
    Employee::user_is_direction(db, user_id).await
}

/// Employés actifs de la Direction.
pub async fn chief_employees(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Employee>> {
    Employee::list_where(db, "g.is_direction IS TRUE AND e.is_active IS TRUE", "e.id")
        .await
}
