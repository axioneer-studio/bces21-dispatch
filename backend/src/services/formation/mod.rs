//! Page Formation : une fiche par employé en formation, de la période d'essai
//! (grades « Période d'essai ») à la période de formation (grades « En
//! formation »), comme la feuille de suivi du BCES. Les règles de calcul sont
//! dans `scoring`, la gestion des modules dans `catalog`, les fiches et les
//! passages de grade dans `records`.

pub mod catalog;
pub mod records;
pub mod scoring;
pub mod stages;
pub mod thresholds;

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::Utc;
use sqlx::{PgConnection, PgPool};

use crate::errors::{AppError, AppResult};
use crate::models::employee::Employee;
use crate::models::formation::{
    self as fm, InternCriterion, InternModule, InternQuestion, InternRecord,
};
use crate::models::grade::Grade;
use crate::models::training::Training;
use crate::services::access::CurrentUser;
use crate::services::access::hospital::{is_direction, linked_employee, user_can_manage_hospital};
use crate::services::access::training_rights::{
    TRAINER, employees_with_training_permission, parse_training_permissions,
};
use crate::services::trainings::{active_employees, get_active_employee};
use crate::state::AppState;
use crate::utils::number::py_round;
use crate::views::formation::{
    FormationGradeOut, InternModuleOut, InternPersonOut, InternQuestionOut, InternRecordOut,
    InternThresholdsOut, InternsPageOut, SimulationCriterionOut,
};
use scoring::{blockers, missing_required, progress, simulation, simulation_score, status};
use stages::{TRAINING, TRIAL, employee_stage};

pub const MANAGER_DENIED: &str = "Seuls la Direction, « Gérer l’hôpital » et le Responsable du pôle Formation modifient \
     les modules, le questionnaire, les simulations et les seuils.";

// --- Droits ---

/// L'employé est Responsable d'un pôle qui donne le droit Formateur.
async fn leads_trainer_pole(db: &PgPool, employee: Option<&Employee>) -> AppResult<bool> {
    let Some(employee) = employee else {
        return Ok(false);
    };
    let led = Training::where_member_status(db, employee.id, "lead").await?;
    Ok(led.iter().any(|t| {
        parse_training_permissions(t.permissions.as_deref())
            .iter()
            .any(|p| p == TRAINER)
    }))
}

/// Direction, « Gérer l'hôpital » (super-admins compris) et Responsable d'un
/// pôle qui donne le droit Formateur.
pub async fn user_manages_formation(db: &PgPool, user: &CurrentUser) -> AppResult<bool> {
    if user_can_manage_hospital(db, user).await? {
        return Ok(true);
    }
    leads_trainer_pole(db, linked_employee(db, user).await?.as_ref()).await
}

/// Forcer un passage : Direction (super-admins compris) et Responsable du pôle
/// qui donne le droit Formateur, pas « Gérer l'hôpital ».
pub async fn user_can_force_passage(db: &PgPool, user: &CurrentUser) -> AppResult<bool> {
    if user.has_super_admin_rights() {
        return Ok(true);
    }
    let employee = linked_employee(db, user).await?;
    Ok(is_direction(employee.as_ref()) || leads_trainer_pole(db, employee.as_ref()).await?)
}

// --- Grades des passages ---

/// Grade juste au-dessus (niveau plus petit). Pour le passage de la période
/// d'essai : un grade « En formation », à défaut le plus bas d'entre eux.
fn grade_above<'a>(
    grades: &'a [Grade],
    grade: Option<&Grade>,
    training_only: bool,
) -> Option<&'a Grade> {
    let mut pool: Vec<&Grade> = grades
        .iter()
        .filter(|g| !training_only || g.is_training)
        .collect();
    pool.sort_by(|a, b| b.level.cmp(&a.level).then(a.id.cmp(&b.id)));
    if let Some(grade) = grade {
        if let Some(above) = pool.iter().find(|g| g.level < grade.level) {
            return Some(above);
        }
        if !training_only {
            return None;
        }
    }
    if training_only {
        pool.first().copied()
    } else {
        None
    }
}

