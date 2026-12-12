//! Dossiers et fichiers de la page Documents. Les fichiers sont sur le S3
//! (`object_key`) ; leur texte lu pour la recherche est en base.

use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgExecutor};

#[derive(Clone, Debug, FromRow)]
pub struct DocumentFolder {
    pub id: i32,
    pub name: String,
    pub parent_id: Option<i32>,
    pub created_by_user_id: Option<i32>,
    /// Grades autorisés (liste JSON).
    pub grade_ids: String,
    /// Rôles autorisés (liste JSON).
    pub role_ids: String,
    /// Pôles autorisés (formations générales, liste JSON). Les trois listes
    /// vides : ouvert à tous ; sinon, il suffit d'en remplir une.
    pub pole_ids: String,
    /// Ceux qui voient le dossier peuvent en modifier le contenu (sous-dossiers
    /// compris).
    pub members_can_edit: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

const FOLDER_COLUMNS: &str = "id, name, parent_id, created_by_user_id, grade_ids, role_ids, pole_ids, members_can_edit, created_at, updated_at";

/// Fichier, sans son texte indexé (voir `DocumentText`).
#[derive(Clone, Debug, FromRow)]
pub struct Document {
    pub id: i32,
    pub folder_id: Option<i32>,
    pub name: String,
    pub object_key: String,
    pub content_type: String,
    pub size: i32,
    pub content_indexed: bool,
    pub ocr_pending: bool,
    pub created_by_user_id: Option<i32>,
    pub updated_by_user_id: Option<i32>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

const DOCUMENT_COLUMNS: &str = "id, folder_id, name, object_key, content_type, size, content_indexed, ocr_pending, \
     created_by_user_id, updated_by_user_id, created_at, updated_at";

/// Fichier avec son texte, pour la recherche.
#[derive(Clone, Debug, FromRow)]
pub struct DocumentText {
    #[sqlx(flatten)]
    pub document: Document,
    /// Texte normalisé (minuscules, sans accents).
    pub search_text: String,
    /// Texte tel qu'écrit, pour les extraits.
    pub content_text: String,
}

/// Contenu d'un fichier envoyé (ou remplacé).
pub struct DocumentContent<'a> {
    pub name: &'a str,
    pub object_key: &'a str,
    pub content_type: &'a str,
    pub size: i32,
    pub search_text: &'a str,
    pub content_text: &'a str,
    pub content_indexed: bool,
    pub ocr_pending: bool,
}

/// Fichier en attente d'OCR.
#[derive(Clone, Debug, FromRow)]
pub struct PendingOcr {
    pub id: i32,
    pub name: String,
    pub object_key: String,
    pub content_type: String,
}

impl DocumentFolder {
    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {FOLDER_COLUMNS} FROM document_folders ORDER BY id"
        )))
        .fetch_all(db)
        .await
    }

    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {FOLDER_COLUMNS} FROM document_folders WHERE id = $1"
        )))
        .bind(id)
        .fetch_optional(db)
        .await
    }

    /// Noms des dossiers rangés dans `parent_id` (racine : `None`).
    pub async fn children(
        db: impl PgExecutor<'_>,
        parent_id: Option<i32>,
    ) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {FOLDER_COLUMNS} FROM document_folders WHERE parent_id IS NOT DISTINCT FROM $1 ORDER BY id"
        )))
        .bind(parent_id)
        .fetch_all(db)
        .await
    }

    pub async fn insert(
        db: impl PgExecutor<'_>,
        name: &str,
        parent_id: Option<i32>,
        created_by: i32,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "INSERT INTO document_folders (name, parent_id, created_by_user_id, grade_ids, created_at, updated_at) \
             VALUES ($1, $2, $3, '[]', now(), now()) RETURNING {FOLDER_COLUMNS}"
        )))
        .bind(name)
        .bind(parent_id)
        .bind(created_by)
        .fetch_one(db)
        .await
    }

    pub async fn save(&self, db: impl PgExecutor<'_>) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE document_folders SET name = $2, parent_id = $3, grade_ids = $4, role_ids = $5, pole_ids = $6, \
             members_can_edit = $7, updated_at = now() WHERE id = $1 RETURNING {FOLDER_COLUMNS}"
        )))
        .bind(self.id)
        .bind(&self.name)
        .bind(self.parent_id)
        .bind(&self.grade_ids)
        .bind(&self.role_ids)
        .bind(&self.pole_ids)
        .bind(self.members_can_edit)
        .fetch_one(db)
        .await
    }

    /// Range les dossiers dans `parent_id` (ceux qui y sont déjà ne changent pas).
    pub async fn move_to(
        db: impl PgExecutor<'_>,
        ids: &[i32],
        parent_id: Option<i32>,
    ) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE document_folders SET parent_id = $2, updated_at = now() \
             WHERE id = ANY($1) AND parent_id IS DISTINCT FROM $2 RETURNING {FOLDER_COLUMNS}"
        )))
        .bind(ids)
        .bind(parent_id)
        .fetch_all(db)
        .await
    }

    /// Supprime les dossiers, les plus profonds d'abord (donnés dans cet ordre).
    pub async fn delete_in_order(
        db: &mut sqlx::PgConnection,
        ids: &[i32],
    ) -> sqlx::Result<()> {
        for id in ids {
            sqlx::query("DELETE FROM document_folders WHERE id = $1")
                .bind(id)
                .execute(&mut *db)
                .await?;
        }
        Ok(())
    }
}

