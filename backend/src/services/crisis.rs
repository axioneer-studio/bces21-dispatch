//! Gestion de crise : équipe sur place, blessés et leurs lits, intervention
//! « Primo » du Dispatch.

use std::collections::{HashMap, HashSet};

use chrono::Utc;
use sqlx::PgConnection;

use crate::errors::{AppError, AppResult};
use crate::models::crisis::{CrisisMember, CrisisState, CrisisVictim};
use crate::models::dispatch::{DispatchAssignment, DispatchSlot};
use crate::models::employee::Employee;
use crate::models::hospital::{HospitalBed, HospitalBedReason, RoomWithBeds};
use crate::models::intervention_status::InterventionStatus;
use crate::services::access::CurrentUser;
use crate::services::access::hospital::linked_employee;
use crate::services::crisis_link::primo_slot;
use crate::services::dispatch::{FIXED_SLOT_KINDS, SheetsScope, push_snapshot, spawn_sheets_sync};
use crate::services::morgue::group_choices;
use crate::state::AppState;
use crate::views::crisis::{CrisisBedOut, CrisisEmployeeOut, CrisisOut, CrisisVictimOut};

pub const SURGERY_REASON: &str = "En attente d’opération";

/// Case fixe de la Centrale au Dispatch.
const CENTRAL_KIND: &str = "centrale";

/// Modification d'un blessé (`None` : inchangé ; `bed_id` : `Some(None)` retire le lit).
#[derive(Default)]
pub struct VictimChanges {
    pub full_name: Option<String>,
    pub affiliation: Option<String>,
    pub coma: Option<bool>,
    pub severe: Option<bool>,
    pub unconscious: Option<bool>,
    pub injuries: Option<String>,
    pub repatriating_doctor: Option<String>,
    pub treating_doctor: Option<String>,
    pub arrived: Option<bool>,
    pub care_done: Option<bool>,
    pub channel_added: Option<bool>,
    pub bed_id: Option<Option<i32>>,
}

/// Nouveau blessé.
pub struct NewVictim {
    pub full_name: String,
    pub affiliation: String,
    pub coma: bool,
    pub severe: bool,
    pub unconscious: bool,
    pub injuries: String,
}

fn bed_patient_name(victim: &CrisisVictim) -> String {
    if victim.full_name.is_empty() {
        "Blessé de la crise".into()
    } else {
        victim.full_name.clone()
    }
}

/// Accident inscrit sur le lit, 200 caractères au plus.
pub fn bed_accident(injuries: &str) -> String {
    let text = if injuries.is_empty() {
        "Crise".to_owned()
    } else {
        format!("Crise : {injuries}")
    };
    text.chars().take(200).collect()
}

/// Nom de la tuile liée au compte, sinon nom RP, sinon pseudo Discord.
async fn user_display_name(state: &AppState, user: &CurrentUser) -> AppResult<String> {
    if let Some(employee) = linked_employee(&state.db, user).await? {
        return Ok(CrisisEmployeeOut::from(&employee).name);
    }
    let u = &user.user;
    let rp = format!(
        "{} {}",
        u.prenom_rp.as_deref().unwrap_or(""),
        u.nom_rp.as_deref().unwrap_or("")
    )
    .trim()
    .to_owned();
    let name = if rp.is_empty() {
        u.discord_username.clone()
    } else {
        rp
    };
    Ok(name.chars().take(120).collect())
}

/// Retire le blessé de son lit : le lit redevient libre.
async fn release_bed(db: &mut PgConnection, victim: &mut CrisisVictim) -> sqlx::Result<()> {
    let Some(bed_id) = victim.bed_id.take() else {
        return Ok(());
    };
    if let Some(mut bed) = HospitalBed::find(&mut *db, bed_id).await? {
        bed.clear_patient();
        bed.save(&mut *db).await?;
    }
    Ok(())
}

/// Installe le blessé dans un lit libre, avec la raison « En attente
/// d'opération » (ajoutée à la liste si elle n'y est pas).
async fn install_in_bed(
    state: &AppState,
    db: &mut PgConnection,
    victim: &mut CrisisVictim,
    bed_id: i32,
) -> AppResult<()> {
    let mut bed = HospitalBed::find(&mut *db, bed_id)
        .await?
        .ok_or_else(|| AppError::not_found("Lit introuvable."))?;
    if bed.patient_name.as_deref().is_some_and(|n| !n.is_empty()) {
        return Err(AppError::conflict("Ce lit est déjà occupé."));
    }
    let lowered = SURGERY_REASON.to_lowercase();
    let names = vec![lowered.clone(), lowered.replace('’', "'")];
    let reason = match HospitalBedReason::find_named(&mut *db, &names).await? {
        Some(reason) => reason,
        None => HospitalBedReason::insert(&mut *db, SURGERY_REASON).await?,
    };
    bed.clear_patient();
    bed.patient_name = Some(bed_patient_name(victim));
    bed.accident = bed_accident(&victim.injuries);
    bed.arrival_date = Some(
        Utc::now()
            .with_timezone(&state.config.timezone)
            .date_naive(),
    );
    bed.reason = reason.name;
    bed.save(&mut *db).await?;
    victim.bed_id = Some(bed.id);
    Ok(())
}

