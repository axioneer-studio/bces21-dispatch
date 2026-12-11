//! Discord OAuth2 : URL d'autorisation, échange du code, profil et serveurs.

use serde::Deserialize;
use serde_json::Value;

use crate::config::Config;
use crate::utils::url::urlencode;

pub const AUTHORIZE_URL: &str = "https://discord.com/api/oauth2/authorize";
pub const TOKEN_URL: &str = "https://discord.com/api/oauth2/token";
pub const ME_URL: &str = "https://discord.com/api/users/@me";
pub const ME_GUILDS_URL: &str = "https://discord.com/api/users/@me/guilds";
const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);

/// Échec d'un appel à Discord (le message garde le corps de la réponse, pour
/// reconnaître une limitation de débit ; il n'est jamais renvoyé au client).
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct DiscordError(pub String);

impl DiscordError {
    pub fn is_rate_limited(&self) -> bool {
        self.0.to_lowercase().contains("rate limit")
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct DiscordProfile {
    #[serde(default)]
    pub id: Value,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub avatar: Option<String>,
}

impl DiscordProfile {
    /// Identifiant Discord en texte (vide s'il manque).
    pub fn discord_id(&self) -> String {
        match &self.id {
            Value::String(text) => text.clone(),
            Value::Number(number) => number.to_string(),
            _ => String::new(),
        }
    }
}

pub fn authorize_url(config: &Config, state: &str) -> String {
    let scope = config.discord_scope_list().join(" ");
    let query = urlencode([
        ("client_id", Some(config.discord_client_id.as_str())),
        ("redirect_uri", Some(config.discord_redirect_uri.as_str())),
        ("response_type", Some("code")),
        ("scope", Some(scope.as_str())),
        ("state", Some(state)),
        ("prompt", Some("consent")),
    ]);
    format!("{AUTHORIZE_URL}?{query}")
}

async fn read_json(response: reqwest::Response, what: &str) -> Result<Value, DiscordError> {
    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(|error| DiscordError(format!("{what} échouée: {error}")))?;
    if status != reqwest::StatusCode::OK {
        return Err(DiscordError(format!(
            "{what} échouée ({}): {text}",
            status.as_u16()
        )));
    }
    serde_json::from_str(&text)
        .map_err(|error| DiscordError(format!("{what} : réponse illisible ({error})")))
}

/// Échange le code d'autorisation contre un jeton d'accès.
pub async fn exchange_code(
    http: &reqwest::Client,
    config: &Config,
    code: &str,
) -> Result<String, DiscordError> {
    let body = urlencode([
        ("client_id", Some(config.discord_client_id.as_str())),
        ("client_secret", Some(config.discord_client_secret.as_str())),
        ("grant_type", Some("authorization_code")),
        ("code", Some(code)),
        ("redirect_uri", Some(config.discord_redirect_uri.as_str())),
    ]);
    let response = http
        .post(TOKEN_URL)
        .timeout(TIMEOUT)
        .header(
            reqwest::header::CONTENT_TYPE,
            "application/x-www-form-urlencoded",
        )
        .body(body)
        .send()
        .await
        .map_err(|error| DiscordError(format!("Échange du code OAuth échoué: {error}")))?;
    let payload = read_json(response, "Échange du code OAuth").await?;
    payload
        .get("access_token")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| DiscordError("Réponse OAuth Discord invalide (pas d'access_token).".into()))
}

pub async fn fetch_me(
    http: &reqwest::Client,
    access_token: &str,
) -> Result<DiscordProfile, DiscordError> {
    let response = http
        .get(ME_URL)
        .timeout(TIMEOUT)
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|error| {
            DiscordError(format!("Récupération du profil Discord échouée: {error}"))
        })?;
    let payload = read_json(response, "Récupération du profil Discord").await?;
    serde_json::from_value(payload)
        .map_err(|error| DiscordError(format!("Profil Discord illisible: {error}")))
}

/// Identifiants des serveurs Discord du compte.
pub async fn fetch_guild_ids(
    http: &reqwest::Client,
    access_token: &str,
) -> Result<Vec<String>, DiscordError> {
    let response = http
        .get(ME_GUILDS_URL)
        .timeout(TIMEOUT)
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|error| {
            DiscordError(format!(
                "Récupération des serveurs Discord échouée: {error}"
            ))
        })?;
    let payload = read_json(response, "Récupération des serveurs Discord").await?;
    Ok(payload
        .as_array()
        .map(|guilds| {
            guilds
                .iter()
                .filter_map(|guild| match guild.get("id") {
                    Some(Value::String(id)) => Some(id.clone()),
                    Some(Value::Number(id)) => Some(id.to_string()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authorize_url_matches_python() {
        let mut config = Config::for_tests();
        config.discord_client_id = "123".into();
        config.discord_redirect_uri = "http://localhost:8000/api/auth/discord/callback".into();
        config.discord_scopes = "identify,guilds".into();
        assert_eq!(
            authorize_url(&config, "abc"),
            "https://discord.com/api/oauth2/authorize?client_id=123&redirect_uri=http%3A%2F%2Flocalhost%3A8000%2Fapi%2Fauth%2Fdiscord%2Fcallback&response_type=code&scope=identify+guilds&state=abc&prompt=consent"
        );
    }

    #[test]
    fn rate_limit_detection() {
        assert!(DiscordError("x (429): You are being rate limited.".into()).is_rate_limited());
        assert!(!DiscordError("x (400): invalid_grant".into()).is_rate_limited());
    }
}
