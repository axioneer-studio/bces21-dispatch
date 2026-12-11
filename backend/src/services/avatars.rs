//! Images de profil, stockées sur le S3 (dossier `images/profiles/`).
//!
//! Le navigateur recadre l'image (carré de 256 px) avant l'envoi ; seuls le
//! PNG, le JPEG et le WebP sont acceptés, reconnus à leurs premiers octets
//! (le SVG est exclu : il peut contenir du script). Le dossier `images/` est
//! public : les pages utilisent l'adresse S3 directe, qui change à chaque envoi.

use crate::errors::{AppError, AppResult};
use crate::models::avatar::UserAvatar;
use crate::services::background::delete_stored_object;
use crate::state::AppState;

pub const MAX_AVATAR_BYTES: usize = 512 * 1024;
pub const AVATAR_PREFIX: &str = "images/profiles/";
pub const TOO_LARGE: &str = "Image trop lourde : 512 Ko au plus.";

/// Type d'image reconnu à ses premiers octets, et son extension.
pub fn sniff_image_type(data: &[u8]) -> Option<(&'static str, &'static str)> {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(("image/png", "png"))
    } else if data.starts_with(b"\xff\xd8\xff") {
        Some(("image/jpeg", "jpg"))
    } else if data.len() >= 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        Some(("image/webp", "webp"))
    } else {
        None
    }
}

pub fn ensure_storage(state: &AppState) -> AppResult<()> {
    if !state.storage.configured() {
        return Err(AppError::service_unavailable(
            "Envoi impossible : le stockage des images (S3) n'est pas configuré.",
        ));
    }
    Ok(())
}

/// Enregistre la nouvelle image du compte ; renvoie son adresse.
pub async fn save_avatar(state: &AppState, user_id: i32, data: Vec<u8>) -> AppResult<String> {
    if data.is_empty() {
        return Err(AppError::unprocessable("Aucune image reçue."));
    }
    let (content_type, extension) = sniff_image_type(&data).ok_or_else(|| {
        AppError::unsupported_media_type("Format non pris en charge : PNG, JPEG ou WebP.")
    })?;
    let key = format!(
        "{AVATAR_PREFIX}{user_id}-{}.{extension}",
        uuid::Uuid::new_v4().simple()
    );
    state
        .storage
        .put_bytes(&key, data, content_type)
        .await
        .map_err(|_| AppError::bad_gateway("Envoi de l'image impossible, réessayez."))?;
    let previous = match UserAvatar::upsert(&state.db, user_id, &key, content_type).await {
        Ok(previous) => previous,
        Err(error) => {
            delete_stored_object(state, &key).await;
            return Err(error.into());
        }
    };
    if let Some(previous) = previous.filter(|previous| *previous != key) {
        delete_stored_object(state, &previous).await;
    }
    Ok(state.storage.public_url(&key))
}

/// Retire l'image du compte (base puis S3) ; faux s'il n'en avait pas.
pub async fn delete_user_avatar(state: &AppState, user_id: i32) -> AppResult<bool> {
    match UserAvatar::delete(&state.db, user_id).await? {
        Some(key) => {
            delete_stored_object(state, &key).await;
            Ok(true)
        }
        None => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniffs_allowed_formats_only() {
        assert_eq!(
            sniff_image_type(b"\x89PNG\r\n\x1a\nrest").unwrap().0,
            "image/png"
        );
        assert_eq!(sniff_image_type(b"\xff\xd8\xff\xe0").unwrap().1, "jpg");
        assert_eq!(
            sniff_image_type(b"RIFF\0\0\0\0WEBPVP8 ").unwrap().0,
            "image/webp"
        );
        assert!(sniff_image_type(b"<svg xmlns=").is_none());
        assert!(sniff_image_type(b"GIF89a").is_none());
    }
}
