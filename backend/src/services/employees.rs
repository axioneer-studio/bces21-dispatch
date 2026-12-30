//! Ressources humaines : fiches des employés, tuile du compte, profil
//! « Détail », astreinte, modération des profils.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use chrono::{Datelike, Utc};
use regex::Regex;

use crate::errors::{AppError, AppResult};
use crate::models::avatar::UserAvatar;
use crate::models::dispatch::{DispatchAssignment, DispatchSlot};
use crate::models::employee::{Employee, EmployeeFields};
use crate::models::grade::Grade;
use crate::models::training::Training;
use crate::models::user::User;
use crate::services::access::CurrentUser;
use crate::services::access::training_rights::{emoji_key, user_has_hr_access};
use crate::services::avatars::delete_user_avatar;
use crate::services::dispatch::{push_employees_changed, sync_google_sheets_now};
use crate::state::AppState;
use crate::utils::json::py_dumps_unicode;
use crate::utils::patch::Patch;
use crate::views::employee::{EmployeeOut, EmployeeProfileOut, ProfileTrainingOut};

pub fn employee_not_found() -> AppError {
    AppError::not_found("Employé introuvable.")
}

/// Emojis à la fin d'un nom de tuile : symboles, drapeaux, touches (1️⃣) et ce
/// qui les compose (teinte de peau, liant). Même règle que `splitTileName`
/// côté navigateur.
static TRAILING_EMOJIS: LazyLock<Regex> = LazyLock::new(|| {
    const START: &str = r"[\p{So}\p{Extended_Pictographic}]|[0-9#*]\x{FE0F}?\x{20E3}";
    const PART: &str = r"[\p{Sk}\p{Mn}\p{Me}\x{200D}\x{E0020}-\x{E007F}\s]";
    Regex::new(&format!(r"(?:{START})(?:{START}|{PART})*$")).unwrap()
});

/// Surnom et emojis d'un nom de tuile : « Doc 🚑🩺 » → (« Doc », « 🚑🩺 »).
pub fn split_tile_name(text: &str) -> (&str, &str) {
    let text = text.trim();
    let start = TRAILING_EMOJIS.find(text).map_or(text.len(), |found| found.start());
    (text[..start].trim_end(), &text[start..])
}

/// Nom affiché sur la tuile : le surnom, ou à défaut le prénom, puis les emojis.
pub fn shown_name(first_name: &str, display_name: Option<&str>) -> String {
    let (nickname, emojis) = split_tile_name(display_name.unwrap_or(""));
    let name = if nickname.is_empty() {
        first_name.trim()
    } else {
        nickname
    };
    if emojis.is_empty() {
        name.to_owned()
    } else {
        format!("{name} {emojis}")
    }
}

fn tile_name(employee: &Employee) -> String {
    shown_name(&employee.first_name, employee.display_name.as_deref())
}

/// Comparaison sans casse (équivalent de `casefold`).
fn fold(text: &str) -> String {
    text.to_lowercase().replace('ß', "ss")
}

pub async fn reload(state: &AppState, id: i32) -> AppResult<Employee> {
    Employee::find(&state.db, id).await?.ok_or_else(employee_not_found)
}

// --- Tuile du compte connecté ---

pub async fn my_tile(state: &AppState, user_id: i32) -> AppResult<Option<Employee>> {
    Ok(Employee::active_for_user(&state.db, user_id).await?)
}

/// Le titulaire change le nom de sa tuile ; deux tuiles actives ne peuvent
/// pas afficher le même nom.
pub async fn update_my_tile(
    state: &AppState,
    user_id: i32,
    name: Option<String>,
) -> AppResult<Employee> {
    let employee = Employee::active_for_user(&state.db, user_id)
        .await?
        .ok_or_else(|| AppError::not_found("Aucune tuile n'est liée à votre compte."))?;
    let first = employee.first_name.trim();
    if let Some(name) = name.as_deref().filter(|n| !n.is_empty())
        && fold(name) != fold(first)
    {
        let shown = shown_name(&employee.first_name, Some(name));
        let others = Employee::other_active(&state.db, employee.id).await?;
        if others.iter().any(|other| fold(&tile_name(other)) == fold(&shown)) {
            return Err(AppError::conflict(format!(
                "« {shown} » est déjà affiché sur une autre tuile. Choisissez un autre nom."
            )));
        }
    }
    let stored = name.filter(|n| n != first);
    Employee::set_display_name(&state.db, employee.id, stored.as_deref()).await?;
    let employee = reload(state, employee.id).await?;
    push_employees_changed(state).await;
    Ok(employee)
}

