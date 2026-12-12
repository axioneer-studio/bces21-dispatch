//! Défunts pris en charge par la morgue : cellule réfrigérée, puis urne
//! (incinération) ou cercueil, réservés aux légistes après l'autopsie.

use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{FromRow, PgExecutor};

const COLUMNS: &str = "m.id, m.death_date, m.identity, m.cid, m.affiliation, m.info_shareable, m.autopsy_done, m.examiner_id, \
    NULLIF(trim(concat_ws(' ', e.first_name, e.last_name)), '') AS examiner_name, \
    (e.id IS NOT NULL) AS has_examiner, m.emergency_contacts, m.recoverable, m.incinerated_at, m.coffined_at, \
    m.created_at, m.updated_at, r.document_id AS report_document_id, r.generated_at AS report_generated_at";
const FROM: &str = "morgue_entries m LEFT JOIN employees e ON e.id = m.examiner_id \
    LEFT JOIN autopsy_reports r ON r.morgue_entry_id = m.id";

#[derive(Clone, Debug, FromRow)]
pub struct MorgueEntry {
    pub id: i32,
    pub death_date: NaiveDate,
    pub identity: String,
    /// CID du défunt (identifiant RP, ex. `829-10462`).
    pub cid: String,
    pub affiliation: String,
    pub info_shareable: bool,
    pub autopsy_done: bool,
    pub examiner_id: Option<i32>,
    /// Nom du légiste (`prénom nom`), lu avec la fiche.
    pub examiner_name: Option<String>,
    pub has_examiner: bool,
    pub emergency_contacts: String,
    pub recoverable: bool,
    pub incinerated_at: Option<DateTime<Utc>>,
    pub coffined_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// PDF du rapport d'autopsie dans les Documents, s'il a été généré.
    pub report_document_id: Option<i32>,
    pub report_generated_at: Option<DateTime<Utc>>,
}

/// Fiche saisie à l'ajout d'un défunt.
pub struct NewMorgueEntry {
    pub death_date: NaiveDate,
    pub identity: String,
    pub cid: String,
    pub affiliation: String,
    pub info_shareable: bool,
    pub emergency_contacts: String,
}

impl MorgueEntry {
    /// Par date de décès, puis ordre d'arrivée.
    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM {FROM} ORDER BY m.death_date, m.id"
        )))
        .fetch_all(db)
        .await
    }

    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM {FROM} WHERE m.id = $1"
        )))
        .bind(id)
        .fetch_optional(db)
        .await
    }

    pub async fn insert(
        db: impl PgExecutor<'_>,
        entry: &NewMorgueEntry,
    ) -> sqlx::Result<i32> {
        sqlx::query_scalar(
            "INSERT INTO morgue_entries (death_date, identity, affiliation, info_shareable, autopsy_done, \
             emergency_contacts, recoverable, cid, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, FALSE, $5, FALSE, $6, now(), now()) RETURNING id",
        )
        .bind(entry.death_date)
        .bind(&entry.identity)
        .bind(&entry.affiliation)
        .bind(entry.info_shareable)
        .bind(&entry.emergency_contacts)
        .bind(&entry.cid)
        .fetch_one(db)
        .await
    }

    /// Enregistre la fiche (le nom du légiste est relu ensuite).
    pub async fn save(&self, db: impl PgExecutor<'_>) -> sqlx::Result<()> {
        sqlx::query(
            "UPDATE morgue_entries SET death_date = $2, identity = $3, affiliation = $4, info_shareable = $5, \
             autopsy_done = $6, examiner_id = $7, emergency_contacts = $8, recoverable = $9, incinerated_at = $10, \
             coffined_at = $11, cid = $12, updated_at = now() WHERE id = $1",
        )
        .bind(self.id)
        .bind(self.death_date)
        .bind(&self.identity)
        .bind(&self.affiliation)
        .bind(self.info_shareable)
        .bind(self.autopsy_done)
        .bind(self.examiner_id)
        .bind(&self.emergency_contacts)
        .bind(self.recoverable)
        .bind(self.incinerated_at)
        .bind(self.coffined_at)
        .bind(&self.cid)
        .execute(db)
        .await
        .map(|_| ())
    }

    /// Autopsie faite (et légiste, s'il est donné) pour un corps encore en
    /// cellule ; sans effet sinon.
    pub async fn mark_autopsied(
        db: impl PgExecutor<'_>,
        id: i32,
        examiner_id: Option<i32>,
    ) -> sqlx::Result<()> {
        sqlx::query(
            "UPDATE morgue_entries SET autopsy_done = TRUE, examiner_id = COALESCE($2, examiner_id), \
             updated_at = now() WHERE id = $1 AND incinerated_at IS NULL AND coffined_at IS NULL",
        )
        .bind(id)
        .bind(examiner_id)
        .execute(db)
        .await
        .map(|_| ())
    }

    pub async fn delete(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM morgue_entries WHERE id = $1")
            .bind(id)
            .execute(db)
            .await
            .map(|_| ())
    }
}
