//! Intégration Google Sheets (API REST v4) avec un compte de service.
//!
//! La configuration (classeur, onglet, cellules, clé S3) vient de la table
//! `application_settings`. Le JSON du compte de service est sur S3 sous
//! `credentials/<clé>`, chiffré Fernet ; il est gardé 5 minutes en mémoire et
//! n'est jamais journalisé ni renvoyé au navigateur.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgExecutor;
use tokio::sync::Mutex;

use super::storage::Storage;
use crate::models::setting::ApplicationSetting;

pub const SCOPE: &str = "https://www.googleapis.com/auth/spreadsheets";
pub const DEFAULT_S3_KEY: &str = "google-service-account.json";
pub const CREDENTIALS_PREFIX: &str = "credentials/";
/// Délai maximal d'un appel (lecture, écriture).
pub const CALL_TIMEOUT: Duration = Duration::from_secs(10);
const SERVICE_ACCOUNT_CACHE_TTL: Duration = Duration::from_secs(300);
const API: &str = "https://sheets.googleapis.com/v4/spreadsheets";

/// Erreur Google Sheets ; le message est montré tel quel dans l'interface.
#[derive(Debug, Clone, thiserror::Error, PartialEq, Eq)]
#[error("{0}")]
pub struct SheetsError(pub String);

#[derive(Clone, Deserialize)]
struct ServiceAccount {
    client_email: String,
    private_key: String,
    #[serde(default)]
    private_key_id: Option<String>,
    #[serde(default = "default_token_uri")]
    token_uri: String,
}

fn default_token_uri() -> String {
    "https://oauth2.googleapis.com/token".into()
}

/// Résultat du test de connexion (aucune donnée sensible).
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ConnectionTest {
    pub connected: bool,
    pub error: Option<String>,
    pub spreadsheet_title: Option<String>,
    pub sheet_names: Vec<String>,
    pub target_sheet_found: bool,
}

impl ConnectionTest {
    fn failed(error: impl Into<String>) -> Self {
        Self {
            connected: false,
            error: Some(error.into()),
            spreadsheet_title: None,
            sheet_names: Vec::new(),
            target_sheet_found: false,
        }
    }
}

/// Client Google Sheets partagé : caches du compte de service et des jetons.
#[derive(Clone)]
pub struct GoogleSheets {
    storage: Storage,
    http: reqwest::Client,
    accounts: Arc<Mutex<HashMap<String, (Instant, ServiceAccount)>>>,
    tokens: Arc<Mutex<HashMap<String, (Instant, String)>>>,
}

impl GoogleSheets {
    pub fn new(storage: Storage) -> Self {
        // Résolution IPv4 seulement : certains réseaux échouent en IPv6.
        let http = reqwest::Client::builder()
            .local_address(IpAddr::V4(Ipv4Addr::UNSPECIFIED))
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .build()
            .expect("client HTTP Google");
        Self {
            storage,
            http,
            accounts: Arc::default(),
            tokens: Arc::default(),
        }
    }

    pub fn storage(&self) -> &Storage {
        &self.storage
    }

    /// Force le rechargement du JSON après remplacement ou suppression.
    pub async fn invalidate_service_account_cache(&self, s3_key: &str) {
        let key = if s3_key.is_empty() {
            DEFAULT_S3_KEY
        } else {
            s3_key
        };
        if let Some((_, account)) = self.accounts.lock().await.remove(key) {
            self.tokens.lock().await.remove(&account.client_email);
        }
    }

    /// Client pour un classeur et un onglet.
    pub fn sheet(&self, spreadsheet_id: &str, sheet_name: &str, s3_key: &str) -> SheetClient {
        SheetClient {
            sheets: self.clone(),
            spreadsheet_id: spreadsheet_id.to_owned(),
            sheet_name: sheet_name.to_owned(),
            s3_key: if s3_key.is_empty() {
                DEFAULT_S3_KEY.to_owned()
            } else {
                s3_key.to_owned()
            },
        }
    }

