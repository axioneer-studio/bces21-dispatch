//! Opérations sur le tableau du Dispatch : cases, affectations, radios, état
//! et prise de note. Chaque opération valide puis diffuse le nouvel état.

use serde_json::Value;

use crate::errors::{AppError, AppResult};
use crate::models::dispatch::{
    DispatchAssignment, DispatchNote, DispatchRadio, DispatchSlot, DispatchState,
    SlotWithAssignments, mask_serial,
};
use crate::models::employee::Employee;
use crate::models::intervention_status::InterventionStatus;
use crate::models::logs::{
    SlotChange, SlotLog, TARGET_CENTRALE, TARGET_INTERVENTION, TileMove,
};
use crate::services::access::CurrentUser;
use crate::services::dispatch::{
    FIXED_SLOT_KINDS, SheetsScope, current_snapshot, log_hospital_status,
    push_employees_changed, push_snapshot, spawn_sheets_sync,
};
use crate::services::stock::user_name;
use crate::services::{crisis_link, hospital_places};
use crate::state::AppState;
use crate::utils::patch::Patch;

/// Champs modifiables d'une case (absents : inchangés).
#[derive(Debug, Default)]
pub struct SlotChanges {
    pub title: Patch<String>,
    pub status: Patch<String>,
    pub zip_code: Patch<String>,
    pub consultation_room: Patch<String>,
    pub location: Patch<String>,
    pub type_label: Patch<String>,
}

/// Porteur et état d'une radio (absents : inchangés).
#[derive(Debug, Default)]
pub struct RadioChanges {
    pub employee_id: Patch<i32>,
    pub is_on: Patch<bool>,
    pub is_loading: Patch<bool>,
}

fn slot_not_found() -> AppError {
    AppError::not_found("Slot introuvable")
}

pub async fn update_note(state: &AppState, content: &str) -> AppResult<Value> {
    DispatchNote::set(&state.db, content).await?;
    push_snapshot(state).await;
    current_snapshot(state).await
}

pub async fn create_slot(
    state: &AppState,
    kind: &str,
    user: &CurrentUser,
) -> AppResult<SlotWithAssignments> {
    let logged_by = user_name(state, user).await?;
    let order = DispatchSlot::next_order(&state.db).await?;
    let mut title = kind.to_owned();
    if let Some(first) = title.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    let slot = DispatchSlot::insert(&state.db, kind, &title, order).await?;
    if let Some(target) = log_target(&slot) {
        SlotLog::insert(
            &state.db,
            &logged_by,
            target,
            "created",
            Some(slot.id),
            &slot_label(&slot),
            &[],
        )
        .await?;
    }
    push_snapshot(state).await;
    Ok(SlotWithAssignments {
        slot,
        assignments: Vec::new(),
    })
}

pub async fn update_slot(
    state: &AppState,
    slot_id: i32,
    changes: SlotChanges,
    user: &CurrentUser,
) -> AppResult<SlotWithAssignments> {
    let logged_by = user_name(state, user).await?;
    let mut tx = state.db.begin().await?;
    let mut slot = DispatchSlot::find_for_update(&mut tx, slot_id)
        .await?
        .ok_or_else(slot_not_found)?;
    let before = slot.clone();
    if let Some(room) = changes.consultation_room.value() {
        let rooms = hospital_places::consultation_rooms(&state.db).await?;
        if !rooms.iter().any(|candidate| candidate.key == *room) {
            return Err(AppError::unprocessable(
                "Cette salle n'est pas proposée en consultation.",
            ));
        }
    }
    let status_changed = changes.status.is_set();
    let apply = |field: &mut Option<String>, patch: Patch<String>| {
        if let Some(value) = patch.into_option() {
            *field = value;
        }
    };
    apply(&mut slot.title, changes.title);
    apply(&mut slot.status, changes.status);
    apply(&mut slot.zip_code, changes.zip_code);
    apply(&mut slot.consultation_room, changes.consultation_room);
    apply(&mut slot.location, changes.location);
    apply(&mut slot.type_label, changes.type_label);
    if status_changed {
        // La salle ne vaut que pour une consultation : un autre statut la retire.
        let kind = match &slot.status {
            Some(status) => InterventionStatus::kind_of(&mut *tx, status).await?,
            None => None,
        };
        if kind.as_deref() != Some("consultation") {
            slot.consultation_room = None;
        }
    }
    let slot = slot.save(&mut *tx).await?;
    if status_changed {
        crisis_link::sync_crisis_from_slot(&mut tx, &slot, None).await?;
    }
    if let Some(target) = log_target(&slot) {
        let diff = slot_changes(state, &before, &slot).await?;
        if !diff.is_empty() {
            SlotLog::insert(
                &mut *tx,
                &logged_by,
                target,
                "updated",
                Some(slot.id),
                &slot_label(&slot),
                &diff,
            )
            .await?;
        }
    }
    tx.commit().await?;
    push_snapshot(state).await;
    let mut conn = state.db.acquire().await?;
    SlotWithAssignments::find(&mut conn, slot_id).await?.ok_or_else(slot_not_found)
}

