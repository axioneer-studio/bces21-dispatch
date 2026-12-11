//! Modules, questionnaire, lignes des simulations et seuils de la page
//! Formation. L'emoji d'un module rejoint les compétences des employés de son
//! étape qui l'ont au niveau le plus haut.

use sqlx::PgConnection;

use super::criteria;
use super::scoring::{max_level, read_scores};
use super::stages::{TRAINING, TRIAL, TRIAL_CATEGORIES, employee_stage, module_stage};
use super::thresholds::{Threshold, read_thresholds, write_thresholds};
use crate::errors::{AppError, AppResult};
use crate::models::employee::Employee;
use crate::models::formation::{
    self as fm, InternCriterion, InternModule, InternQuestion, InternRecord,
};
use crate::services::access::training_rights::emoji_key;
use crate::services::competencies;
use crate::services::dispatch::push_employees_changed;
use crate::state::AppState;
use crate::utils::json::py_dumps;
use crate::views::formation::{
    InternModuleOut, InternQuestionOut, InternThresholdsOut, SimulationCriterionOut,
};

/// Module demandé (champs déjà nettoyés).
pub struct ModuleData {
    pub category: String,
    pub name: String,
    pub emoji: Option<String>,
    pub is_required: bool,
}

fn module_not_found() -> AppError {
    AppError::not_found("Module introuvable.")
}

/// L'emoji est unique parmi les modules (un pôle peut avoir le même).
async fn ensure_module_emoji_available(
    db: &mut PgConnection,
    emoji: &str,
    module_id: Option<i32>,
) -> AppResult<()> {
    let key = emoji_key(emoji);
    for module in InternModule::with_emoji(db).await? {
        if Some(module.id) != module_id
            && module.emoji.as_deref().is_some_and(|e| emoji_key(e) == key)
        {
            return Err(AppError::conflict(format!(
                "L’emoji {emoji} est déjà celui du module « {} ».",
                module.name
            )));
        }
    }
    Ok(())
}

pub async fn create_module(state: &AppState, data: ModuleData) -> AppResult<InternModuleOut> {
    let mut tx = state.db.begin().await?;
    if let Some(emoji) = &data.emoji {
        ensure_module_emoji_available(&mut tx, emoji, None).await?;
    }
    let module = InternModule::insert(
        &mut *tx,
        &data.category,
        &data.name,
        data.emoji.as_deref(),
        data.is_required,
    )
    .await?;
    tx.commit().await?;
    Ok(InternModuleOut::from(&module))
}

/// Chez les employés à l'étape du module, un nouvel emoji remplace l'ancien et
/// un emoji retiré quitte leurs compétences ; un emoji ajouté va à ceux qui ont
/// déjà le module au plus haut. Le module reste à son étape.
pub async fn update_module(
    state: &AppState,
    module_id: i32,
    data: ModuleData,
) -> AppResult<InternModuleOut> {
    let mut tx = state.db.begin().await?;
    let module = InternModule::find(&mut *tx, module_id)
        .await?
        .ok_or_else(module_not_found)?;
    if TRIAL_CATEGORIES.contains(&data.category.as_str())
        != TRIAL_CATEGORIES.contains(&module.category.as_str())
    {
        return Err(AppError::unprocessable(
            "Un module ne change pas d’étape : créez-le dans l’autre.",
        ));
    }
    if let Some(emoji) = &data.emoji {
        ensure_module_emoji_available(&mut tx, emoji, Some(module.id)).await?;
    }
    let stage = module_stage(&module);
    let at_stage = |e: &Employee| employee_stage(e) == Some(stage);
    let changed = match (&module.emoji, &data.emoji) {
        (Some(old), Some(new)) => {
            competencies::replace_everywhere(&mut tx, old, new, at_stage).await?
        }
        (Some(old), None) => competencies::remove_everywhere(&mut tx, old, at_stage).await?,
        (None, Some(new)) => {
            let mut changed = false;
            let ids = fm::employees_at_level(&mut *tx, module.id, max_level(&module)).await?;
            for mut employee in Employee::by_ids(&mut *tx, &ids).await? {
                if at_stage(&employee) {
                    changed |= competencies::give(&mut tx, &mut employee, new).await?;
                }
            }
            changed
        }
        (None, None) => false,
    };
    let saved = InternModule::update(
        &mut *tx,
        module.id,
        &data.category,
        &data.name,
        data.emoji.as_deref(),
        data.is_required,
    )
    .await?;
    tx.commit().await?;
    if changed {
        push_employees_changed(state).await;
    }
    Ok(InternModuleOut::from(&saved))
}

