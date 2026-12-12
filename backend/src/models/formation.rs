//! Page Formation : modules, questionnaire, lignes des simulations et fiches.

use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgConnection, PgExecutor};

#[derive(Clone, Debug, FromRow)]
pub struct InternModule {
    pub id: i32,
    pub category: String,
    pub name: String,
    pub emoji: Option<String>,
    pub is_required: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Clone, Debug, FromRow)]
pub struct InternQuestion {
    pub id: i32,
    pub question: String,
    pub answer: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Clone, Debug, FromRow)]
pub struct InternCriterion {
    pub id: i32,
    pub stage: String,
    pub key: String,
    pub label: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Default, FromRow)]
pub struct InternRecord {
    pub employee_id: i32,
    pub notes: String,
    pub simulation: String,
    pub resident_simulation: String,
    pub resident_at: Option<DateTime<Utc>>,
    pub previous_grade_id: Option<i32>,
    pub completed_at: Option<DateTime<Utc>>,
    pub completed_from_grade_id: Option<i32>,
}

const MODULE_COLUMNS: &str = "id, category, name, emoji, is_required, created_at";
const RECORD_COLUMNS: &str = "employee_id, notes, simulation, resident_simulation, resident_at, previous_grade_id, \
     completed_at, completed_from_grade_id";

impl InternModule {
    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {MODULE_COLUMNS} FROM intern_modules ORDER BY id"
        )))
        .fetch_all(db)
        .await
    }

    pub async fn with_emoji(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {MODULE_COLUMNS} FROM intern_modules WHERE emoji IS NOT NULL ORDER BY id"
        )))
        .fetch_all(db)
        .await
    }

    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {MODULE_COLUMNS} FROM intern_modules WHERE id = $1"
        )))
        .bind(id)
        .fetch_optional(db)
        .await
    }

    pub async fn insert(
        db: impl PgExecutor<'_>,
        category: &str,
        name: &str,
        emoji: Option<&str>,
        is_required: bool,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "INSERT INTO intern_modules (category, name, emoji, is_required, created_at) \
             VALUES ($1, $2, $3, $4, $5) RETURNING {MODULE_COLUMNS}"
        )))
        .bind(category)
        .bind(name)
        .bind(emoji)
        .bind(is_required)
        .bind(Utc::now())
        .fetch_one(db)
        .await
    }

    pub async fn update(
        db: impl PgExecutor<'_>,
        id: i32,
        category: &str,
        name: &str,
        emoji: Option<&str>,
        is_required: bool,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE intern_modules SET category = $2, name = $3, emoji = $4, is_required = $5 \
             WHERE id = $1 RETURNING {MODULE_COLUMNS}"
        )))
        .bind(id)
        .bind(category)
        .bind(name)
        .bind(emoji)
        .bind(is_required)
        .fetch_one(db)
        .await
    }

    /// Supprime le module et les niveaux des employés.
    pub async fn delete(db: &mut PgConnection, id: i32) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM intern_module_levels WHERE module_id = $1")
            .bind(id)
            .execute(&mut *db)
            .await?;
        sqlx::query("DELETE FROM intern_modules WHERE id = $1")
            .bind(id)
            .execute(&mut *db)
            .await?;
        Ok(())
    }
}

impl InternQuestion {
    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(
            "SELECT id, question, answer, created_at FROM intern_questions ORDER BY id",
        )
        .fetch_all(db)
        .await
    }

    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(
            "SELECT id, question, answer, created_at FROM intern_questions WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(db)
        .await
    }

    pub async fn insert(
        db: impl PgExecutor<'_>,
        question: &str,
        answer: &str,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(
            "INSERT INTO intern_questions (question, answer, created_at) VALUES ($1, $2, $3) \
             RETURNING id, question, answer, created_at",
        )
        .bind(question)
        .bind(answer)
        .bind(Utc::now())
        .fetch_one(db)
        .await
    }

    pub async fn update(
        db: impl PgExecutor<'_>,
        id: i32,
        question: &str,
        answer: &str,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(
            "UPDATE intern_questions SET question = $2, answer = $3 WHERE id = $1 \
             RETURNING id, question, answer, created_at",
        )
        .bind(id)
        .bind(question)
        .bind(answer)
        .fetch_one(db)
        .await
    }

    pub async fn delete(db: &mut PgConnection, id: i32) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM intern_answers WHERE question_id = $1")
            .bind(id)
            .execute(&mut *db)
            .await?;
        sqlx::query("DELETE FROM intern_questions WHERE id = $1")
            .bind(id)
            .execute(&mut *db)
            .await?;
        Ok(())
    }
}

