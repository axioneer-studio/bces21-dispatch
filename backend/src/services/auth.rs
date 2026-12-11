//! Connexion Discord : création ou mise à jour du compte, statut, cible de
//! redirection et profil RP.

use base64::Engine;
use chrono::{Duration, Utc};
use rand::RngCore;

use crate::errors::{AppError, AppResult};
use crate::models::setting::ApplicationSetting;
use crate::models::user::User;
use crate::services::discord::{self, DiscordError, DiscordProfile};
use crate::state::AppState;
use crate::utils::time::py_isoformat;
use crate::utils::url::urlencode;

/// Durée de vie du cookie d'état OAuth.
pub const PENDING_TTL_SECONDS: i64 = 60 * 10;
pub const OAUTH_STATE_COOKIE_PREFIX: &str = "bces_oauth_state_";

pub fn state_cookie_name(state: &str) -> String {
    format!("{OAUTH_STATE_COOKIE_PREFIX}{state}")
}

/// Équivalent de `secrets.token_urlsafe(24)`.
pub fn new_state() -> String {
    let mut bytes = [0u8; 24];
    rand::thread_rng().fill_bytes(&mut bytes);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

/// Comparaison à temps constant du `state` reçu et de celui du cookie.
pub fn state_matches(received: &str, cookie: Option<&str>) -> bool {
    use subtle::ConstantTimeEq;
    cookie.is_some_and(|cookie| received.as_bytes().ct_eq(cookie.as_bytes()).into())
}

/// Adresse du site avec ses paramètres.
pub fn frontend_redirect(state: &AppState, path: &str, params: &[(&str, Option<&str>)]) -> String {
    let base = state.config.frontend_base_url.trim_end_matches('/');
    let query = urlencode(params.iter().copied());
    if query.is_empty() {
        format!("{base}{path}")
    } else {
        format!("{base}{path}?{query}")
    }
}

/// Page où envoyer le compte après connexion (chemin et paramètre).
pub fn status_target(state: &AppState, user: &User) -> (&'static str, Option<String>) {
    if user.status() == "pending" {
        return ("/attente", None);
    }
    if !state.config.requires_rp_name(
        &user.discord_id,
        user.prenom_rp.as_deref(),
        user.nom_rp.as_deref(),
    ) {
        return ("/dispatch", None);
    }
    (
        "/complete-profile",
        user.rp_name_deadline.as_ref().map(py_isoformat),
    )
}

/// Issue d'une connexion Discord.
pub enum LoginOutcome {
    LoggedIn(Box<User>),
    /// Compte refusé ou désactivé.
    Refused,
    RegistrationClosed,
    /// Pas membre du serveur Discord requis (message à afficher).
    GuildRequired(&'static str),
}

/// Échec de la connexion avant de connaître le compte.
pub enum LoginError {
    Discord(DiscordError),
    ProfileUnavailable,
    App(AppError),
}

impl From<AppError> for LoginError {
    fn from(error: AppError) -> Self {
        Self::App(error)
    }
}

impl From<sqlx::Error> for LoginError {
    fn from(error: sqlx::Error) -> Self {
        Self::App(error.into())
    }
}

pub const GUILD_REQUIRED: &str =
    "Vous devez être membre du serveur Discord BCES pour vous connecter.";

async fn is_guild_member(
    state: &AppState,
    access_token: &str,
    discord_id: &str,
) -> AppResult<bool> {
    let config = &state.config;
    if config.required_discord_guild_id.is_empty()
        || config
            .discord_bypass_user_ids
            .iter()
            .any(|id| id == discord_id)
    {
        return Ok(true);
    }
    let guilds = discord::fetch_guild_ids(&state.http, access_token)
        .await
        .map_err(AppError::internal)?;
    Ok(guilds
        .iter()
        .any(|id| *id == config.required_discord_guild_id))
}

/// Échange le code, vérifie le compte et l'appartenance au serveur, puis
/// crée ou met à jour le compte.
pub async fn login_with_code(state: &AppState, code: &str) -> Result<LoginOutcome, LoginError> {
    let access_token = discord::exchange_code(&state.http, &state.config, code)
        .await
        .map_err(LoginError::Discord)?;
    let profile: DiscordProfile = discord::fetch_me(&state.http, &access_token)
        .await
        .map_err(LoginError::Discord)?;
    let discord_id = profile.discord_id();
    if discord_id.is_empty() {
        return Err(LoginError::ProfileUnavailable);
    }
    let existing = User::find_by_discord_id(&state.db, &discord_id).await?;
    match &existing {
        None => {
            if ApplicationSetting::get(&state.db, "registration_open")
                .await?
                .as_deref()
                == Some("false")
            {
                return Ok(LoginOutcome::RegistrationClosed);
            }
        }
        Some(user) if matches!(user.status(), "disabled" | "rejected") => {
            return Ok(LoginOutcome::Refused);
        }
        Some(_) => {}
    }
    if !is_guild_member(state, &access_token, &discord_id).await? {
        tracing::warn!("Discord guild check failed: {GUILD_REQUIRED}");
        return Ok(LoginOutcome::GuildRequired(GUILD_REQUIRED));
    }
    let now = Utc::now();
    let user = match existing {
        Some(user) => {
            let username = profile
                .username
                .as_deref()
                .filter(|u| !u.is_empty())
                .unwrap_or(&user.discord_username);
            let avatar = profile.avatar.as_deref().filter(|a| !a.is_empty());
            User::record_login(&state.db, user.id, username, avatar, now).await?
        }
        None => {
            let config = &state.config;
            let is_first_user = User::count(&state.db).await? == 0;
            let is_staff_21 = config.discord_staff_21_user_ids.contains(&discord_id);
            let is_dev_or_staff_21 =
                is_staff_21 || config.discord_dev_user_ids.contains(&discord_id);
            let deadline =
                (!is_staff_21).then(|| now + Duration::seconds(config.profile_deadline_seconds));
            let username = profile
                .username
                .as_deref()
                .filter(|u| !u.is_empty())
                .unwrap_or("Discord");
            let user = User::insert_from_discord(
                &state.db,
                &discord_id,
                username,
                profile.avatar.as_deref().filter(|a| !a.is_empty()),
                deadline,
                is_first_user || is_dev_or_staff_21,
                now,
            )
            .await?;
            if is_first_user {
                tracing::info!(
                    discord_id,
                    "Bootstrap: premier compte validé automatiquement."
                );
            } else if is_dev_or_staff_21 {
                tracing::info!(
                    discord_id,
                    "Super-admin automatique: compte dans Discord Dev/Staff 21."
                );
            }
            user
        }
    };
    Ok(LoginOutcome::LoggedIn(Box::new(user)))
}

/// Nom et prénom RP : le compte part en attente de validation, sauf le
/// fondateur et les comptes Dev / Staff 21.
pub async fn complete_profile(
    state: &AppState,
    user: &User,
    prenom: &str,
    nom: &str,
) -> AppResult<User> {
    let config = &state.config;
    let is_dev_or_staff_21 = config
        .discord_dev_user_ids
        .iter()
        .chain(&config.discord_staff_21_user_ids)
        .any(|id| *id == user.discord_id);
    let is_founder = User::founder_id(&state.db).await? == Some(user.id);
    Ok(User::complete_profile(
        &state.db,
        user.id,
        prenom,
        nom,
        !is_founder && !is_dev_or_staff_21,
    )
    .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_is_token_urlsafe_24() {
        let state = new_state();
        assert_eq!(state.len(), 32);
        assert!(
            state
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        );
        assert_ne!(state, new_state());
    }

    #[test]
    fn state_comparison() {
        assert!(state_matches("abc", Some("abc")));
        assert!(!state_matches("abc", Some("abd")));
        assert!(!state_matches("abc", None));
    }
}
