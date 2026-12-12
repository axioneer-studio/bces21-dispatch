//! Morgue : l'autopsie et le légiste ne se renseignent que par un médecin
//! légiste (pôle), la Direction ou l'EM (rôle donnant la page Direction) ou
//! un super-admin (voir `access::autopsy`) ; le légiste qui déclare
//! l'autopsie devient le légiste du défunt. Seuls les légistes incinèrent ou
//! mettent en cercueil, une fois l'autopsie faite.

use chrono::Utc;

use crate::errors::{AppError, AppResult};
use crate::models::affiliation_group::AffiliationGroup;
use crate::models::autopsy::AutopsyReport;
use crate::models::employee::Employee;
use crate::models::morgue::{MorgueEntry, NewMorgueEntry};
use crate::services::access::CurrentUser;
use crate::services::access::autopsy::{AUTOPSY_DENIED, user_can_autopsy};
use crate::services::access::hospital::linked_employee;
use crate::services::access::training_rights::{
    FORENSIC, employees_with_training_permission, user_has_training_permission,
};
use crate::services::documents::drop_objects;
use crate::state::AppState;
use crate::views::affiliation::AffiliationGroupOut;
use crate::views::morgue::{MorgueEntryOut, MorgueExaminerOut, MorgueOut};

/// Modification d'une fiche (`None` : inchangé).
#[derive(Default)]
pub struct MorgueChanges {
    pub death_date: Option<chrono::NaiveDate>,
    pub identity: Option<String>,
    pub cid: Option<String>,
    pub affiliation: Option<String>,
    pub info_shareable: Option<bool>,
    pub emergency_contacts: Option<String>,
    pub recoverable: Option<bool>,
}

fn employee_name(employee: &Employee) -> String {
    format!("{} {}", employee.first_name, employee.last_name)
        .trim()
        .to_owned()
}

pub async fn group_choices(state: &AppState) -> AppResult<Vec<AffiliationGroupOut>> {
    Ok(AffiliationGroup::all(&state.db)
        .await?
        .iter()
        .map(AffiliationGroupOut::from)
        .collect())
}

/// Employés actifs, liés à un compte, qui ont validé une formation de légiste.
async fn examiners(state: &AppState) -> AppResult<Vec<Employee>> {
    Ok(employees_with_training_permission(&state.db, FORENSIC)
        .await?
        .into_iter()
        .filter(|employee| employee.account_user_id.is_some())
        .collect())
}

/// Légiste, Direction, EM ou super-admin ; renvoie s'il est légiste et sa tuile.
pub async fn require_autopsy_rights(
    state: &AppState,
    user: &CurrentUser,
) -> AppResult<(bool, Option<Employee>)> {
    if !user_can_autopsy(&state.db, user).await? {
        return Err(AppError::forbidden(AUTOPSY_DENIED));
    }
    let is_forensic = user_has_training_permission(&state.db, user, FORENSIC).await?;
    let employee = linked_employee(&state.db, user).await?;
    Ok((is_forensic, employee))
}

pub async fn get_entry(state: &AppState, id: i32) -> AppResult<MorgueEntry> {
    MorgueEntry::find(&state.db, id)
        .await?
        .ok_or_else(|| AppError::not_found("Défunt introuvable."))
}

/// Refuse toute action réservée à un corps encore en cellule réfrigérée.
pub fn ensure_in_cell(entry: &MorgueEntry) -> AppResult<()> {
    if entry.incinerated_at.is_some() {
        return Err(AppError::conflict("Ce défunt a déjà été incinéré."));
    }
    if entry.coffined_at.is_some() {
        return Err(AppError::conflict("Ce défunt a déjà été mis en cercueil."));
    }
    Ok(())
}

pub fn ensure_autopsy_done(entry: &MorgueEntry) -> AppResult<()> {
    if !entry.autopsy_done {
        return Err(AppError::conflict("L’autopsie doit être faite avant."));
    }
    Ok(())
}

async fn saved(state: &AppState, entry: &MorgueEntry) -> AppResult<MorgueEntryOut> {
    entry.save(&state.db).await?;
    let entry = get_entry(state, entry.id).await?;
    Ok(MorgueEntryOut::from(&entry))
}

