//! Fiches de formation : arrivée, notes, mentors, simulations, niveaux,
//! questionnaire et passages de grade (avec leur annulation).

use std::collections::{HashMap, HashSet};

use chrono::{NaiveDate, Utc};
use serde_json::Value;
use sqlx::PgConnection;

use super::scoring::{max_level, max_level_of_stage};
use super::stages::{TRAINING, TRIAL, employee_stage, module_stage};
use super::{criteria, fiche, in_formation, load, next_grade, record_out, user_can_force_passage};
use crate::errors::{AppError, AppResult};
use crate::models::employee::Employee;
use crate::models::formation::{self as fm, InternModule, InternQuestion, InternRecord};
use crate::models::grade::Grade;
use crate::services::access::CurrentUser;
use crate::services::access::training_rights::{TRAINER, employees_with_training_permission};
use crate::services::competencies;
use crate::services::dispatch::push_employees_changed;
use crate::services::trainings::get_active_employee;
use crate::state::AppState;
use crate::utils::json::py_dumps;
use crate::utils::patch::Patch;
use crate::views::formation::InternRecordOut;

/// Changements d'une fiche (champs absents ou nuls : inchangés, sauf l'arrivée).
pub struct RecordChanges {
    pub arrival_date: Patch<NaiveDate>,
    pub notes: Option<String>,
    pub mentor_ids: Option<Vec<i32>>,
    pub simulation: Option<Vec<(String, i64)>>,
    pub resident_simulation: Option<Vec<(String, i64)>>,
}

/// Notes de 1 à 5 ; celles d'une ligne supprimée entre-temps sont ignorées.
async fn checked_scores(
    db: &mut PgConnection,
    scores: &[(String, i64)],
    stage: &str,
) -> AppResult<String> {
    if scores.iter().any(|(_, s)| !(1..=5).contains(s)) {
        return Err(AppError::unprocessable(
            "Chaque ligne de la simulation se note de 1 à 5.",
        ));
    }
    let (trial, training) = criteria(db).await?;
    let keys: HashSet<String> = if stage == TRIAL { trial } else { training }
        .into_iter()
        .map(|c| c.key)
        .collect();
    let kept: serde_json::Map<String, Value> = scores
        .iter()
        .filter(|(k, _)| keys.contains(k))
        .map(|(k, s)| (k.clone(), Value::from(*s)))
        .collect();
    Ok(py_dumps(&kept))
}

pub async fn update_record(
    state: &AppState,
    employee_id: i32,
    changes: RecordChanges,
) -> AppResult<InternRecordOut> {
    let mut tx = state.db.begin().await?;
    let (employee, stage) = in_formation(&mut tx, employee_id).await?;
    let mut record = InternRecord::get_or_default(&mut *tx, employee.id).await?;
    let mut employees_changed = false;
    if changes.arrival_date.is_set() {
        Employee::set_arrival_date(&mut *tx, employee.id, changes.arrival_date.into_value())
            .await?;
        employees_changed = true;
    }
    if let Some(notes) = changes.notes {
        record.notes = notes.trim().to_owned();
    }
    if let Some(ids) = changes.mentor_ids {
        let trainers: HashSet<i32> = employees_with_training_permission(&state.db, TRAINER)
            .await?
            .iter()
            .map(|e| e.id)
            .collect();
        let mut mentor_ids: Vec<i32> = Vec::new();
        for id in ids {
            if !mentor_ids.contains(&id) {
                mentor_ids.push(id);
            }
        }
        if mentor_ids.iter().any(|id| !trainers.contains(id)) {
            return Err(AppError::unprocessable("Un mentor doit être un formateur."));
        }
        if mentor_ids.contains(&employee.id) {
            return Err(AppError::unprocessable(
                "Un employé ne peut pas être son propre mentor.",
            ));
        }
        fm::replace_mentors(&mut tx, employee.id, &mentor_ids).await?;
    }
    for (scores, key_stage) in [
        (changes.simulation, TRIAL),
        (changes.resident_simulation, TRAINING),
    ] {
        let Some(scores) = scores else { continue };
        if stage != key_stage {
            return Err(AppError::conflict(
                "Cette simulation n’est pas celle de l’étape de l’employé.",
            ));
        }
        let stored = checked_scores(&mut tx, &scores, key_stage).await?;
        if key_stage == TRIAL {
            record.simulation = stored;
        } else {
            record.resident_simulation = stored;
        }
    }
    record.save(&mut *tx).await?;
    tx.commit().await?;
    if employees_changed {
        push_employees_changed(state).await;
    }
    fiche(state, &mut *state.db.acquire().await?, employee.id).await
}

