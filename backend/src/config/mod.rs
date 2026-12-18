//! Configuration de l'API, lue dans l'environnement (et le fichier `.env` en
//! développement). Les noms et valeurs par défaut sont ceux de l'ancienne API
//! Python : un `.env` existant reste valable tel quel.

use std::env;
use std::time::Duration;

use chrono_tz::Tz;

/// Erreur de configuration : variable présente mais illisible.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("variable {name} invalide : {reason}")]
    Invalid {
        name: &'static str,
        reason: String,
    },
}

#[derive(Clone, Debug)]
pub struct Config {
    pub app_name: String,
    pub app_version: String,
    pub debug: bool,
    pub app_timezone: String,
    pub timezone: Tz,

    pub database_url: String,
    pub database_max_connections: u32,

    pub host: String,
    pub port: u16,

    pub frontend_base_url: String,

    pub discord_client_id: String,
    pub discord_client_secret: String,
    pub discord_redirect_uri: String,
    pub discord_scopes: String,
    pub required_discord_guild_id: String,
    pub discord_bypass_user_ids: Vec<String>,
    pub discord_dev_user_ids: Vec<String>,
    pub discord_staff_21_user_ids: Vec<String>,

    pub session_secret: String,
    pub session_cookie_name: String,
    pub session_ttl_seconds: i64,
    pub session_cookie_domain: Option<String>,
    pub session_cookie_secure: bool,

    pub profile_deadline_seconds: i64,
    pub cleanup_interval_seconds: u64,
    pub status_sync_interval_seconds: u64,

    pub s3_endpoint: String,
    /// Adresse des fichiers publics vue par le navigateur, si elle diffère de
    /// `s3_endpoint` (dev Docker : `http://rustfs:9000` côté API,
    /// `http://localhost:9000` côté navigateur). Vide : `s3_endpoint`.
    pub s3_public_url: String,
    pub s3_region: String,
    pub s3_bucket: String,
    pub s3_access_key: String,
    pub s3_secret_key: String,

    pub google_sa_encryption_key: String,

    pub cors_allow_origins: Vec<String>,

    pub redis_url: String,
}

fn var(name: &str) -> Option<String> {
    // Les noms sont insensibles à la casse côté Python (pydantic-settings) :
    // on lit la forme majuscule, puis minuscule.
    env::var(name.to_ascii_uppercase())
        .ok()
        .or_else(|| env::var(name.to_ascii_lowercase()).ok())
}

fn string(name: &str, default: &str) -> String {
    var(name).unwrap_or_else(|| default.to_owned())
}

fn boolean(name: &'static str, default: bool) -> Result<bool, ConfigError> {
    match var(name) {
        None => Ok(default),
        Some(value) => parse_bool(&value).ok_or(ConfigError::Invalid {
            name,
            reason: format!("« {value} » n'est pas un booléen"),
        }),
    }
}

/// Booléens acceptés par pydantic : true/false, 1/0, yes/no, on/off, t/f, y/n.
pub fn parse_bool(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "t" | "yes" | "y" | "on" => Some(true),
        "0" | "false" | "f" | "no" | "n" | "off" => Some(false),
        _ => None,
    }
}

fn number<T: std::str::FromStr>(
    name: &'static str,
    default: T,
) -> Result<T, ConfigError> {
    match var(name) {
        None => Ok(default),
        Some(value) => value.trim().parse().map_err(|_| ConfigError::Invalid {
            name,
            reason: format!("« {value} » n'est pas un nombre"),
        }),
    }
}