/// Case Centrale où l'employé est affecté, s'il y est.
async fn central_slot_of(
    db: &mut PgConnection,
    employee_id: i32,
) -> sqlx::Result<Option<DispatchSlot>> {
    let Some(assignment) = DispatchAssignment::of_employee(&mut *db, employee_id).await? else {
        return Ok(None);
    };
    Ok(DispatchSlot::find(&mut *db, assignment.slot_id)
        .await?
        .filter(|slot| slot.kind == CENTRAL_KIND))
}

/// Affecte le Primo à l'intervention « Primo » de la crise, créée au besoin
/// avec le code postal de la crise et le premier statut « Primo Inter ».
/// Un Primo à la Centrale y reste : c'est la case Centrale qui devient celle
/// de la crise (statut « Primo Inter » et code postal de la crise).
async fn assign_primo_on_dispatch(db: &mut PgConnection, employee_id: i32) -> sqlx::Result<()> {
    let mut crisis = CrisisState::get(&mut *db).await?.unwrap_or_default();
    if let Some(mut central) = central_slot_of(db, employee_id).await? {
        central.status = InterventionStatus::primo_keys(&mut *db)
            .await?
            .into_iter()
            .next();
        if crisis.zip_code.is_some() {
            central.zip_code = crisis.zip_code.clone();
        }
        let central = central.save(&mut *db).await?;
        crisis.slot_id = Some(central.id);
        crisis.save(&mut *db).await?;
        return Ok(());
    }
    let slot = match primo_slot(db, Some(&crisis)).await? {
        Some(slot) => slot,
        None => {
            let order = DispatchSlot::next_order(&mut *db).await?;
            let mut slot =
                DispatchSlot::insert(&mut *db, "intervention", "Intervention", order).await?;
            slot.status = InterventionStatus::primo_keys(&mut *db)
                .await?
                .into_iter()
                .next();
            slot.zip_code = crisis.zip_code.clone();
            let slot = slot.save(&mut *db).await?;
            crisis.slot_id = Some(slot.id);
            crisis.save(&mut *db).await?;
            slot
        }
    };
    match DispatchAssignment::of_employee(&mut *db, employee_id).await? {
        None => DispatchAssignment::insert(&mut *db, slot.id, employee_id).await?,
        Some(assignment) if assignment.slot_id != slot.id => {
            DispatchAssignment::move_to(
                &mut *db,
                assignment.id,
                slot.id,
                assignment.astreinte_fin_from_astreinte,
            )
            .await?
        }
        Some(_) => {}
    }
    DispatchAssignment::renumber(&mut *db, slot.id).await
}

async fn get_victim(db: &mut PgConnection, id: i32) -> AppResult<CrisisVictim> {
    CrisisVictim::find(db, id)
        .await?
        .ok_or_else(|| AppError::not_found("Blessé introuvable."))
}

pub async fn crisis(state: &AppState) -> AppResult<CrisisOut> {
    let members = CrisisMember::all(&state.db).await?;
    let member_ids: Vec<i32> = members.iter().map(|m| m.employee_id).collect();
    let by_id: HashMap<i32, Employee> = Employee::by_ids(&state.db, &member_ids)
        .await?
        .into_iter()
        .map(|e| (e.id, e))
        .collect();
    let primo = members
        .iter()
        .find(|m| m.is_primo)
        .and_then(|m| by_id.get(&m.employee_id))
        .map(CrisisEmployeeOut::from);
    let helpers = members
        .iter()
        .filter(|m| !m.is_primo)
        .filter_map(|m| by_id.get(&m.employee_id))
        .map(CrisisEmployeeOut::from)
        .collect();
    let victims = CrisisVictim::all(&state.db).await?;
    let employees = Employee::list_where(
        &state.db,
        "e.is_active IS TRUE AND e.is_temporary IS FALSE",
        // Par grade, puis ancienneté (date d'arrivée), puis ordre alphabétique.
        "g.level IS NULL, g.level, e.arrival_date IS NULL, e.arrival_date, \
         lower(e.first_name), lower(e.last_name), e.id",
    )
    .await?;
    let rooms = RoomWithBeds::all(&state.db).await?;
    let beds = rooms
        .iter()
        .flat_map(|r| {
            r.beds.iter().map(|bed| CrisisBedOut {
                id: bed.id,
                label: format!("{} · {}", r.room.name, bed.label),
                patient_name: bed.patient_name.clone(),
            })
        })
        .collect();
    let crisis = CrisisState::get(&state.db).await?;
    let slot = {
        let mut conn = state.db.acquire().await?;
        primo_slot(&mut conn, crisis.as_ref()).await?
    };
    let zip_code = match slot {
        Some(slot) => slot.zip_code,
        None => crisis.and_then(|c| c.zip_code),
    };
    Ok(CrisisOut {
        zip_code,
        primo,
        helpers,
        victims: victims.iter().map(CrisisVictimOut::from).collect(),
        employees: employees.iter().map(CrisisEmployeeOut::from).collect(),
        beds,
        groups: group_choices(state).await?,
    })
}

