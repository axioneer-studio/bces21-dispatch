//! Poches de sang → Google Sheets (Paramètres › Google Sheets).
//!
//! Recopie la dernière mise à jour du stock de sang, le nombre de poches
//! utilisables et la liste jour par jour des poches non périmées (paires de
//! colonnes date / quantité). La feuille est réécrite après chaque écriture
//! du Stock et à minuit ; une écriture identique à la précédente n'est pas
//! renvoyée.

use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock};
use std::time::Duration as StdDuration;

use chrono::{DateTime, Duration, NaiveDate, TimeZone, Utc};
use chrono_tz::Tz;
use regex::Regex;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{PgExecutor, PgPool};
use tokio::sync::{Mutex, Notify};
use tokio_util::sync::CancellationToken;

use super::google_sheets::{GoogleSheets, SheetsSettings, truthy};
use crate::models::setting::ApplicationSetting;
use crate::models::stock::{BloodBagBatch, StockLocation};

pub const KEY_PREFIX: &str = "blood_sheet_";
pub const UPDATED_LABEL: &str = "Mise a jour :";
pub const USABLE_LABEL: &str = "🩸 Poches utilisables";
pub const LIST_TITLE: &str = "Poches de Sangs BCES";
pub const HEADER_DATE: &str = "Date";
pub const HEADER_QUANTITY: &str = "Quantité";
const MAX_WAIT: StdDuration = StdDuration::from_secs(3600);

static CELL_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([A-Z]{1,3})([1-9][0-9]*)$").unwrap());
static RANGE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([A-Z]{1,3})([1-9][0-9]*):([A-Z]{1,3})([1-9][0-9]*)$").unwrap());

/// Réglages de l'envoi.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BloodSheetConfig {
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

impl Default for BloodSheetConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            spreadsheet_id: String::new(),
            sheet_name: String::new(),
            updated_cell: "D2".into(),
            usable_cell: "D4".into(),
            list_range: "D7:E45".into(),
            updated_label_cell: "D1".into(),
            usable_label_cell: "D3".into(),
            title_cell: "D5".into(),
            header_range: "D6:E6".into(),
        }
    }
}

/// État du dernier envoi (affiché dans les paramètres).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SyncState {
    pub last_synced_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
    pub truncated: usize,
}

// --- Plages A1 ---

fn col_to_index(col: &str) -> u32 {
    col.bytes()
        .fold(0, |acc, b| acc * 26 + u32::from(b - b'A' + 1))
}

fn index_to_col(mut index: u32) -> String {
    let mut col = Vec::new();
    while index > 0 {
        let rest = (index - 1) % 26;
        index = (index - 1) / 26;
        col.push(b'A' + rest as u8);
    }
    col.reverse();
    String::from_utf8(col).unwrap_or_default()
}

pub fn normalize_cell(value: &str) -> Result<String, String> {
    let cell = value.trim().to_uppercase().replace('$', "");
    if !CELL_RE.is_match(&cell) {
        return Err(format!("« {value} » n'est pas une cellule (ex. D2)."));
    }
    Ok(cell)
}

pub fn normalize_optional_cell(value: &str) -> Result<String, String> {
    if value.trim().is_empty() {
        Ok(String::new())
    } else {
        normalize_cell(value)
    }
}

/// Plage de la liste : au moins 2 colonnes, en nombre pair.
pub fn normalize_range(value: &str) -> Result<String, String> {
    let text = value.trim().to_uppercase().replace('$', "");
    let captures = RANGE_RE
        .captures(&text)
        .ok_or_else(|| format!("« {value} » n'est pas une plage (ex. D7:E45)."))?;
    let (c1, c2) = (col_to_index(&captures[1]), col_to_index(&captures[3]));
    let (r1, r2): (u32, u32) = (
        captures[2].parse().unwrap_or(1),
        captures[4].parse().unwrap_or(1),
    );
    let (start_col, end_col) = (c1.min(c2), c1.max(c2));
    let (start_row, end_row) = (r1.min(r2), r1.max(r2));
    let width = end_col - start_col + 1;
    if width < 2 || width % 2 != 0 {
        return Err("La plage de la liste doit avoir un nombre pair de colonnes (date puis quantité), ex. D7:E45.".into());
    }
    Ok(format!(
        "{}{start_row}:{}{end_row}",
        index_to_col(start_col),
        index_to_col(end_col)
    ))
}

/// En-têtes « Date | Quantité » : une ligne, cellules par paires. Vide : rien.
pub fn normalize_header_range(value: &str) -> Result<String, String> {
    if value.trim().is_empty() {
        return Ok(String::new());
    }
    let message =
        "« Date | Quantité » prend deux cellules côte à côte sur une ligne, ex. D6:E6.".to_owned();
    let header = normalize_range(value).map_err(|_| message.clone())?;
    if range_size(&header).0 != 1 {
        return Err(message);
    }
    Ok(header)
}

