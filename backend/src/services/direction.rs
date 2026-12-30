//! Page Direction : grades, radios, fréquences et statut super-admin.

use std::collections::{HashMap, HashSet};

use crate::errors::{AppError, AppResult};
use crate::models::dispatch::{DispatchRadio, DispatchState, sort_radios};
use crate::models::employee::Employee;
use crate::models::grade::Grade;
use crate::models::user::User;
use crate::services::access::CurrentUser;
use crate::services::access::grade_permissions::{
    GRADE_PERMISSION_CATALOG, is_grade_permission,
};
use crate::services::access::service_chief::chief_employees;
use crate::services::dispatch::{
    push_employees_changed, push_snapshot, sync_google_sheets_now,
};
use crate::services::dispatch_settings::{
    FREQUENCY_KINDS, read_all_bounds, write_bounds,
};
use crate::state::AppState;
use crate::utils::fields::casefold;
use crate::utils::json::py_dumps;
use crate::views::direction::{
    DirectionRadioOut, DirectionSuperAdminsOut, FrequencySettingOut, GradeColorsOut,
    GradeOut, SuperAdminAccountOut,
};

const GRADE_EXISTS: &str = "Ce grade existe déjà.";

/// Champs d'un grade à créer ou modifier (`None` : inchangé).
#[derive(Default)]
pub struct GradeChanges {
    pub name: Option<String>,
    pub level: Option<i32>,
    pub color: Option<String>,
    /// `Some(None)` : retour à la couleur automatique.
    pub color_deuteranopia: Option<Option<String>>,
    pub color_tritanopia: Option<Option<String>>,
    pub color_protanopia: Option<Option<String>>,
    pub permissions: Option<Vec<String>>,
    pub is_direction: Option<bool>,
    pub google_sheets_info_enabled: Option<bool>,
    pub is_trial: Option<bool>,
    pub is_training: Option<bool>,
}

/// Permissions connues, sans doublon ; 422 sinon.
pub fn validated_permissions(permissions: &[String]) -> AppResult<Vec<String>> {
    let mut unknown: Vec<&str> = permissions
        .iter()
        .map(String::as_str)
        .filter(|p| !is_grade_permission(p))
        .collect();
    if !unknown.is_empty() {
        unknown.sort_unstable();
        unknown.dedup();
        return Err(AppError::unprocessable(format!(
            "Permissions inconnues : {}.",
            unknown.join(", ")
        )));
    }
    let mut seen = HashSet::new();
    Ok(permissions.iter().filter(|p| seen.insert(p.as_str())).cloned().collect())
}

/// Période d'essai ou formation, pas les deux.
fn check_training_flags(grade: &Grade) -> AppResult<()> {
    if grade.is_trial && grade.is_training {
        return Err(AppError::unprocessable(
            "Un grade ne peut pas être à la fois « Période d’essai » et « En formation ».",
        ));
    }
    Ok(())
}

fn unique_violation(error: &sqlx::Error) -> bool {
    error.as_database_error().is_some_and(|e| e.code().as_deref() == Some("23505"))
}

pub fn permission_catalog() -> Vec<(&'static str, &'static str)> {
    GRADE_PERMISSION_CATALOG.to_vec()
}

pub async fn list_grades(state: &AppState) -> AppResult<Vec<GradeOut>> {
    let counts = Grade::employee_counts(&state.db).await?;
    Ok(Grade::all(&state.db)
        .await?
        .iter()
        .map(|g| GradeOut::new(g, counts.get(&g.id).copied().unwrap_or(0)))
        .collect())
}

/// Couleurs de tous les grades, du plus haut au plus bas.
pub async fn grade_colors(state: &AppState) -> AppResult<Vec<GradeColorsOut>> {
    Ok(Grade::all(&state.db).await?.into_iter().map(GradeColorsOut::from).collect())
}

