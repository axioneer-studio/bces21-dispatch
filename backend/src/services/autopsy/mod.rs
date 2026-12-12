//! Rapport d'autopsie d'un défunt de la morgue (légistes, Direction, EM,
//! super-admins : règle `AutopsyAccess`).
//!
//! - Le formulaire est enregistré en brouillon (`autopsy_reports.data`) ;
//!   sans brouillon, il est pré-rempli d'après la fiche et le compte.
//! - La capture de la carte est un objet privé du S3 (`autopsy/<uuid>.<ext>`),
//!   relu par le serveur pour l'aperçu, le PDF et l'affichage.
//! - La génération compose le PDF (Typst, voir [`pdf`]) et le range dans le
//!   dossier « Rapports d'autopsie » des Documents : une régénération remplace
//!   le contenu du même document. L'autopsie est alors déclarée faite.

pub mod pdf;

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
use crate::models::document::{Document, DocumentContent, DocumentFolder};
use crate::models::morgue::MorgueEntry;
use crate::models::role::Role;
use crate::models::setting::ApplicationSetting;
use crate::models::training::Training;
use crate::services::access::CurrentUser;
use crate::services::access::training_rights::FORENSIC;
use crate::services::document_search::{extract_text, image_type, needs_ocr};
use crate::services::documents::{
    self, clean_name, document_names, drop_objects, ensure_storage, free_name, indexing,
    name_conflict, same_name, user_names,
};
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
const FOLDER_SETTING: &str = "autopsy_reports_folder_id";
const FOLDER_NAME: &str = "Rapports d'autopsie";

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

fn id_list(ids: impl IntoIterator<Item = i32>) -> String {
    let mut ids: Vec<i32> = ids.into_iter().collect();
    ids.sort_unstable();
    ids.dedup();
    serde_json::to_string(&ids).unwrap_or_else(|_| "[]".to_owned())
}

/// Dossier « Rapports d'autopsie » (à la racine) : celui mémorisé, sinon un
/// dossier de ce nom déjà présent, sinon un nouveau, réservé par défaut aux
/// pôles de légistes et aux rôles qui ont la page Direction. Ceux qui le
/// voient peuvent en modifier le contenu (« les membres peuvent modifier »).
async fn reports_folder(state: &AppState, user: &CurrentUser) -> AppResult<i32> {
    if let Some(id) = ApplicationSetting::get(&state.db, FOLDER_SETTING)
        .await?
        .and_then(|value| value.trim().parse::<i32>().ok())
        && DocumentFolder::find(&state.db, id).await?.is_some()
    {
        return Ok(id);
    }
    let existing = |folders: Vec<DocumentFolder>| {
        folders
            .into_iter()
            .find(|folder| same_name(&folder.name, FOLDER_NAME))
    };
    let folder = match existing(DocumentFolder::children(&state.db, None).await?) {
        Some(folder) => folder,
        None => match DocumentFolder::insert(&state.db, FOLDER_NAME, None, user.id()).await {
            Ok(folder) => folder,
            // Créé au même moment par une autre génération.
            Err(error) if crate::errors::is_unique_violation(&error) => {
                existing(DocumentFolder::children(&state.db, None).await?)
                    .ok_or_else(|| AppError::from(error))?
            }
            Err(error) => return Err(error.into()),
        },
    };
    // Nouveau dossier, ou dossier du même nom repris alors qu'il est ouvert à
    // tous : les rapports ne doivent pas devenir visibles de tout le service.
    let id = if folder_is_open(&folder) {
        restrict_to_autopsy(state, folder).await?
    } else if !folder.members_can_edit {
        // Dossier du même nom déjà réservé : ceux qui le voient le modifient.
        let mut folder = folder;
        folder.members_can_edit = true;
        folder.save(&state.db).await?.id
    } else {
        folder.id
    };
    ApplicationSetting::set(&state.db, FOLDER_SETTING, &id.to_string()).await?;
    Ok(id)
}

fn folder_is_open(folder: &DocumentFolder) -> bool {
    use crate::views::documents::{folder_grade_ids, folder_pole_ids, folder_role_ids};
    folder_grade_ids(folder).is_empty()
        && folder_role_ids(folder).is_empty()
        && folder_pole_ids(folder).is_empty()
}

