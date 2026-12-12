//! Paramètres de l'application : inscriptions, alertes d'astreinte, Tempête,
//! Google Sheets et poches de sang.

use std::sync::LazyLock;
use std::time::Duration;

use chrono::{NaiveTime, Utc};
use regex::Regex;

use crate::errors::{AppError, AppResult};
use crate::models::setting::ApplicationSetting;
use crate::services::background::{
    StormSchedule, next_storm, read_storm_schedule, write_storm_schedule,
};
use crate::services::blood_sheet::{self, BloodSheetConfig};
use crate::services::dispatch::{push_snapshot, sync_google_sheets_now};
use crate::services::dispatch_settings::{
    AstreinteAlerts, read_astreinte_alerts, write_astreinte_alerts,
};
use crate::services::google_sheets::{CREDENTIALS_PREFIX, SheetsSettings};
use crate::state::AppState;
use crate::views::administration::{
    ApplicationSettingsOut, BloodSheetConfigOut, GoogleSheetsConfigOut,
    GoogleSheetsTestResponse, StormSettingsOut,
};

const REGISTRATION_KEY: &str = "registration_open";
/// Délai du test de connexion affiché dans la page.
const STATUS_TEST_TIMEOUT: Duration = Duration::from_secs(5);

// --- Inscriptions et alertes d'astreinte ---

fn settings_out(registration_open: bool, a: &AstreinteAlerts) -> ApplicationSettingsOut {
    ApplicationSettingsOut {
        registration_open,
        astreinte_alert_delay_minutes: a.astreinte_minutes,
        astreinte_fin_alert_delay_minutes: a.astreinte_fin_minutes,
        astreinte_to_fin_alert_delay_minutes: a.astreinte_to_fin_minutes,
        astreinte_fin_alert_enabled: a.astreinte_fin_enabled,
        astreinte_to_fin_alert_enabled: a.astreinte_to_fin_enabled,
        astreinte_alert_enabled: a.astreinte_enabled,
    }
}

pub async fn application_settings(state: &AppState) -> AppResult<ApplicationSettingsOut> {
    let open = ApplicationSetting::get(&state.db, REGISTRATION_KEY)
        .await?
        .is_none_or(|v| v == "true");
    Ok(settings_out(open, &read_astreinte_alerts(&state.db).await?))
}

pub async fn update_application_settings(
    state: &AppState,
    registration_open: bool,
    alerts: AstreinteAlerts,
) -> AppResult<ApplicationSettingsOut> {
    let mut tx = state.db.begin().await?;
    ApplicationSetting::set(
        &mut *tx,
        REGISTRATION_KEY,
        if registration_open {
            "true"
        } else {
            "false"
        },
    )
    .await?;
    write_astreinte_alerts(&mut tx, &alerts).await?;
    tx.commit().await?;
    push_snapshot(state).await;
    Ok(settings_out(registration_open, &alerts))
}

// --- Tempête ---

fn storm_out(state: &AppState, schedule: StormSchedule) -> StormSettingsOut {
    let tz = state.config.timezone;
    StormSettingsOut {
        enabled: schedule.enabled,
        time: schedule.at.format("%H:%M").to_string(),
        timezone: state.config.app_timezone.clone(),
        next_storm_at: schedule.enabled.then(|| {
            next_storm(Utc::now().with_timezone(&tz), schedule.at).fixed_offset()
        }),
    }
}

pub async fn storm_settings(state: &AppState) -> AppResult<StormSettingsOut> {
    Ok(storm_out(state, read_storm_schedule(&state.db).await?))
}

pub async fn update_storm_settings(
    state: &AppState,
    enabled: bool,
    at: NaiveTime,
) -> AppResult<StormSettingsOut> {
    let schedule = StormSchedule {
        enabled,
        at,
    };
    write_storm_schedule(state, schedule).await?;
    Ok(storm_out(state, schedule))
}

// --- Google Sheets ---

/// Réglages Google Sheets demandés.
pub struct SheetsChanges {
    pub spreadsheet_id: String,
    pub sheet_name: String,
    pub enabled: bool,
    pub timeout_seconds: i64,
    pub read_spreadsheet_id: String,
    pub read_sheet_name: String,
    pub read_lses_cell: String,
    pub read_safd_cell: String,
    pub read_lses_central_cell: String,
    pub read_enabled: bool,
    pub write_name_cell: String,
    pub write_phone_cell: String,
    pub write_hospital_cell: String,
    pub write_info_cell: String,
    pub write_info_text: String,
    pub write_info_auto_text: String,
}