pub async fn create_grade(
    state: &AppState,
    changes: GradeChanges,
) -> AppResult<GradeOut> {
    let name = changes.name.unwrap_or_default();
    if Grade::name_taken(&state.db, &name, None).await? {
        return Err(AppError::conflict(GRADE_EXISTS));
    }
    let permissions = validated_permissions(&changes.permissions.unwrap_or_default())?;
    let grade = Grade {
        id: 0,
        name,
        level: changes.level.unwrap_or(1),
        color: changes.color.unwrap_or_else(|| "#46996d".into()),
        color_deuteranopia: changes.color_deuteranopia.flatten(),
        color_tritanopia: changes.color_tritanopia.flatten(),
        color_protanopia: changes.color_protanopia.flatten(),
        permissions: Some(py_dumps(&permissions)),
        is_direction: changes.is_direction.unwrap_or(false),
        google_sheets_info_enabled: changes.google_sheets_info_enabled.unwrap_or(false),
        is_trial: changes.is_trial.unwrap_or(false),
        is_training: changes.is_training.unwrap_or(false),
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
    };
    check_training_flags(&grade)?;
    let grade = Grade::insert(&state.db, &grade)
        .await?
        .ok_or_else(|| AppError::conflict(GRADE_EXISTS))?;
    Ok(GradeOut::new(&grade, 0))
}

pub async fn update_grade(
    state: &AppState,
    id: i32,
    changes: GradeChanges,
) -> AppResult<GradeOut> {
    let mut grade = Grade::find(&state.db, id)
        .await?
        .ok_or_else(|| AppError::not_found("Grade introuvable."))?;
    if let Some(name) = &changes.name
        && Grade::name_taken(&state.db, name, Some(id)).await?
    {
        return Err(AppError::conflict(GRADE_EXISTS));
    }
    let permissions =
        changes.permissions.as_deref().map(validated_permissions).transpose()?;
    let sheets_changed = changes
        .google_sheets_info_enabled
        .is_some_and(|v| v != grade.google_sheets_info_enabled)
        || changes
            .name
            .as_ref()
            .is_some_and(|n| *n != grade.name && grade.google_sheets_info_enabled);
    if let Some(name) = changes.name {
        grade.name = name;
    }
    if let Some(level) = changes.level {
        grade.level = level;
    }
    if let Some(color) = changes.color {
        grade.color = color;
    }
    if let Some(color) = changes.color_deuteranopia {
        grade.color_deuteranopia = color;
    }
    if let Some(color) = changes.color_tritanopia {
        grade.color_tritanopia = color;
    }
    if let Some(color) = changes.color_protanopia {
        grade.color_protanopia = color;
    }
    if let Some(permissions) = permissions {
        grade.permissions = Some(py_dumps(&permissions));
    }
    if let Some(value) = changes.is_direction {
        grade.is_direction = value;
    }
    if let Some(value) = changes.google_sheets_info_enabled {
        grade.google_sheets_info_enabled = value;
    }
    if let Some(value) = changes.is_trial {
        grade.is_trial = value;
    }
    if let Some(value) = changes.is_training {
        grade.is_training = value;
    }
    check_training_flags(&grade)?;
    let grade = match grade.save(&state.db).await {
        Ok(grade) => grade,
        Err(error) if unique_violation(&error) => {
            return Err(AppError::conflict(GRADE_EXISTS));
        }
        Err(error) => return Err(error.into()),
    };
    push_employees_changed(state).await;
    if sheets_changed {
        let state = state.clone();
        tokio::spawn(async move {
            if let Err(error) = sync_google_sheets_now(&state).await {
                tracing::warn!(%error, "synchronisation Google Sheets après un grade échouée");
            }
        });
    }
    let count = Grade::employee_count(&state.db, grade.id).await?;
    Ok(GradeOut::new(&grade, count))
}

pub async fn delete_grade(state: &AppState, id: i32) -> AppResult<()> {
    let grade = Grade::find(&state.db, id)
        .await?
        .ok_or_else(|| AppError::not_found("Grade introuvable."))?;
    if Grade::employee_count(&state.db, grade.id).await? > 0 {
        return Err(AppError::conflict(
            "Réattribuez d’abord ce grade aux employés concernés.",
        ));
    }
    Grade::delete(&state.db, grade.id).await?;
    Ok(())
}

fn joined_name(parts: &[Option<&str>]) -> String {
    parts
        .iter()
        .flatten()
        .filter(|p| !p.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" ")
}

fn radio_out(
    radio: &DispatchRadio,
    employees: &HashMap<i32, Employee>,
) -> DirectionRadioOut {
    let employee = radio.employee_id.and_then(|id| employees.get(&id));
    DirectionRadioOut {
        id: radio.id,
        serial: radio.serial.clone(),
        employee_id: radio.employee_id,
        employee_name: employee
            .map(|e| joined_name(&[Some(&e.first_name), Some(&e.last_name)])),
        is_on: radio.is_on,
        is_loading: radio.is_loading,
        is_direction: employee.is_some_and(Employee::is_direction),
    }
}

