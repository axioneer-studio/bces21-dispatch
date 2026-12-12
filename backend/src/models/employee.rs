//! Employés (tuiles du Dispatch et fiches RH), avec leur grade.

use chrono::{DateTime, NaiveDate, Utc};
use sqlx::postgres::PgRow;
use sqlx::{FromRow, PgExecutor, Row};

use super::grade::{Grade, JOINED_GRADE_COLUMNS};
use crate::utils::json::string_list;

#[derive(Clone, Debug)]
pub struct Employee {
    pub id: i32,
    pub first_name: String,
    pub last_name: String,
    pub display_name: Option<String>,
    pub astreinte_validated: bool,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub arrival_date: Option<NaiveDate>,
    pub gender: Option<String>,
    pub birth_date: Option<NaiveDate>,
    pub diploma: bool,
    pub boat_license: bool,
    pub boat_license_date: Option<NaiveDate>,
    pub helicopter_license: bool,
    pub helicopter_license_date: Option<NaiveDate>,
    pub competencies: Option<String>,
    pub is_active: bool,
    pub is_temporary: bool,
    pub account_user_id: Option<i32>,
    pub grade_id: Option<i32>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// Grade chargé avec l'employé (jointure).
    pub grade: Option<Grade>,
    /// Nom Discord du compte lié.
    pub account_username: Option<String>,
}

/// Champs écrits par la fiche RH (création et modification).
#[derive(Clone, Debug, Default)]
pub struct EmployeeFields {
    pub first_name: String,
    pub last_name: String,
    pub display_name: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub arrival_date: Option<NaiveDate>,
    pub gender: Option<String>,
    pub birth_date: Option<NaiveDate>,
    pub diploma: bool,
    pub boat_license: bool,
    pub boat_license_date: Option<NaiveDate>,
    pub helicopter_license: bool,
    pub helicopter_license_date: Option<NaiveDate>,
    /// Liste déjà écrite en JSON.
    pub competencies: String,
    pub is_active: bool,
    pub grade_id: Option<i32>,
    pub account_user_id: Option<i32>,
}

/// `SELECT` d'un employé avec son grade : compléter avec `WHERE …`.
pub fn select_employees() -> String {
    format!(
        "SELECT e.id, e.first_name, e.last_name, e.display_name, e.astreinte_validated, e.phone, e.email, \
         e.arrival_date, e.gender, e.birth_date, e.diploma, e.boat_license, e.boat_license_date, \
         e.helicopter_license, e.helicopter_license_date, e.competencies, e.is_active, e.is_temporary, \
         e.account_user_id, e.grade_id, e.created_at, e.updated_at, {JOINED_GRADE_COLUMNS}, \
         (SELECT u.discord_username FROM users u WHERE u.id = e.account_user_id) AS account_username \
         FROM employees e LEFT JOIN grades g ON g.id = e.grade_id"
    )
}

impl<'r> FromRow<'r, PgRow> for Employee {
    fn from_row(row: &'r PgRow) -> sqlx::Result<Self> {
        Ok(Self {
            id: row.try_get("id")?,
            first_name: row.try_get("first_name")?,
            last_name: row.try_get::<Option<String>, _>("last_name")?.unwrap_or_default(),
            display_name: row.try_get("display_name")?,
            astreinte_validated: row
                .try_get::<Option<bool>, _>("astreinte_validated")?
                .unwrap_or(false),
            phone: row.try_get("phone")?,
            email: row.try_get("email")?,
            arrival_date: row.try_get("arrival_date")?,
            gender: row.try_get("gender")?,
            birth_date: row.try_get("birth_date")?,
            diploma: row.try_get::<Option<bool>, _>("diploma")?.unwrap_or(false),
            boat_license: row
                .try_get::<Option<bool>, _>("boat_license")?
                .unwrap_or(false),
            boat_license_date: row.try_get("boat_license_date")?,
            helicopter_license: row
                .try_get::<Option<bool>, _>("helicopter_license")?
                .unwrap_or(false),
            helicopter_license_date: row.try_get("helicopter_license_date")?,
            competencies: row.try_get("competencies")?,
            is_active: row.try_get::<Option<bool>, _>("is_active")?.unwrap_or(true),
            is_temporary: row
                .try_get::<Option<bool>, _>("is_temporary")?
                .unwrap_or(false),
            account_user_id: row.try_get("account_user_id")?,
            grade_id: row.try_get("grade_id")?,
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
            grade: Grade::from_prefixed(row)?,
            account_username: row
                .try_get::<Option<String>, _>("account_username")
                .ok()
                .flatten(),
        })
    }
}

impl Employee {
    pub fn competency_list(&self) -> Vec<String> {
        string_list(self.competencies.as_deref())
    }