/// État de la configuration ; `test` lance aussi un test de connexion (5 s).
pub async fn sheets_config(
    state: &AppState,
    test: bool,
) -> AppResult<GoogleSheetsConfigOut> {
    let s = SheetsSettings::load(&state.db).await?;
    let client = state.sheets.sheet(&s.spreadsheet_id, &s.sheet_name, &s.s3_key);
    let configured = client.configured().await;
    let service_account_configured = state
        .storage
        .object_exists(&format!("{CREDENTIALS_PREFIX}{}", s.s3_key))
        .await
        .unwrap_or(false);
    let mut connection_status = "non_configuré".to_owned();
    let mut connection_error = None;
    if s.spreadsheet_id.is_empty() {
        connection_error = Some("Spreadsheet ID manquant.".to_owned());
    } else if s.sheet_name.is_empty() {
        connection_error = Some("Nom d'onglet manquant.".to_owned());
    } else if !service_account_configured {
        connection_error =
            Some("Credentials du compte de service introuvables sur S3.".to_owned());
    } else {
        connection_status = "connecté".to_owned();
        if test {
            match tokio::time::timeout(STATUS_TEST_TIMEOUT, client.test_connection())
                .await
            {
                Ok(result) if result.connected => {}
                Ok(result) => {
                    connection_status = "erreur".to_owned();
                    connection_error =
                        Some(result.error.unwrap_or_else(|| {
                            "Erreur de connexion inconnue.".to_owned()
                        }));
                }
                Err(_) => {
                    tracing::warn!(
                        "Test de connexion Google Sheets dépassé (timeout 5s)."
                    );
                    connection_status = "erreur".to_owned();
                    connection_error =
                        Some("Connexion Google Sheets dépassée (timeout).".to_owned());
                }
            }
        }
    }
    Ok(GoogleSheetsConfigOut {
        configured,
        enabled: s.enabled,
        spreadsheet_id: s.spreadsheet_id,
        sheet_name: s.sheet_name,
        timeout_seconds: s.timeout_seconds,
        service_account_configured,
        connection_status,
        connection_error,
        read_enabled: s.read_enabled,
        read_spreadsheet_id: s.read_spreadsheet_id,
        read_sheet_name: s.read_sheet_name,
        read_lses_cell: s.read_lses_cell,
        read_safd_cell: s.read_safd_cell,
        read_lses_central_cell: s.read_lses_central_cell,
        write_name_cell: s.write_name_cell,
        write_phone_cell: s.write_phone_cell,
        write_hospital_cell: s.write_hospital_cell,
        write_info_cell: s.write_info_cell,
        write_info_text: s.write_info_text,
        write_info_auto_text: s.write_info_auto_text,
    })
}

/// Délai d'appel : 0 ou absent → 15 s, au moins 1 s.
pub fn effective_timeout(value: i64) -> i64 {
    (if value == 0 {
        15
    } else {
        value
    })
    .max(1)
}

fn spawn_sheets_resync(state: &AppState) {
    let state = state.clone();
    tokio::spawn(async move {
        if let Err(error) = sync_google_sheets_now(&state).await {
            tracing::warn!(error = %error, "synchronisation Google Sheets échouée");
        }
    });
}