/// Liste séparée par des virgules, sans les éléments vides.
pub fn csv(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Accepte les URL SQLAlchemy (`postgresql+asyncpg://`) et `postgres://`.
pub fn normalize_database_url(url: &str) -> String {
    let url = url.trim();
    for prefix in
        ["postgresql+asyncpg://", "postgresql+psycopg://", "postgres+asyncpg://"]
    {
        if let Some(rest) = url.strip_prefix(prefix) {
            return format!("postgres://{rest}");
        }
    }
    url.to_owned()
}

impl Config {
    /// Lit la configuration dans l'environnement.
    pub fn from_env() -> Result<Self, ConfigError> {
        let app_timezone = string("app_timezone", "Europe/Paris");
        let timezone: Tz = app_timezone.parse().map_err(|_| ConfigError::Invalid {
            name: "APP_TIMEZONE",
            reason: format!("fuseau « {app_timezone} » inconnu"),
        })?;
        let session_cookie_domain = var("session_cookie_domain")
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());
        Ok(Self {
            app_name: string("app_name", "BCES Dispatch API"),
            app_version: string("app_version", env!("CARGO_PKG_VERSION")),
            debug: boolean("debug", false)?,
            app_timezone,
            timezone,
            database_url: normalize_database_url(&string(
                "database_url",
                "postgres://postgres:postgres@localhost:5432/bces_dispatch",
            )),
            database_max_connections: number("database_max_connections", 10)?,
            host: string("host", "0.0.0.0"),
            port: number("port", 8000)?,
            frontend_base_url: string("frontend_base_url", "http://localhost:3000"),
            discord_client_id: string("discord_client_id", ""),
            discord_client_secret: string("discord_client_secret", ""),
            discord_redirect_uri: string(
                "discord_redirect_uri",
                "http://localhost:8000/api/auth/discord/callback",
            ),
            discord_scopes: string("discord_scopes", "identify"),
            required_discord_guild_id: string("required_discord_guild_id", ""),
            discord_bypass_user_ids: csv(&string("discord_bypass_user_ids", "")),
            discord_dev_user_ids: csv(&string("discord_dev_user_ids", "")),
            discord_staff_21_user_ids: csv(&string("discord_staff_21_user_ids", "")),
            session_secret: string("session_secret", "change-me-in-production"),
            session_cookie_name: string("session_cookie_name", "bces_session"),
            session_ttl_seconds: number("session_ttl_seconds", 60 * 60 * 24 * 14)?,
            session_cookie_domain,
            session_cookie_secure: boolean("session_cookie_secure", false)?,
            profile_deadline_seconds: number("profile_deadline_seconds", 60 * 60 * 24)?,
            cleanup_interval_seconds: number("cleanup_interval_seconds", 60 * 30)?,
            status_sync_interval_seconds: number("status_sync_interval_seconds", 10)?,
            s3_endpoint: string("s3_endpoint", ""),
            s3_public_url: string("s3_public_url", "").trim().to_owned(),
            s3_region: string("s3_region", "us-east-1"),
            s3_bucket: string("s3_bucket", ""),
            s3_access_key: string("s3_access_key", ""),
            s3_secret_key: string("s3_secret_key", ""),
            google_sa_encryption_key: string("google_sa_encryption_key", "")
                .trim()
                .to_owned(),
            cors_allow_origins: csv(&string(
                "cors_allow_origins",
                "http://localhost:3000",
            )),
            redis_url: string("redis_url", "").trim().to_owned(),
        })
    }

    /// Refuse un secret de session faible quand les cookies sont sécurisés
    /// (production) : sinon n'importe qui fabriquerait une session.
    pub fn ensure_secure(&self) -> Result<(), String> {
        if self.session_cookie_secure
            && (self.session_secret.len() < 32
                || self.session_secret.starts_with("change-me"))
        {
            return Err(
                "SESSION_SECRET absent ou trop faible : générez-en un (openssl rand -hex 32)."
                    .into(),
            );
        }
        Ok(())
    }

    pub fn discord_scope_list(&self) -> Vec<String> {
        csv(&self.discord_scopes)
    }

    /// Nom et prénom RP à remplir avant d'utiliser l'application. Tout le
    /// monde, Dev compris, sauf Staff 21 (staff du serveur, sans personnage).
    pub fn requires_rp_name(
        &self,
        discord_id: &str,
        prenom_rp: Option<&str>,
        nom_rp: Option<&str>,
    ) -> bool {
        let filled = |value: Option<&str>| value.is_some_and(|v| !v.is_empty());
        if filled(prenom_rp) && filled(nom_rp) {
            return false;
        }
        !self.discord_staff_21_user_ids.iter().any(|id| id == discord_id)
    }

    pub fn s3_configured(&self) -> bool {
        !self.s3_bucket.is_empty()
            && !self.s3_access_key.is_empty()
            && !self.s3_secret_key.is_empty()
    }

    pub fn cleanup_interval(&self) -> Duration {
        Duration::from_secs(self.cleanup_interval_seconds.max(1))
    }

    /// Configuration de test : aucune variable d'environnement lue.
    pub fn for_tests() -> Self {
        Self {
            app_name: "BCES Dispatch API".into(),
            app_version: env!("CARGO_PKG_VERSION").into(),
            debug: false,
            app_timezone: "Europe/Paris".into(),
            timezone: chrono_tz::Europe::Paris,
            database_url: String::new(),
            database_max_connections: 2,
            host: "127.0.0.1".into(),
            port: 0,
            frontend_base_url: "http://localhost:3000".into(),
            discord_client_id: "client".into(),
            discord_client_secret: "secret".into(),
            discord_redirect_uri: "http://localhost:3000/auth/discord/callback".into(),
            discord_scopes: "identify,guilds".into(),
            required_discord_guild_id: String::new(),
            discord_bypass_user_ids: vec![],
            discord_dev_user_ids: vec![],
            discord_staff_21_user_ids: vec!["21".into()],
            session_secret: "test-secret-0123456789abcdef0123456789abcdef".into(),
            session_cookie_name: "bces_session".into(),
            session_ttl_seconds: 3600,
            session_cookie_domain: None,
            session_cookie_secure: false,
            profile_deadline_seconds: 86400,
            cleanup_interval_seconds: 1800,
            status_sync_interval_seconds: 10,
            s3_endpoint: String::new(),
            s3_public_url: String::new(),
            s3_region: "us-east-1".into(),
            s3_bucket: String::new(),
            s3_access_key: String::new(),
            s3_secret_key: String::new(),
            google_sa_encryption_key: String::new(),
            cors_allow_origins: vec!["http://localhost:3000".into()],
            redis_url: String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_drops_blanks() {
        assert_eq!(csv(" a, ,b,"), vec!["a", "b"]);
        assert!(csv("").is_empty());
    }

    #[test]
    fn database_url_accepts_sqlalchemy_scheme() {
        assert_eq!(
            normalize_database_url("postgresql+asyncpg://u:p@h/db"),
            "postgres://u:p@h/db"
        );
        assert_eq!(normalize_database_url("postgres://u@h/db"), "postgres://u@h/db");
    }

    #[test]
    fn booleans_like_pydantic() {
        assert_eq!(parse_bool("True"), Some(true));
        assert_eq!(parse_bool("0"), Some(false));
        assert_eq!(parse_bool("maybe"), None);
    }

    #[test]
    fn rp_name_required_except_staff_21() {
        let config = Config::for_tests();
        assert!(config.requires_rp_name("1", None, Some("Nom")));
        assert!(!config.requires_rp_name("1", Some("A"), Some("B")));
        assert!(!config.requires_rp_name("21", None, None));
    }

    #[test]
    fn weak_secret_refused_when_secure() {
        let mut config = Config::for_tests();
        config.session_cookie_secure = true;
        config.session_secret = "change-me-in-production".into();
        assert!(config.ensure_secure().is_err());
        config.session_secret = "x".repeat(40);
        assert!(config.ensure_secure().is_ok());
    }
}