/// Niveau sur un module de l'étape ; au plus haut, l'emoji du module rejoint
/// les compétences, en dessous il les quitte.
pub async fn set_module_level(
    state: &AppState,
    employee_id: i32,
    module_id: i32,
    level: i32,
) -> AppResult<InternRecordOut> {
    let mut tx = state.db.begin().await?;
    let (mut employee, stage) = in_formation(&mut tx, employee_id).await?;
    let module = InternModule::find(&mut *tx, module_id)
        .await?
        .ok_or_else(|| AppError::not_found("Module introuvable."))?;
    if module_stage(&module) != stage {
        return Err(AppError::conflict(
            "Ce module n’est pas de l’étape de l’employé.",
        ));
    }
    let max = max_level(&module);
    if level > max {
        return Err(AppError::unprocessable(format!(
            "Ce module se note de 0 à {max}."
        )));
    }
    InternRecord::ensure(&mut *tx, employee.id).await?;
    fm::set_level(&mut *tx, employee.id, module.id, level).await?;
    let changed = match &module.emoji {
        Some(emoji) if level == max => competencies::give(&mut tx, &mut employee, emoji).await?,
        Some(emoji) => competencies::take(&mut tx, &mut employee, emoji).await?,
        None => false,
    };
    tx.commit().await?;
    if changed {
        push_employees_changed(state).await;
    }
    fiche(state, &mut *state.db.acquire().await?, employee.id).await
}

pub async fn set_answer(
    state: &AppState,
    employee_id: i32,
    question_id: i32,
    correct: bool,
) -> AppResult<InternRecordOut> {
    let mut tx = state.db.begin().await?;
    let (employee, stage) = in_formation(&mut tx, employee_id).await?;
    if stage != TRIAL {
        return Err(AppError::conflict(
            "Le questionnaire se remplit pendant la période d’essai.",
        ));
    }
    if InternQuestion::find(&mut *tx, question_id).await?.is_none() {
        return Err(AppError::not_found("Question introuvable."));
    }
    InternRecord::ensure(&mut *tx, employee.id).await?;
    fm::set_answer(&mut *tx, employee.id, question_id, correct).await?;
    tx.commit().await?;
    fiche(state, &mut *state.db.acquire().await?, employee.id).await
}

// --- Passages de grade ---

/// Donne (`present`) les emojis des modules de l'étape au plus haut, ou retire
/// tous ceux de l'étape.
async fn stage_emojis(
    db: &mut PgConnection,
    employee: &mut Employee,
    stage: &str,
    present: bool,
) -> AppResult<()> {
    let modules = InternModule::with_emoji(&mut *db).await?;
    let levels: HashMap<i32, i32> = fm::levels_of(&mut *db, &[employee.id])
        .await?
        .into_iter()
        .map(|(_, module, level)| (module, level))
        .collect();
    for module in modules.iter().filter(|m| module_stage(m) == stage) {
        let Some(emoji) = &module.emoji else { continue };
        if present && levels.get(&module.id) == Some(&max_level_of_stage(stage)) {
            competencies::give(db, employee, emoji).await?;
        } else if !present {
            competencies::take(db, employee, emoji).await?;
        }
    }
    Ok(())
}

