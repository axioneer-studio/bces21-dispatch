//! Page Documents : dossiers et fichiers de tout format, stockés sur le S3.
//!
//! - Lecture (lister, ouvrir, télécharger, rechercher) : tout compte qui a la
//!   page, hors dossiers réservés à d'autres grades, rôles ou pôles.
//! - Modification (ajouter, renommer, déplacer, remplacer, supprimer) : les
//!   super-admins et les rôles « Gérer l'hôpital », Direction comprise ; et,
//!   dans un dossier dont « les membres peuvent modifier » est coché (ou un de
//!   ses parents), ceux qui le voient. L'accès des dossiers et la racine
//!   restent aux premiers.
//!
//! Les fichiers sont dans le dossier privé `documents/` du bucket, sous un nom
//! unique : le serveur les relit pour les servir, jamais d'adresse S3 publique.
//! Supprimer un dossier supprime tout ce qu'il contient (base puis S3).

pub mod archive;
pub mod files;
pub mod folders;
pub mod indexing;
pub mod reading;
pub mod selection;

use std::collections::{HashMap, HashSet};

use sqlx::PgPool;

use crate::errors::{AppError, AppResult};
use crate::models::document::{Document, DocumentFolder};
use crate::models::user::User;
use crate::services::access::CurrentUser;
use crate::services::access::hospital::{linked_employee, user_can_manage_hospital};
use crate::services::access::training_rights::user_pole_ids;
use crate::services::document_search::{extension_of, image_type};
use crate::state::AppState;
use crate::utils::fields::casefold;
use crate::views::documents::{folder_grade_ids, folder_pole_ids, folder_role_ids};

pub const MAX_UPLOAD_BYTES: usize = 50 * 1024 * 1024;
pub const MAX_FILES_PER_UPLOAD: usize = 20;
pub const MAX_SEARCH_RESULTS: usize = 60;
const OBJECT_PREFIX: &str = "documents/";
const MANAGE_DENIED: &str =
    "Seuls les super-admins et les rôles « Gérer l’hôpital » peuvent faire cette modification.";
const EDIT_DENIED: &str = "Vous ne pouvez pas modifier ce dossier : demandez à un gestionnaire \
     (« Gérer l’hôpital ») d’autoriser ses membres à le modifier.";
const HIDDEN_INSIDE: &str = "Ce dossier contient des sous-dossiers que vous ne voyez pas : \
     seul un gestionnaire peut le renommer, le déplacer ou le supprimer.";
const NAME_TAKEN_MEANWHILE: &str =
    "Un élément du même nom vient d'être ajouté ici : rechargez la page.";

// --- Droits ---

pub async fn can_manage(db: &PgPool, user: &CurrentUser) -> AppResult<bool> {
    Ok(user_can_manage_hospital(db, user).await?)
}

/// Ce qui ouvre un dossier restreint : le grade, les rôles et les pôles du compte.
#[derive(Clone, Debug, Default)]
pub struct Membership {
    pub grade_id: Option<i32>,
    pub role_ids: HashSet<i32>,
    pub pole_ids: HashSet<i32>,
}

impl Membership {
    /// Dossier sans restriction, ou dont un grade, un rôle ou un pôle est le sien.
    pub fn opens(&self, folder: &DocumentFolder) -> bool {
        let grades = folder_grade_ids(folder);
        let roles = folder_role_ids(folder);
        let poles = folder_pole_ids(folder);
        (grades.is_empty() && roles.is_empty() && poles.is_empty())
            || self.grade_id.is_some_and(|grade| grades.contains(&grade))
            || roles.iter().any(|id| self.role_ids.contains(id))
            || poles.iter().any(|id| self.pole_ids.contains(id))
    }
}

async fn membership(
    db: &PgPool,
    user: &CurrentUser,
    folders: &[DocumentFolder],
) -> AppResult<Membership> {
    Ok(Membership {
        grade_id: linked_employee(db, user)
            .await?
            .and_then(|employee| employee.grade_id),
        role_ids: user.roles.iter().map(|role| role.id).collect(),
        // Les pôles coûtent plusieurs requêtes : seulement s'ils servent.
        pole_ids: if folders
            .iter()
            .any(|folder| !folder_pole_ids(folder).is_empty())
        {
            user_pole_ids(db, user).await?
        } else {
            HashSet::new()
        },
    })
}