    /// « Prénom Nom », sans nom vide.
    pub fn full_name(&self) -> String {
        [self.first_name.as_str(), self.last_name.as_str()]
            .iter()
            .filter(|part| !part.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn is_direction(&self) -> bool {
        self.grade.as_ref().is_some_and(|grade| grade.is_direction)
    }

    pub fn grade_name(&self) -> Option<&str> {
        self.grade.as_ref().map(|grade| grade.name.as_str())
    }

    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{} WHERE e.id = $1",
            select_employees()
        )))
        .bind(id)
        .fetch_optional(db)
        .await
    }

    /// Employé lié au compte (actif ou non).
    pub async fn for_user(
        db: impl PgExecutor<'_>,
        user_id: i32,
    ) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{} WHERE e.account_user_id = $1 LIMIT 1",
            select_employees()
        )))
        .bind(user_id)
        .fetch_optional(db)
        .await
    }

    /// Employé actif lié au compte.
    pub async fn active_for_user(
        db: impl PgExecutor<'_>,
        user_id: i32,
    ) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{} WHERE e.account_user_id = $1 AND e.is_active IS TRUE LIMIT 1",
            select_employees()
        )))
        .bind(user_id)
        .fetch_optional(db)
        .await
    }

    /// Employés selon une condition SQL écrite dans le code (jamais saisie).
    pub async fn list_where(
        db: impl PgExecutor<'_>,
        condition: &'static str,
        order: &'static str,
    ) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{} WHERE {condition} ORDER BY {order}",
            select_employees()
        )))
        .fetch_all(db)
        .await
    }

    pub async fn by_ids(db: impl PgExecutor<'_>, ids: &[i32]) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{} WHERE e.id = ANY($1) ORDER BY e.id",
            select_employees()
        )))
        .bind(ids)
        .fetch_all(db)
        .await
    }

    /// Le compte a une tuile active d'un grade de la Direction.
    pub async fn user_is_direction(
        db: impl PgExecutor<'_>,
        user_id: i32,
    ) -> sqlx::Result<bool> {
        sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM employees e JOIN grades g ON g.id = e.grade_id \
             WHERE e.account_user_id = $1 AND e.is_active IS TRUE AND g.is_direction IS TRUE)",
        )
        .bind(user_id)
        .fetch_one(db)
        .await
    }

    pub async fn user_has_active_tile(
        db: impl PgExecutor<'_>,
        user_id: i32,
    ) -> sqlx::Result<bool> {
        sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM employees WHERE account_user_id = $1 AND is_active IS TRUE)",
        )
        .bind(user_id)
        .fetch_one(db)
        .await
    }

    /// Fiche RH sous forme de champs modifiables.
    pub fn fields(&self) -> EmployeeFields {
        EmployeeFields {
            first_name: self.first_name.clone(),
            last_name: self.last_name.clone(),
            display_name: self.display_name.clone(),
            phone: self.phone.clone(),
            email: self.email.clone(),
            arrival_date: self.arrival_date,
            gender: self.gender.clone(),
            birth_date: self.birth_date,
            diploma: self.diploma,
            boat_license: self.boat_license,
            boat_license_date: self.boat_license_date,
            helicopter_license: self.helicopter_license,
            helicopter_license_date: self.helicopter_license_date,
            competencies: self.competencies.clone().unwrap_or_else(|| "[]".into()),
            is_active: self.is_active,
            grade_id: self.grade_id,
            account_user_id: self.account_user_id,
        }
    }

    /// Liste RH : actifs d'abord, puis par prénom et nom.
    pub async fn listing(
        db: impl PgExecutor<'_>,
        include_inactive: bool,
    ) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{} WHERE ($1 OR e.is_active IS TRUE) ORDER BY e.is_active DESC, e.first_name ASC, e.last_name ASC",
            select_employees()
        )))
        .bind(include_inactive)
        .fetch_all(db)
        .await
    }

    /// Autres tuiles actives (pour vérifier qu'un nom affiché est libre).
    pub async fn other_active(
        db: impl PgExecutor<'_>,
        id: i32,
    ) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{} WHERE e.is_active IS TRUE AND e.id <> $1",
            select_employees()
        )))
        .bind(id)
        .fetch_all(db)
        .await
    }

    /// Un compte (autre que l'employé donné) est déjà lié.
    pub async fn account_linked_elsewhere(
        db: impl PgExecutor<'_>,
        user_id: i32,
        except: Option<i32>,
    ) -> sqlx::Result<bool> {
        sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM employees WHERE account_user_id = $1 AND ($2::int IS NULL OR id <> $2))",
        )
        .bind(user_id)
        .bind(except)
        .fetch_one(db)
        .await
    }

    /// L'employé occupe un poste ou porte une radio au Dispatch.
    pub async fn on_dispatch(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<bool> {
        sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM dispatch_employee_assignments WHERE employee_id = $1) \
             OR EXISTS (SELECT 1 FROM dispatch_radios WHERE employee_id = $1)",
        )
        .bind(id)
        .fetch_one(db)
        .await
    }

    pub async fn insert(
        db: impl PgExecutor<'_>,
        f: &EmployeeFields,
    ) -> sqlx::Result<i32> {
        sqlx::query_scalar(
            "INSERT INTO employees (first_name, last_name, display_name, astreinte_validated, phone, email, arrival_date, \
             gender, birth_date, diploma, boat_license, boat_license_date, helicopter_license, helicopter_license_date, \
             competencies, is_active, is_temporary, account_user_id, grade_id, created_at, updated_at) \
             VALUES ($1, $2, $3, false, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, false, $16, $17, now(), now()) \
             RETURNING id",
        )
        .bind(&f.first_name)
        .bind(&f.last_name)
        .bind(&f.display_name)
        .bind(&f.phone)
        .bind(&f.email)
        .bind(f.arrival_date)
        .bind(&f.gender)
        .bind(f.birth_date)
        .bind(f.diploma)
        .bind(f.boat_license)
        .bind(f.boat_license_date)
        .bind(f.helicopter_license)
        .bind(f.helicopter_license_date)
        .bind(&f.competencies)
        .bind(f.is_active)
        .bind(f.account_user_id)
        .bind(f.grade_id)
        .fetch_one(db)
        .await
    }

    pub async fn save_fields(
        db: impl PgExecutor<'_>,
        id: i32,
        f: &EmployeeFields,
    ) -> sqlx::Result<()> {
        sqlx::query(
            "UPDATE employees SET first_name = $2, last_name = $3, display_name = $4, phone = $5, email = $6, \
             arrival_date = $7, gender = $8, birth_date = $9, diploma = $10, boat_license = $11, boat_license_date = $12, \
             helicopter_license = $13, helicopter_license_date = $14, competencies = $15, is_active = $16, \
             account_user_id = $17, grade_id = $18, updated_at = now() WHERE id = $1",
        )
        .bind(id)
        .bind(&f.first_name)
        .bind(&f.last_name)
        .bind(&f.display_name)
        .bind(&f.phone)
        .bind(&f.email)
        .bind(f.arrival_date)
        .bind(&f.gender)
        .bind(f.birth_date)
        .bind(f.diploma)
        .bind(f.boat_license)
        .bind(f.boat_license_date)
        .bind(f.helicopter_license)
        .bind(f.helicopter_license_date)
        .bind(&f.competencies)
        .bind(f.is_active)
        .bind(f.account_user_id)
        .bind(f.grade_id)
        .execute(db)
        .await
        .map(|_| ())
    }

    pub async fn set_display_name(
        db: impl PgExecutor<'_>,
        id: i32,
        name: Option<&str>,
    ) -> sqlx::Result<()> {
        sqlx::query(
            "UPDATE employees SET display_name = $2, updated_at = now() WHERE id = $1",
        )
        .bind(id)
        .bind(name)
        .execute(db)
        .await
        .map(|_| ())
    }

    pub async fn set_astreinte_validated(
        db: impl PgExecutor<'_>,
        id: i32,
        validated: bool,
    ) -> sqlx::Result<()> {
        sqlx::query(
            "UPDATE employees SET astreinte_validated = $2, updated_at = now() WHERE id = $1",
        )
        .bind(id)
        .bind(validated)
        .execute(db)
        .await
        .map(|_| ())
    }

    pub async fn set_account(
        db: impl PgExecutor<'_>,
        id: i32,
        user_id: Option<i32>,
    ) -> sqlx::Result<()> {
        sqlx::query(
            "UPDATE employees SET account_user_id = $2, updated_at = now() WHERE id = $1",
        )
        .bind(id)
        .bind(user_id)
        .execute(db)
        .await
        .map(|_| ())
    }

    pub async fn set_grade(
        db: impl PgExecutor<'_>,
        id: i32,
        grade_id: i32,
    ) -> sqlx::Result<()> {
        sqlx::query(
            "UPDATE employees SET grade_id = $2, updated_at = now() WHERE id = $1",
        )
        .bind(id)
        .bind(grade_id)
        .execute(db)
        .await
        .map(|_| ())
    }

    pub async fn set_arrival_date(
        db: impl PgExecutor<'_>,
        id: i32,
        arrival: Option<chrono::NaiveDate>,
    ) -> sqlx::Result<()> {
        sqlx::query(
            "UPDATE employees SET arrival_date = $2, updated_at = now() WHERE id = $1",
        )
        .bind(id)
        .bind(arrival)
        .execute(db)
        .await
        .map(|_| ())
    }

    /// Active ou désactive la tuile liée au compte ; `true` si une tuile existe.
    pub async fn set_active_for_account(
        db: impl PgExecutor<'_>,
        user_id: i32,
        active: bool,
    ) -> sqlx::Result<bool> {
        let updated = sqlx::query(
            "UPDATE employees SET is_active = $2, updated_at = now() WHERE account_user_id = $1",
        )
        .bind(user_id)
        .bind(active)
        .execute(db)
        .await?;
        Ok(updated.rows_affected() > 0)
    }

    pub async fn delete(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM employees WHERE id = $1")
            .bind(id)
            .execute(db)
            .await
            .map(|_| ())
    }

    pub async fn set_competencies(
        db: impl PgExecutor<'_>,
        id: i32,
        competencies: &[String],
    ) -> sqlx::Result<()> {
        sqlx::query(
            "UPDATE employees SET competencies = $1, updated_at = $2 WHERE id = $3",
        )
        .bind(crate::utils::json::py_dumps_unicode(competencies))
        .bind(Utc::now())
        .bind(id)
        .execute(db)
        .await?;
        Ok(())
    }
}