/// Change le grade : les emojis de l'étape quittée partent, ceux de l'étape
/// retrouvée reviennent selon les niveaux gardés.
async fn change_grade(
    db: &mut PgConnection,
    employee: &mut Employee,
    grade: &Grade,
    leaving: &str,
    entering: Option<&str>,
) -> AppResult<()> {
    stage_emojis(db, employee, leaving, false).await?;
    Employee::set_grade(&mut *db, employee.id, grade.id).await?;
    if let Some(entering) = entering {
        stage_emojis(db, employee, entering, true).await?;
    }
    Ok(())
}

/// Passage normal si rien ne manque ; sinon forcé, par la Direction ou le
/// Responsable du pôle Formation, et seulement avec les modules obligatoires.
async fn ensure_can_pass(
    state: &AppState,
    user: &CurrentUser,
    fiche: &InternRecordOut,
    force: bool,
) -> AppResult<()> {
    if fiche.blockers.is_empty() {
        return Ok(());
    }
    if !force {
        return Err(AppError::conflict(format!(
            "Passage impossible : {}.",
            fiche.blockers.join(" ; ")
        )));
    }
    if !user_can_force_passage(&state.db, user).await? {
        return Err(AppError::forbidden(
            "Seuls la Direction et le Responsable du pôle Formation forcent un passage.",
        ));
    }
    if !fiche.missing_required.is_empty() {
        return Err(AppError::conflict(format!(
            "Même forcé, il faut valider les modules obligatoires : {}.",
            fiche.missing_required.join(", ")
        )));
    }
    if fiche.next_grade_name.is_none() {
        return Err(AppError::conflict(
            "Aucun grade au-dessus : vérifiez Direction.",
        ));
    }
    Ok(())
}

fn no_grade_above() -> AppError {
    AppError::conflict("Aucun grade au-dessus dans Direction.")
}

/// Fin de période d'essai : le grade « En formation » juste au-dessus.
pub async fn pass_training_grade(
    state: &AppState,
    employee_id: i32,
    force: bool,
    user: &CurrentUser,
) -> AppResult<InternRecordOut> {
    let mut tx = state.db.begin().await?;
    let (mut employee, stage) = in_formation(&mut tx, employee_id).await?;
    if stage != TRIAL {
        return Err(AppError::conflict(
            "Cet employé n’est pas en période d’essai.",
        ));
    }
    let current = fiche(state, &mut tx, employee.id).await?;
    ensure_can_pass(state, user, &current, force).await?;
    let grades = Grade::all(&mut *tx).await?;
    let target = next_grade(&grades, &employee)
        .cloned()
        .ok_or_else(no_grade_above)?;
    let mut record = InternRecord::get_or_default(&mut *tx, employee.id).await?;
    record.previous_grade_id = employee.grade_id;
    record.resident_at = Some(Utc::now());
    record.save(&mut *tx).await?;
    change_grade(&mut tx, &mut employee, &target, TRIAL, Some(TRAINING)).await?;
    tx.commit().await?;
    push_employees_changed(state).await;
    fiche(state, &mut *state.db.acquire().await?, employee.id).await
}

