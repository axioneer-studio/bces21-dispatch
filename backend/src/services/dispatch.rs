//! Logique du Dispatch hors HTTP : construction et diffusion du snapshot,
//! Tempête, synchronisation vers Google Sheets.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};
use sqlx::{PgExecutor, PgPool};
use tokio::sync::Mutex;

use crate::errors::AppResult;
use crate::models::dispatch::{
    DispatchAssignment, DispatchNote, DispatchRadio, DispatchSlot, DispatchState,
    SlotWithAssignments, assigned_grades, first_central_employee,
};
use crate::models::dispatch_link::DispatchLink;
use crate::models::fleet::{FleetEntry, ParkingSpot, Vehicle};
use crate::models::hospital::RoomWithBeds;
use crate::models::intervention_status::InterventionStatus;
use crate::models::logs::{SlotChange, SlotLog, StormLog, TARGET_HOSPITAL};
use crate::services::google_sheets::SheetsSettings;
use crate::services::{crisis_link, dispatch_settings, hospital_places};
use crate::state::AppState;
use crate::views::dispatch::DispatchLinkOut;
use crate::views::dispatch::{
    DispatchSnapshot, FleetEntryOut, InterventionStatusOut, ParkingSpotOut, RadioOut,
    SlotOut, StateOut, VehicleOut,
};

/// Cases fixes du Dispatch : elles ne se suppriment pas.
pub const FIXED_SLOT_KINDS: [&str; 7] =
    ["centrale", "hopital", "astreinte", "conges", "ipt", "astreinte-fin", "pause"];

/// Diffusions en rafale et écritures Google Sheets : une à la fois.
#[derive(Clone, Default)]
pub struct DispatchSync {
    inner: Arc<SyncInner>,
}

#[derive(Default)]
struct SyncInner {
    pending: AtomicBool,
    running: AtomicBool,
    sheets_lock: Mutex<()>,
}

/// Construit l'état complet du Dispatch.
pub async fn build_snapshot(db: &PgPool) -> AppResult<DispatchSnapshot> {
    let mut conn = db.acquire().await?;
    let slots = SlotWithAssignments::all(&mut conn).await?;
    drop(conn);
    let (
        radios,
        state,
        note,
        fleet,
        vehicles,
        parking_spots,
        statuses,
        rooms,
        card_order,
        bounds,
        alerts,
        links,
    ) = tokio::try_join!(
        DispatchRadio::all(db),
        DispatchState::get(db),
        DispatchNote::content(db),
        FleetEntry::all(db),
        Vehicle::all_by_name(db),
        ParkingSpot::all(db),
        InterventionStatus::all(db),
        RoomWithBeds::all(db),
        dispatch_settings::read_card_order(db),
        dispatch_settings::read_all_bounds(db),
        dispatch_settings::read_astreinte_alerts(db),
        DispatchLink::all(db),
    )?;
    let mut status_views: Vec<InterventionStatusOut> =
        statuses.iter().map(InterventionStatusOut::from).collect();
    // Chambres et lits « Lieu d'intervention » : après les lieux d'Administration.
    status_views.extend(hospital_places::places_from(&rooms));
    Ok(DispatchSnapshot {
        slots: slots.iter().map(SlotOut::from).collect(),
        radios: radios.iter().map(RadioOut::masked).collect(),
        state: StateOut::from(&state),
        note,
        fleet: fleet.iter().map(FleetEntryOut::from).collect(),
        vehicles: vehicles.iter().map(VehicleOut::from).collect(),
        parking_spots: parking_spots.iter().map(ParkingSpotOut::from).collect(),
        links: links.iter().map(DispatchLinkOut::from).collect(),
        statuses: status_views,
        card_order,
        consultation_rooms: hospital_places::consultation_rooms_from(&rooms),
        frequency_bounds: bounds,
        astreinte_alert_delay_minutes: alerts.astreinte_minutes,
        astreinte_fin_alert_delay_minutes: alerts.astreinte_fin_minutes,
        astreinte_to_fin_alert_delay_minutes: alerts.astreinte_to_fin_minutes,
        astreinte_fin_alert_enabled: alerts.astreinte_fin_enabled,
        astreinte_to_fin_alert_enabled: alerts.astreinte_to_fin_enabled,
        astreinte_alert_enabled: alerts.astreinte_enabled,
    })
}

async fn build_and_cache(state: &AppState) -> AppResult<Value> {
    let version = state.realtime.snapshot_version().await;
    let snapshot = serde_json::to_value(build_snapshot(&state.db).await?)
        .map_err(crate::errors::AppError::internal)?;
    state.realtime.store_snapshot(version, &snapshot).await;
    Ok(snapshot)
}

/// L'état du Dispatch, depuis le cache s'il est à jour.
pub async fn current_snapshot(state: &AppState) -> AppResult<Value> {
    if let Some(cached) = state.realtime.cached_snapshot().await {
        return Ok(cached);
    }
    build_and_cache(state).await
}

