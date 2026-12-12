//! Tâches de fond : nettoyage des comptes et sessions, statuts LSES/SAFD lus
//! dans Google Sheets, Tempête automatique, poches de sang, OCR des documents.

use std::time::Duration;

use chrono::{NaiveTime, TimeZone, Timelike, Utc};
use chrono_tz::Tz;
use tokio::task::JoinHandle;

use crate::models::dispatch::DispatchState;
use crate::models::session::RevokedSession;
use crate::models::setting::ApplicationSetting;
use crate::services::google_sheets::SheetsSettings;
use crate::services::{account_cleanup, dispatch};
use crate::state::AppState;

/// Lance toutes les tâches ; elles s'arrêtent avec `state.shutdown`.
pub fn spawn_all(state: &AppState) -> Vec<JoinHandle<()>> {
    let mut tasks = vec![
        tokio::spawn(cleanup_loop(state.clone())),
        tokio::spawn(status_sync_loop(state.clone())),
        tokio::spawn(storm_loop(state.clone())),
        state.blood_sheet.spawn_worker(
            state.db.clone(),
            state.sheets.clone(),
            state.config.timezone,
            state.shutdown.clone(),
        ),
        tokio::spawn(documents_ocr(state.clone())),
    ];
    if let Some(listener) = state.realtime.spawn_listener(state.shutdown.clone()) {
        tasks.push(listener);
    }
    tasks
}

/// Au démarrage : OCR des documents restés en attente.
async fn documents_ocr(state: AppState) {
    crate::services::documents::indexing::index_pending(&state, None).await;
}

/// Attend `duration`, ou l'arrêt de l'application (renvoie `false`).
async fn sleep_or_stop(state: &AppState, duration: Duration) -> bool {
    tokio::select! {
        () = state.shutdown.cancelled() => false,
        () = tokio::time::sleep(duration) => true,
    }
}

// --- Nettoyage ---

/// Comptes sans nom RP après le délai (sauf Staff 21) : supprimés.
pub async fn purge_uncompleted_accounts(state: &AppState) -> anyhow::Result<u64> {
    let staff_21: Vec<String> = state.config.discord_staff_21_user_ids.clone();
    let mut tx = state.db.begin().await?;
    let ids: Vec<i32> = sqlx::query_scalar(
        "SELECT id FROM users WHERE prenom_rp IS NULL AND nom_rp IS NULL AND rp_name_deadline IS NOT NULL \
         AND rp_name_deadline <= now() AND NOT (discord_id = ANY($1))",
    )
    .bind(&staff_21)
    .fetch_all(&mut *tx)
    .await?;
    if ids.is_empty() {
        return Ok(0);
    }
    let (avatar_keys, tile_unlinked) = account_cleanup::detach_accounts(&mut tx, &ids).await?;
    let count = sqlx::query("DELETE FROM users WHERE id = ANY($1)")
        .bind(&ids)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    tx.commit().await?;
    for key in avatar_keys {
        delete_stored_object(state, &key).await;
    }
    for id in &ids {
        state.realtime.revoke_user(*id).await;
    }
    if tile_unlinked {
        dispatch::push_employees_changed(state).await;
    }
    if count > 0 {
        tracing::info!(count, "comptes jamais complétés supprimés");
    }
    Ok(count)
}

/// Suppression sur le S3 sans faire échouer l'action en cours.
pub async fn delete_stored_object(state: &AppState, key: &str) {
    if !state.storage.configured() {
        return;
    }
    if let Err(error) = state.storage.delete_key(key).await {
        tracing::warn!(key, %error, "suppression S3 impossible (objet orphelin)");
    }
}

/// Images de comptes supprimés.
async fn purge_orphan_avatars(state: &AppState) -> anyhow::Result<usize> {
    let keys: Vec<String> = sqlx::query_scalar(
        "DELETE FROM user_avatar_objects WHERE user_id NOT IN (SELECT id FROM users) RETURNING object_key",
    )
    .fetch_all(&state.db)
    .await?;
    for key in &keys {
        delete_stored_object(state, key).await;
    }
    Ok(keys.len())
}

async fn cleanup_once(state: &AppState) -> anyhow::Result<()> {
    let purged = purge_uncompleted_accounts(state).await?;
    RevokedSession::purge_expired(&state.db, Utc::now()).await?;
    purge_orphan_avatars(state).await?;
    if purged > 0 {
        state.realtime.notify_data_changed("").await;
    }
    Ok(())
}

