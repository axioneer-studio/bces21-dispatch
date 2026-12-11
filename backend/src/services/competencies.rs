//! Emoji d'une formation dans les compétences des employés (ligne
//! « Compétences » des Ressources humaines) : l'emoji est la trace de la
//! validation d'un pôle, d'une spécialité ou d'un module de formation.

use sqlx::PgConnection;

use crate::errors::{AppError, AppResult};
use crate::models::employee::Employee;
use crate::models::training::Training;
use crate::services::access::training_rights::emoji_key;

/// Même limite que la fiche employé des Ressources humaines.
pub const MAX_COMPETENCIES: usize = 20;

/// Liste sans doublon exact, dans l'ordre.
fn deduplicated(items: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(items.len());
    for item in items {
        if !out.contains(&item) {
            out.push(item);
        }
    }
    out
}

pub fn has_emoji(competencies: &[String], emoji: &str) -> bool {
    let key = emoji_key(emoji);
    competencies.iter().any(|item| emoji_key(item) == key)
}

/// Ajoute l'emoji ; `Ok(true)` s'il n'y était pas.
pub fn add_emoji(competencies: &mut Vec<String>, emoji: &str) -> AppResult<bool> {
    if has_emoji(competencies, emoji) {
        return Ok(false);
    }
    if competencies.len() >= MAX_COMPETENCIES {
        return Err(AppError::conflict(format!(
            "Cet employé a déjà {MAX_COMPETENCIES} compétences : retirez-en une dans les Ressources humaines."
        )));
    }
    competencies.push(emoji.to_owned());
    *competencies = deduplicated(std::mem::take(competencies));
    Ok(true)
}

/// Retire l'emoji ; `true` s'il y était.
pub fn remove_emoji(competencies: &mut Vec<String>, emoji: &str) -> bool {
    if !has_emoji(competencies, emoji) {
        return false;
    }
    let key = emoji_key(emoji);
    *competencies = deduplicated(
        std::mem::take(competencies)
            .into_iter()
            .filter(|i| emoji_key(i) != key)
            .collect(),
    );
    true
}

/// Employés hors tuiles temporaires (pas de formation pour elles).
pub async fn all_employees(db: &mut PgConnection) -> sqlx::Result<Vec<Employee>> {
    Employee::list_where(db, "e.is_temporary IS FALSE", "e.id").await
}

pub async fn save(
    db: &mut PgConnection,
    employee_id: i32,
    competencies: &[String],
) -> sqlx::Result<()> {
    Employee::set_competencies(db, employee_id, competencies).await
}

/// Ajoute l'emoji chez un employé et l'enregistre ; `Ok(true)` s'il n'y était pas.
pub async fn give(db: &mut PgConnection, employee: &mut Employee, emoji: &str) -> AppResult<bool> {
    let mut list = employee.competency_list();
    if !add_emoji(&mut list, emoji)? {
        return Ok(false);
    }
    save(db, employee.id, &list).await?;
    employee.competencies = Some(crate::utils::json::py_dumps_unicode(&list));
    Ok(true)
}

/// Retire l'emoji chez un employé et l'enregistre ; `true` s'il y était.
pub async fn take(
    db: &mut PgConnection,
    employee: &mut Employee,
    emoji: &str,
) -> sqlx::Result<bool> {
    let mut list = employee.competency_list();
    if !remove_emoji(&mut list, emoji) {
        return Ok(false);
    }
    save(db, employee.id, &list).await?;
    employee.competencies = Some(crate::utils::json::py_dumps_unicode(&list));
    Ok(true)
}

/// Le nouvel emoji remplace l'ancien chez les employés qui l'avaient (parmi
/// ceux que `only` retient).
pub async fn replace_everywhere(
    db: &mut PgConnection,
    old: &str,
    new: &str,
    only: impl Fn(&Employee) -> bool,
) -> sqlx::Result<bool> {
    let old_key = emoji_key(old);
    if old_key == emoji_key(new) {
        return Ok(false);
    }
    let mut changed = false;
    for employee in all_employees(db).await? {
        if !only(&employee) {
            continue;
        }
        let list = employee.competency_list();
        if list.iter().any(|item| emoji_key(item) == old_key) {
            let replaced: Vec<String> = list
                .into_iter()
                .map(|item| {
                    if emoji_key(&item) == old_key {
                        new.to_owned()
                    } else {
                        item
                    }
                })
                .collect();
            save(db, employee.id, &deduplicated(replaced)).await?;
            changed = true;
        }
    }
    Ok(changed)
}

/// Retire l'emoji chez les employés (parmi ceux que `only` retient).
pub async fn remove_everywhere(
    db: &mut PgConnection,
    emoji: &str,
    only: impl Fn(&Employee) -> bool,
) -> sqlx::Result<bool> {
    let mut changed = false;
    for mut employee in all_employees(db).await? {
        if only(&employee) {
            changed |= take(db, &mut employee, emoji).await?;
        }
    }
    Ok(changed)
}

/// L'emoji est unique parmi les pôles et spécialités (un module de la page
/// Formation peut avoir le même).
pub async fn ensure_training_emoji_available(
    db: &mut PgConnection,
    emoji: Option<&str>,
    training_id: Option<i32>,
) -> AppResult<()> {
    let Some(emoji) = emoji else { return Ok(()) };
    let key = emoji_key(emoji);
    for training in Training::all(db).await? {
        if Some(training.id) != training_id
            && training
                .emoji
                .as_deref()
                .is_some_and(|e| emoji_key(e) == key)
        {
            return Err(AppError::conflict(format!(
                "L’emoji {emoji} est déjà celui de la formation « {} ».",
                training.name
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emoji_variants_match() {
        let mut list = vec!["❤️".to_owned(), "🚑".to_owned()];
        assert!(has_emoji(&list, "❤"));
        assert!(!add_emoji(&mut list, "❤").unwrap());
        assert!(remove_emoji(&mut list, "❤"));
        assert_eq!(list, vec!["🚑".to_owned()]);
    }

    #[test]
    fn limit_is_enforced() {
        let mut list: Vec<String> = (0..MAX_COMPETENCIES).map(|i| i.to_string()).collect();
        assert!(add_emoji(&mut list, "🚑").is_err());
    }
}