pub async fn update_my_profile_message(
    state: &AppState,
    user_id: i32,
    message: Option<String>,
) -> AppResult<Option<String>> {
    sqlx::query(
        "UPDATE users SET profile_message = $2, updated_at = now() WHERE id = $1",
    )
    .bind(user_id)
    .bind(&message)
    .execute(&state.db)
    .await?;
    Ok(message)
}

// --- Profil « Détail » ---

fn age(state: &AppState, birth: Option<chrono::NaiveDate>) -> Option<i32> {
    let birth = birth?;
    let today = Utc::now().with_timezone(&state.config.timezone).date_naive();
    let before_birthday = (today.month(), today.day()) < (birth.month(), birth.day());
    Some(today.year() - birth.year() - i32::from(before_birthday))
}

/// Formations de Pôles & Spé tenues : le rôle vient de la ligne de membre ;
/// sans ligne, l'emoji de la formation dans les compétences vaut « Validé ».
async fn profile_trainings(
    state: &AppState,
    employee: &Employee,
) -> AppResult<Vec<ProfileTrainingOut>> {
    let statuses: HashMap<i32, String> = sqlx::query_as::<_, (i32, String)>(
        "SELECT training_id, status FROM training_members WHERE employee_id = $1",
    )
    .bind(employee.id)
    .fetch_all(&state.db)
    .await?
    .into_iter()
    .collect();
    let owned: HashSet<String> =
        employee.competency_list().iter().map(|item| emoji_key(item)).collect();
    let mut trainings = Training::general(&state.db).await?;
    trainings.sort_by(|a, b| {
        (a.category.as_str(), a.name.as_str())
            .cmp(&(b.category.as_str(), b.name.as_str()))
    });
    Ok(trainings
        .into_iter()
        .filter_map(|training| {
            let status = statuses.get(&training.id).cloned().or_else(|| {
                training
                    .emoji
                    .as_deref()
                    .filter(|emoji| {
                        !emoji.is_empty() && owned.contains(&emoji_key(emoji))
                    })
                    .map(|_| "validated".to_owned())
            })?;
            Some(ProfileTrainingOut {
                id: training.id,
                name: training.name,
                emoji: training.emoji,
                category: training.category,
                status,
            })
        })
        .collect())
}

/// L'employé du compte est affecté à la Centrale.
async fn is_in_centrale(state: &AppState, employee_id: i32) -> AppResult<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM dispatch_employee_assignments a JOIN dispatch_slots s ON s.id = a.slot_id \
         WHERE s.kind = 'centrale' AND a.employee_id = $1)",
    )
    .bind(employee_id)
    .fetch_one(&state.db)
    .await?)
}

pub async fn employee_profile(
    state: &AppState,
    employee_id: i32,
    current: &CurrentUser,
) -> AppResult<EmployeeProfileOut> {
    let employee = Employee::find(&state.db, employee_id).await?;
    let employee = match employee {
        Some(e) if e.is_active || user_has_hr_access(&state.db, current).await? => e,
        _ => return Err(employee_not_found()),
    };
    let own = Employee::for_user(&state.db, current.id()).await?;
    let can_validate_astreinte = match own {
        Some(own) => is_in_centrale(state, own.id).await?,
        None => false,
    };
    let account = match employee.account_user_id {
        Some(id) => User::find(&state.db, id).await?,
        None => None,
    };
    let avatar_url = match employee.account_user_id {
        Some(id) => UserAvatar::key_of(&state.db, id)
            .await?
            .map(|key| state.storage.public_url(&key)),
        None => None,
    };
    Ok(EmployeeProfileOut {
        id: employee.id,
        first_name: employee.first_name.clone(),
        last_name: employee.last_name.clone(),
        display_name: employee.display_name.clone(),
        phone: employee.phone.clone(),
        birth_date: employee.birth_date,
        age: age(state, employee.birth_date),
        grade_name: employee.grade.as_ref().map(|g| g.name.clone()),
        grade_color: employee.grade.as_ref().map(|g| g.color.clone()),
        competencies: employee.competency_list(),
        avatar_url,
        profile_message: account.and_then(|a| a.profile_message),
        trainings: profile_trainings(state, &employee).await?,
        astreinte_validated: employee.astreinte_validated,
        can_validate_astreinte,
    })
}