impl InternCriterion {
    /// Lignes des simulations, dans l'ordre de création.
    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(
            "SELECT id, stage, key, label, created_at FROM intern_simulation_criteria ORDER BY id",
        )
        .fetch_all(db)
        .await
    }

    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as("SELECT id, stage, key, label, created_at FROM intern_simulation_criteria WHERE id = $1")
            .bind(id)
            .fetch_optional(db)
            .await
    }

    pub async fn insert(
        db: impl PgExecutor<'_>,
        stage: &str,
        key: &str,
        label: &str,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(
            "INSERT INTO intern_simulation_criteria (stage, key, label, created_at) VALUES ($1, $2, $3, $4) \
             RETURNING id, stage, key, label, created_at",
        )
        .bind(stage)
        .bind(key)
        .bind(label)
        .bind(Utc::now())
        .fetch_one(db)
        .await
    }

    pub async fn rename(
        db: impl PgExecutor<'_>,
        id: i32,
        label: &str,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(
            "UPDATE intern_simulation_criteria SET label = $2 WHERE id = $1 \
             RETURNING id, stage, key, label, created_at",
        )
        .bind(id)
        .bind(label)
        .fetch_one(db)
        .await
    }

    pub async fn delete(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM intern_simulation_criteria WHERE id = $1")
            .bind(id)
            .execute(db)
            .await?;
        Ok(())
    }
}

impl InternRecord {
    pub async fn find(
        db: impl PgExecutor<'_>,
        employee_id: i32,
    ) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {RECORD_COLUMNS} FROM intern_records WHERE employee_id = $1"
        )))
        .bind(employee_id)
        .fetch_optional(db)
        .await
    }

    pub async fn for_employees(
        db: impl PgExecutor<'_>,
        ids: &[i32],
    ) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {RECORD_COLUMNS} FROM intern_records WHERE employee_id = ANY($1)"
        )))
        .bind(ids)
        .fetch_all(db)
        .await
    }

    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {RECORD_COLUMNS} FROM intern_records"
        )))
        .fetch_all(db)
        .await
    }

    /// Employés dont la fin de formation a été validée depuis la page.
    pub async fn completed_employee_ids(
        db: impl PgExecutor<'_>,
    ) -> sqlx::Result<Vec<i32>> {
        sqlx::query_scalar(
            "SELECT employee_id FROM intern_records WHERE completed_at IS NOT NULL",
        )
        .fetch_all(db)
        .await
    }

    /// Fiche de l'employé, créée vide si besoin.
    pub async fn ensure(db: impl PgExecutor<'_>, employee_id: i32) -> sqlx::Result<()> {
        let now = Utc::now();
        sqlx::query(
            "INSERT INTO intern_records (employee_id, notes, simulation, resident_simulation, created_at, updated_at) \
             VALUES ($1, '', '{}', '{}', $2, $2) ON CONFLICT (employee_id) DO NOTHING",
        )
        .bind(employee_id)
        .bind(now)
        .execute(db)
        .await?;
        Ok(())
    }

    pub async fn save(&self, db: impl PgExecutor<'_>) -> sqlx::Result<()> {
        let now = Utc::now();
        sqlx::query(
            "INSERT INTO intern_records (employee_id, notes, simulation, resident_simulation, resident_at, \
             previous_grade_id, completed_at, completed_from_grade_id, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $9) \
             ON CONFLICT (employee_id) DO UPDATE SET notes = EXCLUDED.notes, simulation = EXCLUDED.simulation, \
             resident_simulation = EXCLUDED.resident_simulation, resident_at = EXCLUDED.resident_at, \
             previous_grade_id = EXCLUDED.previous_grade_id, completed_at = EXCLUDED.completed_at, \
             completed_from_grade_id = EXCLUDED.completed_from_grade_id, updated_at = EXCLUDED.updated_at",
        )
        .bind(self.employee_id)
        .bind(&self.notes)
        .bind(&self.simulation)
        .bind(&self.resident_simulation)
        .bind(self.resident_at)
        .bind(self.previous_grade_id)
        .bind(self.completed_at)
        .bind(self.completed_from_grade_id)
        .bind(now)
        .execute(db)
        .await?;
        Ok(())
    }

    /// Fiche existante ou vide (pas encore enregistrée).
    pub async fn get_or_default(
        db: impl PgExecutor<'_>,
        employee_id: i32,
    ) -> sqlx::Result<Self> {
        Ok(Self::find(db, employee_id).await?.unwrap_or_else(|| Self {
            employee_id,
            simulation: "{}".into(),
            resident_simulation: "{}".into(),
            ..Self::default()
        }))
    }
}

