//! Pôles & Spé : formations générales, rangées en pôles et spécialités.
//!
//! Valider une formation ajoute son emoji aux compétences de l'employé. Une
//! formation a une équipe (Responsable, Second, Validé, En cours) gérée par
//! « Gérer l'hôpital » (tout), son Responsable (Second, Validé, En cours) ou
//! ses Seconds (Validé, En cours).

use std::collections::HashSet;

use sqlx::PgConnection;

use crate::errors::{AppError, AppResult};
use crate::models::employee::Employee;
use crate::models::training::{Training, TrainingMember};
use crate::services::access::CurrentUser;
use crate::services::access::hospital::{linked_employee, user_can_manage_hospital};
use crate::services::access::training_rights::{
    TRAINING_PERMISSION_CATALOG, from_stage_module, training_permission_label,
};
use crate::services::competencies::{self, has_emoji};
use crate::services::dispatch::push_employees_changed;
use crate::services::formation::stages::{ModuleEmojis, module_emojis_by_stage};
use crate::state::AppState;
use crate::utils::json::py_dumps;
use crate::views::training::{
    TrainingEmployeeOut, TrainingMemberOut, TrainingOut, TrainingPageOut,
    TrainingPermissionOption, in_formation,
};

/// Formation demandée (nom, emoji, catégorie, droits), déjà nettoyée.
pub struct TrainingData {
    pub name: String,
    pub emoji: Option<String>,
    pub category: String,
    pub permissions: Vec<String>,
}

const RESPONSIBLE_STATUSES: [&str; 3] = ["second", "validated", "in_progress"];
const SECOND_STATUSES: [&str; 2] = ["validated", "in_progress"];

/// Droits connus, sans doublon.
pub fn granted_permissions(permissions: &[String]) -> AppResult<Vec<String>> {
    let mut unknown: Vec<&str> = permissions
        .iter()
        .map(String::as_str)
        .filter(|p| training_permission_label(p).is_none())
        .collect();
    if !unknown.is_empty() {
        unknown.sort_unstable();
        unknown.dedup();
        return Err(AppError::unprocessable(format!(
            "Droits inconnus : {}.",
            unknown.join(", ")
        )));
    }
    let mut seen = HashSet::new();
    Ok(permissions.iter().filter(|p| seen.insert(p.as_str())).cloned().collect())
}

/// Employés actifs, du plus haut grade au plus bas.
pub async fn active_employees(db: &mut PgConnection) -> sqlx::Result<Vec<Employee>> {
    Employee::list_where(
        db,
        "e.is_active IS TRUE AND e.is_temporary IS FALSE",
        "g.level IS NULL, g.level ASC, lower(e.first_name), e.id",
    )
    .await
}

pub async fn get_active_employee(db: &mut PgConnection, id: i32) -> AppResult<Employee> {
    let employee = Employee::find(db, id)
        .await?
        .ok_or_else(|| AppError::not_found("Employé introuvable."))?;
    if !employee.is_active {
        return Err(AppError::conflict("Cet employé est désactivé."));
    }
    Ok(employee)
}

/// Chaque page ne voit que ses formations : les autres sont introuvables.
pub async fn get_training_of_kind(
    db: &mut PgConnection,
    id: i32,
    kinds: &[&str],
) -> AppResult<Training> {
    Training::find(db, id)
        .await?
        .filter(|t| kinds.contains(&t.kind.as_str()))
        .ok_or_else(|| AppError::not_found("Formation introuvable."))
}

/// L'emoji vaut validation du pôle (il ne vient pas d'un module de l'étape).
fn pole_holder<'a>(
    emoji: &'a str,
    modules: &'a ModuleEmojis,
) -> impl Fn(&Employee) -> bool + 'a {
    move |employee| !from_stage_module(employee, emoji, modules)
}

async fn ensure_can_edit_roster(
    state: &AppState,
    db: &mut PgConnection,
    user: &CurrentUser,
    training: &Training,
    employee_id: i32,
    new_status: Option<&str>,
) -> AppResult<()> {
    if user_can_manage_hospital(&state.db, user).await? {
        return Ok(());
    }
    let own = match linked_employee(&state.db, user).await? {
        Some(employee) => TrainingMember::find(&mut *db, training.id, employee.id)
            .await?
            .map(|m| m.status),
        None => None,
    };
    let allowed: &[&str] = match own.as_deref() {
        Some("lead") => &RESPONSIBLE_STATUSES,
        Some("second") => &SECOND_STATUSES,
        _ => {
            return Err(AppError::forbidden(
                "Seuls le Responsable, le Second de la formation et la Direction gèrent son équipe.",
            ));
        }
    };
    let current = TrainingMember::find(&mut *db, training.id, employee_id)
        .await?
        .map_or_else(|| "validated".to_owned(), |m| m.status);
    if !allowed.contains(&current.as_str())
        || new_status.is_some_and(|s| !allowed.contains(&s))
    {
        return Err(AppError::forbidden(if own.as_deref() == Some("lead") {
            "Seule la Direction nomme ou retire le Responsable d’une formation."
        } else {
            "Le Second ajoute des Validés et des En cours, pas de Second ni de Responsable."
        }));
    }
    Ok(())
}