/// Dossiers que ce compte ne voit pas : réservés à d'autres grades, rôles ou
/// pôles, eux ou un de leurs parents. Les gestionnaires (et super-admins)
/// voient tout.
pub async fn hidden_folder_ids(
    db: &PgPool,
    user: &CurrentUser,
    folders: &[DocumentFolder],
) -> AppResult<HashSet<i32>> {
    if can_manage(db, user).await? {
        return Ok(HashSet::new());
    }
    Ok(hidden_for(folders, &membership(db, user, folders).await?))
}

fn hidden_for(folders: &[DocumentFolder], membership: &Membership) -> HashSet<i32> {
    by_ancestry(folders, |folder| !membership.opens(folder))
}

/// Dossiers pour lesquels `test` est vrai pour eux ou un de leurs parents.
fn by_ancestry(folders: &[DocumentFolder], test: impl Fn(&DocumentFolder) -> bool) -> HashSet<i32> {
    let by_id: HashMap<i32, &DocumentFolder> =
        folders.iter().map(|folder| (folder.id, folder)).collect();
    let mut known: HashMap<i32, bool> = HashMap::new();
    for folder in folders {
        // Remonte jusqu'à un dossier qui répond oui, une réponse connue ou la racine.
        let mut chain = Vec::new();
        let mut current = Some(folder.id);
        let mut result = false;
        while let Some(id) = current {
            if let Some(answer) = known.get(&id) {
                result = *answer;
                break;
            }
            if chain.contains(&id) {
                break;
            }
            chain.push(id);
            let item = by_id[&id];
            if test(item) {
                result = true;
                break;
            }
            current = item.parent_id.filter(|parent| by_id.contains_key(parent));
        }
        for id in chain {
            known.insert(id, result);
        }
    }
    known
        .into_iter()
        .filter(|(_, answer)| *answer)
        .map(|(id, _)| id)
        .collect()
}

/// Ce que le compte peut modifier sur la page Documents.
///
/// - Gestionnaires (super-admins, « Gérer l'hôpital ») : tout.
/// - Les autres : le contenu des dossiers qu'ils voient et dont eux-mêmes ou
///   un parent ont « les membres peuvent modifier » coché (ajouter, renommer,
///   déplacer, remplacer, supprimer, créer des sous-dossiers). L'accès d'un
///   dossier reste aux gestionnaires, comme la racine.
#[derive(Clone, Debug, Default)]
pub struct Rights {
    pub manager: bool,
    hidden: HashSet<i32>,
    editable: HashSet<i32>,
}

impl Rights {
    pub async fn load(
        db: &PgPool,
        user: &CurrentUser,
        folders: &[DocumentFolder],
    ) -> AppResult<Self> {
        if can_manage(db, user).await? {
            return Ok(Self {
                manager: true,
                ..Self::default()
            });
        }
        Ok(Self::member(folders, &membership(db, user, folders).await?))
    }

    fn member(folders: &[DocumentFolder], membership: &Membership) -> Self {
        let hidden = hidden_for(folders, membership);
        let editable = by_ancestry(folders, |folder| folder.members_can_edit)
            .into_iter()
            .filter(|id| !hidden.contains(id))
            .collect();
        Self {
            manager: false,
            hidden,
            editable,
        }
    }

    pub fn hidden(&self) -> &HashSet<i32> {
        &self.hidden
    }

    /// Dossiers dont ce compte (non gestionnaire) peut modifier le contenu.
    pub fn editable_ids(&self) -> Vec<i32> {
        let mut ids: Vec<i32> = self.editable.iter().copied().collect();
        ids.sort_unstable();
        ids
    }

    /// Ajouter, renommer, supprimer… dans ce dossier (`None` : la racine).
    pub fn can_edit_in(&self, folder_id: Option<i32>) -> bool {
        self.manager || folder_id.is_some_and(|id| self.editable.contains(&id))
    }

    pub fn require_edit_in(&self, folder_id: Option<i32>) -> AppResult<()> {
        if self.can_edit_in(folder_id) {
            Ok(())
        } else {
            Err(AppError::forbidden(EDIT_DENIED))
        }
    }

    pub fn require_manage(&self) -> AppResult<()> {
        if self.manager {
            Ok(())
        } else {
            Err(AppError::forbidden(MANAGE_DENIED))
        }
    }

