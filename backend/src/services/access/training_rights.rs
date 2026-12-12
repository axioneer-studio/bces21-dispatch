//! Droits donnés par les formations générales (Formateur, Médecin légiste,
//! RH, Stock) : à ceux qui ont l'emoji de la formation dans leurs compétences
//! (hors emojis des modules de leur étape) et à ceux qui y sont « En cours ».
//! La Direction a le droit RH par défaut ; un super-admin les a tous.

use std::collections::{HashMap, HashSet};

use sqlx::PgPool;

use super::CurrentUser;
use crate::models::employee::Employee;
use crate::models::training::{Training, TrainingMember};
use crate::services::formation::stages::{ModuleEmojis, employee_stage, module_emojis_by_stage};
use crate::utils::json::string_list;

pub const TRAINER: &str = "training.validate";
pub const FORENSIC: &str = "hospital.forensic";
pub const HUMAN_RESOURCES: &str = "human_resources.manage";
pub const STOCK: &str = "stock.manage";

/// (clé, libellé), dans l'ordre d'affichage.
pub const TRAINING_PERMISSION_CATALOG: [(&str, &str); 4] = [
    (TRAINER, "Formateur"),
    (FORENSIC, "Médecin légiste"),
    (HUMAN_RESOURCES, "Ressources humaines"),
    (STOCK, "Stock"),
];

/// « En cours » : pas encore l'emoji, mais déjà les droits.
pub const IN_PROGRESS_STATUS: &str = "in_progress";

pub fn training_permission_label(key: &str) -> Option<&'static str> {
    TRAINING_PERMISSION_CATALOG
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, label)| *label)
}

/// Message de refus d'une route réservée à un droit de formation.
pub fn denied_message(permission: &str) -> String {
    format!(
        "Réservé à ceux qui ont validé une formation « {} ».",
        training_permission_label(permission).unwrap_or(permission)
    )
}

/// Un même emoji peut s'écrire avec ou sans sélecteur de variante (U+FE0F).
pub fn emoji_key(value: &str) -> String {
    value.replace('\u{FE0F}', "").trim().to_owned()
}

pub fn parse_training_permissions(value: Option<&str>) -> Vec<String> {
    string_list(value)
        .into_iter()
        .filter(|p| training_permission_label(p).is_some())
        .collect()
}

/// L'emoji vient d'un module de l'étape de l'employé (pas d'un pôle).
pub fn from_stage_module(employee: &Employee, emoji: &str, modules: &ModuleEmojis) -> bool {
    let Some(stage) = employee_stage(employee) else {
        return false;
    };
    let key = emoji_key(emoji);
    modules.of(stage).iter().any(|item| emoji_key(item) == key)
}

/// Compétences qui comptent pour les pôles et spécialités.
pub fn pole_competencies(employee: &Employee, modules: &ModuleEmojis) -> Vec<String> {
    employee
        .competency_list()
        .into_iter()
        .filter(|item| !from_stage_module(employee, item, modules))
        .collect()
}

pub async fn granting_trainings(db: &PgPool) -> sqlx::Result<Vec<Training>> {
    Ok(Training::general(db)
        .await?
        .into_iter()
        .filter(|t| !parse_training_permissions(t.permissions.as_deref()).is_empty())
        .collect())
}

/// Formations où chaque employé est « En cours » : {employé: {formation}}.
pub async fn in_progress_trainings(
    db: &PgPool,
    employee_id: Option<i32>,
) -> sqlx::Result<HashMap<i32, HashSet<i32>>> {
    let mut result: HashMap<i32, HashSet<i32>> = HashMap::new();
    for member in TrainingMember::with_status(db, IN_PROGRESS_STATUS, employee_id).await? {
        result
            .entry(member.employee_id)
            .or_default()
            .insert(member.training_id);
    }
    Ok(result)
}

/// Formations suivies par l'employé : emoji dans ses compétences (hors
/// modules de son étape) ou « En cours ».
pub fn followed_trainings<'a>(
    employee: &Employee,
    trainings: &'a [Training],
    modules: &ModuleEmojis,
    in_progress: Option<&HashSet<i32>>,
) -> Vec<&'a Training> {
    let owned: HashSet<String> = pole_competencies(employee, modules)
        .iter()
        .map(|c| emoji_key(c))
        .collect();
    trainings
        .iter()
        .filter(|training| {
            let validated = training
                .emoji
                .as_deref()
                .is_some_and(|emoji| owned.contains(&emoji_key(emoji)));
            validated || in_progress.is_some_and(|ids| ids.contains(&training.id))
        })
        .collect()
}

pub fn permissions_of(
    employee: &Employee,
    trainings: &[Training],
    modules: &ModuleEmojis,
    in_progress: Option<&HashSet<i32>>,
) -> HashSet<String> {
    followed_trainings(employee, trainings, modules, in_progress)
        .into_iter()
        .flat_map(|training| parse_training_permissions(training.permissions.as_deref()))
        .collect()
}

