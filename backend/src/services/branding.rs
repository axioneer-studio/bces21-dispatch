//! Nom, logo et image de fond du site (Administration › Paramètres), et
//! icônes de l'application installée, fabriquées à partir du logo.
//!
//! Une image par type, rangée sur le S3 (`images/logos/`, `images/backgrounds/`,
//! lisibles publiquement) ; la base garde sa clé dans `branding_<type>_key`.
//! Sans image envoyée : les images par défaut servies par le frontend.

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::{LazyLock, Mutex};

use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, ImageReader, Limits, Rgba, RgbaImage};

use crate::errors::{AppError, AppResult};
use crate::models::setting::ApplicationSetting;
use crate::services::avatars::{ensure_storage, sniff_image_type};
use crate::services::background::delete_stored_object;
use crate::state::AppState;
use crate::views::branding::BrandingOut;

pub const KINDS: [&str; 2] = ["logo", "background"];
pub const DEFAULT_NAME: &str = "BCES";
pub const NAME_SETTING: &str = "branding_name";
pub const NAME_MAX_LENGTH: usize = 32;
/// Fichier reçu : au-delà, refusé sans être lu en entier.
pub const MAX_UPLOAD_BYTES: usize = 25 * 1024 * 1024;
/// Garde-fou contre les images « bombes ».
const MAX_PIXELS: u64 = 80_000_000;
pub const ICON_SIZES: [u32; 3] = [180, 192, 512];
/// Fond de l'application : l'icône se fond dans l'écran de lancement.
const ICON_BACKGROUND: [u8; 3] = [15, 18, 22];
/// Le logo occupe 70 % du côté (zone sûre des icônes « maskable »).
const LOGO_RATIO: f64 = 0.7;
static DEFAULT_LOGO: &[u8] = include_bytes!("../../assets/logo.png");

fn default_url(kind: &str) -> &'static str {
    if kind == "logo" {
        "/assets/img/logo.png"
    } else {
        "/assets/img/background.png"
    }
}

fn prefix(kind: &str) -> &'static str {
    if kind == "logo" {
        "images/logos/"
    } else {
        "images/backgrounds/"
    }
}

/// Taille enregistrée sur le S3 : au-delà, l'image est réduite et compressée.
fn max_bytes(kind: &str) -> usize {
    if kind == "logo" {
        1024 * 1024
    } else {
        8 * 1024 * 1024
    }
}

fn max_side(kind: &str) -> u32 {
    if kind == "logo" { 512 } else { 2560 }
}

fn key_setting(kind: &str) -> String {
    format!("branding_{kind}_key")
}

fn type_setting(kind: &str) -> String {
    format!("branding_{kind}_type")
}

fn extension(content_type: &str) -> &'static str {
    match content_type {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        _ => "webp",
    }
}

pub async fn branding(state: &AppState) -> AppResult<BrandingOut> {
    let describe = async |kind: &str| -> AppResult<(String, bool)> {
        Ok(
            match ApplicationSetting::get(&state.db, &key_setting(kind))
                .await?
                .filter(|k| !k.is_empty())
            {
                Some(key) => (state.storage.public_url(&key), true),
                None => (default_url(kind).to_owned(), false),
            },
        )
    };
    let (logo_url, logo_custom) = describe("logo").await?;
    let (background_url, background_custom) = describe("background").await?;
    let name = ApplicationSetting::get(&state.db, NAME_SETTING)
        .await?
        .filter(|n| !n.is_empty());
    Ok(BrandingOut {
        name: name.unwrap_or_else(|| DEFAULT_NAME.into()),
        logo_url,
        logo_custom,
        background_url,
        background_custom,
        storage_available: state.storage.configured(),
    })
}

fn decode(data: &[u8]) -> Result<DynamicImage, image::ImageError> {
    let mut reader = ImageReader::new(Cursor::new(data))
        .with_guessed_format()
        .map_err(image::ImageError::IoError)?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_PIXELS * 4);
    reader.limits(limits);
    let image = reader.decode()?;
    if u64::from(image.width()) * u64::from(image.height()) > MAX_PIXELS {
        return Err(image::ImageError::Limits(
            image::error::LimitError::from_kind(image::error::LimitErrorKind::DimensionError),
        ));
    }
    Ok(image)
}