/// Réserve le dossier aux pôles de légistes et aux rôles qui ont la page
/// Direction (Direction, EM), qui peuvent aussi en modifier le contenu.
async fn restrict_to_autopsy(state: &AppState, mut folder: DocumentFolder) -> AppResult<i32> {
    let poles = Training::general(&state.db)
        .await?
        .into_iter()
        .filter(|training| {
            training
                .permission_list()
                .iter()
                .any(|permission| permission == FORENSIC)
        });
    let roles = Role::all(&state.db)
        .await?
        .into_iter()
        .filter(|role| role.page_list().iter().any(|page| page == "direction"));
    folder.pole_ids = id_list(poles.map(|training| training.id));
    folder.role_ids = id_list(roles.map(|role| role.id));
    folder.members_can_edit = true;
    Ok(folder.save(&state.db).await?.id)
}

/// Range le PDF dans les Documents : nouveau contenu du document précédent
/// s'il existe encore (renommé si le nom attendu est libre), sinon nouveau
/// document dans le dossier des rapports.
async fn store_document(
    state: &AppState,
    user: &CurrentUser,
    previous: Option<i32>,
    wanted: &str,
    data: Vec<u8>,
) -> AppResult<Document> {
    let wanted = clean_name(wanted, 200)?;
    let current = match previous {
        Some(id) => Document::find(&state.db, id).await?,
        None => None,
    };
    let (folder_id, name) = match &current {
        Some(document) => {
            let taken = document_names(&state.db, document.folder_id, Some(document.id)).await?;
            let name = if taken.iter().any(|existing| same_name(existing, &wanted)) {
                document.name.clone()
            } else {
                wanted
            };
            (document.folder_id, name)
        }
        None => {
            let folder_id = reports_folder(state, user).await?;
            let taken = document_names(&state.db, Some(folder_id), None).await?;
            (Some(folder_id), free_name(&wanted, &taken))
        }
    };
    // Texte du PDF pour la recherche des Documents (OCR inutile en principe).
    let (data, extracted, pending) = {
        let name = name.clone();
        tokio::task::spawn_blocking(move || {
            let extracted = extract_text(&name, &data, false);
            let pending = needs_ocr(&name, &data, &extracted.original);
            (data, extracted, pending)
        })
        .await
        .map_err(AppError::internal)?
    };
    let size = i32::try_from(data.len()).unwrap_or(i32::MAX);
    let kind = "application/pdf";
    let key = documents::store(state, data, kind).await?;
    let content = DocumentContent {
        name: &name,
        object_key: &key,
        content_type: kind,
        size,
        search_text: &extracted.text,
        content_text: &extracted.original,
        content_indexed: extracted.indexed,
        ocr_pending: pending,
    };
    let saved = match &current {
        Some(document) => {
            Document::replace_content(&state.db, document.id, &content, user.id()).await
        }
        None => Document::insert(&state.db, folder_id, &content, user.id()).await,
    };
    let saved = match saved {
        Ok(saved) => saved,
        Err(error) => {
            drop_objects(state, std::slice::from_ref(&key)).await;
            return Err(name_conflict(error));
        }
    };
    if let Some(document) = current {
        drop_objects(state, &[document.object_key]).await;
    }
    if saved.ocr_pending {
        indexing::schedule(state, vec![saved.id]);
    }
    Ok(saved)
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
    let document = store_document(state, user, report.document_id, &name, bytes).await?;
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
        assert_eq!(id_list([3, 1, 3]), "[1,3]");
        assert_eq!(id_list([]), "[]");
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

    #[test]
    fn open_folder_has_no_restriction() {
        let mut folder = DocumentFolder {
            id: 1,
            name: FOLDER_NAME.into(),
            parent_id: None,
            created_by_user_id: None,
            grade_ids: "[]".into(),
            role_ids: "[]".into(),
            pole_ids: "[]".into(),
            members_can_edit: false,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        assert!(folder_is_open(&folder));
        folder.role_ids = "[4]".into();
        assert!(!folder_is_open(&folder));
    }
}
