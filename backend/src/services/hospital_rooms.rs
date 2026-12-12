//! Chambres et lits de l'hôpital : lieux d'intervention et salles de
//! consultation du Dispatch, patients, raisons d'hospitalisation.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use crate::errors::{AppError, AppResult};
use crate::models::hospital::{
    HospitalBed, HospitalBedReason, HospitalRoom, RoomWithBeds,
};
use crate::services::access::CurrentUser;
use crate::services::dispatch::push_snapshot;
use crate::services::hospital_places::{
    bed_place_key, ensure_places_unused, room_place_key,
};
use crate::state::AppState;
use crate::utils::patch::Patch;

static BED_LABEL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^lit (\d+)$").unwrap());

pub fn room_not_found() -> AppError {
    AppError::not_found("Chambre introuvable.")
}

pub fn bed_not_found() -> AppError {
    AppError::not_found("Lit introuvable.")
}

pub fn reason_not_found() -> AppError {
    AppError::not_found("Raison introuvable.")
}

/// Premier « Lit N » libre de la chambre.
pub fn next_bed_label(beds: &[HospitalBed]) -> String {
    let used: HashSet<u64> = beds
        .iter()
        .filter_map(|bed| BED_LABEL.captures(&bed.label).and_then(|c| c[1].parse().ok()))
        .collect();
    let mut number = 1;
    while used.contains(&number) {
        number += 1;
    }
    format!("Lit {number}")
}

/// Réglages d'une chambre ou d'un lit (`None` : inchangés).
pub struct PlaceSettings {
    pub name: String,
    pub is_place: Option<bool>,
    pub is_consultation: Option<bool>,
    /// `Missing` : couleur inchangée (sauf si ce n'est plus un lieu).
    pub color: Patch<String>,
}

async fn room(state: &AppState, id: i32) -> AppResult<RoomWithBeds> {
    RoomWithBeds::find(&state.db, id).await?.ok_or_else(room_not_found)
}

pub async fn get_bed(state: &AppState, id: i32) -> AppResult<HospitalBed> {
    HospitalBed::find(&state.db, id).await?.ok_or_else(bed_not_found)
}

async fn ensure_room_name_available(
    state: &AppState,
    name: &str,
    except: Option<i32>,
) -> AppResult<()> {
    if HospitalRoom::name_taken(&state.db, name, except).await? {
        return Err(AppError::conflict("Une chambre porte déjà ce nom."));
    }
    Ok(())
}

pub async fn create_room(
    state: &AppState,
    settings: PlaceSettings,
) -> AppResult<RoomWithBeds> {
    ensure_room_name_available(state, &settings.name, None).await?;
    let is_place = settings.is_place.unwrap_or(false);
    let color = if is_place {
        settings.color.value().cloned()
    } else {
        None
    };
    let created = HospitalRoom::insert(
        &state.db,
        &settings.name,
        is_place,
        settings.is_consultation.unwrap_or(false),
        color.as_deref(),
    )
    .await?;
    if created.shown_in_dispatch() {
        push_snapshot(state).await;
    }
    Ok(RoomWithBeds {
        room: created,
        beds: Vec::new(),
    })
}

/// Renomme la chambre et règle ses cases « Lieu d'intervention » et « Lieu de
/// consultation » (le nom figure aussi dans le lieu de ses lits).
pub async fn update_room(
    state: &AppState,
    id: i32,
    settings: PlaceSettings,
) -> AppResult<RoomWithBeds> {
    let RoomWithBeds {
        room: mut item,
        beds,
    } = room(state, id).await?;
    ensure_room_name_available(state, &settings.name, Some(item.id)).await?;
    let key = room_place_key(item.id);
    if settings.is_place == Some(false) && item.is_place {
        ensure_places_unused(
            &state.db,
            std::slice::from_ref(&key),
            "cette chambre",
            true,
            false,
        )
        .await?;
    }
    if settings.is_consultation == Some(false) && item.is_consultation {
        ensure_places_unused(
            &state.db,
            std::slice::from_ref(&key),
            "cette chambre",
            false,
            true,
        )
        .await?;
    }
    let mut places_changed =
        item.shown_in_dispatch() || beds.iter().any(HospitalBed::shown_in_dispatch);
    item.name = settings.name;
    if let Some(is_place) = settings.is_place {
        places_changed |= is_place;
        item.is_place = is_place;
    }
    if let Some(is_consultation) = settings.is_consultation {
        places_changed |= is_consultation;
        item.is_consultation = is_consultation;
    }
    if settings.color.is_set() || !item.is_place {
        item.color = if item.is_place {
            settings.color.into_value()
        } else {
            None
        };
    }
    let item = item.save(&state.db).await?;
    if places_changed {
        push_snapshot(state).await;
    }
    Ok(RoomWithBeds {
        room: item,
        beds,
    })
}