/// Remplace l'équipe. Un nouveau Primo est aussi affecté à l'intervention
/// « Primo » du Dispatch.
pub async fn set_team(
    state: &AppState,
    primo_id: Option<i32>,
    helper_ids: &[i32],
) -> AppResult<()> {
    let mut seen = HashSet::new();
    let helpers: Vec<i32> = helper_ids
        .iter()
        .copied()
        .filter(|id| seen.insert(*id) && Some(*id) != primo_id)
        .collect();
    let wanted: Vec<i32> = helpers.iter().copied().chain(primo_id).collect();
    let mut tx = state.db.begin().await?;
    let previous_primo = CrisisMember::primo_id(&mut *tx).await?;
    if !wanted.is_empty() {
        let found: HashSet<i32> = Employee::by_ids(&mut *tx, &wanted)
            .await?
            .into_iter()
            .filter(|e| e.is_active)
            .map(|e| e.id)
            .collect();
        if found != wanted.iter().copied().collect::<HashSet<_>>() {
            return Err(AppError::not_found("Employé introuvable ou inactif."));
        }
    }
    CrisisMember::delete_all(&mut *tx).await?;
    if let Some(primo) = primo_id {
        CrisisMember::insert(&mut *tx, primo, true).await?;
    }
    for helper in &helpers {
        CrisisMember::insert(&mut *tx, *helper, false).await?;
    }
    let on_dispatch = match primo_id {
        Some(primo) if Some(primo) != previous_primo => {
            assign_primo_on_dispatch(&mut tx, primo).await?;
            true
        }
        _ => false,
    };
    tx.commit().await?;
    if on_dispatch {
        push_snapshot(state).await;
        spawn_sheets_sync(state, SheetsScope::Employee);
    }
    Ok(())
}

/// Code postal de la crise, repris sur l'intervention « Primo ».
pub async fn set_zip(state: &AppState, zip_code: Option<String>) -> AppResult<()> {
    let mut tx = state.db.begin().await?;
    let mut crisis = CrisisState::get(&mut *tx).await?.unwrap_or_default();
    crisis.zip_code = zip_code.clone();
    crisis.save(&mut *tx).await?;
    let slot = primo_slot(&mut tx, Some(&crisis)).await?;
    if let Some(mut slot) = slot.clone() {
        slot.zip_code = zip_code;
        slot.save(&mut *tx).await?;
    }
    tx.commit().await?;
    if slot.is_some() {
        push_snapshot(state).await;
    }
    Ok(())
}

pub async fn create_victim(state: &AppState, v: NewVictim) -> AppResult<CrisisVictim> {
    Ok(CrisisVictim::insert(
        &state.db,
        &v.full_name,
        &v.affiliation,
        v.coma,
        v.severe,
        v.unconscious,
        &v.injuries,
    )
    .await?)
}