async fn cleanup_loop(state: AppState) {
    let interval = state.config.cleanup_interval().max(Duration::from_secs(30));
    tracing::info!(
        interval = interval.as_secs(),
        deadline = state.config.profile_deadline_seconds,
        "nettoyage de fond démarré"
    );
    loop {
        if let Err(error) = cleanup_once(&state).await {
            tracing::error!(%error, "itération de nettoyage échouée");
        }
        if !sleep_or_stop(&state, interval).await {
            return;
        }
    }
}

// --- Statuts LSES / SAFD ---

const LSES_MIC: char = '\u{1f399}';
const LSES_MOON: char = '\u{1f319}';
const STATUS_SYNC_SECONDS: u64 = 10;
/// Longueur gardée de la centrale du LSES (colonne `VARCHAR(255)`).
const LSES_CENTRAL_MAX: usize = 255;

/// Statuts lus dans le Sheet.
#[derive(Debug, PartialEq, Eq)]
pub struct SheetStatuses {
    pub lses: &'static str,
    pub safd: &'static str,
    /// Centrale du LSES, nettoyée ; vide si la cellule n'est pas configurée.
    pub lses_central: String,
}

/// Texte de la cellule « centrale » : espaces retirés, longueur bornée.
pub fn clean_central(raw: Option<&str>) -> String {
    raw.unwrap_or("")
        .trim()
        .chars()
        .take(LSES_CENTRAL_MAX)
        .collect()
}

pub fn map_lses(raw: Option<&str>) -> &'static str {
    let value = raw.unwrap_or("").trim();
    if value.is_empty() {
        return "bug";
    }
    let lower = value.to_lowercase();
    if lower.starts_with("off") || lower == "fermé" || lower == "ferme" {
        "ferme"
    } else if lower.contains("nuit") {
        "nuit"
    } else if lower == "ouvert" || value.contains(LSES_MIC) {
        "ouvert"
    } else if value.contains(LSES_MOON) {
        "nuit"
    } else {
        "bug"
    }
}

pub fn map_safd(raw: Option<&str>) -> &'static str {
    let value = raw.unwrap_or("").trim();
    let lower = value.to_lowercase();
    match lower.as_str() {
        "disponibles" | "disponible" | "oui" | "yes" | "true" | "1" => return "disponible",
        "indisponibles" | "indisponible" | "non" | "no" | "false" | "0" => return "indisponible",
        "" => return "bug",
        _ => {}
    }
    match value.replace(',', ".").parse::<f64>() {
        Ok(number) if number > 0.0 => "disponible",
        Ok(_) => "indisponible",
        Err(_) => "bug",
    }
}

/// (statuts, délai avant le prochain essai).
async fn fetch_statuses(state: &AppState) -> anyhow::Result<(Option<SheetStatuses>, u64)> {
    let settings = SheetsSettings::load(&state.db).await?;
    if !settings.read_enabled
        || settings.read_spreadsheet_id.is_empty()
        || settings.read_sheet_name.is_empty()
    {
        return Ok((None, STATUS_SYNC_SECONDS));
    }
    let client = state.sheets.sheet(
        &settings.read_spreadsheet_id,
        &settings.read_sheet_name,
        &settings.s3_key,
    );
    if !client.configured().await {
        return Ok((None, STATUS_SYNC_SECONDS));
    }
    let read = async {
        let lses = client.read_cell(&settings.read_lses_cell).await?;
        let safd = client.read_cell(&settings.read_safd_cell).await?;
        let central = if settings.read_lses_central_cell.is_empty() {
            None
        } else {
            client.read_cell(&settings.read_lses_central_cell).await?
        };
        Ok::<_, crate::services::google_sheets::SheetsError>(SheetStatuses {
            lses: map_lses(lses.as_deref()),
            safd: map_safd(safd.as_deref()),
            lses_central: clean_central(central.as_deref()),
        })
    };
    match read.await {
        Ok(statuses) => Ok((Some(statuses), STATUS_SYNC_SECONDS)),
        Err(error) => {
            tracing::warn!(%error, "échec de la lecture Google Sheets (statuts)");
            Ok((None, 60))
        }
    }
}