    async fn service_account(&self, s3_key: &str) -> Result<ServiceAccount, SheetsError> {
        if let Some((at, account)) = self.accounts.lock().await.get(s3_key)
            && at.elapsed() < SERVICE_ACCOUNT_CACHE_TTL
        {
            return Ok(account.clone());
        }
        let content = self
            .storage
            .download_service_account(&format!("{CREDENTIALS_PREFIX}{s3_key}"))
            .await
            .map_err(|_| {
                SheetsError(format!(
                    "Impossible de récupérer les credentials depuis S3 (clé={s3_key})."
                ))
            })?;
        let account: ServiceAccount = serde_json::from_slice(&content).map_err(|error| {
            SheetsError(format!(
                "Le JSON du compte de service sur S3 est invalide : {error}"
            ))
        })?;
        self.accounts
            .lock()
            .await
            .insert(s3_key.to_owned(), (Instant::now(), account.clone()));
        Ok(account)
    }

    async fn access_token(&self, account: &ServiceAccount) -> Result<String, SheetsError> {
        if let Some((expires, token)) = self.tokens.lock().await.get(&account.client_email)
            && Instant::now() + Duration::from_secs(60) < *expires
        {
            return Ok(token.clone());
        }
        #[derive(Serialize)]
        struct Claims<'a> {
            iss: &'a str,
            scope: &'a str,
            aud: &'a str,
            iat: i64,
            exp: i64,
        }
        let now = chrono::Utc::now().timestamp();
        let mut header = Header::new(Algorithm::RS256);
        header.kid = account.private_key_id.clone();
        let key = EncodingKey::from_rsa_pem(account.private_key.as_bytes())
            .map_err(|error| SheetsError(format!("Erreur d'authentification : {error}")))?;
        let assertion = encode(
            &header,
            &Claims {
                iss: &account.client_email,
                scope: SCOPE,
                aud: &account.token_uri,
                iat: now,
                exp: now + 3600,
            },
            &key,
        )
        .map_err(|error| SheetsError(format!("Erreur d'authentification : {error}")))?;
        #[derive(Deserialize)]
        struct TokenResponse {
            access_token: String,
            #[serde(default = "default_expiry")]
            expires_in: u64,
        }
        fn default_expiry() -> u64 {
            3600
        }
        let response = self
            .http
            .post(&account.token_uri)
            .form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer"),
                ("assertion", &assertion),
            ])
            .send()
            .await
            .map_err(|error| {
                SheetsError(format!(
                    "Erreur d'authentification : {}",
                    without_url(&error)
                ))
            })?;
        if !response.status().is_success() {
            let status = response.status().as_u16();
            return Err(match status {
                400 | 401 | 403 => SheetsError(
                    "Credentials du compte de service invalides ou insuffisants.".into(),
                ),
                _ => SheetsError(format!("Erreur d'authentification : HTTP {status}")),
            });
        }
        let token: TokenResponse = response
            .json()
            .await
            .map_err(|error| SheetsError(format!("Erreur d'authentification : {error}")))?;
        self.tokens.lock().await.insert(
            account.client_email.clone(),
            (
                Instant::now() + Duration::from_secs(token.expires_in),
                token.access_token.clone(),
            ),
        );
        Ok(token.access_token)
    }
}

fn without_url(error: &reqwest::Error) -> String {
    let mut text = error.to_string();
    if let Some(url) = error.url() {
        text = text.replace(url.as_str(), "");
    }
    text
}

/// Message d'une erreur HTTP de l'API.
fn http_error(status: u16, quota_hint: bool) -> SheetsError {
    let message = match status {
        404 => "Spreadsheet introuvable ou accès refusé.".to_owned(),
        401 | 403 => "Credentials du compte de service invalides ou insuffisants.".to_owned(),
        429 if quota_hint => "Quota Google Sheets dépassé, réessayez plus tard.".to_owned(),
        429 => "Quota Google Sheets dépassé.".to_owned(),
        other => format!("Erreur API Google Sheets (HTTP {other})."),
    };
    tracing::warn!(error = %message, "erreur API Google Sheets");
    SheetsError(message)
}

/// Accès à un onglet d'un classeur.
pub struct SheetClient {
    sheets: GoogleSheets,
    spreadsheet_id: String,
    sheet_name: String,
    s3_key: String,
}

enum CallError {
    Http(u16),
    Other(String),
}

impl SheetClient {
    /// Plage complète, nom d'onglet entre apostrophes (espaces, émojis…).
    pub fn a1(&self, range: &str) -> String {
        format!("'{}'!{range}", self.sheet_name.replace('\'', "''"))
    }

    /// Classeur, onglet et compte de service présents.
    pub async fn configured(&self) -> bool {
        if self.spreadsheet_id.is_empty() || self.sheet_name.is_empty() {
            return false;
        }
        self.sheets
            .storage
            .object_exists(&format!("{CREDENTIALS_PREFIX}{}", self.s3_key))
            .await
            .unwrap_or(false)
    }