/// (lignes, colonnes) d'une plage normalisée.
fn range_size(range: &str) -> (usize, usize) {
    match RANGE_RE.captures(range) {
        Some(c) => {
            let rows = c[4].parse::<i64>().unwrap_or(0) - c[2].parse::<i64>().unwrap_or(0) + 1;
            let cols = i64::from(col_to_index(&c[3])) - i64::from(col_to_index(&c[1])) + 1;
            (rows.max(0) as usize, cols.max(0) as usize)
        }
        None => (0, 0),
    }
}

fn header_pairs(header: &str) -> usize {
    if RANGE_RE.is_match(header) {
        range_size(header).1 / 2
    } else {
        1
    }
}

// --- Réglages ---

pub async fn read_config(db: impl PgExecutor<'_>) -> sqlx::Result<BloodSheetConfig> {
    let names = [
        "enabled",
        "spreadsheet_id",
        "sheet_name",
        "updated_cell",
        "usable_cell",
        "list_range",
        "updated_label_cell",
        "usable_label_cell",
        "title_cell",
        "header_range",
    ];
    let keys: Vec<String> = names.iter().map(|n| format!("{KEY_PREFIX}{n}")).collect();
    let refs: Vec<&str> = keys.iter().map(String::as_str).collect();
    let stored: std::collections::HashMap<String, String> = ApplicationSetting::get_many(db, &refs)
        .await?
        .into_iter()
        .collect();
    let defaults = BloodSheetConfig::default();
    let get = |name: &str| stored.get(&format!("{KEY_PREFIX}{name}")).cloned();
    let or_default = |name: &str, default: &str| match get(name) {
        Some(value) if !value.is_empty() => value,
        _ => default.to_owned(),
    };
    let label = |name: &str, default: &str| {
        get(name)
            .unwrap_or_else(|| default.to_owned())
            .trim()
            .to_owned()
    };
    Ok(BloodSheetConfig {
        enabled: truthy(&get("enabled").unwrap_or_else(|| "false".into())),
        spreadsheet_id: get("spreadsheet_id").unwrap_or_default().trim().to_owned(),
        sheet_name: get("sheet_name").unwrap_or_default().trim().to_owned(),
        updated_cell: or_default("updated_cell", &defaults.updated_cell),
        usable_cell: or_default("usable_cell", &defaults.usable_cell),
        list_range: or_default("list_range", &defaults.list_range),
        updated_label_cell: label("updated_label_cell", &defaults.updated_label_cell),
        usable_label_cell: label("usable_label_cell", &defaults.usable_label_cell),
        title_cell: label("title_cell", &defaults.title_cell),
        header_range: label("header_range", &defaults.header_range),
    })
}

pub async fn write_config(db: &PgPool, config: &BloodSheetConfig) -> sqlx::Result<()> {
    let values = [
        ("enabled", if config.enabled { "true" } else { "false" }),
        ("spreadsheet_id", config.spreadsheet_id.as_str()),
        ("sheet_name", config.sheet_name.as_str()),
        ("updated_cell", config.updated_cell.as_str()),
        ("usable_cell", config.usable_cell.as_str()),
        ("list_range", config.list_range.as_str()),
        ("updated_label_cell", config.updated_label_cell.as_str()),
        ("usable_label_cell", config.usable_label_cell.as_str()),
        ("title_cell", config.title_cell.as_str()),
        ("header_range", config.header_range.as_str()),
    ];
    let mut tx = db.begin().await?;
    for (name, value) in values {
        ApplicationSetting::set(&mut *tx, &format!("{KEY_PREFIX}{name}"), value).await?;
    }
    tx.commit().await
}

// --- Contenu ---

pub fn today(tz: Tz) -> NaiveDate {
    Utc::now().with_timezone(&tz).date_naive()
}

/// Plages à écrire, et le nombre de jours qui ne tiennent pas dans la liste.
/// Plages à écrire : (plage A1, valeurs).
pub type SheetRanges = Vec<(String, Vec<Vec<Value>>)>;