/// « Arrivé » coché : celui qui coche devient le médecin qui rapatrie ;
/// « Soigné » : le médecin soignant (si ces champs sont vides). « Canal » ne
/// se coche qu'une fois le blessé soigné.
pub async fn update_victim(
    state: &AppState,
    id: i32,
    changes: VictimChanges,
    user: &CurrentUser,
) -> AppResult<CrisisVictim> {
    let mut tx = state.db.begin().await?;
    let mut victim = get_victim(&mut tx, id).await?;
    let newly_arrived = changes.arrived == Some(true) && victim.arrived_at.is_none();
    let newly_cared = changes.care_done == Some(true) && !victim.care_done;
    let name_changed = changes.full_name.is_some();
    macro_rules! apply {
        ($($field:ident),*) => { $(if let Some(value) = changes.$field { victim.$field = value; })* };
    }
    apply!(
        full_name,
        affiliation,
        coma,
        severe,
        unconscious,
        injuries,
        repatriating_doctor,
        treating_doctor,
        care_done
    );
    if let Some(channel_added) = changes.channel_added {
        victim.channel_added = channel_added;
    }
    if changes.arrived == Some(false) {
        victim.arrived_at = None;
    } else if newly_arrived {
        victim.arrived_at = Some(Utc::now());
    }
    if !victim.care_done {
        if changes.channel_added == Some(true) {
            return Err(AppError::conflict("Cochez « Soigné » avant « Canal »."));
        }
        victim.channel_added = false;
    }
    let sets_repatriating = newly_arrived && victim.repatriating_doctor.is_empty();
    let sets_treating = newly_cared && victim.treating_doctor.is_empty();
    if sets_repatriating || sets_treating {
        let name = user_display_name(state, user).await?;
        if sets_repatriating {
            victim.repatriating_doctor = name.clone();
        }
        if sets_treating {
            victim.treating_doctor = name;
        }
    }
    match changes.bed_id {
        Some(next_bed) if next_bed != victim.bed_id => {
            if next_bed.is_some() && victim.care_done {
                return Err(AppError::conflict(
                    "Ce blessé est déjà soigné : il n’a plus besoin de lit.",
                ));
            }
            release_bed(&mut tx, &mut victim).await?;
            if let Some(bed_id) = next_bed {
                install_in_bed(state, &mut tx, &mut victim, bed_id).await?;
            }
        }
        _ if victim.care_done => release_bed(&mut tx, &mut victim).await?,
        _ if name_changed => {
            if let Some(bed_id) = victim.bed_id
                && let Some(mut bed) = HospitalBed::find(&mut *tx, bed_id).await?
            {
                bed.patient_name = Some(bed_patient_name(&victim));
                bed.save(&mut *tx).await?;
            }
        }
        _ => {}
    }
    let victim = victim.save(&mut *tx).await?;
    tx.commit().await?;
    Ok(victim)
}

pub async fn delete_victim(state: &AppState, id: i32) -> AppResult<()> {
    let mut tx = state.db.begin().await?;
    let mut victim = get_victim(&mut tx, id).await?;
    release_bed(&mut tx, &mut victim).await?;
    CrisisVictim::delete(&mut *tx, victim.id).await?;
    tx.commit().await?;
    Ok(())
}

/// Tempête : vide blessés, équipe et code postal, libère les lits des blessés,
/// supprime l'intervention « Primo » (une case fixe perd seulement statut,
/// lieu, code postal et salle). Le Primo rejoint l'Hôpital, sauf s'il est à
/// la Centrale liée à la crise : il y reste, seules les infos de la case sont
/// vidées. Les assistants redeviennent disponibles.
pub async fn reset_crisis(state: &AppState) -> AppResult<()> {
    let mut tx = state.db.begin().await?;
    let crisis = CrisisState::get(&mut *tx).await?;
    let slot = primo_slot(&mut tx, crisis.as_ref()).await?;
    let primo = CrisisMember::primo_id(&mut *tx).await?;
    let hospital = DispatchSlot::first_of_kind(&mut *tx, "hopital").await?;
    let primo_stays = match (primo, &slot) {
        (Some(primo), Some(slot)) if slot.kind == CENTRAL_KIND => central_slot_of(&mut tx, primo)
            .await?
            .is_some_and(|central| central.id == slot.id),
        _ => false,
    };
    if let Some(primo) = primo.filter(|_| !primo_stays) {
        DispatchAssignment::delete_of_employees(&mut *tx, &[primo]).await?;
        if let Some(hospital) = &hospital {
            DispatchAssignment::append(&mut *tx, hospital.id, primo).await?;
        }
    }
    if let Some(slot) = &slot {
        if FIXED_SLOT_KINDS.contains(&slot.kind.as_str()) {
            let mut fixed = slot.clone();
            fixed.status = None;
            fixed.location = None;
            fixed.zip_code = None;
            fixed.consultation_room = None;
            fixed.save(&mut *tx).await?;
        } else {
            DispatchSlot::delete(&mut *tx, slot.id).await?;
        }
    }
    for mut victim in CrisisVictim::in_beds(&mut *tx).await? {
        release_bed(&mut tx, &mut victim).await?;
    }
    CrisisVictim::delete_all(&mut *tx).await?;
    CrisisMember::delete_all(&mut *tx).await?;
    CrisisState::delete(&mut *tx).await?;
    tx.commit().await?;
    if slot.is_some() || (primo.is_some() && hospital.is_some()) {
        push_snapshot(state).await;
        spawn_sheets_sync(state, SheetsScope::Employee);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accident_text() {
        assert_eq!(bed_accident(""), "Crise");
        assert_eq!(bed_accident("Fracture"), "Crise : Fracture");
        assert_eq!(bed_accident(&"x".repeat(300)).chars().count(), 200);
    }
}