/// Mentors : (interne, mentor).
pub async fn mentors_of(
    db: impl PgExecutor<'_>,
    intern_ids: &[i32],
) -> sqlx::Result<Vec<(i32, i32)>> {
    sqlx::query_as(
        "SELECT intern_id, mentor_id FROM intern_mentors WHERE intern_id = ANY($1)",
    )
    .bind(intern_ids)
    .fetch_all(db)
    .await
}

pub async fn replace_mentors(
    db: &mut PgConnection,
    intern_id: i32,
    mentor_ids: &[i32],
) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM intern_mentors WHERE intern_id = $1")
        .bind(intern_id)
        .execute(&mut *db)
        .await?;
    for mentor_id in mentor_ids {
        sqlx::query("INSERT INTO intern_mentors (intern_id, mentor_id) VALUES ($1, $2)")
            .bind(intern_id)
            .bind(mentor_id)
            .execute(&mut *db)
            .await?;
    }
    Ok(())
}

/// Niveaux : (employé, module, niveau).
pub async fn levels_of(
    db: impl PgExecutor<'_>,
    employee_ids: &[i32],
) -> sqlx::Result<Vec<(i32, i32, i32)>> {
    sqlx::query_as("SELECT employee_id, module_id, level FROM intern_module_levels WHERE employee_id = ANY($1)")
        .bind(employee_ids)
        .fetch_all(db)
        .await
}

/// Employés au niveau donné sur un module.
pub async fn employees_at_level(
    db: impl PgExecutor<'_>,
    module_id: i32,
    level: i32,
) -> sqlx::Result<Vec<i32>> {
    sqlx::query_scalar(
        "SELECT employee_id FROM intern_module_levels WHERE module_id = $1 AND level = $2",
    )
    .bind(module_id)
    .bind(level)
    .fetch_all(db)
    .await
}

/// Niveau d'un employé sur un module ; 0 retire la ligne (« Non observé »).
pub async fn set_level(
    db: impl PgExecutor<'_>,
    employee_id: i32,
    module_id: i32,
    level: i32,
) -> sqlx::Result<()> {
    if level == 0 {
        sqlx::query(
            "DELETE FROM intern_module_levels WHERE employee_id = $1 AND module_id = $2",
        )
        .bind(employee_id)
        .bind(module_id)
        .execute(db)
        .await?;
    } else {
        sqlx::query(
            "INSERT INTO intern_module_levels (employee_id, module_id, level) VALUES ($1, $2, $3) \
             ON CONFLICT (employee_id, module_id) DO UPDATE SET level = EXCLUDED.level",
        )
        .bind(employee_id)
        .bind(module_id)
        .bind(level)
        .execute(db)
        .await?;
    }
    Ok(())
}

/// Bonnes réponses : (employé, question).
pub async fn answers_of(
    db: impl PgExecutor<'_>,
    employee_ids: &[i32],
) -> sqlx::Result<Vec<(i32, i32)>> {
    sqlx::query_as(
        "SELECT employee_id, question_id FROM intern_answers WHERE employee_id = ANY($1)",
    )
    .bind(employee_ids)
    .fetch_all(db)
    .await
}

pub async fn set_answer(
    db: impl PgExecutor<'_>,
    employee_id: i32,
    question_id: i32,
    correct: bool,
) -> sqlx::Result<()> {
    if correct {
        sqlx::query(
            "INSERT INTO intern_answers (employee_id, question_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        )
        .bind(employee_id)
        .bind(question_id)
        .execute(db)
        .await?;
    } else {
        sqlx::query(
            "DELETE FROM intern_answers WHERE employee_id = $1 AND question_id = $2",
        )
        .bind(employee_id)
        .bind(question_id)
        .execute(db)
        .await?;
    }
    Ok(())
}