/// Grade donné par le prochain passage de l'employé.
pub fn next_grade<'a>(grades: &'a [Grade], employee: &Employee) -> Option<&'a Grade> {
    match employee_stage(employee) {
        Some(TRIAL) => grade_above(grades, employee.grade.as_ref(), true),
        Some(_) => grade_above(grades, employee.grade.as_ref(), false),
        None => None,
    }
}

// --- Données d'une page ---

/// Tout ce qu'il faut pour calculer des fiches, chargé en une fois.
pub struct PageData {
    pub modules: Vec<InternModule>,
    pub questions: Vec<InternQuestion>,
    pub trial_criteria: Vec<InternCriterion>,
    pub training_criteria: Vec<InternCriterion>,
    records: HashMap<i32, InternRecord>,
    mentors: HashMap<i32, Vec<i32>>,
    levels: HashMap<i32, HashMap<i32, i32>>,
    answers: HashMap<i32, HashSet<i32>>,
    people: HashMap<i32, Employee>,
    pub thresholds: InternThresholdsOut,
    today: chrono::NaiveDate,
}

/// Lignes des simulations par étape, dans l'ordre de création.
pub async fn criteria(
    db: &mut PgConnection,
) -> sqlx::Result<(Vec<InternCriterion>, Vec<InternCriterion>)> {
    let all = InternCriterion::all(db).await?;
    let (trial, rest): (Vec<_>, Vec<_>) = all.into_iter().partition(|c| c.stage == TRIAL);
    Ok((
        trial,
        rest.into_iter().filter(|c| c.stage == TRAINING).collect(),
    ))
}

pub async fn load(state: &AppState, db: &mut PgConnection, ids: &[i32]) -> AppResult<PageData> {
    let modules = InternModule::all(&mut *db).await?;
    let questions = InternQuestion::all(&mut *db).await?;
    let (trial_criteria, training_criteria) = criteria(db).await?;
    let records = InternRecord::for_employees(&mut *db, ids)
        .await?
        .into_iter()
        .map(|r| (r.employee_id, r))
        .collect();
    let mut mentors: HashMap<i32, Vec<i32>> = HashMap::new();
    for (intern, mentor) in fm::mentors_of(&mut *db, ids).await? {
        mentors.entry(intern).or_default().push(mentor);
    }
    let mut levels: HashMap<i32, HashMap<i32, i32>> = HashMap::new();
    for (employee, module, level) in fm::levels_of(&mut *db, ids).await? {
        levels.entry(employee).or_default().insert(module, level);
    }
    let mut answers: HashMap<i32, HashSet<i32>> = HashMap::new();
    for (employee, question) in fm::answers_of(&mut *db, ids).await? {
        answers.entry(employee).or_default().insert(question);
    }
    let mentor_ids: Vec<i32> = mentors
        .values()
        .flatten()
        .copied()
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let people = Employee::by_ids(&mut *db, &mentor_ids)
        .await?
        .into_iter()
        .map(|e| (e.id, e))
        .collect();
    Ok(PageData {
        modules,
        questions,
        trial_criteria,
        training_criteria,
        records,
        mentors,
        levels,
        answers,
        people,
        thresholds: thresholds::read_thresholds(&mut *db).await?,
        today: Utc::now()
            .with_timezone(&state.config.timezone)
            .date_naive(),
    })
}

fn person(employee: &Employee) -> InternPersonOut {
    InternPersonOut {
        id: employee.id,
        name: employee.full_name(),
    }
}

