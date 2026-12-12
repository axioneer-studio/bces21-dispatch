//! Corps et paramètres de la page Documents.

use serde::Deserialize;
use serde_json::Value;
use utoipa::{IntoParams, ToSchema};

use crate::errors::{AppError, AppResult, ValidationIssue};
use crate::utils::checks::{Checks, Input};
use crate::utils::patch::Patch;

const MAX_SELECTION: usize = 500;

#[derive(Debug, Deserialize, ToSchema)]
pub struct DocumentFolderCreate {
    pub name: String,
    #[serde(default)]
    pub parent_id: Option<i32>,
}

impl Input for DocumentFolderCreate {
    fn prepare(&mut self, checks: &mut Checks) {
        checks.length(&["name"], &self.name, 1, 120);
    }
}

/// Champs absents : inchangés. `parent_id` à null : à la racine.
#[derive(Debug, Deserialize, ToSchema)]
pub struct DocumentFolderUpdate {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    #[schema(value_type = Option<i32>)]
    pub parent_id: Patch<i32>,
    /// Grades autorisés (100 au plus, ids inconnus ignorés). Les trois listes
    /// vides : ouvert à tous ; sinon, visible avec un des grades, un des rôles
    /// ou un des pôles.
    #[serde(default)]
    pub grade_ids: Option<Vec<i32>>,
    /// Rôles autorisés (100 au plus, ids inconnus ignorés).
    #[serde(default)]
    pub role_ids: Option<Vec<i32>>,
    /// Pôles autorisés : formations générales (100 au plus, ids inconnus ignorés).
    #[serde(default)]
    pub pole_ids: Option<Vec<i32>>,
    /// Ceux qui voient le dossier peuvent en modifier le contenu (ajouter,
    /// renommer, déplacer, supprimer, créer des sous-dossiers). Les
    /// gestionnaires (« Gérer l'hôpital ») le peuvent toujours.
    #[serde(default)]
    pub members_can_edit: Option<bool>,
}

impl Input for DocumentFolderUpdate {
    fn prepare(&mut self, checks: &mut Checks) {
        if let Some(name) = &self.name {
            checks.length(&["name"], name, 1, 120);
        }
        if let Some(ids) = &self.grade_ids {
            checks.max_items(&["grade_ids"], ids, 100);
        }
        if let Some(ids) = &self.role_ids {
            checks.max_items(&["role_ids"], ids, 100);
        }
        if let Some(ids) = &self.pole_ids {
            checks.max_items(&["pole_ids"], ids, 100);
        }
    }
}

/// Champs absents : inchangés. `folder_id` à null : à la racine.
#[derive(Debug, Deserialize, ToSchema)]
pub struct DocumentUpdate {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    #[schema(value_type = Option<i32>)]
    pub folder_id: Patch<i32>,
}

impl Input for DocumentUpdate {
    fn prepare(&mut self, checks: &mut Checks) {
        if let Some(name) = &self.name {
            checks.length(&["name"], name, 1, 200);
        }
    }
}

/// Plusieurs fichiers et dossiers (sélection multiple).
#[derive(Debug, Deserialize, ToSchema)]
pub struct DocumentSelection {
    #[serde(default)]
    pub folder_ids: Vec<i32>,
    #[serde(default)]
    pub document_ids: Vec<i32>,
}