/// Employés actifs (hors tuiles temporaires) qui ont ce droit, par prénom puis nom.
pub async fn employees_with_training_permission(
    db: &PgPool,
    permission: &str,
) -> sqlx::Result<Vec<Employee>> {
    let trainings = granting_trainings(db).await?;
    if trainings.is_empty() {
        return Ok(Vec::new());
    }
    let employees = Employee::list_where(
        db,
        "e.is_active IS TRUE AND e.is_temporary IS FALSE",
        "e.first_name, e.last_name",
    )
    .await?;
    let modules = module_emojis_by_stage(db).await?;
    let in_progress = in_progress_trainings(db, None).await?;
    Ok(employees
        .into_iter()
        .filter(|employee| {
            permissions_of(
                employee,
                &trainings,
                &modules,
                in_progress.get(&employee.id),
            )
            .contains(permission)
        })
        .collect())
}

/// Droits de formation du compte, dans l'ordre du catalogue.
pub async fn user_training_permissions(
    db: &PgPool,
    user: &CurrentUser,
) -> sqlx::Result<Vec<String>> {
    if user.has_super_admin_rights() {
        return Ok(TRAINING_PERMISSION_CATALOG
            .iter()
            .map(|(k, _)| (*k).to_owned())
            .collect());
    }
    if user.is_spectator() {
        return Ok(Vec::new());
    }
    let Some(employee) = Employee::for_user(db, user.id()).await? else {
        return Ok(Vec::new());
    };
    if !employee.is_active {
        return Ok(Vec::new());
    }
    let in_progress = in_progress_trainings(db, Some(employee.id)).await?;
    let mut permissions = permissions_of(
        &employee,
        &granting_trainings(db).await?,
        &module_emojis_by_stage(db).await?,
        in_progress.get(&employee.id),
    );
    if employee.is_direction() {
        permissions.insert(HUMAN_RESOURCES.to_owned());
    }
    Ok(TRAINING_PERMISSION_CATALOG
        .iter()
        .filter(|(key, _)| permissions.contains(*key))
        .map(|(key, _)| (*key).to_owned())
        .collect())
}

/// Pôles (formations générales) de l'employé lié au compte. Vide pour un
/// spectateur, un compte sans employé ou un employé inactif.
pub async fn user_pole_ids(db: &PgPool, user: &CurrentUser) -> sqlx::Result<HashSet<i32>> {
    if user.is_spectator() {
        return Ok(HashSet::new());
    }
    let Some(employee) = Employee::for_user(db, user.id()).await? else {
        return Ok(HashSet::new());
    };
    if !employee.is_active {
        return Ok(HashSet::new());
    }
    let in_progress = in_progress_trainings(db, Some(employee.id)).await?;
    let trainings = Training::general(db).await?;
    Ok(followed_trainings(
        &employee,
        &trainings,
        &module_emojis_by_stage(db).await?,
        in_progress.get(&employee.id),
    )
    .into_iter()
    .map(|training| training.id)
    .collect())
}

pub async fn user_has_training_permission(
    db: &PgPool,
    user: &CurrentUser,
    permission: &str,
) -> sqlx::Result<bool> {
    Ok(user_training_permissions(db, user)
        .await?
        .iter()
        .any(|p| p == permission))
}

/// Page Ressources humaines : droit RH (formation ou Direction).
pub async fn user_has_hr_access(db: &PgPool, user: &CurrentUser) -> sqlx::Result<bool> {
    user_has_training_permission(db, user, HUMAN_RESOURCES).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emoji_key_ignores_variation_selector() {
        assert_eq!(emoji_key("⛑️"), emoji_key("⛑"));
        assert_eq!(emoji_key(" 🚑 "), "🚑");
    }

    fn employee(competencies: &str) -> Employee {
        Employee {
            id: 1,
            first_name: "Ada".into(),
            last_name: "Test".into(),
            display_name: None,
            astreinte_validated: false,
            phone: None,
            email: None,
            arrival_date: None,
            gender: None,
            birth_date: None,
            diploma: false,
            boat_license: false,
            boat_license_date: None,
            helicopter_license: false,
            helicopter_license_date: None,
            competencies: Some(competencies.into()),
            is_active: true,
            is_temporary: false,
            account_user_id: Some(1),
            grade_id: None,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
            grade: None,
            account_username: None,
        }
    }

    fn training(id: i32, emoji: Option<&str>, permissions: &str) -> Training {
        Training {
            id,
            name: format!("T{id}"),
            emoji: emoji.map(Into::into),
            kind: "general".into(),
            category: "pole".into(),
            permissions: Some(permissions.into()),
            created_at: chrono::Utc::now(),
        }
    }

    #[test]
    fn followed_trainings_use_emojis_or_in_progress() {
        let trainings = vec![
            training(1, Some("⛑️"), r#"["hospital.forensic"]"#),
            training(2, Some("🚑"), "[]"),
            training(3, None, r#"["stock.manage"]"#),
        ];
        let modules = ModuleEmojis::default();
        let someone = employee(r#"["⛑", "🚒"]"#);
        let ids = |in_progress: Option<&HashSet<i32>>| -> Vec<i32> {
            followed_trainings(&someone, &trainings, &modules, in_progress)
                .iter()
                .map(|t| t.id)
                .collect()
        };
        assert_eq!(ids(None), vec![1]);
        assert_eq!(ids(Some(&HashSet::from([3]))), vec![1, 3]);
        assert_eq!(
            permissions_of(&someone, &trainings, &modules, Some(&HashSet::from([3]))),
            HashSet::from([FORENSIC.to_owned(), STOCK.to_owned()])
        );
    }

    #[test]
    fn denied_message_uses_label() {
        assert_eq!(
            denied_message(TRAINER),
            "Réservé à ceux qui ont validé une formation « Formateur »."
        );
    }
}