/// Annule le passage : l'employé reprend son grade de période d'essai d'avant,
/// à défaut le grade « Période d'essai » juste en dessous du sien.
pub async fn cancel_training_grade(
    state: &AppState,
    employee_id: i32,
) -> AppResult<InternRecordOut> {
    let mut tx = state.db.begin().await?;
    let (mut employee, stage) = in_formation(&mut tx, employee_id).await?;
    if stage != TRAINING {
        return Err(AppError::conflict("Cet employé n’est pas en formation."));
    }
    let mut record = InternRecord::get_or_default(&mut *tx, employee.id).await?;
    let grades = Grade::all(&mut *tx).await?;
    let mut previous = record
        .previous_grade_id
        .and_then(|id| grades.iter().find(|g| g.id == id))
        .filter(|g| g.is_trial);
    if previous.is_none() {
        let mut trial: Vec<&Grade> = grades.iter().filter(|g| g.is_trial).collect();
        trial.sort_by_key(|g| g.level);
        let Some(current) = employee.grade.as_ref() else {
            return Err(AppError::conflict("Grade de l’employé introuvable."));
        };
        previous = trial
            .iter()
            .find(|g| g.level > current.level)
            .copied()
            .or_else(|| trial.last().copied());
    }
    let previous = previous.cloned().ok_or_else(|| {
        AppError::conflict("Aucun grade « Période d’essai » : cochez-le dans Direction.")
    })?;
    record.resident_at = None;
    record.previous_grade_id = None;
    record.save(&mut *tx).await?;
    change_grade(&mut tx, &mut employee, &previous, TRAINING, Some(TRIAL)).await?;
    tx.commit().await?;
    push_employees_changed(state).await;
    fiche(state, &mut *state.db.acquire().await?, employee.id).await
}

/// Fin de formation : le grade juste au-dessus.
pub async fn complete_formation(
    state: &AppState,
    employee_id: i32,
    force: bool,
    user: &CurrentUser,
) -> AppResult<InternRecordOut> {
    let mut tx = state.db.begin().await?;
    let (mut employee, stage) = in_formation(&mut tx, employee_id).await?;
    if stage != TRAINING {
        return Err(AppError::conflict("Cet employé n’est pas en formation."));
    }
    let current = fiche(state, &mut tx, employee.id).await?;
    ensure_can_pass(state, user, &current, force).await?;
    let grades = Grade::all(&mut *tx).await?;
    let target = next_grade(&grades, &employee)
        .cloned()
        .ok_or_else(no_grade_above)?;
    let mut record = InternRecord::get_or_default(&mut *tx, employee.id).await?;
    record.completed_from_grade_id = employee.grade_id;
    record.completed_at = Some(Utc::now());
    record.save(&mut *tx).await?;
    change_grade(&mut tx, &mut employee, &target, TRAINING, None).await?;
    tx.commit().await?;
    push_employees_changed(state).await;
    let mut conn = state.db.acquire().await?;
    let employee = Employee::find(&mut *conn, employee.id)
        .await?
        .ok_or_else(|| AppError::not_found("Employé introuvable."))?;
    let data = load(state, &mut conn, &[employee.id]).await?;
    Ok(record_out(&employee, &data, TRAINING, None))
}

/// Annule la fin de formation : l'employé reprend son grade « En formation ».
pub async fn cancel_completion(state: &AppState, employee_id: i32) -> AppResult<InternRecordOut> {
    let mut tx = state.db.begin().await?;
    let mut employee = get_active_employee(&mut tx, employee_id).await?;
    let record = InternRecord::find(&mut *tx, employee.id).await?;
    let Some(mut record) =
        record.filter(|r| r.completed_at.is_some() && employee_stage(&employee).is_none())
    else {
        return Err(AppError::conflict(
            "Cette fin de formation n’a pas été validée depuis la page Formation.",
        ));
    };
    let grades = Grade::all(&mut *tx).await?;
    let mut previous = record
        .completed_from_grade_id
        .and_then(|id| grades.iter().find(|g| g.id == id))
        .filter(|g| g.is_training);
    if previous.is_none() {
        previous = grades
            .iter()
            .filter(|g| g.is_training)
            .min_by_key(|g| g.level);
    }
    let previous = previous.cloned().ok_or_else(|| {
        AppError::conflict("Aucun grade « En formation » : cochez-le dans Direction.")
    })?;
    record.completed_at = None;
    record.completed_from_grade_id = None;
    record.save(&mut *tx).await?;
    Employee::set_grade(&mut *tx, employee.id, previous.id).await?;
    stage_emojis(&mut tx, &mut employee, TRAINING, true).await?;
    tx.commit().await?;
    push_employees_changed(state).await;
    fiche(state, &mut *state.db.acquire().await?, employee.id).await
}