impl Input for DocumentSelection {
    fn prepare(&mut self, checks: &mut Checks) {
        checks.max_items(&["folder_ids"], &self.folder_ids, MAX_SELECTION);
        checks.max_items(&["document_ids"], &self.document_ids, MAX_SELECTION);
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DocumentBulkMove {
    #[serde(default)]
    pub folder_ids: Vec<i32>,
    #[serde(default)]
    pub document_ids: Vec<i32>,
    /// null : à la racine.
    #[serde(default)]
    pub destination_id: Option<i32>,
}

impl Input for DocumentBulkMove {
    fn prepare(&mut self, checks: &mut Checks) {
        checks.max_items(&["folder_ids"], &self.folder_ids, MAX_SELECTION);
        checks.max_items(&["document_ids"], &self.document_ids, MAX_SELECTION);
    }
}

// --- Paramètres de requête ---

/// Recherche (`q`, 200 caractères au plus).
#[derive(Debug, Deserialize, IntoParams)]
pub struct SearchParams {
    #[serde(default)]
    pub q: String,
}

/// Téléchargement : `inline=true` ouvre le fichier dans le navigateur.
#[derive(Debug, Deserialize, IntoParams)]
pub struct DownloadParams {
    pub inline: Option<String>,
}

/// ZIP : `folders` et `files` répétés (`?folders=1&folders=2&files=3`), et
/// `check=true` pour seulement vérifier la sélection.
#[derive(Debug, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ArchiveParams {
    #[param(value_type = Option<Vec<i32>>)]
    pub folders: Vec<i32>,
    #[param(value_type = Option<Vec<i32>>)]
    pub files: Vec<i32>,
    #[param(value_type = Option<bool>)]
    pub check: bool,
}

fn issue(kind: &str, loc: Vec<Value>, message: &str, input: Value) -> ValidationIssue {
    ValidationIssue::new(kind, loc, message, input)
}

/// Booléen d'un paramètre, comme pydantic (`true`, `1`, `yes`, `on`…).
pub fn query_bool(name: &str, value: Option<&str>) -> AppResult<bool> {
    let Some(value) = value else { return Ok(false) };
    match value.to_lowercase().as_str() {
        "true" | "1" | "yes" | "on" | "t" | "y" => Ok(true),
        "false" | "0" | "no" | "off" | "f" | "n" => Ok(false),
        _ => Err(AppError::Validation(vec![issue(
            "bool_parsing",
            vec!["query".into(), name.into()],
            "Input should be a valid boolean, unable to interpret input",
            value.into(),
        )])),
    }
}

pub fn check_search(params: &SearchParams) -> AppResult<()> {
    if params.q.chars().count() > 200 {
        return Err(AppError::Validation(vec![issue(
            "string_too_long",
            vec!["query".into(), "q".into()],
            "String should have at most 200 characters",
            params.q.clone().into(),
        )]));
    }
    Ok(())
}

impl ArchiveParams {
    pub fn parse(raw: Option<&str>) -> AppResult<Self> {
        let mut folders: Vec<String> = Vec::new();
        let mut files: Vec<String> = Vec::new();
        let mut check = None;
        for (key, value) in url::form_urlencoded::parse(raw.unwrap_or("").as_bytes()) {
            match key.as_ref() {
                "folders" => folders.push(value.into_owned()),
                "files" => files.push(value.into_owned()),
                "check" => check = Some(value.into_owned()),
                _ => {}
            }
        }
        let mut issues = Vec::new();
        let mut ints = |name: &str, values: &[String]| -> Vec<i32> {
            let mut out = Vec::new();
            for (index, value) in values.iter().enumerate() {
                match value.trim().parse::<i32>() {
                    Ok(number) => out.push(number),
                    Err(_) => issues.push(issue(
                        "int_parsing",
                        vec!["query".into(), name.into(), index.into()],
                        "Input should be a valid integer, unable to parse string as an integer",
                        value.clone().into(),
                    )),
                }
            }
            if values.len() > MAX_SELECTION {
                issues.push(issue(
                    "too_long",
                    vec!["query".into(), name.into()],
                    &format!(
                        "List should have at most {MAX_SELECTION} items after validation, not {}",
                        values.len()
                    ),
                    Value::from(values.to_vec()),
                ));
            }
            out
        };
        let folders = ints("folders", &folders);
        let files = ints("files", &files);
        let check = match query_bool("check", check.as_deref()) {
            Ok(check) => check,
            Err(AppError::Validation(found)) => {
                issues.extend(found);
                false
            }
            Err(other) => return Err(other),
        };
        if issues.is_empty() {
            Ok(Self {
                folders,
                files,
                check,
            })
        } else {
            Err(AppError::Validation(issues))
        }
    }
}

/// `folder_id` du formulaire d'envoi : vide ou absent, la racine.
pub fn form_folder_id(texts: &[(String, String)]) -> AppResult<Option<i32>> {
    let Some((_, value)) = texts.iter().find(|(name, _)| name == "folder_id") else {
        return Ok(None);
    };
    if value.is_empty() {
        return Ok(None);
    }
    value.trim().parse::<i32>().map(Some).map_err(|_| {
        AppError::Validation(vec![issue(
            "int_parsing",
            vec!["body".into(), "folder_id".into()],
            "Input should be a valid integer, unable to parse string as an integer",
            value.clone().into(),
        )])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_parameters_repeat() {
        let params = ArchiveParams::parse(Some("folders=1&folders=2&files=3&check=true")).unwrap();
        assert_eq!(
            (params.folders, params.files, params.check),
            (vec![1, 2], vec![3], true)
        );
        let error = ArchiveParams::parse(Some("folders=x&check=peut-être")).unwrap_err();
        let AppError::Validation(issues) = error else {
            panic!("erreur de validation attendue")
        };
        assert_eq!(issues.len(), 2);
        assert_eq!(
            issues[0].loc,
            vec![Value::from("query"), Value::from("folders"), Value::from(0)]
        );
    }

    #[test]
    fn form_folder_ids_accept_empty_values() {
        assert_eq!(form_folder_id(&[]).unwrap(), None);
        assert_eq!(
            form_folder_id(&[("folder_id".into(), String::new())]).unwrap(),
            None
        );
        assert_eq!(
            form_folder_id(&[("folder_id".into(), "7".into())]).unwrap(),
            Some(7)
        );
        assert!(form_folder_id(&[("folder_id".into(), "x".into())]).is_err());
        assert!(query_bool("inline", Some("YES")).unwrap());
    }
}