/// Réduit l'image trop lourde et la réenregistre en WebP (transparence
/// gardée), en baissant la qualité jusqu'à passer sous la limite.
pub fn compress(data: &[u8], kind: &str) -> AppResult<Vec<u8>> {
    let image = decode(data).map_err(|_| {
        AppError::unprocessable("Image illisible ou trop grande pour être compressée.")
    })?;
    let image = if image.color().has_alpha() {
        DynamicImage::ImageRgba8(image.to_rgba8())
    } else {
        DynamicImage::ImageRgb8(image.to_rgb8())
    };
    let side = max_side(kind);
    let image = if image.width() > side || image.height() > side {
        image.resize(side, side, FilterType::Lanczos3)
    } else {
        image
    };
    let encoder = webp::Encoder::from_image(&image).map_err(|_| {
        AppError::unprocessable("Image illisible ou trop grande pour être compressée.")
    })?;
    for quality in [88.0, 80.0, 72.0, 64.0, 56.0, 48.0, 40.0] {
        let encoded = encoder.encode(quality);
        if encoded.len() <= max_bytes(kind) {
            return Ok(encoded.to_vec());
        }
    }
    Err(AppError::payload_too_large(
        "Image trop lourde, même après compression.",
    ))
}

pub async fn upload(state: &AppState, kind: &str, data: Vec<u8>) -> AppResult<BrandingOut> {
    ensure_storage(state)?;
    if data.is_empty() {
        return Err(AppError::unprocessable("Aucune image reçue."));
    }
    if data.len() > MAX_UPLOAD_BYTES {
        return Err(AppError::payload_too_large(format!(
            "Image trop lourde : {} Mo au plus.",
            MAX_UPLOAD_BYTES / (1024 * 1024)
        )));
    }
    let Some((mut content_type, _)) = sniff_image_type(&data) else {
        return Err(AppError::unsupported_media_type(
            "Format non pris en charge : PNG, JPEG ou WebP.",
        ));
    };
    let mut data = data;
    if data.len() > max_bytes(kind) {
        let owned_kind = kind.to_owned();
        data = tokio::task::spawn_blocking(move || compress(&data, &owned_kind))
            .await
            .map_err(AppError::internal)??;
        content_type = "image/webp";
    }
    let key = format!(
        "{}{kind}-{}.{}",
        prefix(kind),
        uuid::Uuid::new_v4().simple(),
        extension(content_type)
    );
    state
        .storage
        .put_bytes(&key, data, content_type)
        .await
        .map_err(|_| AppError::bad_gateway("Envoi de l'image impossible, réessayez."))?;
    let previous = ApplicationSetting::get(&state.db, &key_setting(kind)).await?;
    let saved = async {
        let mut tx = state.db.begin().await?;
        ApplicationSetting::set(&mut *tx, &key_setting(kind), &key).await?;
        // Ancien réglage (type MIME), plus utilisé depuis l'adresse S3 directe.
        ApplicationSetting::delete(&mut *tx, &type_setting(kind)).await?;
        tx.commit().await
    }
    .await;
    if let Err(error) = saved {
        delete_stored_object(state, &key).await;
        return Err(error.into());
    }
    if let Some(previous) = previous.filter(|p| !p.is_empty() && *p != key) {
        delete_stored_object(state, &previous).await;
    }
    forget_icons();
    branding(state).await
}

pub async fn reset(state: &AppState, kind: &str) -> AppResult<BrandingOut> {
    let previous = ApplicationSetting::get(&state.db, &key_setting(kind)).await?;
    let mut tx = state.db.begin().await?;
    ApplicationSetting::delete(&mut *tx, &key_setting(kind)).await?;
    ApplicationSetting::delete(&mut *tx, &type_setting(kind)).await?;
    tx.commit().await?;
    if let Some(previous) = previous.filter(|p| !p.is_empty()) {
        delete_stored_object(state, &previous).await;
    }
    forget_icons();
    branding(state).await
}

/// Nom court du site ; vide : le nom par défaut.
pub async fn update_name(state: &AppState, name: &str) -> AppResult<BrandingOut> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.chars().count() > NAME_MAX_LENGTH {
        return Err(AppError::unprocessable(format!(
            "Nom trop long : {NAME_MAX_LENGTH} caractères au plus."
        )));
    }
    if name.is_empty() || name == DEFAULT_NAME {
        ApplicationSetting::delete(&state.db, NAME_SETTING).await?;
    } else {
        ApplicationSetting::set(&state.db, NAME_SETTING, &name).await?;
    }
    branding(state).await
}

