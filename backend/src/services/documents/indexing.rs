//! OCR en arrière-plan des images et des PDF scannés : après un envoi pour les
//! fichiers envoyés, au démarrage pour tous ceux restés en attente.

use tokio::sync::Mutex;

use super::content_type;
use crate::models::document::Document;
use crate::services::document_search::{extract_text, needs_ocr, ocr};
use crate::state::AppState;

/// Un OCR à la fois : Tesseract occupe déjà un cœur.
static OCR_LOCK: Mutex<()> = Mutex::const_new(());

/// Après l'envoi : OCR des fichiers en attente, sans faire attendre.
pub fn schedule(state: &AppState, document_ids: Vec<i32>) {
    if document_ids.is_empty() {
        return;
    }
    let state = state.clone();
    tokio::spawn(async move {
        index_pending(&state, Some(document_ids)).await;
    });
}

/// Tâche de fond : une erreur est journalisée, jamais remontée. Renvoie le
/// nombre de fichiers lus.
pub async fn index_pending(state: &AppState, document_ids: Option<Vec<i32>>) -> usize {
    let _guard = OCR_LOCK.lock().await;
    match run(state, document_ids.as_deref()).await {
        Ok(count) => count,
        Err(error) => {
            tracing::error!(%error, "OCR des documents interrompu");
            0
        }
    }
}

/// Lit par OCR les fichiers en attente (`ocr_pending`). Chaque fichier n'est
/// lu qu'une fois. Sans Tesseract ni S3, rien n'est fait : ils restent en
/// attente pour le prochain démarrage.
async fn run(state: &AppState, document_ids: Option<&[i32]>) -> anyhow::Result<usize> {
    if !state.storage.configured() || !tokio::task::spawn_blocking(ocr::available).await? {
        return Ok(0);
    }
    let rows = Document::pending_ocr(&state.db, document_ids).await?;
    let mut indexed = 0;
    for row in &rows {
        if state.shutdown.is_cancelled() {
            break;
        }
        let data = match state.storage.get_bytes(&row.object_key).await {
            Ok(data) => data,
            Err(_) => {
                tracing::warn!(
                    document = row.id,
                    "document illisible sur le S3 : OCR au prochain démarrage"
                );
                continue;
            }
        };
        let mut kind = None;
        let mut text = None;
        if let Some(data) = data {
            let name = row.name.clone();
            let declared = row.content_type.clone();
            let (detected, extracted) = tokio::task::spawn_blocking(move || {
                if !needs_ocr(&name, &data, "") {
                    return (None, None);
                }
                let extracted = extract_text(&name, &data, true);
                (
                    Some(content_type(&name, Some(&declared), &data)),
                    Some(extracted),
                )
            })
            .await?;
            kind = detected;
            if let Some(extracted) = extracted.filter(|e| e.indexed) {
                text = Some((extracted.text, extracted.original));
                indexed += 1;
            }
        }
        Document::finish_ocr(
            &state.db,
            row.id,
            &row.object_key,
            kind.as_deref(),
            text.as_ref().map(|(t, o)| (t.as_str(), o.as_str())),
        )
        .await?;
    }
    if !rows.is_empty() {
        state.realtime.notify_data_changed("/api/documents").await;
    }
    if indexed > 0 {
        tracing::info!(indexed, "OCR : documents indexés");
    }
    Ok(indexed)
}