pub async fn delete_slot(
    state: &AppState,
    slot_id: i32,
    user: &CurrentUser,
) -> AppResult<()> {
    let logged_by = user_name(state, user).await?;
    let mut tx = state.db.begin().await?;
    let slot = DispatchSlot::find_for_update(&mut tx, slot_id)
        .await?
        .ok_or_else(slot_not_found)?;
    if FIXED_SLOT_KINDS.contains(&slot.kind.as_str()) {
        return Err(AppError::bad_request("Case fixe — non supprimable"));
    }
    crisis_link::slot_emptied(&mut tx, slot.id).await?;
    DispatchSlot::delete(&mut *tx, slot.id).await?;
    if let Some(target) = log_target(&slot) {
        SlotLog::insert(
            &mut *tx,
            &logged_by,
            target,
            "deleted",
            Some(slot.id),
            &slot_label(&slot),
            &[],
        )
        .await?;
    }
    tx.commit().await?;
    push_snapshot(state).await;
    Ok(())
}

/// Nom d'une case dans les Logs : la case fixe, ou « Intervention » et son titre
/// (à défaut son lieu).
fn slot_label(slot: &DispatchSlot) -> String {
    let fixed = match slot.kind.as_str() {
        "centrale" => Some("Centrale"),
        "hopital" => Some("Hôpital"),
        "astreinte" => Some("Astreinte"),
        "conges" => Some("Congés"),
        "ipt" => Some("IPT"),
        "astreinte-fin" => Some("Astreinte fin de service"),
        "pause" => Some("Pause"),
        _ => None,
    };
    if let Some(label) = fixed {
        return label.to_owned();
    }
    let kind = if slot.kind == "consultation" {
        "Consultation"
    } else {
        "Intervention"
    };
    // Le titre par défaut (« Intervention ») ne répète pas le type.
    let detail = [slot.title.as_deref(), slot.location.as_deref()]
        .into_iter()
        .flatten()
        .map(str::trim)
        .find(|text| !text.is_empty() && !text.eq_ignore_ascii_case(kind));
    match detail {
        Some(detail) => format!("{kind} · {detail}"),
        None => kind.to_owned(),
    }
}

/// Onglet des Logs d'une case : interventions et consultations, ou Centrale.
fn log_target(slot: &DispatchSlot) -> Option<&'static str> {
    match slot.kind.as_str() {
        "intervention" | "consultation" => Some(TARGET_INTERVENTION),
        "centrale" => Some(TARGET_CENTRALE),
        _ => None,
    }
}

/// Champs changés d'une case, avec des libellés lisibles (statut et salle par leur nom).
async fn slot_changes(
    state: &AppState,
    before: &DispatchSlot,
    after: &DispatchSlot,
) -> AppResult<Vec<SlotChange>> {
    let clean = |value: &Option<String>| {
        value.as_deref().map(str::trim).filter(|text| !text.is_empty()).map(str::to_owned)
    };
    let mut changes = Vec::new();
    let mut push = |field: &str, from: Option<String>, to: Option<String>| {
        if from != to {
            changes.push(SlotChange {
                field: field.to_owned(),
                from,
                to,
            });
        }
    };
    if clean(&before.status) != clean(&after.status) {
        let statuses = InterventionStatus::all(&state.db).await?;
        let label = |key: Option<String>| {
            key.map(|key| {
                statuses.iter().find(|status| status.key == key).map_or(
                    key.clone(),
                    |status| {
                        format!("{} {}", status.emoji, status.label).trim().to_owned()
                    },
                )
            })
        };
        push("Statut", label(clean(&before.status)), label(clean(&after.status)));
    }
    if clean(&before.consultation_room) != clean(&after.consultation_room) {
        let rooms = hospital_places::consultation_rooms(&state.db).await?;
        let label = |key: Option<String>| {
            key.map(|key| {
                rooms
                    .iter()
                    .find(|room| room.key == key)
                    .map_or(key.clone(), |room| room.label.clone())
            })
        };
        push(
            "Salle",
            label(clean(&before.consultation_room)),
            label(clean(&after.consultation_room)),
        );
    }
    push("Titre", clean(&before.title), clean(&after.title));
    push("Lieu", clean(&before.location), clean(&after.location));
    push("Code postal", clean(&before.zip_code), clean(&after.zip_code));
    push("Type", clean(&before.type_label), clean(&after.type_label));
    Ok(changes)
}