pub async fn training_page(
    state: &AppState,
    user: &CurrentUser,
) -> AppResult<TrainingPageOut> {
    let mut conn = state.db.acquire().await?;
    let mut trainings = Training::general(&mut *conn).await?;
    trainings.sort_by_key(|a| (a.name.to_lowercase(), a.id));
    let members = TrainingMember::all_by_arrival(&mut *conn).await?;
    let modules = module_emojis_by_stage(&mut *conn).await?;
    let employees = active_employees(&mut conn).await?;
    let own = linked_employee(&state.db, user).await?;
    let can_manage = user_can_manage_hospital(&state.db, user).await?;
    Ok(TrainingPageOut {
        trainings: trainings.iter().map(TrainingOut::from).collect(),
        employees: employees
            .iter()
            .map(|e| TrainingEmployeeOut::new(e, &modules))
            .collect(),
        members: members.iter().map(TrainingMemberOut::from).collect(),
        permission_options: TRAINING_PERMISSION_CATALOG
            .iter()
            .map(|(key, label)| TrainingPermissionOption {
                key: (*key).into(),
                label: (*label).into(),
            })
            .collect(),
        can_manage,
        can_assign_lead: can_manage,
        employee_id: own.map(|e| e.id),
    })
}

pub async fn create_training(
    state: &AppState,
    data: TrainingData,
) -> AppResult<TrainingOut> {
    let mut tx = state.db.begin().await?;
    competencies::ensure_training_emoji_available(&mut tx, data.emoji.as_deref(), None)
        .await?;
    let permissions = granted_permissions(&data.permissions)?;
    let training = Training::insert(
        &mut *tx,
        &data.name,
        data.emoji.as_deref(),
        "general",
        &data.category,
        &py_dumps(&permissions),
    )
    .await?;
    tx.commit().await?;
    Ok(TrainingOut::from(&training))
}

/// Modifie la formation sans faire perdre la validation à personne :
/// nouvel emoji → il remplace l'ancien ; emoji retiré → chaque Validé reçoit
/// une ligne « validated » ; emoji ajouté → il arrive chez les membres et les
/// lignes « validated » deviennent inutiles.
pub async fn update_training(
    state: &AppState,
    id: i32,
    data: TrainingData,
) -> AppResult<TrainingOut> {
    let mut tx = state.db.begin().await?;
    let mut training = get_training_of_kind(&mut tx, id, &["general"]).await?;
    competencies::ensure_training_emoji_available(
        &mut tx,
        data.emoji.as_deref(),
        Some(training.id),
    )
    .await?;
    let members = TrainingMember::of_training(&mut *tx, training.id).await?;
    let mut changed = false;
    match (training.emoji.clone(), data.emoji.as_deref()) {
        (Some(old), Some(new)) => {
            let modules = module_emojis_by_stage(&mut *tx).await?;
            changed = competencies::replace_everywhere(
                &mut tx,
                &old,
                new,
                pole_holder(&old, &modules),
            )
            .await?;
        }
        (Some(old), None) => {
            let modules = module_emojis_by_stage(&mut *tx).await?;
            let holds = pole_holder(&old, &modules);
            let with_row: HashSet<i32> = members.iter().map(|m| m.employee_id).collect();
            for mut employee in competencies::all_employees(&mut tx).await? {
                if !holds(&employee) || !has_emoji(&employee.competency_list(), &old) {
                    continue;
                }
                if !with_row.contains(&employee.id) {
                    TrainingMember::upsert(
                        &mut *tx,
                        training.id,
                        employee.id,
                        "validated",
                    )
                    .await?;
                }
                changed |= competencies::take(&mut tx, &mut employee, &old).await?;
            }
        }
        (None, Some(new)) => {
            let validated: HashSet<i32> = members
                .iter()
                .filter(|m| m.status != "in_progress")
                .map(|m| m.employee_id)
                .collect();
            for mut employee in competencies::all_employees(&mut tx).await? {
                if validated.contains(&employee.id) {
                    changed |= competencies::give(&mut tx, &mut employee, new).await?;
                }
            }
            TrainingMember::delete_with_status(&mut *tx, training.id, "validated")
                .await?;
        }
        (None, None) => {}
    }
    training.name = data.name;
    training.emoji = data.emoji;
    training.category = data.category;
    training.permissions = Some(py_dumps(&granted_permissions(&data.permissions)?));
    let training = training.save(&mut *tx).await?;
    tx.commit().await?;
    if changed {
        push_employees_changed(state).await;
    }
    Ok(TrainingOut::from(&training))
}

