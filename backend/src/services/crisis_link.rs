//! Lien entre la Crise et son intervention « Primo » du Dispatch.
//!
//! La crise a au plus une intervention « Primo » (`crisis_state.slot_id`) :
//! désigner un Primo l'y affecte ; passer une intervention au statut
//! « Primo » en fait celle de la crise si elle n'en a pas ; l'équipe suit les
//! membres de cette intervention (premier arrivé Primo, les suivants en
//! assistance ; qui la quitte quitte l'équipe, et si c'était le Primo, le
//! suivant prend sa place).

use sqlx::PgConnection;

use crate::models::crisis::{CrisisMember, CrisisState};
use crate::models::dispatch::{DispatchAssignment, DispatchSlot};
use crate::models::intervention_status::InterventionStatus;

/// Intervention « Primo » de la crise, si elle existe encore sur le Dispatch.
pub async fn primo_slot(
    db: &mut PgConnection,
    state: Option<&CrisisState>,
) -> sqlx::Result<Option<DispatchSlot>> {
    match state.and_then(|state| state.slot_id) {
        Some(slot_id) => DispatchSlot::find(db, slot_id).await,
        None => Ok(None),
    }
}

pub async fn linked_slot_id(db: &mut PgConnection) -> sqlx::Result<Option<i32>> {
    let state = CrisisState::get(&mut *db).await?;
    Ok(primo_slot(db, state.as_ref()).await?.map(|slot| slot.id))
}

/// Ajoute à l'équipe : Primo s'il n'y en a pas, sinon en assistance.
async fn add_member(db: &mut PgConnection, employee_id: i32) -> sqlx::Result<()> {
    if CrisisMember::find(&mut *db, employee_id).await?.is_some() {
        return Ok(());
    }
    let has_primo = CrisisMember::primo_id(&mut *db).await?.is_some();
    CrisisMember::insert(db, employee_id, !has_primo).await
}

/// Une intervention change de statut ou reçoit quelqu'un (`joined_id`).
pub async fn sync_crisis_from_slot(
    db: &mut PgConnection,
    slot: &DispatchSlot,
    joined_id: Option<i32>,
) -> sqlx::Result<()> {
    let mut state = CrisisState::get(&mut *db).await?.unwrap_or_default();
    let linked = primo_slot(db, Some(&state)).await?;
    let newly_linked = linked.is_none()
        && match &slot.status {
            Some(status) => {
                InterventionStatus::primo_keys(&mut *db).await?.contains(status)
            }
            None => false,
        };
    let linked_id = if newly_linked {
        state.slot_id = Some(slot.id);
        if slot.zip_code.as_deref().is_some_and(|zip| !zip.is_empty()) {
            state.zip_code = slot.zip_code.clone();
        }
        state.save(&mut *db).await?;
        Some(slot.id)
    } else {
        linked.map(|linked| linked.id)
    };
    if linked_id != Some(slot.id) {
        return Ok(());
    }
    if newly_linked {
        for employee_id in
            DispatchAssignment::employee_ids_by_arrival(&mut *db, slot.id).await?
        {
            add_member(db, employee_id).await?;
        }
    } else if let Some(employee_id) = joined_id {
        add_member(db, employee_id).await?;
    }
    Ok(())
}

/// Quelqu'un quitte une intervention (retiré ou déplacé).
pub async fn employee_left_slot(
    db: &mut PgConnection,
    slot_id: Option<i32>,
    employee_id: i32,
) -> sqlx::Result<()> {
    let Some(slot_id) = slot_id else {
        return Ok(());
    };
    if Some(slot_id) != linked_slot_id(db).await? {
        return Ok(());
    }
    let Some(member) = CrisisMember::find(&mut *db, employee_id).await? else {
        return Ok(());
    };
    CrisisMember::delete(&mut *db, employee_id).await?;
    if !member.is_primo {
        return Ok(());
    }
    let remaining: Vec<i32> =
        DispatchAssignment::employee_ids_by_arrival(&mut *db, slot_id)
            .await?
            .into_iter()
            .filter(|other| *other != employee_id)
            .collect();
    let Some(successor) = remaining.first().copied() else {
        return Ok(());
    };
    if CrisisMember::find(&mut *db, successor).await?.is_none() {
        CrisisMember::insert(db, successor, true).await
    } else {
        CrisisMember::set_primo(db, successor).await
    }
}

/// Avant de vider ou de supprimer une intervention : si c'est celle de la
/// crise, ses membres quittent l'équipe.
pub async fn slot_emptied(db: &mut PgConnection, slot_id: i32) -> sqlx::Result<()> {
    if Some(slot_id) != linked_slot_id(db).await? {
        return Ok(());
    }
    let employee_ids =
        DispatchAssignment::employee_ids_by_arrival(&mut *db, slot_id).await?;
    if !employee_ids.is_empty() {
        CrisisMember::delete_many(db, &employee_ids).await?;
    }
    Ok(())
}