    async fn token(&self) -> Result<String, SheetsError> {
        let account = self.sheets.service_account(&self.s3_key).await?;
        self.sheets.access_token(&account).await
    }

    /// Appel REST avec deux nouvelles tentatives sur 429 et 5xx.
    async fn call(
        &self,
        method: reqwest::Method,
        url: String,
        query: &[(&str, &str)],
        body: Option<&Value>,
    ) -> Result<Value, CallError> {
        let token = self.token().await.map_err(|e| CallError::Other(e.0))?;
        let mut attempt = 0;
        loop {
            let mut request = self
                .sheets
                .http
                .request(method.clone(), &url)
                .bearer_auth(&token)
                .query(query);
            if let Some(body) = body {
                request = request.json(body);
            }
            match request.send().await {
                Ok(response) if response.status().is_success() => {
                    return response
                        .json::<Value>()
                        .await
                        .map_err(|e| CallError::Other(format!("Erreur inattendue : {e}")));
                }
                Ok(response) => {
                    let status = response.status().as_u16();
                    if (status == 429 || status >= 500) && attempt < 2 {
                        attempt += 1;
                        tokio::time::sleep(Duration::from_millis(500 * (1 << attempt))).await;
                        continue;
                    }
                    return Err(CallError::Http(status));
                }
                Err(error) => {
                    if attempt < 2 && (error.is_connect() || error.is_timeout()) {
                        attempt += 1;
                        continue;
                    }
                    return Err(CallError::Other(format!(
                        "Erreur inattendue : {}",
                        without_url(&error)
                    )));
                }
            }
        }
    }

    async fn timed(
        &self,
        method: reqwest::Method,
        url: String,
        query: &[(&str, &str)],
        body: Option<&Value>,
        timeout_message: String,
    ) -> Result<Value, SheetsError> {
        match tokio::time::timeout(CALL_TIMEOUT, self.call(method, url, query, body)).await {
            Err(_) => {
                tracing::warn!(message = %timeout_message, "délai Google Sheets dépassé");
                Err(SheetsError(timeout_message))
            }
            Ok(Ok(value)) => Ok(value),
            Ok(Err(CallError::Http(status))) => Err(http_error(status, false)),
            Ok(Err(CallError::Other(message))) => Err(SheetsError(message)),
        }
    }

    async fn ensure_configured(&self) -> Result<(), SheetsError> {
        if self.configured().await {
            Ok(())
        } else {
            Err(SheetsError("Google Sheets non configuré.".into()))
        }
    }

    fn values_url(&self, range: &str, suffix: &str) -> String {
        format!(
            "{API}/{}/values/{}{suffix}",
            percent_encoding::utf8_percent_encode(
                &self.spreadsheet_id,
                percent_encoding::NON_ALPHANUMERIC
            ),
            percent_encoding::utf8_percent_encode(
                &self.a1(range),
                percent_encoding::NON_ALPHANUMERIC
            )
        )
    }