async fn radio_owners(
    state: &AppState,
    radios: &[DispatchRadio],
) -> AppResult<HashMap<i32, Employee>> {
    let ids: Vec<i32> = radios.iter().filter_map(|r| r.employee_id).collect();
    Ok(Employee::by_ids(&state.db, &ids).await?.into_iter().map(|e| (e.id, e)).collect())
}

async fn one_radio_out(
    state: &AppState,
    radio: &DispatchRadio,
) -> AppResult<DirectionRadioOut> {
    let owners = radio_owners(state, std::slice::from_ref(radio)).await?;
    Ok(radio_out(radio, &owners))
}

/// Radios de la Direction d'abord, puis celles portées, puis les libres.
pub async fn list_radios(state: &AppState) -> AppResult<Vec<DirectionRadioOut>> {
    let mut radios = DispatchRadio::all(&state.db).await?;
    sort_radios(&mut radios);
    let owners = radio_owners(state, &radios).await?;
    let mut out: Vec<DirectionRadioOut> =
        radios.iter().map(|r| radio_out(r, &owners)).collect();
    out.sort_by_key(|r| {
        if r.is_direction {
            0
        } else if r.employee_id.is_some() {
            1
        } else {
            2
        }
    });
    Ok(out)
}

async fn ensure_serial_available(
    state: &AppState,
    serial: &str,
    except: Option<i32>,
) -> AppResult<()> {
    if DispatchRadio::serial_taken(&state.db, serial, except).await? {
        return Err(AppError::conflict("Une radio porte déjà ce numéro de série."));
    }
    Ok(())
}

pub async fn create_radio(
    state: &AppState,
    serial: &str,
) -> AppResult<DirectionRadioOut> {
    ensure_serial_available(state, serial, None).await?;
    let radio = DispatchRadio::insert(&state.db, serial, 0).await?;
    push_snapshot(state).await;
    one_radio_out(state, &radio).await
}

async fn get_radio(state: &AppState, id: i32) -> AppResult<DispatchRadio> {
    DispatchRadio::find(&state.db, id)
        .await?
        .ok_or_else(|| AppError::not_found("Radio introuvable."))
}

pub async fn update_radio(
    state: &AppState,
    id: i32,
    serial: Option<String>,
) -> AppResult<DirectionRadioOut> {
    let mut radio = get_radio(state, id).await?;
    if let Some(serial) = serial {
        ensure_serial_available(state, &serial, Some(radio.id)).await?;
        radio.serial = serial;
    }
    let radio = radio.save(&state.db).await?;
    push_snapshot(state).await;
    one_radio_out(state, &radio).await
}

pub async fn delete_radio(state: &AppState, id: i32) -> AppResult<()> {
    let radio = get_radio(state, id).await?;
    DispatchRadio::delete(&state.db, radio.id).await?;
    push_snapshot(state).await;
    Ok(())
}

fn frequency_out(
    current: &DispatchState,
    kind: &str,
    min: Option<i64>,
    max: Option<i64>,
) -> FrequencySettingOut {
    FrequencySettingOut {
        min,
        max,
        kind: kind.to_owned(),
        current: current.frequency(kind).cloned(),
    }
}

pub async fn list_frequencies(state: &AppState) -> AppResult<Vec<FrequencySettingOut>> {
    let current = DispatchState::get(&state.db).await?;
    let mut bounds = read_all_bounds(&state.db).await?;
    Ok(FREQUENCY_KINDS
        .iter()
        .map(|kind| {
            let b = bounds.remove(*kind).unwrap_or_default();
            frequency_out(&current, kind, b.min, b.max)
        })
        .collect())
}