pub fn build_ranges(
    config: &BloodSheetConfig,
    batches: &[(NaiveDate, i32)],
    updated_at: Option<DateTime<Utc>>,
    today: NaiveDate,
    tz: Tz,
) -> (SheetRanges, usize) {
    let updated = updated_at
        .map(|stamp| {
            stamp
                .with_timezone(&tz)
                .format("%d/%m/%Y %H:%M")
                .to_string()
        })
        .unwrap_or_default();
    let (rows, width) = range_size(&config.list_range);
    let mut grid: Vec<Vec<Value>> = vec![vec![Value::from(""); width]; rows];
    let capacity = rows * (width / 2);
    let mut quantities: BTreeMap<NaiveDate, i64> = BTreeMap::new();
    for (day, quantity) in batches {
        *quantities.entry(*day).or_default() += i64::from(*quantity);
    }
    let days: Vec<NaiveDate> = match quantities.keys().next_back() {
        Some(last) => (0..=(*last - today).num_days())
            .map(|offset| today + Duration::days(offset))
            .collect(),
        None => Vec::new(),
    };
    for (index, day) in days.iter().take(capacity).enumerate() {
        // `rows` vaut 0 pour une plage vide : rien à écrire.
        let (Some(pair), Some(row)) = (index.checked_div(rows), index.checked_rem(rows)) else {
            break;
        };
        grid[row][pair * 2] = Value::from(day.format("%d/%m").to_string());
        grid[row][pair * 2 + 1] = Value::from(*quantities.get(day).unwrap_or(&0));
    }
    let usable: i64 = batches.iter().map(|(_, q)| i64::from(*q)).sum();
    let mut ranges = vec![
        (
            config.updated_cell.clone(),
            vec![vec![Value::from(updated)]],
        ),
        (config.usable_cell.clone(), vec![vec![Value::from(usable)]]),
        (config.list_range.clone(), grid),
    ];
    let header: Vec<Value> = (0..header_pairs(&config.header_range))
        .flat_map(|_| [Value::from(HEADER_DATE), Value::from(HEADER_QUANTITY)])
        .collect();
    let labels = [
        (
            &config.updated_label_cell,
            vec![vec![Value::from(UPDATED_LABEL)]],
        ),
        (
            &config.usable_label_cell,
            vec![vec![Value::from(USABLE_LABEL)]],
        ),
        (&config.title_cell, vec![vec![Value::from(LIST_TITLE)]]),
        (&config.header_range, vec![header]),
    ];
    ranges.extend(
        labels
            .into_iter()
            .filter(|(cell, _)| !cell.is_empty())
            .map(|(cell, values)| (cell.clone(), values)),
    );
    (ranges, days.len().saturating_sub(capacity))
}

fn signature(config: &BloodSheetConfig, ranges: &[(String, Vec<Vec<Value>>)]) -> String {
    let raw = json!([config.spreadsheet_id, config.sheet_name, ranges]).to_string();
    hex::encode(Sha256::digest(raw.as_bytes()))
}

// --- Envoi ---

#[derive(Default)]
struct Inner {
    state: Mutex<SyncState>,
    last_signature: Mutex<Option<String>>,
    sync_lock: Mutex<()>,
    pending: std::sync::atomic::AtomicBool,
    force: std::sync::atomic::AtomicBool,
    wake: Notify,
}

/// Envoi des poches de sang, partagé dans l'application.
#[derive(Clone, Default)]
pub struct BloodSheet {
    inner: Arc<Inner>,
}

impl BloodSheet {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn state(&self) -> SyncState {
        self.inner.state.lock().await.clone()
    }

    /// Demande une réécriture, sans attendre. Les demandes rapprochées n'en font qu'une.
    pub fn request_sync(&self, force: bool) {
        use std::sync::atomic::Ordering;
        if force {
            self.inner.force.store(true, Ordering::SeqCst);
        }
        self.inner.pending.store(true, Ordering::SeqCst);
        self.inner.wake.notify_one();
    }

    /// Efface la dernière erreur (réglages modifiés).
    pub async fn clear_error(&self) {
        self.inner.state.lock().await.last_error = None;
    }

    /// Réglages modifiés : le prochain envoi part même si le contenu est identique.
    pub async fn forget_last_write(&self) {
        *self.inner.last_signature.lock().await = None;
    }

    /// Réécrit la feuille si l'envoi est activé et si le contenu a changé.
    pub async fn sync_now(
        &self,
        db: &PgPool,
        sheets: &GoogleSheets,
        tz: Tz,
        force: bool,
    ) -> sqlx::Result<SyncState> {
        let _guard = self.inner.sync_lock.lock().await;
        let config = read_config(db).await?;
        if !config.enabled {
            return Ok(self.state().await);
        }
        if config.spreadsheet_id.is_empty() || config.sheet_name.is_empty() {
            self.inner.state.lock().await.last_error =
                Some("Spreadsheet ID ou nom d'onglet manquant.".into());
            return Ok(self.state().await);
        }
        let today = today(tz);
        let batches: Vec<(NaiveDate, i32)> = BloodBagBatch::usable_from(db, today)
            .await?
            .into_iter()
            .map(|batch| (batch.expires_on, batch.quantity))
            .collect();
        let updated_at = StockLocation::find(db, "sang")
            .await?
            .and_then(|location| location.updated_at);
        let (ranges, truncated) = build_ranges(&config, &batches, updated_at, today, tz);
        let general = SheetsSettings::load(db).await?;
        let signature = signature(&config, &ranges);
        if !force && self.inner.last_signature.lock().await.as_deref() == Some(signature.as_str()) {
            return Ok(self.state().await);
        }
        let client = sheets.sheet(&config.spreadsheet_id, &config.sheet_name, &general.s3_key);
        // RAW : « 07/12 » reste un texte, sans conversion en date.
        if let Err(error) = client.write_values_batch(ranges, "RAW").await {
            tracing::warn!(error = %error, "poches de sang → Google Sheets");
            self.inner.state.lock().await.last_error = Some(error.0);
            return Ok(self.state().await);
        }
        *self.inner.last_signature.lock().await = Some(signature);
        let mut state = self.inner.state.lock().await;
        state.last_synced_at = Some(Utc::now());
        state.last_error = None;
        state.truncated = truncated;
        if truncated > 0 {
            tracing::warn!(truncated, range = %config.list_range, "poches de sang : la liste ne tient pas dans la plage");
        }
        Ok(state.clone())
    }