impl Document {
    /// Tous les fichiers, sans leur texte.
    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {DOCUMENT_COLUMNS} FROM documents ORDER BY id"
        )))
        .fetch_all(db)
        .await
    }

    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {DOCUMENT_COLUMNS} FROM documents WHERE id = $1"
        )))
        .bind(id)
        .fetch_optional(db)
        .await
    }

    pub async fn by_ids(db: impl PgExecutor<'_>, ids: &[i32]) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {DOCUMENT_COLUMNS} FROM documents WHERE id = ANY($1) ORDER BY id"
        )))
        .bind(ids)
        .fetch_all(db)
        .await
    }

    /// Fichiers rangés dans ces dossiers.
    pub async fn in_folders(
        db: impl PgExecutor<'_>,
        folder_ids: &[i32],
    ) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {DOCUMENT_COLUMNS} FROM documents WHERE folder_id = ANY($1) ORDER BY id"
        )))
        .bind(folder_ids)
        .fetch_all(db)
        .await
    }

    /// (id, nom) des fichiers rangés dans `folder_id` (racine : `None`).
    pub async fn names_in(
        db: impl PgExecutor<'_>,
        folder_id: Option<i32>,
    ) -> sqlx::Result<Vec<(i32, String)>> {
        sqlx::query_as(
            "SELECT id, name FROM documents WHERE folder_id IS NOT DISTINCT FROM $1 ORDER BY id",
        )
        .bind(folder_id)
        .fetch_all(db)
        .await
    }

    /// Tous les fichiers avec leur texte (recherche).
    pub async fn all_with_text(
        db: impl PgExecutor<'_>,
    ) -> sqlx::Result<Vec<DocumentText>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {DOCUMENT_COLUMNS}, search_text, content_text FROM documents ORDER BY id"
        )))
        .fetch_all(db)
        .await
    }

    pub async fn insert(
        db: impl PgExecutor<'_>,
        folder_id: Option<i32>,
        content: &DocumentContent<'_>,
        user_id: i32,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "INSERT INTO documents (folder_id, name, object_key, content_type, size, search_text, content_text, \
             content_indexed, ocr_pending, created_by_user_id, updated_by_user_id, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $10, now(), now()) RETURNING {DOCUMENT_COLUMNS}"
        )))
        .bind(folder_id)
        .bind(content.name)
        .bind(content.object_key)
        .bind(content.content_type)
        .bind(content.size)
        .bind(content.search_text)
        .bind(content.content_text)
        .bind(content.content_indexed)
        .bind(content.ocr_pending)
        .bind(user_id)
        .fetch_one(db)
        .await
    }

    /// Nouvelle version du fichier.
    pub async fn replace_content(
        db: impl PgExecutor<'_>,
        id: i32,
        content: &DocumentContent<'_>,
        user_id: i32,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE documents SET name = $2, object_key = $3, content_type = $4, size = $5, search_text = $6, \
             content_text = $7, content_indexed = $8, ocr_pending = $9, updated_by_user_id = $10, updated_at = now() \
             WHERE id = $1 RETURNING {DOCUMENT_COLUMNS}"
        )))
        .bind(id)
        .bind(content.name)
        .bind(content.object_key)
        .bind(content.content_type)
        .bind(content.size)
        .bind(content.search_text)
        .bind(content.content_text)
        .bind(content.content_indexed)
        .bind(content.ocr_pending)
        .bind(user_id)
        .fetch_one(db)
        .await
    }

    /// Renomme et range le fichier.
    pub async fn rename(
        db: impl PgExecutor<'_>,
        id: i32,
        name: &str,
        folder_id: Option<i32>,
        user_id: i32,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE documents SET name = $2, folder_id = $3, updated_by_user_id = $4, updated_at = now() \
             WHERE id = $1 RETURNING {DOCUMENT_COLUMNS}"
        )))
        .bind(id)
        .bind(name)
        .bind(folder_id)
        .bind(user_id)
        .fetch_one(db)
        .await
    }

    /// Range les fichiers dans `folder_id` (ceux qui y sont déjà ne changent pas).
    pub async fn move_to(
        db: impl PgExecutor<'_>,
        ids: &[i32],
        folder_id: Option<i32>,
        user_id: i32,
    ) -> sqlx::Result<()> {
        sqlx::query(
            "UPDATE documents SET folder_id = $2, updated_by_user_id = $3, updated_at = now() \
             WHERE id = ANY($1) AND folder_id IS DISTINCT FROM $2",
        )
        .bind(ids)
        .bind(folder_id)
        .bind(user_id)
        .execute(db)
        .await?;
        Ok(())
    }

    pub async fn delete_many(db: impl PgExecutor<'_>, ids: &[i32]) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM documents WHERE id = ANY($1)")
            .bind(ids)
            .execute(db)
            .await?;
        Ok(())
    }

    /// Fichiers en attente d'OCR (tous, ou parmi `ids`).
    pub async fn pending_ocr(
        db: impl PgExecutor<'_>,
        ids: Option<&[i32]>,
    ) -> sqlx::Result<Vec<PendingOcr>> {
        sqlx::query_as(
            "SELECT id, name, object_key, content_type FROM documents \
             WHERE ocr_pending IS TRUE AND ($1::int[] IS NULL OR id = ANY($1)) ORDER BY id",
        )
        .bind(ids)
        .fetch_all(db)
        .await
    }

    /// Fin de l'OCR, si le fichier n'a été ni supprimé ni remplacé entre-temps.
    /// La date de modification ne change pas : l'OCR n'est pas une modification.
    pub async fn finish_ocr(
        db: impl PgExecutor<'_>,
        id: i32,
        object_key: &str,
        content_type: Option<&str>,
        text: Option<(&str, &str)>,
    ) -> sqlx::Result<()> {
        sqlx::query(
            "UPDATE documents SET ocr_pending = false, content_type = COALESCE($3, content_type), \
             search_text = COALESCE($4, search_text), content_text = COALESCE($5, content_text), \
             content_indexed = content_indexed OR $4 IS NOT NULL \
             WHERE id = $1 AND object_key = $2",
        )
        .bind(id)
        .bind(object_key)
        .bind(content_type)
        .bind(text.map(|t| t.0))
        .bind(text.map(|t| t.1))
        .execute(db)
        .await?;
        Ok(())
    }
}