async fn sync_statuses(state: &AppState) -> anyhow::Result<u64> {
    let (statuses, delay) = fetch_statuses(state).await?;
    let Some(SheetStatuses {
        lses,
        safd,
        lses_central,
    }) = statuses
    else {
        return Ok(delay);
    };
    let mut current = DispatchState::get(&state.db).await?;
    if current.lses_status != lses
        || current.safd_status != safd
        || current.lses_central != lses_central
    {
        current.lses_status = lses.into();
        current.safd_status = safd.into();
        current.lses_central = lses_central;
        current.save(&state.db).await?;
        dispatch::push_snapshot(state).await;
        state.realtime.notify_data_changed("").await;
        tracing::debug!(lses, safd, "statuts synchronisés depuis le Sheet");
    }
    Ok(delay)
}

async fn status_sync_loop(state: AppState) {
    let interval = STATUS_SYNC_SECONDS.max(15);
    tracing::info!(interval, "synchronisation Google Sheet démarrée");
    loop {
        let delay = match sync_statuses(&state).await {
            Ok(advised) if advised > 0 => advised,
            Ok(_) => interval,
            Err(error) => {
                tracing::error!(%error, "échec de l'itération de synchronisation");
                interval
            }
        };
        if !sleep_or_stop(&state, Duration::from_secs(delay)).await {
            return;
        }
    }
}

// --- Tempête automatique ---

pub const STORM_ENABLED_KEY: &str = "storm_enabled";
pub const STORM_TIME_KEY: &str = "storm_time";
const STORM_MAX_WAIT: Duration = Duration::from_secs(300);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StormSchedule {
    pub enabled: bool,
    pub at: NaiveTime,
}

/// Heure « HH:MM » ou « HH:MM:SS » (comme `time.fromisoformat`).
pub fn parse_storm_time(value: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(value, "%H:%M")
        .or_else(|_| NaiveTime::parse_from_str(value, "%H:%M:%S"))
        .or_else(|_| NaiveTime::parse_from_str(value, "%H:%M:%S%.f"))
        .ok()
}

pub async fn read_storm_schedule(db: &sqlx::PgPool) -> sqlx::Result<StormSchedule> {
    let enabled = ApplicationSetting::get(db, STORM_ENABLED_KEY).await?;
    let at = ApplicationSetting::get(db, STORM_TIME_KEY)
        .await?
        .and_then(|value| parse_storm_time(&value))
        .unwrap_or_else(|| NaiveTime::from_hms_opt(3, 0, 0).unwrap_or_default());
    Ok(StormSchedule {
        enabled: enabled.is_none_or(|value| value == "true"),
        at,
    })
}

pub async fn write_storm_schedule(state: &AppState, schedule: StormSchedule) -> sqlx::Result<()> {
    let mut tx = state.db.begin().await?;
    ApplicationSetting::set(
        &mut *tx,
        STORM_ENABLED_KEY,
        if schedule.enabled { "true" } else { "false" },
    )
    .await?;
    ApplicationSetting::set(
        &mut *tx,
        STORM_TIME_KEY,
        &schedule.at.format("%H:%M").to_string(),
    )
    .await?;
    tx.commit().await?;
    state.storm_changed.notify_waiters();
    state.storm_changed.notify_one();
    Ok(())
}

/// Prochaine Tempête strictement après `now`, dans le fuseau donné. Une heure
/// qui n'existe pas (passage à l'heure d'été) tombe une heure plus tard.
pub fn next_storm(now: chrono::DateTime<Tz>, at: NaiveTime) -> chrono::DateTime<Tz> {
    let tz = now.timezone();
    let at = at
        .with_second(0)
        .and_then(|t| t.with_nanosecond(0))
        .unwrap_or(at);
    let resolve = |day: chrono::NaiveDate| {
        let naive = day.and_time(at);
        tz.from_local_datetime(&naive).earliest().or_else(|| {
            tz.from_local_datetime(&(naive + chrono::Duration::hours(1)))
                .earliest()
        })
    };
    let today = now.date_naive();
    match resolve(today) {
        Some(target) if target > now => target,
        _ => resolve(today + chrono::Duration::days(1)).unwrap_or(now + chrono::Duration::days(1)),
    }
}

async fn run_storm(state: &AppState) -> anyhow::Result<()> {
    dispatch::reset_dispatch(state, false).await?;
    state.realtime.notify_data_changed("").await;
    tracing::info!("Tempête automatique : Dispatch réinitialisé");
    Ok(())
}

