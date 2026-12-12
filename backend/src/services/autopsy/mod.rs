//! Rapport d'autopsie d'un défunt de la morgue (légistes, Direction, EM,
//! super-admins : règle `AutopsyAccess`).
//!
//! - Le formulaire est enregistré en brouillon (`autopsy_reports.data`) ;
//!   sans brouillon, il est pré-rempli d'après la fiche et le compte.
//! - La capture de la carte est un objet privé du S3 (`autopsy/<uuid>.<ext>`),
//!   relu par le serveur pour l'aperçu, le PDF et l'affichage.
//! - La génération compose le PDF (Typst, voir [`pdf`]) et le range dans le
//!   dossier « Rapports d'autopsie » des Documents (voir `storage`) : une
//!   régénération remplace le contenu du même document. L'autopsie est alors
//!   déclarée faite.

pub mod pdf;
mod storage;

use axum::body::Body;
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::{IntoResponse, Response};
use chrono::{NaiveDate, Utc};
use serde_json::json;

use self::pdf::MapImage;
use crate::errors::{AppError, AppResult};
use crate::extractors::UploadedFile;
use crate::models::autopsy::{
    AutopsyReport, AutopsyReportData, AutopsyStaffMember, DEFAULT_POST_AUTOPSY,
};
use crate::models::document::Document;
use crate::models::morgue::MorgueEntry;
use crate::services::access::CurrentUser;
use crate::services::document_search::image_type;
use crate::services::documents::{drop_objects, ensure_storage, user_names};
use crate::services::morgue::{get_entry, require_autopsy_rights};
use crate::state::AppState;
use crate::utils::url::content_disposition;
use crate::views::autopsy::AutopsyReportOut;

/// Capture de la carte : 10 Mo au plus.
pub const MAX_MAP_BYTES: usize = 10 * 1024 * 1024;
/// Capture de la carte : 40 millions de pixels au plus (Typst la décode en
/// entier à chaque PDF).
const MAX_MAP_PIXELS: u64 = 40_000_000;
const MAP_UNREADABLE: &str = "Image illisible ou trop grande (40 millions de pixels au plus).";
const MAP_PREFIX: &str = "autopsy/";
const MAP_FORMATS: &str = "Format non pris en charge : PNG, JPEG ou WebP.";

fn today(state: &AppState) -> NaiveDate {
    Utc::now()
        .with_timezone(&state.config.timezone)
        .date_naive()
}

// --- Lecture ------------------------------------------------------------------

/// Identité de la Morgue souvent saisie « Nom Prénom (CID) » : sépare le nom et
/// le CID (chiffres et tirets entre parenthèses, en fin de texte). Sans CID
/// reconnu, l'identité est rendue telle quelle.
pub fn split_identity(identity: &str) -> (String, Option<String>) {
    let text = identity.trim();
    let parsed = text.strip_suffix(')').and_then(|rest| {
        let open = rest.rfind('(')?;
        let cid = rest[open + 1..].trim();
        let name = rest[..open].trim();
        let looks_like_cid = cid.contains('-')
            && cid.chars().all(|c| c.is_ascii_digit() || c == '-')
            && cid.split('-').all(|part| !part.is_empty());
        (looks_like_cid && !name.is_empty()).then(|| (name.to_owned(), cid.to_owned()))
    });
    match parsed {
        Some((name, cid)) => (name, Some(cid)),
        None => (text.to_owned(), None),
    }
}

/// Formulaire d'un rapport jamais enregistré.
pub fn prefill(entry: &MorgueEntry, user: &CurrentUser, today: NaiveDate) -> AutopsyReportData {
    let name = user.display_name();
    let lower = name.to_lowercase();
    let doctor = if lower.starts_with("dr.") || lower.starts_with("dr ") {
        name
    } else {
        format!("Dr. {name}")
    };
    // CID de la fiche en priorité, sinon celui trouvé dans l'identité.
    let (patient_name, found_cid) = split_identity(&entry.identity);
    let patient_cid = match entry.cid.trim() {
        "" => found_cid.unwrap_or_default(),
        cid => cid.to_owned(),
    };
    AutopsyReportData {
        report_date: today.format("%Y-%m-%d").to_string(),
        examiner_name: doctor.clone(),
        patient_name,
        patient_cid,
        staff: vec![AutopsyStaffMember {
            name: doctor.clone(),
            role: "Autopsie".to_owned(),
        }],
        body: "male".to_owned(),
        post_autopsy: DEFAULT_POST_AUTOPSY.to_owned(),
        signature: doctor,
        ..AutopsyReportData::default()
    }
}

