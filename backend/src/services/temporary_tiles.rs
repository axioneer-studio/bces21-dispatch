//! Tuiles temporaires du Dispatch (renfort LSES…) : des employés marqués
//! `is_temporary`, créés et supprimés depuis le Dispatch, sans fiche RH.

use crate::errors::{AppError, AppResult};
use crate::models::employee::{Employee, EmployeeFields};
use crate::models::setting::ApplicationSetting;
use crate::services::dispatch::{push_employees_changed, push_snapshot};
use crate::state::AppState;
use crate::utils::json::{py_dumps_unicode, string_list};

pub const EMOJIS_KEY: &str = "temporary_tile_emojis";
/// Proposés tant que personne n'a réglé la liste.
pub const DEFAULT_EMOJIS: [&str; 12] = [
    "🏥", "🚑", "🩺", "💉", "🧠", "🦴", "🩸", "🚁", "⛵", "📻", "⭐", "🎓",
];

/// Sans vide ni doublon, dans l'ordre donné.
pub fn clean_emojis(values: &[String]) -> Vec<String> {
    let mut result: Vec<String> = Vec::new();
    for value in values.iter().map(|v| v.trim()).filter(|v| !v.is_empty()) {
        if !result.iter().any(|r| r == value) {
            result.push(value.to_owned());
        }
    }
    result
}

pub struct TileData {
    pub first_name: String,
    pub last_name: String,
    pub phone: Option<String>,
    pub emojis: Vec<String>,
}

fn apply(fields: &mut EmployeeFields, data: &TileData) {
    fields.first_name = data.first_name.trim().to_owned();
    fields.last_name = data.last_name.trim().to_owned();
    fields.phone = data
        .phone
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(str::to_owned);
    fields.competencies = py_dumps_unicode(&clean_emojis(&data.emojis));
}

async fn get_temporary(state: &AppState, id: i32) -> AppResult<Employee> {
    Employee::find(&state.db, id)
        .await?
        .filter(|e| e.is_temporary)
        .ok_or_else(|| AppError::not_found("Tuile temporaire introuvable."))
}

pub async fn create_tile(state: &AppState, data: TileData) -> AppResult<Employee> {
    let mut fields = EmployeeFields {
        is_active: true,
        ..Default::default()
    };
    apply(&mut fields, &data);
    let id = Employee::insert(&state.db, &fields).await?;
    sqlx::query("UPDATE employees SET is_temporary = true WHERE id = $1")
        .bind(id)
        .execute(&state.db)
        .await?;
    let employee = get_temporary(state, id).await?;
    push_employees_changed(state).await;
    Ok(employee)
}

pub async fn update_tile(state: &AppState, id: i32, data: TileData) -> AppResult<Employee> {
    let employee = get_temporary(state, id).await?;
    let mut fields = employee.fields();
    apply(&mut fields, &data);
    Employee::save_fields(&state.db, id, &fields).await?;
    let employee = get_temporary(state, id).await?;
    push_employees_changed(state).await;
    Ok(employee)
}

/// Supprime la tuile après l'avoir retirée des postes, radios, morgue et crise.
pub async fn delete_tile(state: &AppState, id: i32) -> AppResult<()> {
    get_temporary(state, id).await?;
    let mut tx = state.db.begin().await?;
    sqlx::query("DELETE FROM dispatch_employee_assignments WHERE employee_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE dispatch_radios SET employee_id = NULL, is_on = false, is_loading = false, updated_at = now() WHERE employee_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE morgue_entries SET examiner_id = NULL WHERE examiner_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM crisis_members WHERE employee_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    Employee::delete(&mut *tx, id).await?;
    tx.commit().await?;
    push_employees_changed(state).await;
    push_snapshot(state).await;
    Ok(())
}

pub async fn get_emojis(state: &AppState) -> AppResult<Vec<String>> {
    Ok(
        match ApplicationSetting::get(&state.db, EMOJIS_KEY).await? {
            None => DEFAULT_EMOJIS.iter().map(|e| (*e).to_owned()).collect(),
            Some(raw) => string_list(Some(&raw)),
        },
    )
}

pub async fn set_emojis(state: &AppState, values: &[String]) -> AppResult<Vec<String>> {
    let emojis = clean_emojis(values);
    ApplicationSetting::set(&state.db, EMOJIS_KEY, &py_dumps_unicode(&emojis)).await?;
    Ok(emojis)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emojis_are_cleaned_in_order() {
        let values = vec![" 🚑 ".to_owned(), "".into(), "🏥".into(), "🚑".into()];
        assert_eq!(clean_emojis(&values), vec!["🚑", "🏥"]);
    }
}