    /// Renommer, déplacer ou supprimer ce dossier : modifiable là où il est, et
    /// rien dedans que ce compte ne voit pas (supprimé ou déplacé avec lui).
    pub fn require_edit_folder(
        &self,
        folders: &[DocumentFolder],
        folder: &DocumentFolder,
    ) -> AppResult<()> {
        if self.manager {
            return Ok(());
        }
        self.require_edit_in(folder.parent_id)?;
        if descendant_ids(folders, folder.id)
            .iter()
            .any(|id| self.hidden.contains(id))
        {
            return Err(AppError::forbidden(HIDDEN_INSIDE));
        }
        Ok(())
    }
}

/// Droits d'un compte, avec tous les dossiers (relus).
pub async fn rights(db: &PgPool, user: &CurrentUser) -> AppResult<(Rights, Vec<DocumentFolder>)> {
    let folders = DocumentFolder::all(db).await?;
    Ok((Rights::load(db, user, &folders).await?, folders))
}

pub fn not_found_if_hidden(
    hidden: &HashSet<i32>,
    folder_id: Option<i32>,
    what: &str,
) -> AppResult<()> {
    match folder_id {
        Some(id) if hidden.contains(&id) => {
            Err(AppError::not_found(format!("{what} introuvable.")))
        }
        _ => Ok(()),
    }
}

// --- Outils ---

pub fn ensure_storage(state: &AppState) -> AppResult<()> {
    if state.storage.configured() {
        Ok(())
    } else {
        Err(AppError::service_unavailable(
            "Stockage des documents (S3) non configuré.",
        ))
    }
}

/// Nom nettoyé (espaces réduits) : ni vide, ni `/` ou `\`, ni trop long.
pub fn clean_name(raw: &str, max_length: usize) -> AppResult<String> {
    let name = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() || name == "." || name == ".." {
        return Err(AppError::unprocessable("Le nom est vide."));
    }
    if name.chars().any(|c| c < '\u{20}' || c == '/' || c == '\\') {
        return Err(AppError::unprocessable(
            "Le nom ne peut pas contenir / ni \\.",
        ));
    }
    if name.chars().count() > max_length {
        return Err(AppError::unprocessable(format!(
            "Nom trop long : {max_length} caractères au plus."
        )));
    }
    Ok(name)
}

/// Type du fichier : d'après son nom, son vrai format pour une image (une
/// photo JPEG nommée « .png » ou sans extension), sinon celui déclaré.
pub fn content_type(name: &str, declared: Option<&str>, data: &[u8]) -> String {
    let mut guessed = mime_guess::from_path(name).first_raw().map(str::to_owned);
    if let Some(sniffed) = image_type(data)
        && guessed.as_deref().is_none_or(|g| g.starts_with("image/"))
    {
        guessed = Some(sniffed.to_owned());
    }
    let declared = declared
        .unwrap_or("")
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_owned();
    let value = guessed.unwrap_or(if declared.is_empty() {
        "application/octet-stream".to_owned()
    } else {
        declared
    });
    value.chars().take(120).collect()
}

/// Renommer « ticket.jpg » en « Ticket » garde l'extension : « Ticket.jpg ».
pub fn keep_extension(new_name: &str, old_name: &str) -> String {
    let old = extension_of(old_name);
    if !old.is_empty() && extension_of(new_name).is_empty() {
        format!("{new_name}.{old}")
    } else {
        new_name.to_owned()
    }
}

pub fn same_name(a: &str, b: &str) -> bool {
    casefold(a) == casefold(b)
}

/// « rapport.pdf » déjà pris : « rapport (2).pdf », « rapport (3).pdf »…
pub fn free_name(name: &str, taken: &[String]) -> String {
    let lowered: HashSet<String> = taken.iter().map(|existing| casefold(existing)).collect();
    if !lowered.contains(&casefold(name)) {
        return name.to_owned();
    }
    let mut ext = extension_of(name);
    let mut stem = if ext.is_empty() {
        name.to_owned()
    } else {
        name[..name.len() - ext.len() - 1].to_owned()
    };
    if stem.is_empty() {
        // « .env » : pas d'extension, c'est le nom.
        stem = name.to_owned();
        ext.clear();
    }
    let suffix = if ext.is_empty() {
        String::new()
    } else {
        format!(".{ext}")
    };
    let mut counter = 2;
    while lowered.contains(&casefold(&format!("{stem} ({counter}){suffix}"))) {
        counter += 1;
    }
    format!("{stem} ({counter}){suffix}")
}