pub async fn update_sheets_config(
    state: &AppState,
    c: SheetsChanges,
) -> AppResult<GoogleSheetsConfigOut> {
    tracing::info!(
        spreadsheet_id = %c.spreadsheet_id,
        sheet_name = %c.sheet_name,
        enabled = c.enabled,
        "enregistrement de la configuration Google Sheets"
    );
    let timeout = effective_timeout(c.timeout_seconds);
    let current = SheetsSettings::load(&state.db).await?;
    let write_settings_changed = current.enabled != c.enabled
        || current.spreadsheet_id != c.spreadsheet_id
        || current.sheet_name != c.sheet_name
        || current.timeout_seconds != timeout
        || current.write_name_cell != c.write_name_cell
        || current.write_phone_cell != c.write_phone_cell
        || current.write_hospital_cell != c.write_hospital_cell
        || current.write_info_cell != c.write_info_cell
        || current.write_info_text != c.write_info_text
        || current.write_info_auto_text != c.write_info_auto_text;
    let flag = |value: bool| {
        if value {
            "true"
        } else {
            "false"
        }
        .to_owned()
    };
    let values = [
        ("google_sheets_spreadsheet_id", c.spreadsheet_id),
        ("google_sheets_sheet_name", c.sheet_name),
        ("google_sheets_enabled", flag(c.enabled)),
        ("google_sheets_timeout_seconds", timeout.to_string()),
        ("google_sheets_read_spreadsheet_id", c.read_spreadsheet_id),
        ("google_sheets_read_sheet_name", c.read_sheet_name),
        ("google_sheets_read_lses_cell", c.read_lses_cell),
        ("google_sheets_read_safd_cell", c.read_safd_cell),
        (
            "google_sheets_read_lses_central_cell",
            c.read_lses_central_cell.trim().to_owned(),
        ),
        ("google_sheets_read_enabled", flag(c.read_enabled)),
        ("google_sheets_write_name_cell", c.write_name_cell),
        ("google_sheets_write_phone_cell", c.write_phone_cell),
        ("google_sheets_write_hospital_cell", c.write_hospital_cell),
        ("google_sheets_write_info_cell", c.write_info_cell),
        ("google_sheets_write_info_text", c.write_info_text),
        ("google_sheets_write_info_auto_text", c.write_info_auto_text),
    ];
    let mut tx = state.db.begin().await?;
    for (key, value) in &values {
        ApplicationSetting::set(&mut *tx, key, value).await?;
    }
    tx.commit().await?;
    tracing::info!("configuration Google Sheets enregistrée");
    if write_settings_changed {
        spawn_sheets_resync(state);
    }
    sheets_config(state, true).await
}

/// Enregistre le JSON du compte de service (chiffré) sur S3.
pub async fn upload_service_account(state: &AppState, content: &[u8]) -> AppResult<()> {
    if let Err(error) = serde_json::from_slice::<serde_json::Value>(content) {
        return Err(AppError::unprocessable(format!(
            "Le fichier n'est pas un JSON valide : {error}"
        )));
    }
    let s3_key = SheetsSettings::load(&state.db).await?.s3_key;
    let key = format!("{CREDENTIALS_PREFIX}{s3_key}");
    if let Err(error) = state.storage.upload_service_account(&key, content).await {
        return Err(AppError::new(
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            format!(
                "Échec de l'upload vers S3 : {}",
                strip_prefix(&error.0, "Échec de l'upload vers S3 : ")
            ),
        ));
    }
    state.sheets.invalidate_service_account_cache(&s3_key).await;
    tracing::info!(key = %key, "compte de service Google envoyé sur S3");
    spawn_sheets_resync(state);
    Ok(())
}

pub async fn delete_service_account(state: &AppState) -> AppResult<()> {
    let s3_key = SheetsSettings::load(&state.db).await?.s3_key;
    let key = format!("{CREDENTIALS_PREFIX}{s3_key}");
    if let Err(error) = state.storage.delete_service_account(&key).await {
        return Err(AppError::new(
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            format!(
                "Échec de la suppression depuis S3 : {}",
                strip_prefix(&error.0, "Échec de la suppression depuis S3 : ")
            ),
        ));
    }
    state.sheets.invalidate_service_account_cache(&s3_key).await;
    tracing::info!(key = %key, "compte de service Google supprimé de S3");
    Ok(())
}

fn strip_prefix<'a>(message: &'a str, prefix: &str) -> &'a str {
    message.strip_prefix(prefix).unwrap_or(message)
}

pub async fn test_sheets_connection(
    state: &AppState,
) -> AppResult<GoogleSheetsTestResponse> {
    let s = SheetsSettings::load(&state.db).await?;
    let test = state
        .sheets
        .sheet(&s.spreadsheet_id, &s.sheet_name, &s.s3_key)
        .test_connection()
        .await;
    Ok(GoogleSheetsTestResponse {
        connected: test.connected,
        error: test.error,
        spreadsheet_title: test.spreadsheet_title,
        sheet_names: test.sheet_names,
        target_sheet_found: test.target_sheet_found,
    })
}