pub async fn morgue(state: &AppState, user: &CurrentUser) -> AppResult<MorgueOut> {
    let entries = MorgueEntry::all(&state.db).await?;
    let is_forensic = user_has_training_permission(&state.db, user, FORENSIC).await?;
    let can_manage_autopsy = user_can_autopsy(&state.db, user).await?;
    let examiners = if can_manage_autopsy {
        examiners(state).await?
    } else {
        Vec::new()
    };
    Ok(MorgueOut {
        entries: entries.iter().map(MorgueEntryOut::from).collect(),
        examiners: examiners
            .iter()
            .map(|e| MorgueExaminerOut {
                id: e.id,
                name: employee_name(e),
            })
            .collect(),
        can_manage_autopsy,
        is_forensic,
        groups: group_choices(state).await?,
    })
}

pub async fn create_entry(state: &AppState, entry: NewMorgueEntry) -> AppResult<MorgueEntryOut> {
    let id = MorgueEntry::insert(&state.db, &entry).await?;
    Ok(MorgueEntryOut::from(&get_entry(state, id).await?))
}

pub async fn update_entry(
    state: &AppState,
    id: i32,
    changes: MorgueChanges,
) -> AppResult<MorgueEntryOut> {
    let mut entry = get_entry(state, id).await?;
    if let Some(value) = changes.death_date {
        entry.death_date = value;
    }
    if let Some(value) = changes.identity {
        entry.identity = value;
    }
    if let Some(value) = changes.cid {
        entry.cid = value;
    }
    if let Some(value) = changes.affiliation {
        entry.affiliation = value;
    }
    if let Some(value) = changes.info_shareable {
        entry.info_shareable = value;
    }
    if let Some(value) = changes.emergency_contacts {
        entry.emergency_contacts = value;
    }
    if let Some(value) = changes.recoverable {
        entry.recoverable = value;
    }
    saved(state, &entry).await
}

/// Déclare l'autopsie faite ou non ; la Direction peut la déclarer sans
/// devenir le légiste.
pub async fn set_autopsy(
    state: &AppState,
    id: i32,
    done: bool,
    user: &CurrentUser,
) -> AppResult<MorgueEntryOut> {
    let (is_forensic, employee) = require_autopsy_rights(state, user).await?;
    let mut entry = get_entry(state, id).await?;
    ensure_in_cell(&entry)?;
    entry.autopsy_done = done;
    if !done {
        entry.examiner_id = None;
    } else if let (true, Some(employee)) = (is_forensic, employee) {
        entry.examiner_id = Some(employee.id);
    }
    saved(state, &entry).await
}

/// Change le légiste du défunt, parmi les employés au rôle de légiste.
pub async fn set_examiner(
    state: &AppState,
    id: i32,
    examiner_id: Option<i32>,
    user: &CurrentUser,
) -> AppResult<MorgueEntryOut> {
    require_autopsy_rights(state, user).await?;
    let mut entry = get_entry(state, id).await?;
    ensure_in_cell(&entry)?;
    if let Some(examiner) = examiner_id
        && Some(examiner) != entry.examiner_id
        && !examiners(state).await?.iter().any(|e| e.id == examiner)
    {
        return Err(AppError::unprocessable(
            "Le médecin choisi n’a pas le rôle de légiste.",
        ));
    }
    entry.examiner_id = examiner_id;
    saved(state, &entry).await
}

pub async fn incinerate(state: &AppState, id: i32) -> AppResult<MorgueEntryOut> {
    let mut entry = get_entry(state, id).await?;
    ensure_in_cell(&entry)?;
    ensure_autopsy_done(&entry)?;
    entry.incinerated_at = Some(Utc::now());
    saved(state, &entry).await
}

pub async fn coffin(state: &AppState, id: i32) -> AppResult<MorgueEntryOut> {
    let mut entry = get_entry(state, id).await?;
    ensure_in_cell(&entry)?;
    ensure_autopsy_done(&entry)?;
    entry.coffined_at = Some(Utc::now());
    saved(state, &entry).await
}

/// Retire le défunt ; son rapport d'autopsie part avec lui (cascade), sa
/// capture de carte est supprimée du S3. Le PDF reste dans les Documents.
pub async fn delete_entry(state: &AppState, id: i32) -> AppResult<()> {
    let entry = get_entry(state, id).await?;
    let map_key = AutopsyReport::find_by_entry(&state.db, entry.id)
        .await?
        .and_then(|report| report.map_object_key);
    MorgueEntry::delete(&state.db, entry.id).await?;
    if let Some(key) = map_key {
        drop_objects(state, &[key]).await;
    }
    Ok(())
}