/// Fiche d'un employé. `stage` : étape affichée ; `next` : grade du prochain passage.
pub fn record_out(
    employee: &Employee,
    data: &PageData,
    stage: &str,
    next: Option<&Grade>,
) -> InternRecordOut {
    let record = data.records.get(&employee.id);
    let module_ids: HashSet<i32> = data.modules.iter().map(|m| m.id).collect();
    let levels: HashMap<i32, i32> = data
        .levels
        .get(&employee.id)
        .map(|l| {
            l.iter()
                .filter(|(m, _)| module_ids.contains(m))
                .map(|(m, v)| (*m, *v))
                .collect()
        })
        .unwrap_or_default();
    let question_ids: HashSet<i32> = data.questions.iter().map(|q| q.id).collect();
    let mut answers: Vec<i32> = data
        .answers
        .get(&employee.id)
        .map(|a| a.intersection(&question_ids).copied().collect())
        .unwrap_or_default();
    answers.sort_unstable();
    let trial_keys: HashSet<String> = data.trial_criteria.iter().map(|c| c.key.clone()).collect();
    let training_keys: HashSet<String> = data
        .training_criteria
        .iter()
        .map(|c| c.key.clone())
        .collect();
    let trial_scores = simulation(record.map_or("", |r| r.simulation.as_str()), &trial_keys);
    let training_scores = simulation(
        record.map_or("", |r| r.resident_simulation.as_str()),
        &training_keys,
    );
    let grade_stage = employee_stage(employee);
    let progress = progress(&levels, &data.modules);
    let days = employee
        .arrival_date
        .map(|arrival| (data.today - arrival).num_days());
    let questionnaire = (!question_ids.is_empty())
        .then(|| py_round(answers.len() as f64 / question_ids.len() as f64 * 20.0, 1));
    let simulation_value =
        simulation_score(&trial_scores, trial_keys.len(), grade_stage != Some(TRIAL));
    let resident_value = simulation_score(
        &training_scores,
        training_keys.len(),
        grade_stage != Some(TRAINING),
    );
    let average = match (questionnaire, simulation_value) {
        (Some(q), Some(s)) => Some(py_round((q + s) / 2.0, 1)),
        _ => None,
    };
    let in_grade_stage = grade_stage == Some(stage);
    let missing = if in_grade_stage {
        missing_required(&levels, &data.modules, stage)
    } else {
        Vec::new()
    };
    let blockers = if in_grade_stage {
        let note = if stage == TRIAL {
            average
        } else {
            resident_value
        };
        blockers(
            stage,
            &progress,
            note,
            &data.thresholds,
            &missing,
            next.is_some(),
        )
    } else {
        Vec::new()
    };
    let grade_name = employee.grade.as_ref().map(|g| g.name.clone());
    InternRecordOut {
        employee_id: employee.id,
        name: employee.full_name(),
        stage: stage.to_owned(),
        grade_color: employee.grade.as_ref().map(|g| g.color.clone()),
        arrival_date: employee.arrival_date,
        days,
        mentors: data
            .mentors
            .get(&employee.id)
            .map(|ids| {
                ids.iter()
                    .filter_map(|id| data.people.get(id))
                    .map(person)
                    .collect()
            })
            .unwrap_or_default(),
        levels: levels
            .iter()
            .map(|(m, v)| (*m, *v))
            .collect::<BTreeMap<_, _>>(),
        answers,
        simulation: trial_scores,
        resident_simulation: training_scores,
        notes: record.map(|r| r.notes.clone()).unwrap_or_default(),
        questionnaire_score: questionnaire,
        simulation_score: simulation_value,
        average,
        resident_simulation_score: resident_value,
        status: (stage == TRIAL).then(|| {
            status(
                days,
                &progress,
                grade_name.as_deref(),
                data.thresholds.warning_days,
            )
        }),
        progress,
        can_pass_resident: in_grade_stage && stage == TRIAL && blockers.is_empty(),
        can_complete: in_grade_stage && stage == TRAINING && blockers.is_empty(),
        blockers,
        missing_required: missing,
        resident_at: record.and_then(|r| r.resident_at),
        next_grade_name: next.filter(|_| in_grade_stage).map(|g| g.name.clone()),
        completed_at: record.and_then(|r| r.completed_at),
        grade_name,
    }
}

/// Fiche à jour de l'employé (relu en base).
pub async fn fiche(
    state: &AppState,
    db: &mut PgConnection,
    employee_id: i32,
) -> AppResult<InternRecordOut> {
    let employee = Employee::find(&mut *db, employee_id)
        .await?
        .ok_or_else(|| AppError::not_found("Employé introuvable."))?;
    let stage = employee_stage(&employee).unwrap_or(TRAINING);
    let grades = Grade::all(&mut *db).await?;
    let data = load(state, db, &[employee.id]).await?;
    Ok(record_out(
        &employee,
        &data,
        stage,
        next_grade(&grades, &employee),
    ))
}