/// Bornes (les absentes sont conservées) et fréquence actuelle.
pub async fn update_frequency(
    state: &AppState,
    kind: &str,
    min: Option<i64>,
    max: Option<i64>,
    current: Option<i64>,
) -> AppResult<FrequencySettingOut> {
    let mut tx = state.db.begin().await?;
    let mut dispatch = DispatchState::get(&mut *tx).await?;
    let existing = read_all_bounds(&mut *tx).await?.remove(kind).unwrap_or_default();
    let (mut low, mut high) = (existing.min, existing.max);
    if min.is_some() || max.is_some() {
        let (Some(new_low), Some(new_high)) =
            (min.or(existing.min), max.or(existing.max))
        else {
            return Err(AppError::unprocessable(
                "Renseignez les deux bornes de la fréquence.",
            ));
        };
        write_bounds(&mut tx, kind, new_low, new_high).await?;
        (low, high) = (Some(new_low), Some(new_high));
    }
    dispatch.set_frequency(kind, current);
    let dispatch = dispatch.save(&mut *tx).await?;
    tx.commit().await?;
    push_snapshot(state).await;
    Ok(frequency_out(&dispatch, kind, low, high))
}

/// Comptes validés, avec leur tuile et leur statut super-admin.
pub async fn list_super_admins(
    state: &AppState,
    current: &CurrentUser,
) -> AppResult<DirectionSuperAdminsOut> {
    let chiefs = chief_employees(&state.db).await?;
    let chief_ids: HashSet<i32> =
        chiefs.iter().filter_map(|e| e.account_user_id).collect();
    let users = User::active(&state.db).await?;
    let employees: HashMap<i32, Employee> =
        Employee::list_where(&state.db, "e.account_user_id IS NOT NULL", "e.id")
            .await?
            .into_iter()
            .filter_map(|e| e.account_user_id.map(|uid| (uid, e)))
            .collect();
    let config = &state.config;
    let mut accounts: Vec<SuperAdminAccountOut> = users
        .into_iter()
        .map(|user| {
            let employee = employees.get(&user.id);
            let grade = employee.and_then(|e| e.grade.as_ref());
            let name = joined_name(&[user.prenom_rp.as_deref(), user.nom_rp.as_deref()]);
            SuperAdminAccountOut {
                id: user.id,
                name: if name.is_empty() {
                    user.discord_username.clone()
                } else {
                    name
                },
                discord_username: user.discord_username.clone(),
                discord_avatar: user.discord_avatar.clone(),
                employee_name: employee
                    .map(|e| joined_name(&[Some(&e.first_name), Some(&e.last_name)])),
                grade_name: grade.map(|g| g.name.clone()),
                grade_color: grade.map(|g| g.color.clone()),
                is_super_admin: user.is_super_admin,
                is_service_chief: chief_ids.contains(&user.id),
                is_self: user.id == current.id(),
                is_dev: config.discord_dev_user_ids.contains(&user.discord_id),
                is_staff_21: config.discord_staff_21_user_ids.contains(&user.discord_id),
            }
        })
        .collect();
    accounts.sort_by_key(|a| (casefold(&a.name), a.id));
    Ok(DirectionSuperAdminsOut {
        accounts,
        direction_grade_names: Grade::direction_names(&state.db).await?,
        chief_count: chiefs.len(),
    })
}

/// Donne ou retire le statut super-admin d'un autre compte.
pub async fn update_super_admin(
    state: &AppState,
    user_id: i32,
    is_super_admin: bool,
    current: &CurrentUser,
) -> AppResult<DirectionSuperAdminsOut> {
    if user_id == current.id() {
        return Err(AppError::forbidden(
            "Votre propre statut super-admin ne se change pas ici.",
        ));
    }
    let target = User::find(&state.db, user_id)
        .await?
        .filter(|u| u.status.as_deref() == Some("active"))
        .ok_or_else(|| AppError::not_found("Compte introuvable."))?;
    let enable = is_super_admin && !target.is_super_admin;
    User::set_super_admin(&state.db, target.id, is_super_admin, enable).await?;
    list_super_admins(state, current).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permissions_are_checked_and_deduplicated() {
        let ok = validated_permissions(&[
            "dispatch.manage_note".into(),
            "dispatch.manage_note".into(),
        ])
        .unwrap();
        assert_eq!(ok, vec!["dispatch.manage_note".to_owned()]);
        assert!(validated_permissions(&["z".into(), "a".into()]).is_err());
    }

    #[test]
    fn names_skip_empty_parts() {
        assert_eq!(joined_name(&[Some("Jean"), Some("")]), "Jean");
        assert_eq!(joined_name(&[None, Some("Doe")]), "Doe");
    }
}