// --- Icônes de l'application ---

type IconCache = HashMap<(Option<String>, u32), Vec<u8>>;
static ICONS: LazyLock<Mutex<IconCache>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn forget_icons() {
    if let Ok(mut cache) = ICONS.lock() {
        cache.clear();
    }
}

/// Carré opaque, logo centré avec une marge.
pub fn render_icon(logo: &[u8], size: u32) -> Result<Vec<u8>, image::ImageError> {
    let logo = decode(logo)?.to_rgba8();
    let side = (f64::from(size) * LOGO_RATIO).round() as u32;
    // Comme `thumbnail` : réduit seulement, en gardant les proportions.
    let logo = if logo.width() > side || logo.height() > side {
        DynamicImage::ImageRgba8(logo)
            .resize(side, side, FilterType::Lanczos3)
            .to_rgba8()
    } else {
        logo
    };
    let [r, g, b] = ICON_BACKGROUND;
    let mut icon = RgbaImage::from_pixel(size, size, Rgba([r, g, b, 255]));
    let (x, y) = ((size - logo.width()) / 2, (size - logo.height()) / 2);
    image::imageops::overlay(&mut icon, &logo, i64::from(x), i64::from(y));
    let mut out = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(icon)
        .to_rgb8()
        .write_to(&mut out, ImageFormat::Png)?;
    Ok(out.into_inner())
}

async fn icon_for(state: &AppState, key: Option<&str>, size: u32) -> anyhow::Result<Vec<u8>> {
    let cache_key = (key.map(str::to_owned), size);
    if let Some(icon) = ICONS.lock().ok().and_then(|c| c.get(&cache_key).cloned()) {
        return Ok(icon);
    }
    let logo = match key {
        Some(key) => state
            .storage
            .get_bytes(key)
            .await?
            .unwrap_or_else(|| DEFAULT_LOGO.to_vec()),
        None => DEFAULT_LOGO.to_vec(),
    };
    let icon = tokio::task::spawn_blocking(move || render_icon(&logo, size)).await??;
    if let Ok(mut cache) = ICONS.lock() {
        if cache.len() >= 16 {
            cache.clear();
        }
        cache.insert(cache_key, icon.clone());
    }
    Ok(icon)
}

pub async fn app_icon(state: &AppState, size: u32) -> AppResult<Vec<u8>> {
    if !ICON_SIZES.contains(&size) {
        return Err(AppError::not_found("Taille d'icône inconnue."));
    }
    let key = ApplicationSetting::get(&state.db, &key_setting("logo"))
        .await?
        .filter(|k| !k.is_empty());
    match icon_for(state, key.as_deref(), size).await {
        Ok(icon) => Ok(icon),
        Err(error) => {
            tracing::warn!(?key, %error, "icône de l'application non générée");
            if key.is_none() {
                return Err(AppError::service_unavailable("Icône indisponible."));
            }
            // Logo personnalisé illisible : le logo par défaut.
            icon_for(state, None, size)
                .await
                .map_err(|_| AppError::service_unavailable("Icône indisponible."))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_logo_renders_every_size() {
        for size in ICON_SIZES {
            let png = render_icon(DEFAULT_LOGO, size).unwrap();
            let decoded = image::load_from_memory(&png).unwrap();
            assert_eq!((decoded.width(), decoded.height()), (size, size));
        }
    }

    #[test]
    fn compresses_large_logo_to_webp() {
        let image = RgbaImage::from_fn(1500, 1500, |x, y| {
            Rgba([(x % 256) as u8, (y % 256) as u8, ((x * y) % 256) as u8, 255])
        });
        let mut png = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(image)
            .write_to(&mut png, ImageFormat::Png)
            .unwrap();
        let out = compress(png.get_ref(), "logo").unwrap();
        assert_eq!(sniff_image_type(&out).map(|t| t.0), Some("image/webp"));
        assert!(out.len() <= max_bytes("logo"));
        let decoded = image::load_from_memory(&out).unwrap();
        assert!(decoded.width() <= 512 && decoded.height() <= 512);
    }

    #[test]
    fn unreadable_image_is_rejected() {
        assert!(compress(b"\x89PNG\r\n\x1a\nnope", "logo").is_err());
    }
}