/// Le dossier, ou 404 ; `None` : la racine.
pub async fn folder(
    db: impl sqlx::PgExecutor<'_>,
    folder_id: Option<i32>,
) -> AppResult<Option<DocumentFolder>> {
    let Some(id) = folder_id else { return Ok(None) };
    DocumentFolder::find(db, id)
        .await?
        .map(Some)
        .ok_or_else(|| AppError::not_found("Dossier introuvable."))
}

/// Dossier existant (404 sinon).
pub async fn existing_folder(
    db: impl sqlx::PgExecutor<'_>,
    folder_id: i32,
) -> AppResult<DocumentFolder> {
    DocumentFolder::find(db, folder_id)
        .await?
        .ok_or_else(|| AppError::not_found("Dossier introuvable."))
}

pub async fn document(db: impl sqlx::PgExecutor<'_>, document_id: i32) -> AppResult<Document> {
    Document::find(db, document_id)
        .await?
        .ok_or_else(|| AppError::not_found("Document introuvable."))
}

/// Noms des fichiers d'un dossier (sauf `exclude`).
pub async fn document_names(
    db: impl sqlx::PgExecutor<'_>,
    folder_id: Option<i32>,
    exclude: Option<i32>,
) -> AppResult<Vec<String>> {
    Ok(Document::names_in(db, folder_id)
        .await?
        .into_iter()
        .filter(|(id, _)| Some(*id) != exclude)
        .map(|(_, name)| name)
        .collect())
}

pub async fn user_names(
    db: &PgPool,
    ids: impl IntoIterator<Item = Option<i32>>,
) -> AppResult<HashMap<i32, String>> {
    let wanted: Vec<i32> = ids
        .into_iter()
        .flatten()
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    if wanted.is_empty() {
        return Ok(HashMap::new());
    }
    Ok(User::display_names(db, &wanted).await?)
}

/// Le dossier et tous ses sous-dossiers.
pub fn descendant_ids(folders: &[DocumentFolder], root: i32) -> HashSet<i32> {
    let mut children: HashMap<Option<i32>, Vec<i32>> = HashMap::new();
    for folder in folders {
        children
            .entry(folder.parent_id)
            .or_default()
            .push(folder.id);
    }
    let mut found = HashSet::new();
    let mut stack = vec![root];
    while let Some(current) = stack.pop() {
        if found.insert(current) {
            stack.extend(children.get(&Some(current)).into_iter().flatten());
        }
    }
    found
}

/// Les dossiers du plus profond au moins profond : aucune clé étrangère ne bloque.
pub fn deepest_first(folders: &[DocumentFolder], ids: &HashSet<i32>) -> Vec<i32> {
    let by_id: HashMap<i32, &DocumentFolder> =
        folders.iter().map(|folder| (folder.id, folder)).collect();
    let mut ordered: Vec<(usize, i32)> = ids
        .iter()
        .map(|&id| {
            let (mut level, mut current) = (0, by_id.get(&id).and_then(|f| f.parent_id));
            while let Some(parent) = current.filter(|p| by_id.contains_key(p)) {
                if level >= 1000 {
                    break;
                }
                level += 1;
                current = by_id[&parent].parent_id;
            }
            (level, id)
        })
        .collect();
    ordered.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    ordered.into_iter().map(|(_, id)| id).collect()
}

/// Supprime ces fichiers puis ces dossiers (sans valider) ; renvoie les clés
/// S3 à effacer après validation.
pub async fn delete_tree(
    db: &mut sqlx::PgConnection,
    folders: &[DocumentFolder],
    ids: &HashSet<i32>,
    documents: &[Document],
) -> AppResult<Vec<String>> {
    let document_ids: Vec<i32> = documents.iter().map(|d| d.id).collect();
    Document::delete_many(&mut *db, &document_ids).await?;
    DocumentFolder::delete_in_order(db, &deepest_first(folders, ids)).await?;
    Ok(documents.iter().map(|d| d.object_key.clone()).collect())
}