// --- Poches de sang → Google Sheets ---

static SPREADSHEET_URL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"/spreadsheets/d/([a-zA-Z0-9_-]+)").expect("motif valide")
});

/// Accepte l'ID ou le lien complet du Google Sheets.
pub fn spreadsheet_id(value: &str) -> String {
    let text = value.trim();
    SPREADSHEET_URL.captures(text).map_or_else(|| text.to_owned(), |c| c[1].to_owned())
}

pub async fn blood_sheet_out(state: &AppState) -> AppResult<BloodSheetConfigOut> {
    let config = blood_sheet::read_config(&state.db).await?;
    let sync = state.blood_sheet.state().await;
    Ok(BloodSheetConfigOut::new(
        config,
        sync.last_synced_at,
        sync.last_error,
        sync.truncated,
    ))
}

/// Réglages bruts demandés pour l'envoi des poches de sang.
pub struct BloodSheetChanges {
    pub enabled: bool,
    pub spreadsheet_id: String,
    pub sheet_name: String,
    pub updated_cell: String,
    pub usable_cell: String,
    pub list_range: String,
    pub updated_label_cell: String,
    pub usable_label_cell: String,
    pub title_cell: String,
    pub header_range: String,
}

/// Normalise les cellules et plages ; le message d'erreur est renvoyé tel quel.
pub fn blood_sheet_config(c: BloodSheetChanges) -> Result<BloodSheetConfig, String> {
    Ok(BloodSheetConfig {
        enabled: c.enabled,
        spreadsheet_id: spreadsheet_id(&c.spreadsheet_id),
        sheet_name: c.sheet_name.trim().to_owned(),
        updated_cell: blood_sheet::normalize_cell(&c.updated_cell)?,
        usable_cell: blood_sheet::normalize_cell(&c.usable_cell)?,
        list_range: blood_sheet::normalize_range(&c.list_range)?,
        updated_label_cell: blood_sheet::normalize_optional_cell(&c.updated_label_cell)?,
        usable_label_cell: blood_sheet::normalize_optional_cell(&c.usable_label_cell)?,
        title_cell: blood_sheet::normalize_optional_cell(&c.title_cell)?,
        header_range: blood_sheet::normalize_header_range(&c.header_range)?,
    })
}

async fn sync_blood_now(state: &AppState) -> AppResult<()> {
    state
        .blood_sheet
        .sync_now(&state.db, &state.sheets, state.config.timezone, true)
        .await?;
    Ok(())
}

pub async fn update_blood_sheet(
    state: &AppState,
    changes: BloodSheetChanges,
) -> AppResult<BloodSheetConfigOut> {
    let config = blood_sheet_config(changes).map_err(AppError::unprocessable)?;
    if config.enabled
        && (config.spreadsheet_id.is_empty() || config.sheet_name.is_empty())
    {
        return Err(AppError::unprocessable(
            "Renseignez le Spreadsheet ID et le nom de l'onglet.",
        ));
    }
    blood_sheet::write_config(&state.db, &config).await?;
    state.blood_sheet.forget_last_write().await;
    state.blood_sheet.clear_error().await;
    if config.enabled {
        sync_blood_now(state).await?;
    }
    blood_sheet_out(state).await
}

/// « Envoyer maintenant » : réécrit la feuille, même sans changement.
pub async fn sync_blood_sheet(state: &AppState) -> AppResult<BloodSheetConfigOut> {
    if !blood_sheet::read_config(&state.db).await?.enabled {
        return Err(AppError::bad_request("Activez d'abord l'envoi des poches de sang."));
    }
    sync_blood_now(state).await?;
    blood_sheet_out(state).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spreadsheet_links_are_reduced_to_their_id() {
        assert_eq!(
            spreadsheet_id(" https://docs.google.com/spreadsheets/d/AbC-1_x/edit#gid=0 "),
            "AbC-1_x"
        );
        assert_eq!(spreadsheet_id(" raw-id "), "raw-id");
    }

    #[test]
    fn timeout_defaults_like_python() {
        assert_eq!(effective_timeout(0), 15);
        assert_eq!(effective_timeout(-3), 1);
        assert_eq!(effective_timeout(30), 30);
    }
}