/// Employé actif d'un grade « Période d'essai » ou « En formation ».
pub async fn in_formation(
    db: &mut PgConnection,
    employee_id: i32,
) -> AppResult<(Employee, &'static str)> {
    let employee = get_active_employee(db, employee_id).await?;
    let Some(stage) = employee_stage(&employee) else {
        return Err(AppError::conflict(
            "Cet employé n’est ni en période d’essai ni en formation.",
        ));
    };
    Ok((employee, stage))
}

pub async fn formation_page(state: &AppState, user: &CurrentUser) -> AppResult<InternsPageOut> {
    let mut conn = state.db.acquire().await?;
    let active = active_employees(&mut conn).await?;
    let completed_ids: HashSet<i32> = InternRecord::completed_employee_ids(&mut *conn)
        .await?
        .into_iter()
        .collect();
    let is_trial = |e: &Employee| e.grade.as_ref().is_some_and(|g| g.is_trial);
    let is_training = |e: &Employee| e.grade.as_ref().is_some_and(|g| g.is_training);
    let interns: Vec<&Employee> = active.iter().filter(|e| is_trial(e)).collect();
    let residents: Vec<&Employee> = active.iter().filter(|e| is_training(e)).collect();
    let completed: Vec<&Employee> = active
        .iter()
        .filter(|e| completed_ids.contains(&e.id) && employee_stage(e).is_none())
        .collect();
    let ids: Vec<i32> = interns
        .iter()
        .chain(&residents)
        .chain(&completed)
        .map(|e| e.id)
        .collect();
    let data = load(state, &mut conn, &ids).await?;
    let grades = Grade::all(&mut *conn).await?;
    drop(conn);
    let trainers = employees_with_training_permission(&state.db, TRAINER).await?;
    Ok(InternsPageOut {
        modules: data.modules.iter().map(InternModuleOut::from).collect(),
        questions: data.questions.iter().map(InternQuestionOut::from).collect(),
        criteria: data
            .trial_criteria
            .iter()
            .map(SimulationCriterionOut::from)
            .collect(),
        resident_criteria: data
            .training_criteria
            .iter()
            .map(SimulationCriterionOut::from)
            .collect(),
        interns: interns
            .iter()
            .map(|e| record_out(e, &data, TRIAL, next_grade(&grades, e)))
            .collect(),
        residents: residents
            .iter()
            .map(|e| record_out(e, &data, TRAINING, next_grade(&grades, e)))
            .collect(),
        completed: completed
            .iter()
            .map(|e| record_out(e, &data, TRAINING, None))
            .collect(),
        trainers: trainers.iter().map(person).collect(),
        trial_grades: grades
            .iter()
            .filter(|g| g.is_trial)
            .map(FormationGradeOut::from)
            .collect(),
        training_grades: grades
            .iter()
            .filter(|g| g.is_training)
            .map(FormationGradeOut::from)
            .collect(),
        thresholds: data.thresholds,
        can_manage: user_manages_formation(&state.db, user).await?,
        can_force: user_can_force_passage(&state.db, user).await?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grade(id: i32, level: i32, trial: bool, training: bool) -> Grade {
        Grade {
            id,
            name: format!("G{id}"),
            level,
            color: String::new(),
            permissions: None,
            is_direction: false,
            google_sheets_info_enabled: false,
            is_trial: trial,
            is_training: training,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    #[test]
    fn next_grades_follow_levels() {
        let grades = vec![
            grade(1, 10, true, false),
            grade(2, 8, false, true),
            grade(3, 6, false, true),
            grade(4, 4, false, false),
        ];
        // Période d'essai : le grade « En formation » juste au-dessus.
        assert_eq!(
            grade_above(&grades, Some(&grades[0]), true).map(|g| g.id),
            Some(2)
        );
        // Rien au-dessus parmi « En formation » : le plus bas d'entre eux.
        assert_eq!(
            grade_above(&grades, Some(&grades[3]), true).map(|g| g.id),
            Some(2)
        );
        // Fin de formation : n'importe quel grade juste au-dessus.
        assert_eq!(
            grade_above(&grades, Some(&grades[2]), false).map(|g| g.id),
            Some(4)
        );
        assert_eq!(
            grade_above(&grades, Some(&grades[3]), false).map(|g| g.id),
            None
        );
    }
}