async fn out(
    state: &AppState,
    entry: &MorgueEntry,
    user: &CurrentUser,
    report: Option<&AutopsyReport>,
) -> AppResult<AutopsyReportOut> {
    let Some(report) = report else {
        return Ok(AutopsyReportOut {
            entry_id: entry.id,
            data: prefill(entry, user, today(state)),
            saved: false,
            has_map: false,
            document_id: None,
            document_name: None,
            generated_at: None,
            generated_by: None,
            updated_at: None,
            updated_by: None,
        });
    };
    let document = match report.document_id {
        Some(id) => Document::find(&state.db, id).await?,
        None => None,
    };
    let names = user_names(
        &state.db,
        [report.generated_by_user_id, report.updated_by_user_id],
    )
    .await?;
    let name_of = |id: Option<i32>| id.and_then(|id| names.get(&id).cloned());
    Ok(AutopsyReportOut {
        entry_id: entry.id,
        data: report.report_data(),
        saved: true,
        has_map: report.map_object_key.is_some(),
        document_id: document.as_ref().map(|d| d.id),
        document_name: document.map(|d| d.name),
        generated_at: report.generated_at,
        generated_by: name_of(report.generated_by_user_id),
        updated_at: Some(report.updated_at),
        updated_by: name_of(report.updated_by_user_id),
    })
}

/// Brouillon enregistré, sinon formulaire pré-rempli (404 : défunt introuvable).
pub async fn report(
    state: &AppState,
    user: &CurrentUser,
    entry_id: i32,
) -> AppResult<AutopsyReportOut> {
    let entry = get_entry(state, entry_id).await?;
    let report = AutopsyReport::find_by_entry(&state.db, entry_id).await?;
    out(state, &entry, user, report.as_ref()).await
}

// --- Brouillon ----------------------------------------------------------------

pub async fn save(
    state: &AppState,
    user: &CurrentUser,
    entry_id: i32,
    data: AutopsyReportData,
) -> AppResult<AutopsyReportOut> {
    let entry = get_entry(state, entry_id).await?;
    let report = AutopsyReport::upsert_data(&state.db, entry_id, &data, user.id()).await?;
    out(state, &entry, user, Some(&report)).await
}

/// Ligne du rapport, créée avec le formulaire pré-rempli au besoin.
/// Espace des verrous consultatifs PostgreSQL des rapports d'autopsie.
const LOCK_NAMESPACE: i32 = 0x4155_5450; // « AUTP »

/// Verrou par défunt, tenu jusqu'à la fin de la transaction renvoyée
/// (`commit`, ou abandon si la requête échoue) : deux envois de carte ou deux
/// générations du même rapport passent l'un après l'autre, sans clé S3 ni PDF
/// orphelin. Valable entre plusieurs processus de l'API.
async fn lock_report(
    state: &AppState,
    entry_id: i32,
) -> AppResult<sqlx::Transaction<'static, sqlx::Postgres>> {
    let mut lock = state.db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock($1, $2)")
        .bind(LOCK_NAMESPACE)
        .bind(entry_id)
        .execute(&mut *lock)
        .await?;
    Ok(lock)
}

async fn existing_or_prefilled(
    state: &AppState,
    user: &CurrentUser,
    entry: &MorgueEntry,
) -> AppResult<AutopsyReport> {
    if let Some(report) = AutopsyReport::find_by_entry(&state.db, entry.id).await? {
        return Ok(report);
    }
    let data = prefill(entry, user, today(state));
    Ok(AutopsyReport::upsert_data(&state.db, entry.id, &data, user.id()).await?)
}

// --- Carte --------------------------------------------------------------------

fn map_extension(content_type: &str) -> Option<&'static str> {
    match content_type {
        "image/png" => Some("png"),
        "image/jpeg" => Some("jpg"),
        "image/webp" => Some("webp"),
        _ => None,
    }
}

/// L'image se décode entièrement, dans la limite de pixels.
fn readable_map(data: &[u8]) -> bool {
    let Ok(mut reader) = image::ImageReader::new(std::io::Cursor::new(data)).with_guessed_format()
    else {
        return false;
    };
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(MAX_MAP_PIXELS * 4);
    reader.limits(limits);
    reader
        .decode()
        .is_ok_and(|image| u64::from(image.width()) * u64::from(image.height()) <= MAX_MAP_PIXELS)
}