/// Signale un changement du Dispatch, après le commit. L'état est
/// reconstruit et diffusé en tâche de fond ; une rafale de changements ne
/// donne qu'une ou deux reconstructions, toujours avec le dernier état.
pub async fn push_snapshot(state: &AppState) {
    state.realtime.invalidate_snapshot().await;
    let sync = &state.dispatch.inner;
    sync.pending.store(true, Ordering::SeqCst);
    if sync.running.swap(true, Ordering::SeqCst) {
        return;
    }
    let state = state.clone();
    tokio::spawn(async move {
        let sync = state.dispatch.inner.clone();
        loop {
            while sync.pending.swap(false, Ordering::SeqCst) {
                match build_and_cache(&state).await {
                    Ok(snapshot) => {
                        state
                            .realtime
                            .broadcast(json!({"type": "snapshot", "data": snapshot}))
                            .await
                    }
                    Err(error) => {
                        tracing::error!(%error, "diffusion de l'état du Dispatch impossible")
                    }
                }
            }
            sync.running.store(false, Ordering::SeqCst);
            // Une demande arrivée entre la dernière boucle et la remise à zéro.
            if !sync.pending.load(Ordering::SeqCst)
                || sync.running.swap(true, Ordering::SeqCst)
            {
                break;
            }
        }
    });
}

pub async fn push_employees_changed(state: &AppState) {
    state.realtime.broadcast(json!({"type": "employees_changed"})).await;
}

/// Tempête : retire les affectations, éteint les radios, ferme l'hôpital et,
/// sur demande, supprime les interventions.
/// `triggered_by` : qui lance la Tempête (`None` = Tempête automatique), pour les Logs.
pub async fn reset_dispatch(
    state: &AppState,
    delete_interventions: bool,
    triggered_by: Option<&str>,
) -> AppResult<Value> {
    let mut tx = state.db.begin().await?;
    let people = StormLog::assigned_people(&mut *tx).await?;
    let deleted_interventions = if delete_interventions {
        StormLog::intervention_count(&mut *tx).await?
    } else {
        0
    };
    StormLog::insert(
        &mut *tx,
        triggered_by,
        &people,
        delete_interventions,
        i32::try_from(deleted_interventions).unwrap_or(i32::MAX),
    )
    .await?;
    if let Some(linked) = crisis_link::linked_slot_id(&mut tx).await? {
        crisis_link::slot_emptied(&mut tx, linked).await?;
    }
    DispatchAssignment::delete_all(&mut *tx).await?;
    DispatchRadio::switch_all_off(&mut *tx).await?;
    if delete_interventions {
        DispatchSlot::delete_interventions(&mut *tx).await?;
        DispatchSlot::clear_central(&mut *tx).await?;
    }
    let mut dispatch_state = DispatchState::get_for_update(&mut tx).await?;
    log_hospital_status(&mut *tx, triggered_by, &dispatch_state.hospital_status, "ferme")
        .await?;
    dispatch_state.hospital_status = "ferme".into();
    let dispatch_state = dispatch_state.save(&mut *tx).await?;
    tx.commit().await?;
    state.realtime.invalidate_snapshot().await;
    let snapshot = build_and_cache(state).await?;
    state
        .realtime
        .broadcast(json!({"type": "assignments_reset", "data": snapshot}))
        .await;
    spawn_sheets_sync(state, SheetsScope::All(dispatch_state.hospital_status));
    Ok(snapshot)
}

/// Logs : changement du statut de l'hôpital (`by` vide = automatique).
pub async fn log_hospital_status(
    db: impl PgExecutor<'_>,
    by: Option<&str>,
    from: &str,
    to: &str,
) -> sqlx::Result<()> {
    if from == to {
        return Ok(());
    }
    let change = SlotChange {
        field: "Statut".into(),
        from: Some(hospital_status_label(from)),
        to: Some(hospital_status_label(to)),
    };
    SlotLog::insert(
        db,
        by.unwrap_or("Automatique"),
        TARGET_HOSPITAL,
        "updated",
        None,
        "Hôpital",
        &[change],
    )
    .await
}

// --- Google Sheets ---

/// Libellé du statut de l'hôpital écrit dans la feuille.
pub fn hospital_status_label(value: &str) -> String {
    match value.trim().to_lowercase().as_str() {
        "" => String::new(),
        "ouvert" => "Ouvert".into(),
        "ferme" => "Fermé".into(),
        "nuit" => "Mode nuit".into(),
        _ => value.to_owned(),
    }
}

/// « A », « A et B », « A, B et C ».
pub fn join_grades(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [only] => only.clone(),
        [first, second] => format!("{first} et {second}"),
        [head @ .., last] => format!("{} et {last}", head.join(", ")),
    }
}