/// Supprime la formation et retire son emoji des compétences (pas chez ceux
/// qui l'ont d'un module de leur étape).
pub async fn delete_training(state: &AppState, id: i32) -> AppResult<()> {
    let mut tx = state.db.begin().await?;
    let training = get_training_of_kind(&mut tx, id, &["general"]).await?;
    let mut changed = false;
    if let Some(emoji) = &training.emoji {
        let modules = module_emojis_by_stage(&mut *tx).await?;
        changed =
            competencies::remove_everywhere(&mut tx, emoji, pole_holder(emoji, &modules))
                .await?;
    }
    Training::delete(&mut *tx, training.id).await?;
    tx.commit().await?;
    if changed {
        push_employees_changed(state).await;
    }
    Ok(())
}

/// Donne à l'employé son rôle : Responsable, Second et Validé ont l'emoji ;
/// En cours n'a pas encore l'emoji mais a déjà les droits.
pub async fn validate_training(
    state: &AppState,
    training_id: i32,
    employee_id: i32,
    status: &str,
    user: &CurrentUser,
) -> AppResult<TrainingEmployeeOut> {
    let mut tx = state.db.begin().await?;
    let training = get_training_of_kind(&mut tx, training_id, &["general"]).await?;
    ensure_can_edit_roster(state, &mut tx, user, &training, employee_id, Some(status))
        .await?;
    let mut employee = get_active_employee(&mut tx, employee_id).await?;
    if let Some(grade) = employee.grade.as_ref().filter(|_| in_formation(&employee)) {
        return Err(AppError::conflict(format!(
            "{} : un employé en période d’essai ou en formation ne rejoint ni pôle ni spécialité.",
            grade.name
        )));
    }
    if status == "validated" && training.emoji.is_some() {
        TrainingMember::delete(&mut *tx, training.id, employee.id).await?;
    } else {
        TrainingMember::upsert(&mut *tx, training.id, employee.id, status).await?;
    }
    let mut changed = false;
    if let Some(emoji) = &training.emoji {
        changed = if status == "in_progress" {
            competencies::take(&mut tx, &mut employee, emoji).await?
        } else {
            competencies::give(&mut tx, &mut employee, emoji).await?
        };
    }
    let modules = module_emojis_by_stage(&mut *tx).await?;
    let employee = Employee::find(&mut *tx, employee.id).await?.unwrap_or(employee);
    tx.commit().await?;
    if changed {
        push_employees_changed(state).await;
    }
    Ok(TrainingEmployeeOut::new(&employee, &modules))
}

/// Retire l'employé de la formation : l'emoji quitte ses compétences (sauf
/// s'il vient d'un module de son étape) et il perd son rôle.
pub async fn unvalidate_training(
    state: &AppState,
    training_id: i32,
    employee_id: i32,
    user: &CurrentUser,
) -> AppResult<TrainingEmployeeOut> {
    let mut tx = state.db.begin().await?;
    let training = get_training_of_kind(&mut tx, training_id, &["general"]).await?;
    ensure_can_edit_roster(state, &mut tx, user, &training, employee_id, None).await?;
    let mut employee = get_active_employee(&mut tx, employee_id).await?;
    TrainingMember::delete(&mut *tx, training.id, employee.id).await?;
    let modules = module_emojis_by_stage(&mut *tx).await?;
    let mut changed = false;
    if let Some(emoji) = &training.emoji
        && !from_stage_module(&employee, emoji, &modules)
    {
        changed = competencies::take(&mut tx, &mut employee, emoji).await?;
    }
    let employee = Employee::find(&mut *tx, employee.id).await?.unwrap_or(employee);
    tx.commit().await?;
    if changed {
        push_employees_changed(state).await;
    }
    Ok(TrainingEmployeeOut::new(&employee, &modules))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permissions_are_validated() {
        assert_eq!(
            granted_permissions(&["stock.manage".into(), "stock.manage".into()]).unwrap(),
            vec!["stock.manage".to_owned()]
        );
        assert!(granted_permissions(&["nope".into()]).is_err());
    }
}