/// Remplace la capture de la carte (type lu dans les octets) ; l'ancienne
/// est supprimée du S3 ensuite.
pub async fn set_map(
    state: &AppState,
    user: &CurrentUser,
    entry_id: i32,
    file: UploadedFile,
) -> AppResult<AutopsyReportOut> {
    if file.data.len() > MAX_MAP_BYTES {
        return Err(AppError::payload_too_large(format!(
            "Image trop lourde : {} Mo au plus.",
            MAX_MAP_BYTES / (1024 * 1024)
        )));
    }
    let kind = image_type(&file.data)
        .filter(|kind| map_extension(kind).is_some())
        .ok_or_else(|| AppError::unsupported_media_type(MAP_FORMATS))?;
    let extension = map_extension(kind).unwrap_or("png");
    // Une image abîmée ou démesurée ferait échouer chaque aperçu et chaque PDF.
    let file = tokio::task::spawn_blocking(move || readable_map(&file.data).then_some(file))
        .await
        .map_err(AppError::internal)?
        .ok_or_else(|| AppError::unprocessable(MAP_UNREADABLE))?;
    let entry = get_entry(state, entry_id).await?;
    ensure_storage(state)?;
    let key = format!("{MAP_PREFIX}{}.{extension}", uuid::Uuid::new_v4().simple());
    state
        .storage
        .put_bytes(&key, file.data, kind)
        .await
        .map_err(|error| AppError::bad_gateway(error.0))?;
    // La clé remplacée est relue sous le verrou : un envoi simultané ne la
    // laisse pas orpheline sur le S3.
    let lock = match lock_report(state, entry_id).await {
        Ok(lock) => lock,
        Err(error) => {
            drop_objects(state, std::slice::from_ref(&key)).await;
            return Err(error);
        }
    };
    let report = match existing_or_prefilled(state, user, &entry).await {
        Ok(report) => report,
        Err(error) => {
            drop_objects(state, std::slice::from_ref(&key)).await;
            return Err(error);
        }
    };
    let saved =
        match AutopsyReport::set_map(&state.db, report.id, Some((&key, kind)), user.id()).await {
            Ok(saved) => saved,
            Err(error) => {
                drop_objects(state, std::slice::from_ref(&key)).await;
                return Err(error.into());
            }
        };
    lock.commit().await?;
    if let Some(old) = report.map_object_key {
        drop_objects(state, &[old]).await;
    }
    out(state, &entry, user, Some(&saved)).await
}

pub async fn delete_map(
    state: &AppState,
    user: &CurrentUser,
    entry_id: i32,
) -> AppResult<AutopsyReportOut> {
    let entry = get_entry(state, entry_id).await?;
    let lock = lock_report(state, entry_id).await?;
    let Some(report) = AutopsyReport::find_by_entry(&state.db, entry_id).await? else {
        return out(state, &entry, user, None).await;
    };
    let Some(old) = report.map_object_key.clone() else {
        return out(state, &entry, user, Some(&report)).await;
    };
    let saved = AutopsyReport::set_map(&state.db, report.id, None, user.id()).await?;
    lock.commit().await?;
    drop_objects(state, &[old]).await;
    out(state, &entry, user, Some(&saved)).await
}

/// Capture enregistrée, lue sur le S3 (`None` : aucune).
async fn load_map(state: &AppState, report: Option<&AutopsyReport>) -> AppResult<Option<MapImage>> {
    let Some(report) = report else {
        return Ok(None);
    };
    let (Some(key), Some(kind)) = (&report.map_object_key, &report.map_content_type) else {
        return Ok(None);
    };
    ensure_storage(state)?;
    let data = state
        .storage
        .get_bytes(key)
        .await
        .map_err(|error| AppError::bad_gateway(error.0))?;
    let Some(data) = data else {
        tracing::warn!(key, "capture de carte absente du S3 : rapport sans carte");
        return Ok(None);
    };
    // Type relu dans les octets : le fichier virtuel de Typst porte la bonne extension.
    let extension = image_type(&data)
        .and_then(map_extension)
        .or_else(|| map_extension(kind))
        .unwrap_or("png");
    Ok(Some(MapImage { data, extension }))
}

/// L'image de la carte, servie par l'API.
pub async fn map(state: &AppState, entry_id: i32) -> AppResult<Response> {
    get_entry(state, entry_id).await?;
    let report = AutopsyReport::find_by_entry(&state.db, entry_id).await?;
    let missing = || AppError::not_found("Aucune capture de la carte.");
    let report = report.ok_or_else(missing)?;
    let (Some(key), Some(kind)) = (&report.map_object_key, &report.map_content_type) else {
        return Err(missing());
    };
    ensure_storage(state)?;
    let data = state
        .storage
        .get_bytes(key)
        .await
        .map_err(|error| AppError::bad_gateway(error.0))?
        .ok_or_else(missing)?;
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(kind).map_err(AppError::internal)?,
    );
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    Ok((headers, Body::from(data)).into_response())
}