fn employee_name(employee: &Employee) -> String {
    format!("{} {}", employee.first_name, employee.last_name).trim().to_owned()
}

pub async fn assign(
    state: &AppState,
    slot_id: i32,
    employee_id: i32,
    user: &CurrentUser,
) -> AppResult<SlotWithAssignments> {
    let moved_by = user_name(state, user).await?;
    let mut tx = state.db.begin().await?;
    let slot = DispatchSlot::find_for_update(&mut tx, slot_id)
        .await?
        .ok_or_else(slot_not_found)?;
    let employee = Employee::find(&mut *tx, employee_id)
        .await?
        .ok_or_else(|| AppError::not_found("Employé introuvable"))?;
    if !employee.is_active {
        return Err(AppError::conflict("Cet employé est inactif."));
    }
    let assignment = DispatchAssignment::of_employee(&mut *tx, employee.id).await?;
    let from_pool = assignment.is_none();
    let joined = assignment.as_ref().is_none_or(|a| a.slot_id != slot.id);
    let previous = match &assignment {
        Some(existing) if existing.slot_id != slot.id => {
            DispatchSlot::find(&mut *tx, existing.slot_id).await?
        }
        _ => None,
    };
    if joined && slot.kind == "astreinte" {
        // Entrée en astreinte depuis « Hors service BCES » : à valider.
        // Déplacée depuis une autre case, la personne est déjà en service.
        sqlx::query(
            "UPDATE employees SET astreinte_validated = $2, updated_at = now() WHERE id = $1",
        )
        .bind(employee.id)
        .bind(!from_pool)
        .execute(&mut *tx)
        .await?;
    }
    match &assignment {
        None => DispatchAssignment::insert(&mut *tx, slot.id, employee.id).await?,
        Some(existing) if existing.slot_id != slot.id => {
            let from_astreinte =
                previous.as_ref().is_some_and(|previous| previous.kind == "astreinte")
                    && slot.kind == "astreinte-fin";
            crisis_link::employee_left_slot(&mut tx, Some(existing.slot_id), employee.id)
                .await?;
            DispatchAssignment::move_to(&mut *tx, existing.id, slot.id, from_astreinte)
                .await?;
        }
        Some(_) => {}
    }
    if joined {
        crisis_link::sync_crisis_from_slot(&mut tx, &slot, Some(employee.id)).await?;
        TileMove::insert(
            &mut *tx,
            &moved_by,
            employee.id,
            &employee_name(&employee),
            previous.as_ref().map(slot_label).as_deref(),
            Some(&slot_label(&slot)),
        )
        .await?;
    }
    DispatchAssignment::renumber(&mut *tx, slot_id).await?;
    tx.commit().await?;
    if joined && slot.kind == "astreinte" {
        push_employees_changed(state).await;
    }
    push_snapshot(state).await;
    spawn_sheets_sync(state, SheetsScope::Employee);
    let mut conn = state.db.acquire().await?;
    SlotWithAssignments::find(&mut conn, slot_id).await?.ok_or_else(slot_not_found)
}