/// Envoie le fichier sous un nom unique.
pub async fn store(state: &AppState, data: Vec<u8>, content_type: &str) -> AppResult<String> {
    let key = format!("{OBJECT_PREFIX}{}", uuid::Uuid::new_v4().simple());
    state
        .storage
        .put_bytes(&key, data, content_type)
        .await
        .map_err(|error| AppError::bad_gateway(error.0))?;
    Ok(key)
}

/// Suppression sur le S3 sans faire échouer l'action : un objet orphelin est
/// sans effet, l'erreur est journalisée.
pub async fn drop_objects(state: &AppState, keys: &[String]) {
    for key in keys {
        if state.storage.delete_key(key).await.is_err() {
            tracing::warn!(key, "document non supprimé du S3");
        }
    }
}

/// Un nom déjà pris entre le contrôle et l'écriture (deux personnes en même
/// temps) est refusé par la base : 409, pas 500.
pub fn name_conflict(error: sqlx::Error) -> AppError {
    if crate::errors::is_unique_violation(&error) {
        AppError::conflict(NAME_TAKEN_MEANWHILE)
    } else {
        error.into()
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;

    fn folder(id: i32, parent_id: Option<i32>, grades: &str) -> DocumentFolder {
        restricted(id, parent_id, grades, "[]", "[]")
    }

    fn restricted(
        id: i32,
        parent_id: Option<i32>,
        grades: &str,
        roles: &str,
        poles: &str,
    ) -> DocumentFolder {
        DocumentFolder {
            id,
            name: format!("F{id}"),
            parent_id,
            created_by_user_id: None,
            grade_ids: grades.into(),
            role_ids: roles.into(),
            pole_ids: poles.into(),
            members_can_edit: false,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    fn member(grade_id: Option<i32>, roles: &[i32], poles: &[i32]) -> Membership {
        Membership {
            grade_id,
            role_ids: roles.iter().copied().collect(),
            pole_ids: poles.iter().copied().collect(),
        }
    }

    #[test]
    fn names_are_cleaned_and_deduplicated() {
        assert_eq!(clean_name("  Plan   blanc ", 120).unwrap(), "Plan blanc");
        assert!(clean_name(" .. ", 120).is_err());
        assert_eq!(
            clean_name("a/b", 120).unwrap_err().detail(),
            Some("Le nom ne peut pas contenir / ni \\.")
        );
        assert_eq!(
            clean_name("abcd", 3).unwrap_err().detail(),
            Some("Nom trop long : 3 caractères au plus.")
        );
        let taken = vec!["Rapport.pdf".to_owned(), "rapport (2).PDF".to_owned()];
        assert_eq!(free_name("rapport.pdf", &taken), "rapport (3).pdf");
        assert_eq!(free_name("autre.pdf", &taken), "autre.pdf");
        assert_eq!(free_name(".env", &[".ENV".to_owned()]), ".env (2)");
        assert_eq!(keep_extension("Ticket", "ticket.jpg"), "Ticket.jpg");
        assert_eq!(keep_extension("Ticket.png", "ticket.jpg"), "Ticket.png");
    }

    #[test]
    fn content_types_prefer_real_image_formats() {
        assert_eq!(
            content_type("photo.png", Some("image/png"), b"\xff\xd8\xff\xe0"),
            "image/jpeg"
        );
        assert_eq!(
            content_type("Ticket", None, b"\x89PNG\r\n\x1a\n"),
            "image/png"
        );
        assert_eq!(
            content_type("rapport.pdf", Some("text/plain"), b"%PDF-"),
            "application/pdf"
        );
        assert_eq!(
            content_type("inconnu", Some("application/x-truc; charset=x"), b""),
            "application/x-truc"
        );
        assert_eq!(
            content_type("inconnu", None, b""),
            "application/octet-stream"
        );
    }

    #[test]
    fn hidden_folders_follow_their_parents() {
        let folders = vec![
            folder(1, None, "[2]"),
            folder(2, Some(1), "[]"),
            folder(3, None, "[]"),
            folder(4, Some(3), "[5]"),
        ];
        assert_eq!(
            hidden_for(&folders, &member(Some(5), &[], &[])),
            HashSet::from([1, 2])
        );
        assert_eq!(
            hidden_for(&folders, &member(Some(2), &[], &[])),
            HashSet::from([4])
        );
        assert_eq!(
            hidden_for(&folders, &Membership::default()),
            HashSet::from([1, 2, 4])
        );
    }

    #[test]
    fn grades_roles_or_poles_open_folders() {
        let folders = vec![
            // Grade 1, rôle 10 ou pôle 100.
            restricted(1, None, "[1]", "[10]", "[100]"),
            // Rôle 20 seul, et son sous-dossier sans restriction propre.
            restricted(2, None, "[]", "[20]", "[]"),
            restricted(3, Some(2), "[]", "[]", "[]"),
            // Pôle 200 seul.
            restricted(4, None, "[]", "[]", "[200]"),
            folder(5, None, "[]"),
        ];
        assert_eq!(
            hidden_for(&folders, &member(None, &[10], &[])),
            HashSet::from([2, 3, 4])
        );
        assert_eq!(
            hidden_for(&folders, &member(None, &[20], &[])),
            HashSet::from([1, 4])
        );
        assert_eq!(
            hidden_for(&folders, &member(None, &[], &[200, 100])),
            HashSet::from([2, 3])
        );
        assert_eq!(
            hidden_for(&folders, &member(Some(1), &[20], &[200])),
            HashSet::new()
        );
        // Aucun accès : seul le dossier ouvert reste visible.
        assert_eq!(
            hidden_for(&folders, &member(Some(9), &[99], &[999])),
            HashSet::from([1, 2, 3, 4])
        );
    }

    #[test]
    fn members_edit_inside_folders_that_allow_it() {
        let mut team = restricted(1, None, "[]", "[]", "[100]");
        team.members_can_edit = true;
        let folders = vec![
            team,
            // Sous-dossier ouvert : hérite ; sous-dossier d'un autre pôle : caché.
            folder(2, Some(1), "[]"),
            restricted(3, Some(1), "[]", "[]", "[200]"),
            // Dossier du pôle sans la case ; dossier ouvert à tous : lecture seule.
            restricted(4, None, "[]", "[]", "[100]"),
            folder(5, None, "[]"),
        ];
        let rights = Rights::member(&folders, &member(None, &[], &[100]));
        assert_eq!(rights.editable_ids(), vec![1, 2]);
        assert!(rights.can_edit_in(Some(1)) && rights.can_edit_in(Some(2)));
        assert!(!rights.can_edit_in(Some(3)) && !rights.can_edit_in(Some(4)));
        assert!(!rights.can_edit_in(Some(5)));
        assert!(
            !rights.can_edit_in(None),
            "la racine reste aux gestionnaires"
        );
        // Le dossier du pôle lui-même : son parent (la racine) n'est pas modifiable.
        assert!(rights.require_edit_folder(&folders, &folders[0]).is_err());
        assert!(rights.require_edit_folder(&folders, &folders[1]).is_ok());

        // Un autre compte ne voit ni ne modifie rien dans le dossier du pôle.
        let outsider = Rights::member(&folders, &member(None, &[], &[200]));
        assert!(outsider.editable_ids().is_empty());

        // Un sous-dossier caché à ce compte bloque le dossier qui le contient.
        let mut folders = folders;
        folders.push(folder(6, Some(1), "[]"));
        folders.push(restricted(7, Some(6), "[]", "[]", "[200]"));
        let rights = Rights::member(&folders, &member(None, &[], &[100]));
        assert!(rights.can_edit_in(Some(6)));
        assert_eq!(
            rights
                .require_edit_folder(&folders, &folders[5])
                .unwrap_err()
                .detail(),
            Some(HIDDEN_INSIDE)
        );

        // Dossier ouvert à tous avec « tout le monde peut modifier ».
        let mut shared = folder(8, None, "[]");
        shared.members_can_edit = true;
        let rights = Rights::member(&[shared], &Membership::default());
        assert!(rights.can_edit_in(Some(8)));

        let manager = Rights {
            manager: true,
            ..Rights::default()
        };
        assert!(manager.can_edit_in(None));
    }

    #[test]
    fn trees_are_walked_and_deleted_deepest_first() {
        let folders = vec![
            folder(1, None, "[]"),
            folder(2, Some(1), "[]"),
            folder(3, Some(2), "[]"),
            folder(4, None, "[]"),
        ];
        let ids = descendant_ids(&folders, 1);
        assert_eq!(ids, HashSet::from([1, 2, 3]));
        assert_eq!(deepest_first(&folders, &ids), vec![3, 2, 1]);
    }
}