// --- PDF ----------------------------------------------------------------------

/// Réponse PDF ouverte dans le navigateur.
pub fn pdf_response(name: &str, data: Vec<u8>) -> AppResult<Response> {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/pdf"),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&content_disposition("inline", name)).map_err(AppError::internal)?,
    );
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    // Visionneuse de la page : affichage dans un cadre du même site seulement.
    headers.insert(
        header::X_FRAME_OPTIONS,
        HeaderValue::from_static("SAMEORIGIN"),
    );
    Ok((headers, Body::from(data)).into_response())
}

/// Aperçu : rien n'est enregistré. Renvoie le nom du fichier et le PDF.
pub async fn preview(
    state: &AppState,
    entry_id: i32,
    data: AutopsyReportData,
) -> AppResult<(String, Vec<u8>)> {
    get_entry(state, entry_id).await?;
    let report = AutopsyReport::find_by_entry(&state.db, entry_id).await?;
    let map = load_map(state, report.as_ref()).await?;
    let name = pdf::file_name(&data, today(state));
    let bytes = pdf::render(data, map).await?;
    Ok((name, bytes))
}

/// Enregistre le brouillon, génère le PDF et le range dans les Documents ;
/// le défunt encore en cellule est déclaré autopsié (et le légiste auteur
/// devient son légiste).
pub async fn generate(
    state: &AppState,
    user: &CurrentUser,
    entry_id: i32,
    data: AutopsyReportData,
) -> AppResult<AutopsyReportOut> {
    let (is_forensic, employee) = require_autopsy_rights(state, user).await?;
    get_entry(state, entry_id).await?;
    ensure_storage(state)?;
    // Deux générations simultanées : la seconde attend et remplace le PDF
    // de la première au lieu d'en créer un autre.
    let lock = lock_report(state, entry_id).await?;
    let report = AutopsyReport::upsert_data(&state.db, entry_id, &data, user.id()).await?;
    let map = load_map(state, Some(&report)).await?;
    let name = pdf::file_name(&data, today(state));
    let bytes = pdf::render(data, map).await?;
    let document = storage::store_document(state, user, report.document_id, &name, bytes).await?;
    let report = AutopsyReport::set_document(&state.db, report.id, document.id, user.id()).await?;
    // Écriture ciblée sur la fiche relue en base : un changement fait pendant
    // la génération (cercueil, CID…) n'est pas écrasé.
    let examiner_id = employee.filter(|_| is_forensic).map(|employee| employee.id);
    MorgueEntry::mark_autopsied(&state.db, entry_id, examiner_id).await?;
    lock.commit().await?;
    state
        .realtime
        .broadcast(json!({"type": "data_changed", "path": "/api/documents"}))
        .await;
    let entry = get_entry(state, entry_id).await?;
    out(state, &entry, user, Some(&report)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_with_cid_is_split() {
        let split = |text: &str| split_identity(text);
        assert_eq!(
            split("Urbain Max (526-10919)"),
            ("Urbain Max".to_owned(), Some("526-10919".to_owned()))
        );
        assert_eq!(
            split("  Wilson Aaron(829-10462) "),
            ("Wilson Aaron".to_owned(), Some("829-10462".to_owned()))
        );
        // Pas un CID : nom gardé tel quel.
        for text in [
            "Urbain Max",
            "Inconnu (homme)",
            "Doe (12345)",
            "(526-10919)",
            "X (526-)",
        ] {
            assert_eq!(split(text), (text.trim().to_owned(), None), "{text}");
        }
    }

    #[test]
    fn only_png_jpeg_and_webp_maps() {
        assert_eq!(map_extension("image/png"), Some("png"));
        assert_eq!(map_extension("image/jpeg"), Some("jpg"));
        assert_eq!(map_extension("image/webp"), Some("webp"));
        assert_eq!(map_extension("image/gif"), None);
    }

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut out = Vec::new();
        image::DynamicImage::new_rgb8(width, height)
            .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
            .unwrap();
        out
    }

    #[test]
    fn damaged_maps_are_refused() {
        let valid = png(40, 30);
        assert!(readable_map(&valid));
        assert!(!readable_map(&valid[..valid.len() / 2]));
        assert!(!readable_map(b"\x89PNG\r\n\x1a\n pas une image"));
    }
}
