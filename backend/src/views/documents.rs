//! Vues de la page Documents.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::Serialize;
use utoipa::ToSchema;

use crate::models::document::{Document, DocumentFolder};
use crate::models::grade::Grade;
use crate::services::document_search::extension_of;
use crate::utils::time;

/// Ouverts dans le navigateur (onglet) : formats sans script. Le reste (HTML,
/// SVG…) est toujours téléchargé.
const PREVIEWABLE: [&str; 12] = [
    "application/pdf",
    "image/png",
    "image/jpeg",
    "image/gif",
    "image/webp",
    "text/plain",
    "text/csv",
    "audio/mpeg",
    "audio/ogg",
    "audio/wav",
    "video/mp4",
    "video/webm",
];

pub fn previewable(content_type: &str) -> bool {
    PREVIEWABLE.contains(&content_type)
}

/// Grades autorisés d'un dossier (liste JSON d'entiers).
pub fn folder_grade_ids(folder: &DocumentFolder) -> Vec<i32> {
    match serde_json::from_str::<serde_json::Value>(if folder.grade_ids.is_empty() {
        "[]"
    } else {
        &folder.grade_ids
    }) {
        Ok(serde_json::Value::Array(items)) => items
            .iter()
            .filter(|item| item.is_i64() || item.is_u64())
            .filter_map(|item| item.as_i64().and_then(|v| i32::try_from(v).ok()))
            .collect(),
        _ => Vec::new(),
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct DocumentFolderOut {
    pub id: i32,
    pub name: String,
    pub parent_id: Option<i32>,
    /// Grades autorisés ; vide : ouvert à tous (sous-dossiers et fichiers compris).
    pub grade_ids: Vec<i32>,
    pub created_by: Option<String>,
    #[serde(serialize_with = "time::utc")]
    pub created_at: DateTime<Utc>,
    #[serde(serialize_with = "time::utc")]
    pub updated_at: DateTime<Utc>,
}

impl DocumentFolderOut {
    pub fn new(folder: &DocumentFolder, names: &HashMap<i32, String>) -> Self {
        Self {
            id: folder.id,
            name: folder.name.clone(),
            parent_id: folder.parent_id,
            grade_ids: folder_grade_ids(folder),
            created_by: folder
                .created_by_user_id
                .and_then(|id| names.get(&id).cloned()),
            created_at: folder.created_at,
            updated_at: folder.updated_at,
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct DocumentOut {
    pub id: i32,
    pub folder_id: Option<i32>,
    pub name: String,
    pub extension: String,
    pub content_type: String,
    pub size: i32,
    /// Contenu lu pour la recherche (PDF, Word…) ; sinon, nom seul.
    pub content_indexed: bool,
    /// Image ou PDF scanné en attente de lecture par OCR.
    pub ocr_pending: bool,
    /// Ouvrable dans le navigateur (PDF, image, texte…) ; sinon, téléchargé.
    pub previewable: bool,
    pub created_by: Option<String>,
    pub updated_by: Option<String>,
    #[serde(serialize_with = "time::utc")]
    pub created_at: DateTime<Utc>,
    #[serde(serialize_with = "time::utc")]
    pub updated_at: DateTime<Utc>,
}

impl DocumentOut {
    pub fn new(document: &Document, names: &HashMap<i32, String>) -> Self {
        Self {
            id: document.id,
            folder_id: document.folder_id,
            name: document.name.clone(),
            extension: extension_of(&document.name),
            content_type: document.content_type.clone(),
            size: document.size,
            content_indexed: document.content_indexed,
            ocr_pending: document.ocr_pending,
            previewable: previewable(&document.content_type),
            created_by: document
                .created_by_user_id
                .and_then(|id| names.get(&id).cloned()),
            updated_by: document
                .updated_by_user_id
                .and_then(|id| names.get(&id).cloned()),
            created_at: document.created_at,
            updated_at: document.updated_at,
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct DocumentGradeOut {
    pub id: i32,
    pub name: String,
    pub color: String,
}

impl From<&Grade> for DocumentGradeOut {
    fn from(grade: &Grade) -> Self {
        Self {
            id: grade.id,
            name: grade.name.clone(),
            color: grade.color.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct DocumentsPageOut {
    pub folders: Vec<DocumentFolderOut>,
    pub documents: Vec<DocumentOut>,
    /// Super-admins et « Gérer l'hôpital » (Direction comprise) : ajouter,
    /// renommer, déplacer, remplacer, supprimer.
    pub can_manage: bool,
    pub max_upload_bytes: u64,
    /// Grades proposés pour l'accès aux dossiers (gestionnaires seulement).
    pub grades: Vec<DocumentGradeOut>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct DocumentSearchResult {
    /// `document` ou `folder`.
    pub kind: &'static str,
    pub id: i32,
    pub name: String,
    /// Dossiers parents, de la racine au dossier qui le contient.
    pub path: Vec<String>,
    pub folder_id: Option<i32>,
    pub snippet: Option<String>,
    pub score: f64,
    /// Mots trouvés (normalisés), fautes de frappe corrigées : à surligner.
    pub matched: Vec<String>,
    pub document: Option<DocumentOut>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct DocumentSearchOut {
    pub query: String,
    pub results: Vec<DocumentSearchResult>,
    pub total: usize,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct DocumentBulkMoveOut {
    pub folders: Vec<DocumentFolderOut>,
    pub documents: Vec<DocumentOut>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grade_ids_keep_integers_only() {
        let mut folder = DocumentFolder {
            id: 1,
            name: "A".into(),
            parent_id: None,
            created_by_user_id: None,
            grade_ids: r#"[3, "4", 5.0, 7]"#.into(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        assert_eq!(folder_grade_ids(&folder), vec![3, 7]);
        folder.grade_ids = "pas du json".into();
        assert!(folder_grade_ids(&folder).is_empty());
    }
}