pub async fn delete_room(state: &AppState, id: i32) -> AppResult<()> {
    let RoomWithBeds {
        room: item,
        beds,
    } = room(state, id).await?;
    if beds.iter().any(|bed| bed.patient_name.as_deref().is_some_and(|n| !n.is_empty())) {
        return Err(AppError::conflict(
            "Libérez les lits occupés avant de supprimer la chambre.",
        ));
    }
    let keys: Vec<String> = std::iter::once(room_place_key(item.id))
        .chain(beds.iter().map(|b| bed_place_key(b.id)))
        .collect();
    ensure_places_unused(
        &state.db,
        &keys,
        "cette chambre ou l'un de ses lits",
        true,
        true,
    )
    .await?;
    let was_place =
        item.shown_in_dispatch() || beds.iter().any(HospitalBed::shown_in_dispatch);
    HospitalRoom::delete(&state.db, item.id).await?;
    if was_place {
        push_snapshot(state).await;
    }
    Ok(())
}

pub async fn create_bed(state: &AppState, room_id: i32) -> AppResult<HospitalBed> {
    let RoomWithBeds {
        room: item,
        beds,
    } = room(state, room_id).await?;
    Ok(HospitalBed::insert(&state.db, item.id, &next_bed_label(&beds)).await?)
}

/// Renomme le lit (il garde sa place) et règle ses cases de lieu.
pub async fn update_bed(
    state: &AppState,
    id: i32,
    settings: PlaceSettings,
) -> AppResult<HospitalBed> {
    let mut bed = get_bed(state, id).await?;
    let key = bed_place_key(bed.id);
    if settings.is_place == Some(false) && bed.is_place {
        ensure_places_unused(
            &state.db,
            std::slice::from_ref(&key),
            "ce lit",
            true,
            false,
        )
        .await?;
    }
    if settings.is_consultation == Some(false) && bed.is_consultation {
        ensure_places_unused(
            &state.db,
            std::slice::from_ref(&key),
            "ce lit",
            false,
            true,
        )
        .await?;
    }
    if HospitalBed::label_taken(&state.db, bed.room_id, &settings.name, bed.id).await? {
        return Err(AppError::conflict("Un lit de cette chambre porte déjà ce nom."));
    }
    let mut places_changed = bed.shown_in_dispatch();
    bed.label = settings.name;
    if let Some(is_place) = settings.is_place {
        places_changed |= is_place;
        bed.is_place = is_place;
    }
    if let Some(is_consultation) = settings.is_consultation {
        places_changed |= is_consultation;
        bed.is_consultation = is_consultation;
    }
    if settings.color.is_set() || !bed.is_place {
        bed.color = if bed.is_place {
            settings.color.into_value()
        } else {
            None
        };
    }
    let bed = bed.save(&state.db).await?;
    if places_changed {
        push_snapshot(state).await;
    }
    Ok(bed)
}

pub async fn delete_bed(state: &AppState, id: i32) -> AppResult<()> {
    let bed = get_bed(state, id).await?;
    if bed.patient_name.as_deref().is_some_and(|n| !n.is_empty()) {
        return Err(AppError::conflict("Libérez ce lit avant de le supprimer."));
    }
    ensure_places_unused(&state.db, &[bed_place_key(bed.id)], "ce lit", true, true)
        .await?;
    let was_place = bed.shown_in_dispatch();
    HospitalBed::delete(&state.db, bed.id).await?;
    if was_place {
        push_snapshot(state).await;
    }
    Ok(())
}