// --- Modération ---

pub async fn revoke_display_name(
    state: &AppState,
    employee_id: i32,
) -> AppResult<Employee> {
    let employee = reload(state, employee_id).await?;
    if employee.display_name.is_none() {
        return Ok(employee);
    }
    Employee::set_display_name(&state.db, employee_id, None).await?;
    let employee = reload(state, employee_id).await?;
    push_employees_changed(state).await;
    Ok(employee)
}

pub async fn revoke_avatar(state: &AppState, employee_id: i32) -> AppResult<()> {
    let employee = reload(state, employee_id).await?;
    let removed = match employee.account_user_id {
        Some(user_id) => delete_user_avatar(state, user_id).await?,
        None => false,
    };
    if !removed {
        return Err(AppError::not_found("Ce compte n'a pas d'image de profil."));
    }
    push_employees_changed(state).await;
    Ok(())
}

pub async fn revoke_profile_message(state: &AppState, employee_id: i32) -> AppResult<()> {
    let employee = reload(state, employee_id).await?;
    let account = match employee.account_user_id {
        Some(id) => User::find(&state.db, id).await?,
        None => None,
    };
    let Some(account) =
        account.filter(|a| a.profile_message.as_deref().is_some_and(|m| !m.is_empty()))
    else {
        return Err(AppError::not_found("Ce compte n'a pas de description."));
    };
    update_my_profile_message(state, account.id, None).await?;
    push_employees_changed(state).await;
    Ok(())
}

/// Seule la Centrale valide l'astreinte d'un employé venant du pool.
pub async fn validate_astreinte(
    state: &AppState,
    employee_id: i32,
    current: &CurrentUser,
) -> AppResult<Employee> {
    let own = Employee::for_user(&state.db, current.id())
        .await?
        .ok_or_else(|| AppError::forbidden("Votre compte n'est lié à aucun employé."))?;
    let centrale: Option<i32> = sqlx::query_scalar(
        "SELECT id FROM dispatch_slots WHERE kind = 'centrale' LIMIT 1",
    )
    .fetch_optional(&state.db)
    .await?;
    if centrale.is_none() {
        return Err(AppError::forbidden("Aucun slot Centrale trouvé."));
    }
    if !is_in_centrale(state, own.id).await? {
        return Err(AppError::forbidden("Seul Centrale peut valider une astreinte."));
    }
    let target = reload(state, employee_id).await?;
    let slot = match DispatchAssignment::of_employee(&state.db, target.id).await? {
        Some(assignment) => DispatchSlot::find(&state.db, assignment.slot_id).await?,
        None => None,
    };
    if slot.is_none_or(|slot| slot.kind != "astreinte") {
        return Err(AppError::conflict(
            "Cet employé n'est pas actuellement d'astreinte.",
        ));
    }
    Employee::set_astreinte_validated(&state.db, target.id, true).await?;
    let target = reload(state, target.id).await?;
    push_employees_changed(state).await;
    Ok(target)
}

// --- Fiches RH ---

pub async fn list_employees(
    state: &AppState,
    current: &CurrentUser,
) -> AppResult<Vec<EmployeeOut>> {
    // Tout le monde voit les employés actifs (Dispatch) ; les désactivés et les
    // détails RH sont réservés au droit RH.
    let hr = user_has_hr_access(&state.db, current).await?;
    let employees = Employee::listing(&state.db, hr).await?;
    Ok(employees.iter().map(|e| EmployeeOut::new(e, hr)).collect())
}

/// Compte qu'on peut lier à une fiche (actif, pas déjà lié ailleurs).
async fn validate_account_link(
    state: &AppState,
    account_user_id: i32,
    employee_id: Option<i32>,
) -> AppResult<()> {
    let user = User::find(&state.db, account_user_id)
        .await?
        .ok_or_else(|| AppError::not_found("Compte utilisateur introuvable."))?;
    if user.status.as_deref() != Some("active") {
        return Err(AppError::conflict("Ce compte n’est pas actif."));
    }
    if Employee::account_linked_elsewhere(&state.db, account_user_id, employee_id).await?
    {
        return Err(AppError::conflict("Ce compte est déjà lié à un employé."));
    }
    Ok(())
}