/// Supprime le module, les niveaux des employés et son emoji des compétences
/// des employés à son étape.
pub async fn delete_module(state: &AppState, module_id: i32) -> AppResult<()> {
    let mut tx = state.db.begin().await?;
    let module = InternModule::find(&mut *tx, module_id)
        .await?
        .ok_or_else(module_not_found)?;
    let stage = module_stage(&module);
    let changed = match &module.emoji {
        Some(emoji) => {
            competencies::remove_everywhere(&mut tx, emoji, |e| employee_stage(e) == Some(stage))
                .await?
        }
        None => false,
    };
    InternModule::delete(&mut tx, module.id).await?;
    tx.commit().await?;
    if changed {
        push_employees_changed(state).await;
    }
    Ok(())
}

fn question_not_found() -> AppError {
    AppError::not_found("Question introuvable.")
}

pub async fn create_question(
    state: &AppState,
    question: &str,
    answer: &str,
) -> AppResult<InternQuestionOut> {
    Ok(InternQuestionOut::from(
        &InternQuestion::insert(&state.db, question, answer).await?,
    ))
}

pub async fn update_question(
    state: &AppState,
    id: i32,
    question: &str,
    answer: &str,
) -> AppResult<InternQuestionOut> {
    InternQuestion::find(&state.db, id)
        .await?
        .ok_or_else(question_not_found)?;
    Ok(InternQuestionOut::from(
        &InternQuestion::update(&state.db, id, question, answer).await?,
    ))
}

pub async fn delete_question(state: &AppState, id: i32) -> AppResult<()> {
    let mut tx = state.db.begin().await?;
    InternQuestion::find(&mut *tx, id)
        .await?
        .ok_or_else(question_not_found)?;
    InternQuestion::delete(&mut tx, id).await?;
    tx.commit().await?;
    Ok(())
}

fn criterion_not_found() -> AppError {
    AppError::not_found("Ligne de simulation introuvable.")
}

/// Nouvelle ligne, à la fin de la simulation de l'étape.
pub async fn create_criterion(
    state: &AppState,
    stage: &str,
    label: &str,
) -> AppResult<SimulationCriterionOut> {
    let key = format!("line-{}", &uuid::Uuid::new_v4().simple().to_string()[..12]);
    Ok(SimulationCriterionOut::from(
        &InternCriterion::insert(&state.db, stage, &key, label).await?,
    ))
}

/// Renomme la ligne ; ses notes restent.
pub async fn update_criterion(
    state: &AppState,
    id: i32,
    label: &str,
) -> AppResult<SimulationCriterionOut> {
    InternCriterion::find(&state.db, id)
        .await?
        .ok_or_else(criterion_not_found)?;
    Ok(SimulationCriterionOut::from(
        &InternCriterion::rename(&state.db, id, label).await?,
    ))
}

/// Retire la ligne et ses notes des fiches. La simulation garde au moins une ligne.
pub async fn delete_criterion(state: &AppState, id: i32) -> AppResult<()> {
    let mut tx = state.db.begin().await?;
    let criterion = InternCriterion::find(&mut *tx, id)
        .await?
        .ok_or_else(criterion_not_found)?;
    let (trial, training) = criteria(&mut tx).await?;
    let siblings = match criterion.stage.as_str() {
        TRIAL => trial.len(),
        TRAINING => training.len(),
        _ => 0,
    };
    if siblings <= 1 {
        return Err(AppError::conflict(
            "La simulation garde au moins une ligne : ajoutez-en une autre avant.",
        ));
    }
    for mut record in InternRecord::all(&mut *tx).await? {
        let field = if criterion.stage == TRIAL {
            &mut record.simulation
        } else {
            &mut record.resident_simulation
        };
        let mut scores = read_scores(field);
        if scores.shift_remove(&criterion.key).is_some() {
            *field = py_dumps(&scores);
            record.save(&mut *tx).await?;
        }
    }
    InternCriterion::delete(&mut *tx, id).await?;
    tx.commit().await?;
    Ok(())
}

/// Seuils du passage sans forçage, communs à toutes les fiches.
pub async fn update_thresholds(
    state: &AppState,
    values: &[(&str, Threshold)],
) -> AppResult<InternThresholdsOut> {
    let mut tx = state.db.begin().await?;
    write_thresholds(&mut tx, values).await?;
    tx.commit().await?;
    Ok(read_thresholds(&state.db).await?)
}