/// Attend l'arrêt, un changement de réglages ou la fin du délai.
/// Renvoie `false` à l'arrêt.
async fn storm_wait(state: &AppState, timeout: Option<Duration>) -> bool {
    let sleep = async {
        match timeout {
            Some(duration) => tokio::time::sleep(duration).await,
            None => std::future::pending::<()>().await,
        }
    };
    tokio::select! {
        () = state.shutdown.cancelled() => false,
        () = state.storm_changed.notified() => true,
        () = sleep => true,
    }
}

async fn storm_loop(state: AppState) {
    let tz = state.config.timezone;
    loop {
        if state.shutdown.is_cancelled() {
            return;
        }
        let schedule = match read_storm_schedule(&state.db).await {
            Ok(schedule) => schedule,
            Err(error) => {
                tracing::error!(%error, "lecture des réglages de la Tempête automatique impossible");
                if !storm_wait(&state, Some(STORM_MAX_WAIT)).await {
                    return;
                }
                continue;
            }
        };
        if !schedule.enabled {
            tracing::info!("Tempête automatique désactivée");
            if !storm_wait(&state, None).await {
                return;
            }
            continue;
        }
        let storm_at = next_storm(Utc::now().with_timezone(&tz), schedule.at);
        tracing::info!(at = %storm_at.to_rfc3339(), "Tempête automatique programmée");
        loop {
            let remaining = storm_at.with_timezone(&Utc) - Utc::now();
            if remaining <= chrono::Duration::zero() {
                if let Err(error) = run_storm(&state).await {
                    tracing::error!(%error, "échec de la Tempête automatique");
                }
                break;
            }
            let wait = remaining
                .to_std()
                .unwrap_or(Duration::from_secs(1))
                .min(STORM_MAX_WAIT);
            let changed = tokio::select! {
                () = state.shutdown.cancelled() => return,
                () = state.storm_changed.notified() => true,
                () = tokio::time::sleep(wait) => false,
            };
            if changed {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lses_and_safd_mapping() {
        assert_eq!(map_lses(Some("🎙️")), "ouvert");
        assert_eq!(map_lses(Some("Off - 🎙️")), "ferme");
        assert_eq!(map_lses(Some("🌙")), "nuit");
        assert_eq!(map_lses(Some("Mode nuit")), "nuit");
        assert_eq!(map_lses(None), "bug");
        assert_eq!(map_safd(Some("Disponibles")), "disponible");
        assert_eq!(map_safd(Some("2,5")), "disponible");
        assert_eq!(map_safd(Some("0")), "indisponible");
        assert_eq!(map_safd(Some("?")), "bug");
    }

    #[test]
    fn lses_central_is_trimmed_and_bounded() {
        assert_eq!(
            clean_central(Some("  Ferdinand L Cooper - 555-7749 \n")),
            "Ferdinand L Cooper - 555-7749"
        );
        assert_eq!(clean_central(None), "");
        assert_eq!(
            clean_central(Some(&"é".repeat(300))).chars().count(),
            LSES_CENTRAL_MAX
        );
    }

    #[test]
    fn storm_is_strictly_after_now() {
        let tz = chrono_tz::Europe::Paris;
        let now = tz.with_ymd_and_hms(2026, 1, 10, 3, 0, 0).unwrap();
        let at = NaiveTime::from_hms_opt(3, 0, 0).unwrap();
        assert_eq!(
            next_storm(now, at),
            tz.with_ymd_and_hms(2026, 1, 11, 3, 0, 0).unwrap()
        );
        let before = tz.with_ymd_and_hms(2026, 1, 10, 2, 0, 0).unwrap();
        assert_eq!(
            next_storm(before, at),
            tz.with_ymd_and_hms(2026, 1, 10, 3, 0, 0).unwrap()
        );
        // Passage à l'heure d'été : 2 h 30 n'existe pas le 29 mars 2026.
        let spring = tz.with_ymd_and_hms(2026, 3, 29, 1, 0, 0).unwrap();
        let next = next_storm(spring, NaiveTime::from_hms_opt(2, 30, 0).unwrap());
        assert_eq!(
            next.naive_local().time(),
            NaiveTime::from_hms_opt(3, 30, 0).unwrap()
        );
    }
}