    /// Tâche de fond : envoie à chaque demande, au démarrage et à minuit.
    pub fn spawn_worker(
        &self,
        db: PgPool,
        sheets: GoogleSheets,
        tz: Tz,
        shutdown: CancellationToken,
    ) -> tokio::task::JoinHandle<()> {
        use std::sync::atomic::Ordering;
        let this = self.clone();
        this.request_sync(false);
        tokio::spawn(async move {
            loop {
                while this.inner.pending.swap(false, Ordering::SeqCst) {
                    let force = this.inner.force.swap(false, Ordering::SeqCst);
                    if let Err(error) = this.sync_now(&db, &sheets, tz, force).await {
                        tracing::error!(%error, "poches de sang → Google Sheets : échec de l'envoi");
                    }
                }
                let wait = until_next_midnight(tz).min(MAX_WAIT);
                tokio::select! {
                    () = shutdown.cancelled() => return,
                    () = this.inner.wake.notified() => {}
                    () = tokio::time::sleep(wait) => this.request_sync(false),
                }
            }
        })
    }
}

/// Durée jusqu'à minuit et une seconde dans le fuseau de l'application.
pub fn until_next_midnight(tz: Tz) -> StdDuration {
    let now = Utc::now();
    let local_today = now.with_timezone(&tz).date_naive();
    let next = local_today + Duration::days(1);
    let midnight = next
        .and_hms_opt(0, 0, 1)
        .and_then(|naive| tz.from_local_datetime(&naive).earliest());
    match midnight {
        Some(at) => (at.with_timezone(&Utc) - now)
            .to_std()
            .unwrap_or(StdDuration::from_secs(1))
            .max(StdDuration::from_secs(1)),
        None => StdDuration::from_secs(3600),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_are_normalized() {
        assert_eq!(normalize_range("$e45:d7").unwrap(), "D7:E45");
        assert!(normalize_range("D7:F45").is_err());
        assert!(normalize_range("D7").is_err());
        assert_eq!(normalize_cell(" d2 ").unwrap(), "D2");
        assert!(normalize_cell("2D").is_err());
        assert_eq!(normalize_header_range("").unwrap(), "");
        assert!(normalize_header_range("D6:E7").is_err());
        assert_eq!(normalize_header_range("d6:g6").unwrap(), "D6:G6");
        assert_eq!(index_to_col(col_to_index("AB")), "AB");
    }

    #[test]
    fn list_is_a_calendar_without_gaps() {
        let config = BloodSheetConfig {
            list_range: "D7:E9".into(),
            header_range: "D6:E6".into(),
            ..BloodSheetConfig::default()
        };
        let today = NaiveDate::from_ymd_opt(2026, 12, 12).unwrap();
        let batches = vec![
            (today, 0),
            (today + Duration::days(1), 3),
            (today + Duration::days(3), 2),
        ];
        let (ranges, truncated) =
            build_ranges(&config, &batches, None, today, chrono_tz::Europe::Paris);
        assert_eq!(truncated, 1);
        let grid = &ranges[2].1;
        assert_eq!(grid[0], vec![json!("12/12"), json!(0)]);
        assert_eq!(grid[1], vec![json!("13/12"), json!(3)]);
        assert_eq!(grid[2], vec![json!("14/12"), json!(0)]);
        assert_eq!(ranges[1].1, vec![vec![json!(5)]]);
        assert_eq!(
            ranges.last().unwrap().1,
            vec![vec![json!("Date"), json!("Quantité")]]
        );
    }

    #[test]
    fn midnight_wait_is_bounded() {
        let wait = until_next_midnight(chrono_tz::Europe::Paris);
        assert!(wait <= StdDuration::from_secs(25 * 3600));
    }
}