/// Fiche patient d'un lit.
pub struct PatientData {
    pub patient_name: String,
    pub assigned_by: Option<String>,
    pub accident: String,
    pub arrival_date: chrono::NaiveDate,
    pub police_status: String,
    pub reason: String,
}

/// Affecte un patient au lit, ou met à jour sa fiche s'il y est déjà.
pub async fn set_patient(
    state: &AppState,
    id: i32,
    data: PatientData,
    user: &CurrentUser,
) -> AppResult<HospitalBed> {
    let mut bed = get_bed(state, id).await?;
    if bed.patient_name.as_deref().is_none_or(str::is_empty) {
        let u = &user.user;
        let name = format!(
            "{} {}",
            u.prenom_rp.as_deref().unwrap_or(""),
            u.nom_rp.as_deref().unwrap_or("")
        )
        .trim()
        .to_owned();
        let name = if name.is_empty() {
            u.discord_username.clone()
        } else {
            name
        };
        bed.assigned_by = Some(name.chars().take(120).collect());
    }
    bed.patient_name = Some(data.patient_name);
    if let Some(assigned_by) = data.assigned_by.filter(|a| !a.is_empty()) {
        bed.assigned_by = Some(assigned_by);
    }
    bed.accident = data.accident;
    bed.arrival_date = Some(data.arrival_date);
    bed.police_status = data.police_status;
    bed.reason = data.reason;
    Ok(bed.save(&state.db).await?)
}

pub async fn set_flags(
    state: &AppState,
    id: i32,
    care_done: Option<bool>,
    police_status: Option<String>,
) -> AppResult<HospitalBed> {
    let mut bed = get_bed(state, id).await?;
    if bed.patient_name.as_deref().is_none_or(str::is_empty) {
        return Err(AppError::conflict("Ce lit est libre."));
    }
    if let Some(care_done) = care_done {
        bed.care_done = care_done;
    }
    if let Some(police_status) = police_status {
        bed.police_status = police_status;
    }
    Ok(bed.save(&state.db).await?)
}

/// Libère le lit (la victime de crise qui l'occupait n'a plus de lit).
pub async fn release_bed(state: &AppState, id: i32) -> AppResult<HospitalBed> {
    let mut bed = get_bed(state, id).await?;
    bed.clear_patient();
    let mut tx = state.db.begin().await?;
    let bed = bed.save(&mut *tx).await?;
    sqlx::query("UPDATE crisis_victims SET bed_id = NULL WHERE bed_id = $1")
        .bind(bed.id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(bed)
}

pub async fn create_reason(state: &AppState, name: &str) -> AppResult<HospitalBedReason> {
    if HospitalBedReason::name_exists(&state.db, name).await? {
        return Err(AppError::conflict("Cette raison existe déjà."));
    }
    Ok(HospitalBedReason::insert(&state.db, name).await?)
}

pub async fn set_reason_color(
    state: &AppState,
    id: i32,
    color: Option<String>,
) -> AppResult<HospitalBedReason> {
    HospitalBedReason::find(&state.db, id).await?.ok_or_else(reason_not_found)?;
    Ok(HospitalBedReason::set_color(&state.db, id, color.as_deref()).await?)
}

pub async fn delete_reason(state: &AppState, id: i32) -> AppResult<()> {
    HospitalBedReason::find(&state.db, id).await?.ok_or_else(reason_not_found)?;
    HospitalBedReason::delete(&state.db, id).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bed(label: &str) -> HospitalBed {
        HospitalBed {
            id: 1,
            room_id: 1,
            label: label.into(),
            is_place: false,
            is_consultation: false,
            color: None,
            patient_name: None,
            assigned_by: None,
            accident: String::new(),
            arrival_date: None,
            care_done: false,
            police_status: "none".into(),
            reason: String::new(),
        }
    }

    #[test]
    fn next_label_fills_gaps() {
        assert_eq!(next_bed_label(&[]), "Lit 1");
        assert_eq!(next_bed_label(&[bed("Lit 1"), bed("lit 3"), bed("Box")]), "Lit 2");
    }
}