    /// Teste la connexion et décrit le classeur (titre, onglets).
    pub async fn test_connection(&self) -> ConnectionTest {
        if self.spreadsheet_id.is_empty() {
            return ConnectionTest::failed("Spreadsheet ID manquant.");
        }
        if self.sheet_name.is_empty() {
            return ConnectionTest::failed("Nom d'onglet manquant.");
        }
        if let Err(error) = self.token().await {
            return ConnectionTest::failed(error.0);
        }
        let url = format!(
            "{API}/{}",
            percent_encoding::utf8_percent_encode(
                &self.spreadsheet_id,
                percent_encoding::NON_ALPHANUMERIC
            )
        );
        let spreadsheet = match self.call(reqwest::Method::GET, url, &[], None).await {
            Ok(value) => value,
            Err(CallError::Http(status)) => {
                return ConnectionTest::failed(http_error(status, true).0);
            }
            Err(CallError::Other(message)) => return ConnectionTest::failed(message),
        };
        let title = spreadsheet
            .pointer("/properties/title")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let sheet_names: Vec<String> = spreadsheet
            .get("sheets")
            .and_then(Value::as_array)
            .map(|sheets| {
                sheets
                    .iter()
                    .filter_map(|s| s.pointer("/properties/title").and_then(Value::as_str))
                    .filter(|t| !t.is_empty())
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        let target_sheet_found = sheet_names.contains(&self.sheet_name);
        ConnectionTest {
            connected: true,
            error: None,
            spreadsheet_title: title,
            sheet_names,
            target_sheet_found,
        }
    }

    /// Valeur d'une cellule, ou `None` si elle est vide.
    pub async fn read_cell(&self, cell: &str) -> Result<Option<String>, SheetsError> {
        self.ensure_configured().await?;
        let result = self
            .timed(
                reqwest::Method::GET,
                self.values_url(cell, ""),
                &[],
                None,
                format!("Délai dépassé lors de la lecture de la cellule {cell}."),
            )
            .await?;
        Ok(result.pointer("/values/0/0").map(|value| match value {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        }))
    }

    /// Valeurs d'une plage (lignes de cellules).
    pub async fn read_range(&self, range: &str) -> Result<Vec<Vec<Value>>, SheetsError> {
        self.ensure_configured().await?;
        let result = self
            .timed(
                reqwest::Method::GET,
                self.values_url(range, ""),
                &[],
                None,
                format!("Délai dépassé lors de la lecture de la plage {range}."),
            )
            .await?;
        Ok(serde_json::from_value(
            result
                .get("values")
                .cloned()
                .unwrap_or(Value::Array(vec![])),
        )
        .unwrap_or_default())
    }

    pub async fn write_values(
        &self,
        values: Vec<Vec<Value>>,
        range: &str,
    ) -> Result<Value, SheetsError> {
        self.ensure_configured().await?;
        self.timed(
            reqwest::Method::PUT,
            self.values_url(range, ""),
            &[("valueInputOption", "USER_ENTERED")],
            Some(&json!({ "values": values })),
            format!("Délai dépassé lors de l'écriture Google Sheets ({range})."),
        )
        .await
    }

    /// Plusieurs plages en une seule requête (`USER_ENTERED` ou `RAW`).
    pub async fn write_values_batch(
        &self,
        ranges: Vec<(String, Vec<Vec<Value>>)>,
        value_input_option: &str,
    ) -> Result<Value, SheetsError> {
        self.ensure_configured().await?;
        let body = json!({
            "valueInputOption": value_input_option,
            "data": ranges.iter().map(|(range, values)| json!({"range": self.a1(range), "values": values})).collect::<Vec<_>>(),
        });
        let url = format!(
            "{API}/{}/values:batchUpdate",
            percent_encoding::utf8_percent_encode(
                &self.spreadsheet_id,
                percent_encoding::NON_ALPHANUMERIC
            )
        );
        self.timed(
            reqwest::Method::POST,
            url,
            &[],
            Some(&body),
            "Délai dépassé lors de l'écriture batch Google Sheets.".into(),
        )
        .await
    }

    pub async fn append_values(
        &self,
        values: Vec<Vec<Value>>,
        range: &str,
    ) -> Result<Value, SheetsError> {
        self.ensure_configured().await?;
        self.timed(
            reqwest::Method::POST,
            self.values_url(range, ":append"),
            &[
                ("valueInputOption", "USER_ENTERED"),
                ("insertDataOption", "INSERT_ROWS"),
            ],
            Some(&json!({ "values": values })),
            format!("Délai dépassé lors de l'ajout Google Sheets ({range})."),
        )
        .await
    }
}

/// Réglages Google Sheets lus en base (aucune valeur sensible).
#[derive(Clone, Debug, PartialEq)]
pub struct SheetsSettings {
    pub enabled: bool,
    pub spreadsheet_id: String,
    pub sheet_name: String,
    pub timeout_seconds: i64,
    pub s3_key: String,
    pub read_enabled: bool,
    pub read_spreadsheet_id: String,
    pub read_sheet_name: String,
    pub read_lses_cell: String,
    pub read_safd_cell: String,
    /// Centrale du LSES (texte brut) ; vide : non lue.
    pub read_lses_central_cell: String,
    pub write_name_cell: String,
    pub write_phone_cell: String,
    pub write_hospital_cell: String,
    pub write_info_cell: String,
    pub write_info_text: String,
    pub write_info_auto_text: String,
}

pub fn truthy(value: &str) -> bool {
    matches!(
        value.trim().to_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

impl SheetsSettings {
    pub async fn load(db: impl PgExecutor<'_>) -> sqlx::Result<Self> {
        let keys = [
            "google_sheets_enabled",
            "google_sheets_spreadsheet_id",
            "google_sheets_sheet_name",
            "google_sheets_timeout_seconds",
            "google_sheets_s3_key",
            "google_sheets_read_enabled",
            "google_sheets_read_spreadsheet_id",
            "google_sheets_read_sheet_name",
            "google_sheets_read_lses_cell",
            "google_sheets_read_safd_cell",
            "google_sheets_read_lses_central_cell",
            "google_sheets_write_name_cell",
            "google_sheets_write_phone_cell",
            "google_sheets_write_hospital_cell",
            "google_sheets_write_info_cell",
            "google_sheets_write_info_text",
            "google_sheets_write_info_auto_text",
        ];
        let stored: HashMap<String, String> = ApplicationSetting::get_many(db, &keys)
            .await?
            .into_iter()
            .collect();
        let get = |key: &str, default: &str| {
            stored
                .get(key)
                .cloned()
                .unwrap_or_else(|| default.to_owned())
        };
        let or = |value: String, default: &str| {
            if value.is_empty() {
                default.to_owned()
            } else {
                value
            }
        };
        let timeout = get("google_sheets_timeout_seconds", "15")
            .trim()
            .parse::<i64>()
            .unwrap_or(15);
        Ok(Self {
            enabled: truthy(&get("google_sheets_enabled", "false")),
            spreadsheet_id: get("google_sheets_spreadsheet_id", ""),
            sheet_name: get("google_sheets_sheet_name", ""),
            timeout_seconds: timeout.max(1),
            s3_key: or(get("google_sheets_s3_key", DEFAULT_S3_KEY), DEFAULT_S3_KEY),
            read_enabled: truthy(&get("google_sheets_read_enabled", "false")),
            read_spreadsheet_id: get("google_sheets_read_spreadsheet_id", ""),
            read_sheet_name: get("google_sheets_read_sheet_name", ""),
            read_lses_cell: or(get("google_sheets_read_lses_cell", "B3"), "B3"),
            read_safd_cell: or(get("google_sheets_read_safd_cell", "D3"), "D3"),
            // Vide une fois enregistré : volontairement désactivée.
            read_lses_central_cell: get("google_sheets_read_lses_central_cell", "C6")
                .trim()
                .to_owned(),
            write_name_cell: or(get("google_sheets_write_name_cell", "A1"), "A1"),
            write_phone_cell: or(get("google_sheets_write_phone_cell", "B1"), "B1"),
            write_hospital_cell: or(get("google_sheets_write_hospital_cell", "C1"), "C1"),
            write_info_cell: or(get("google_sheets_write_info_cell", "D1"), "D1"),
            write_info_text: get("google_sheets_write_info_text", ""),
            write_info_auto_text: get(
                "google_sheets_write_info_auto_text",
                "En service : {grade}.",
            ),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn a1_quotes_sheet_names() {
        let sheets = GoogleSheets::new(Storage::new(&Config::for_tests()));
        let client = sheets.sheet("id", "LE SANG 🔴", "");
        assert_eq!(client.a1("A1:B2"), "'LE SANG 🔴'!A1:B2");
        let client = sheets.sheet("id", "l'onglet", "");
        assert_eq!(client.a1("C3"), "'l''onglet'!C3");
    }

    #[test]
    fn http_errors_have_french_messages() {
        assert_eq!(
            http_error(404, false).0,
            "Spreadsheet introuvable ou accès refusé."
        );
        assert_eq!(
            http_error(403, false).0,
            "Credentials du compte de service invalides ou insuffisants."
        );
        assert_eq!(http_error(429, false).0, "Quota Google Sheets dépassé.");
        assert_eq!(
            http_error(429, true).0,
            "Quota Google Sheets dépassé, réessayez plus tard."
        );
        assert_eq!(
            http_error(500, false).0,
            "Erreur API Google Sheets (HTTP 500)."
        );
    }

    #[tokio::test]
    async fn unconfigured_sheet_refuses_calls() {
        let sheets = GoogleSheets::new(Storage::new(&Config::for_tests()));
        let client = sheets.sheet("", "", "");
        assert_eq!(
            client.read_cell("A1").await.unwrap_err().0,
            "Google Sheets non configuré."
        );
        let test = client.test_connection().await;
        assert_eq!(test.error.as_deref(), Some("Spreadsheet ID manquant."));
    }
}