async fn ensure_grade(state: &AppState, grade_id: Option<i32>) -> AppResult<()> {
    if let Some(id) = grade_id
        && Grade::find(&state.db, id).await?.is_none()
    {
        return Err(AppError::not_found("Grade introuvable."));
    }
    Ok(())
}

pub async fn create_employee(
    state: &AppState,
    mut fields: EmployeeFields,
    competencies: &[String],
) -> AppResult<Employee> {
    ensure_grade(state, fields.grade_id).await?;
    if let Some(account) = fields.account_user_id {
        validate_account_link(state, account, None).await?;
    }
    if !fields.boat_license {
        fields.boat_license_date = None;
    }
    if !fields.helicopter_license {
        fields.helicopter_license_date = None;
    }
    fields.competencies = py_dumps_unicode(competencies);
    fields.is_active = true;
    let id = Employee::insert(&state.db, &fields).await?;
    let employee = reload(state, id).await?;
    push_employees_changed(state).await;
    Ok(employee)
}

/// Modification d'une fiche (champs envoyés seulement).
#[derive(Debug, Default)]
pub struct EmployeeChanges {
    pub first_name: Patch<String>,
    pub last_name: Patch<String>,
    pub phone: Patch<String>,
    pub email: Patch<String>,
    pub arrival_date: Patch<chrono::NaiveDate>,
    pub gender: Patch<String>,
    pub birth_date: Patch<chrono::NaiveDate>,
    pub diploma: Patch<bool>,
    pub boat_license: Patch<bool>,
    pub boat_license_date: Patch<chrono::NaiveDate>,
    pub helicopter_license: Patch<bool>,
    pub helicopter_license_date: Patch<chrono::NaiveDate>,
    pub competencies: Patch<Vec<String>>,
    pub is_active: Patch<bool>,
    pub grade_id: Patch<i32>,
    pub account_user_id: Patch<i32>,
    pub display_name: Patch<String>,
}

pub async fn update_employee(
    state: &AppState,
    employee_id: i32,
    mut c: EmployeeChanges,
) -> AppResult<Employee> {
    let employee = reload(state, employee_id).await?;
    let grade_changed = match &c.grade_id {
        Patch::Missing => false,
        Patch::Null => employee.grade_id.is_some(),
        Patch::Value(id) => employee.grade_id != Some(*id),
    };
    if matches!(c.boat_license, Patch::Value(false)) {
        c.boat_license_date = Patch::Null;
    }
    if matches!(c.helicopter_license, Patch::Value(false)) {
        c.helicopter_license_date = Patch::Null;
    }
    if let Patch::Value(account) = c.account_user_id {
        validate_account_link(state, account, Some(employee_id)).await?;
    }
    if let Patch::Value(grade) = c.grade_id {
        ensure_grade(state, Some(grade)).await?;
    }
    if matches!(c.is_active, Patch::Value(true))
        && let Some(account) = employee.account_user_id
        && User::find(&state.db, account)
            .await?
            .is_some_and(|u| u.status.as_deref() == Some("pending"))
    {
        return Err(AppError::conflict("Le compte lié est en attente de validation."));
    }
    if matches!(c.is_active, Patch::Value(false))
        && Employee::on_dispatch(&state.db, employee_id).await?
    {
        return Err(AppError::conflict(
            "Retirez cet employé des postes et des radios avant de le désactiver.",
        ));
    }
    if let Patch::Value(name) = &c.display_name
        && fold(name) != fold(employee.first_name.trim())
        && employee.display_name.as_ref() != Some(name)
    {
        let shown = shown_name(&employee.first_name, Some(name));
        let others = Employee::other_active(&state.db, employee.id).await?;
        if others.iter().any(|other| fold(&tile_name(other)) == fold(&shown)) {
            return Err(AppError::conflict(format!(
                "« {shown} » est déjà affiché sur une autre tuile. Choisissez un autre nom."
            )));
        }
    }
    let mut f = employee.fields();
    // Les champs non nuls sans valeur nulle possible gardent leur valeur si
    // `null` est envoyé (la base les refuserait).
    if let Some(v) = c.first_name.into_value() {
        f.first_name = v;
    }
    if let Some(v) = c.last_name.into_value() {
        f.last_name = v;
    }
    if let Some(v) = c.phone.into_option() {
        f.phone = v;
    }
    if let Some(v) = c.email.into_option() {
        f.email = v;
    }
    if let Some(v) = c.arrival_date.into_option() {
        f.arrival_date = v;
    }
    if let Some(v) = c.gender.into_option() {
        f.gender = v;
    }
    if let Some(v) = c.birth_date.into_option() {
        f.birth_date = v;
    }
    if let Some(v) = c.diploma.into_value() {
        f.diploma = v;
    }
    if let Some(v) = c.boat_license.into_value() {
        f.boat_license = v;
    }
    if let Some(v) = c.boat_license_date.into_option() {
        f.boat_license_date = v;
    }
    if let Some(v) = c.helicopter_license.into_value() {
        f.helicopter_license = v;
    }
    if let Some(v) = c.helicopter_license_date.into_option() {
        f.helicopter_license_date = v;
    }
    if let Some(v) = c.competencies.into_value() {
        f.competencies = py_dumps_unicode(&v);
    }
    if let Some(v) = c.is_active.into_value() {
        f.is_active = v;
    }
    if let Some(v) = c.grade_id.into_option() {
        f.grade_id = v;
    }
    if let Some(v) = c.account_user_id.into_option() {
        f.account_user_id = v;
    }
    if let Some(v) = c.display_name.into_option() {
        f.display_name = v;
    }
    Employee::save_fields(&state.db, employee_id, &f).await?;
    let employee = reload(state, employee_id).await?;
    push_employees_changed(state).await;
    if grade_changed {
        let state = state.clone();
        tokio::spawn(async move {
            if let Err(error) = sync_google_sheets_now(&state).await {
                tracing::warn!(%error, "synchronisation Google Sheets après changement de grade échouée");
            }
        });
    }
    Ok(employee)
}