/// Message manuel prioritaire, sinon le modèle si tous les grades affectés l'autorisent.
async fn info_text(db: &PgPool, settings: &SheetsSettings) -> sqlx::Result<String> {
    if !settings.write_info_text.trim().is_empty() {
        return Ok(settings.write_info_text.clone());
    }
    let template = settings.write_info_auto_text.trim();
    if template.is_empty() {
        return Ok(String::new());
    }
    let grades = assigned_grades(db).await?;
    if grades.is_empty()
        || grades.iter().any(|(id, name, _, enabled)| {
            id.is_none()
                || name.as_deref().is_none_or(str::is_empty)
                || !enabled.unwrap_or(false)
        })
    {
        return Ok(String::new());
    }
    let mut named: Vec<(String, i32)> = Vec::new();
    for (_, name, level, _) in &grades {
        let name = name.clone().unwrap_or_default();
        if !named.iter().any(|(existing, _)| *existing == name) {
            // Niveau du premier employé de ce grade, comme l'ancienne API.
            named.push((name, level.unwrap_or(0)));
        }
    }
    named.sort_by_key(|(_, level)| *level);
    let names: Vec<String> = named.into_iter().map(|(name, _)| name).collect();
    Ok(template.replace("{grade}", &join_grades(&names)))
}

/// Ce qui est recopié dans la feuille.
#[derive(Clone, Debug)]
pub enum SheetsScope {
    /// Nom et téléphone de la Centrale, message d'information.
    Employee,
    /// Statut de l'hôpital et message d'information.
    State(String),
    /// Tout, en une seule requête.
    All(String),
}

/// Écrit sans bloquer la requête ; un échec est seulement journalisé.
pub fn spawn_sheets_sync(state: &AppState, scope: SheetsScope) {
    let state = state.clone();
    tokio::spawn(async move {
        if let Err(error) = sync_sheets(&state, scope).await {
            tracing::warn!(%error, "synchronisation Google Sheets (non bloquante) échouée");
        }
    });
}

/// Après la modification d'un grade : recopie l'état courant.
pub async fn sync_google_sheets_now(state: &AppState) -> AppResult<()> {
    let current = DispatchState::get(&state.db).await?;
    sync_sheets(state, SheetsScope::All(current.hospital_status)).await
}

async fn sync_sheets(state: &AppState, scope: SheetsScope) -> AppResult<()> {
    let _guard = state.dispatch.inner.sheets_lock.lock().await;
    let settings = SheetsSettings::load(&state.db).await?;
    let (name, phone) = match first_central_employee(&state.db).await? {
        Some((first, last, phone)) => {
            (format!("{first} {last}").trim().to_owned(), phone.unwrap_or_default())
        }
        None => (String::new(), String::new()),
    };
    let info = info_text(&state.db, &settings).await?;
    if !settings.enabled {
        tracing::debug!("synchronisation Google Sheets désactivée");
        return Ok(());
    }
    if settings.spreadsheet_id.is_empty() || settings.sheet_name.is_empty() {
        tracing::debug!("Google Sheets non configuré, synchronisation ignorée");
        return Ok(());
    }
    let client = state.sheets.sheet(
        &settings.spreadsheet_id,
        &settings.sheet_name,
        &settings.s3_key,
    );
    if !client.configured().await {
        tracing::debug!(
            "Google Sheets non configuré (credentials absents), synchronisation ignorée"
        );
        return Ok(());
    }
    let cell = |value: String| vec![vec![Value::from(value)]];
    let ranges = match scope {
        SheetsScope::Employee => vec![
            (settings.write_name_cell.clone(), cell(name)),
            (settings.write_phone_cell.clone(), cell(phone)),
            (settings.write_info_cell.clone(), cell(info)),
        ],
        SheetsScope::State(hospital) => vec![
            (
                settings.write_hospital_cell.clone(),
                cell(hospital_status_label(&hospital)),
            ),
            (settings.write_info_cell.clone(), cell(info)),
        ],
        SheetsScope::All(hospital) => vec![
            (settings.write_name_cell.clone(), cell(name)),
            (settings.write_phone_cell.clone(), cell(phone)),
            (
                settings.write_hospital_cell.clone(),
                cell(hospital_status_label(&hospital)),
            ),
            (settings.write_info_cell.clone(), cell(info)),
        ],
    };
    if let Err(error) = client.write_values_batch(ranges, "USER_ENTERED").await {
        tracing::warn!(%error, "échec de la synchronisation Google Sheets (non bloquant)");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grades_are_joined_in_french() {
        assert_eq!(join_grades(&["A".into()]), "A");
        assert_eq!(join_grades(&["A".into(), "B".into()]), "A et B");
        assert_eq!(join_grades(&["A".into(), "B".into(), "C".into()]), "A, B et C");
    }

    #[test]
    fn hospital_labels() {
        assert_eq!(hospital_status_label("ferme"), "Fermé");
        assert_eq!(hospital_status_label("NUIT"), "Mode nuit");
        assert_eq!(hospital_status_label("autre"), "autre");
    }
}