pub async fn unassign(
    state: &AppState,
    slot_id: i32,
    employee_id: i32,
    user: &CurrentUser,
) -> AppResult<SlotWithAssignments> {
    let moved_by = user_name(state, user).await?;
    let mut tx = state.db.begin().await?;
    let slot = DispatchSlot::find_for_update(&mut tx, slot_id)
        .await?
        .ok_or_else(slot_not_found)?;
    if DispatchAssignment::delete(&mut *tx, slot_id, employee_id).await? {
        if let Some(employee) = Employee::find(&mut *tx, employee_id).await? {
            TileMove::insert(
                &mut *tx,
                &moved_by,
                employee.id,
                &employee_name(&employee),
                Some(&slot_label(&slot)),
                None,
            )
            .await?;
        }
        DispatchRadio::switch_off_of_employee(&mut *tx, employee_id).await?;
        crisis_link::employee_left_slot(&mut tx, Some(slot_id), employee_id).await?;
        DispatchAssignment::renumber(&mut *tx, slot_id).await?;
    }
    tx.commit().await?;
    let mut conn = state.db.acquire().await?;
    let slot = SlotWithAssignments::find(&mut conn, slot_id)
        .await?
        .ok_or_else(slot_not_found)?;
    drop(conn);
    push_snapshot(state).await;
    spawn_sheets_sync(state, SheetsScope::Employee);
    Ok(slot)
}

pub async fn update_radio(
    state: &AppState,
    radio_id: i32,
    changes: RadioChanges,
) -> AppResult<DispatchRadio> {
    let mut radio = DispatchRadio::find(&state.db, radio_id)
        .await?
        .ok_or_else(|| AppError::not_found("Radio introuvable"))?;
    if let Some(employee_id) = changes.employee_id.value() {
        let employee = Employee::find(&state.db, *employee_id).await?;
        let Some(employee) = employee.filter(|employee| employee.is_active) else {
            return Err(AppError::not_found("Employé actif introuvable."));
        };
        if let Some(other) =
            DispatchRadio::other_serial_of(&state.db, employee.id, radio_id).await?
        {
            let shown = mask_serial(&other);
            let shown = if shown.is_empty() {
                "sans numéro".to_owned()
            } else {
                shown
            };
            return Err(AppError::conflict(format!(
                "Cet employé a déjà une radio ({shown})."
            )));
        }
    }
    if let Some(value) = changes.employee_id.into_option() {
        radio.doctor_id = None;
        radio.employee_id = value;
    }
    let wants_on = changes.is_on.value().copied().unwrap_or(false);
    let wants_loading = changes.is_loading.value().copied().unwrap_or(false);
    if radio.employee_id.is_none() {
        if wants_on || wants_loading {
            return Err(AppError::conflict(
                "Affectez la radio à un employé avant de l’allumer.",
            ));
        }
        radio.is_on = false;
        radio.is_loading = false;
    } else if wants_on && wants_loading {
        return Err(AppError::unprocessable(
            "Une radio ne peut pas être à la fois ON et indisponible.",
        ));
    } else {
        if let Some(on) = changes.is_on.value() {
            radio.is_on = *on;
        }
        if let Some(loading) = changes.is_loading.value() {
            radio.is_loading = *loading;
        }
        if wants_on {
            radio.is_loading = false;
        } else if wants_loading {
            radio.is_on = false;
        }
    }
    let radio = radio.save(&state.db).await?;
    push_snapshot(state).await;
    Ok(radio)
}

pub async fn update_state(
    state: &AppState,
    hospital_status: Option<String>,
    radio_codes: Option<String>,
    user: &CurrentUser,
) -> AppResult<DispatchState> {
    let by = user_name(state, user).await?;
    // Ligne bloquée : plusieurs Dispatch ouverts peuvent fermer l'hôpital en même temps.
    let mut tx = state.db.begin().await?;
    let mut current = DispatchState::get_for_update(&mut tx).await?;
    if let Some(status) = hospital_status {
        // Plus personne en service : c'est la page Dispatch qui ferme, pas la personne.
        let automatic = status == "ferme" && !DispatchAssignment::any(&mut *tx).await?;
        let by = (!automatic).then_some(by.as_str());
        log_hospital_status(&mut *tx, by, &current.hospital_status, &status).await?;
        current.hospital_status = status;
    }
    if let Some(codes) = radio_codes {
        current.radio_codes = codes;
    }
    let current = current.save(&mut *tx).await?;
    tx.commit().await?;
    spawn_sheets_sync(state, SheetsScope::State(current.hospital_status.clone()));
    push_snapshot(state).await;
    Ok(current)
}