pub async fn link_account(
    state: &AppState,
    employee_id: i32,
    account_user_id: Option<i32>,
) -> AppResult<Employee> {
    reload(state, employee_id).await?;
    if let Some(account) = account_user_id {
        validate_account_link(state, account, Some(employee_id)).await?;
    }
    Employee::set_account(&state.db, employee_id, account_user_id).await?;
    let employee = reload(state, employee_id).await?;
    push_employees_changed(state).await;
    Ok(employee)
}

pub async fn delete_employee(state: &AppState, employee_id: i32) -> AppResult<()> {
    let employee = reload(state, employee_id).await?;
    if employee.account_user_id.is_some() {
        return Err(AppError::conflict(
            "Déliez le compte utilisateur avant de supprimer cet employé.",
        ));
    }
    if Employee::on_dispatch(&state.db, employee_id).await? {
        return Err(AppError::conflict(
            "Retirez d’abord cet employé des postes et des radios.",
        ));
    }
    Employee::delete(&state.db, employee_id).await?;
    push_employees_changed(state).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_name_splits_nickname_and_emojis() {
        assert_eq!(split_tile_name("🚑"), ("", "🚑"));
        assert_eq!(split_tile_name("🚑 ❤️"), ("", "🚑 ❤️"));
        assert_eq!(split_tile_name("👩‍⚕️👍🏽"), ("", "👩‍⚕️👍🏽"));
        assert_eq!(split_tile_name("1️⃣🇫🇷"), ("", "1️⃣🇫🇷"));
        assert_eq!(split_tile_name("Doc"), ("Doc", ""));
        assert_eq!(split_tile_name(""), ("", ""));
        assert_eq!(split_tile_name("Doc 🚑🩺"), ("Doc", "🚑🩺"));
        assert_eq!(split_tile_name("Agent 47"), ("Agent 47", ""));
        assert_eq!(split_tile_name("🚑 Doc"), ("🚑 Doc", ""));
        assert_eq!(split_tile_name("Rene\u{301} 🚑"), ("Rene\u{301}", "🚑"));
    }

    #[test]
    fn shown_name_appends_emojis() {
        assert_eq!(shown_name("Sam", Some("🚑")), "Sam 🚑");
        assert_eq!(shown_name("Sam", Some("Doc")), "Doc");
        assert_eq!(shown_name("Sam", Some("Doc🚑🩺")), "Doc 🚑🩺");
        assert_eq!(shown_name(" Sam ", None), "Sam");
    }
}
