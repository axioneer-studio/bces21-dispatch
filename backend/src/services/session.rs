//! Jetons de session (JWT HS256 signé avec `SESSION_SECRET`).
//!
//! Format identique à l'ancienne API : `sub` (id du compte, en texte), `did`
//! (compte Discord), `iat`, `exp`, `type` (`session` ou `ws`). Les sessions
//! ouvertes avant la migration restent donc valides.

use chrono::{DateTime, Duration, TimeZone, Utc};
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use subtle::ConstantTimeEq;

use crate::config::Config;
use crate::errors::{AppError, AppResult};
use crate::models::session::RevokedSession;
use crate::models::user::User;

/// Ticket du WebSocket : il ne vit que le temps d'ouvrir la connexion.
pub const WS_TICKET_TTL_SECONDS: i64 = 60;

pub const SESSION_TOKEN: &str = "session";
pub const WS_TOKEN: &str = "ws";

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub did: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iat: Option<serde_json::Value>,
    pub exp: i64,
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
}

fn encode_token(
    config: &Config,
    user: &User,
    kind: &str,
    ttl_seconds: i64,
) -> AppResult<(String, DateTime<Utc>)> {
    let now = Utc::now();
    let expires = now + Duration::seconds(ttl_seconds);
    let claims = Claims {
        sub: Some(serde_json::Value::from(user.id.to_string())),
        did: Some(serde_json::Value::from(user.discord_id.clone())),
        iat: Some(serde_json::Value::from(now.timestamp())),
        exp: expires.timestamp(),
        kind: Some(kind.to_owned()),
    };
    let token = encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(config.session_secret.as_bytes()).map_err(AppError::internal)?,
    )
    .map_err(AppError::internal)?;
    Ok((token, expires))
}

/// Jeton de session et sa date d'expiration.
pub fn issue_token(config: &Config, user: &User) -> AppResult<(String, DateTime<Utc>)> {
    encode_token(config, user, SESSION_TOKEN, config.session_ttl_seconds)
}

pub fn issue_ws_ticket(config: &Config, user: &User) -> AppResult<String> {
    Ok(encode_token(config, user, WS_TOKEN, WS_TICKET_TTL_SECONDS)?.0)
}

/// Vérifie la signature et l'expiration.
pub fn decode_claims(config: &Config, token: &str) -> AppResult<Claims> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.leeway = 0;
    validation.validate_aud = false;
    validation.required_spec_claims = Default::default();
    validation.validate_exp = true;
    let key =
        DecodingKey::from_secret(config.session_secret.as_bytes()).map_err(AppError::internal)?;
    match decode::<Claims>(token, &key, &validation) {
        Ok(data) => Ok(data.claims),
        Err(error)
            if matches!(
                error.kind(),
                jsonwebtoken::errors::ErrorKind::ExpiredSignature
            ) =>
        {
            Err(AppError::unauthorized("Session expirée."))
        }
        Err(_) => Err(AppError::unauthorized("Session invalide.")),
    }
}

/// Empreinte SHA-256 (hex) du jeton : seule trace gardée en base.
pub fn token_digest(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

/// Déconnexion : le jeton est refusé jusqu'à son expiration. Un jeton déjà
/// invalide est ignoré.
pub async fn revoke_token(db: &PgPool, config: &Config, token: &str) -> AppResult<()> {
    let Ok(claims) = decode_claims(config, token) else {
        return Ok(());
    };
    let Some(expires) = Utc.timestamp_opt(claims.exp, 0).single() else {
        return Ok(());
    };
    RevokedSession::insert(db, &token_digest(token), expires).await?;
    Ok(())
}

fn invalid_session() -> AppError {
    AppError::unauthorized("Session invalide : reconnectez-vous.")
}

fn value_text(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(text) => Some(text.clone()),
        serde_json::Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

/// Compte du jeton, seulement s'il est celui pour lequel le jeton a été émis
/// (même compte Discord) et que le jeton n'est pas révoqué.
pub async fn authenticate_token(
    db: &PgPool,
    config: &Config,
    token: &str,
    kind: &str,
) -> AppResult<User> {
    let claims = decode_claims(config, token)?;
    if claims.kind.as_deref() != Some(kind) {
        return Err(invalid_session());
    }
    let user_id: i32 = claims
        .sub
        .as_ref()
        .and_then(value_text)
        .and_then(|text| text.trim().parse().ok())
        .ok_or_else(invalid_session)?;
    if kind == SESSION_TOKEN && RevokedSession::exists(db, &token_digest(token)).await? {
        return Err(AppError::unauthorized(
            "Session terminée : reconnectez-vous.",
        ));
    }
    let user = User::find(db, user_id).await?.ok_or_else(invalid_session)?;
    let discord_id = claims
        .did
        .as_ref()
        .and_then(value_text)
        .filter(|did| !did.is_empty());
    match discord_id {
        Some(did) => {
            if !bool::from(user.discord_id.as_bytes().ct_eq(did.as_bytes())) {
                return Err(invalid_session());
            }
        }
        None => {
            // Jeton d'avant la liaison au compte Discord : il doit dater d'après
            // la création du compte (sinon il appartenait à un compte supprimé).
            let issued_at = claims
                .iat
                .as_ref()
                .and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)));
            match issued_at {
                Some(iat) if iat + 1 >= user.created_at.timestamp() => {}
                _ => return Err(invalid_session()),
            }
        }
    }
    Ok(user)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::access::test_support::user;

    #[test]
    fn token_round_trip_and_type() {
        let config = Config::for_tests();
        let user = user(7);
        let (token, expires) = issue_token(&config, &user).unwrap();
        assert!(expires > Utc::now());
        let claims = decode_claims(&config, &token).unwrap();
        assert_eq!(claims.sub, Some(serde_json::Value::from("7")));
        assert_eq!(claims.did, Some(serde_json::Value::from("7")));
        assert_eq!(claims.kind.as_deref(), Some("session"));
    }

    #[test]
    fn python_issued_token_is_accepted() {
        // Jeton produit par PyJWT avec le même secret et le même format.
        let config = Config::for_tests();
        let claims = serde_json::json!({"sub": "3", "did": "123", "iat": 1_700_000_000, "exp": 4_102_444_800i64, "type": "session"});
        let token = encode(
            &Header::new(Algorithm::HS256),
            &claims,
            &EncodingKey::from_secret(config.session_secret.as_bytes()).unwrap(),
        )
        .unwrap();
        let decoded = decode_claims(&config, &token).unwrap();
        assert_eq!(decoded.kind.as_deref(), Some("session"));
    }

    #[test]
    fn expired_and_forged_tokens_are_refused() {
        let config = Config::for_tests();
        let claims = serde_json::json!({"sub": "1", "exp": 1_000, "type": "session"});
        let token = encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(config.session_secret.as_bytes()).unwrap(),
        )
        .unwrap();
        assert_eq!(
            decode_claims(&config, &token).unwrap_err().detail(),
            Some("Session expirée.")
        );
        let forged = encode(
            &Header::default(),
            &serde_json::json!({"sub": "1", "exp": 4_102_444_800i64}),
            &EncodingKey::from_secret(b"other").unwrap(),
        )
        .unwrap();
        assert_eq!(
            decode_claims(&config, &forged).unwrap_err().detail(),
            Some("Session invalide.")
        );
    }

    #[test]
    fn digest_is_sha256_hex() {
        assert_eq!(
            token_digest("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
