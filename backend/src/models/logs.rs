//! Logs : tuiles du Dispatch, Tempêtes, interventions, Agenda et activité du site.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use sqlx::{FromRow, PgExecutor, PgPool};
use utoipa::ToSchema;

/// Déplacement d'une tuile : `from_label` vide = depuis « Hors service »,
/// `to_label` vide = retirée vers « Hors service ».
#[derive(Clone, Debug, FromRow)]
pub struct TileMove {
    pub id: i32,
    pub moved_at: DateTime<Utc>,
    pub moved_by: String,
    pub employee_id: Option<i32>,
    pub employee_name: String,
    pub from_label: Option<String>,
    pub to_label: Option<String>,
}

const COLUMNS: &str =
    "id, moved_at, moved_by, employee_id, employee_name, from_label, to_label";

impl TileMove {
    /// Derniers déplacements, le plus récent d'abord.
    pub async fn latest(db: impl PgExecutor<'_>, limit: i64) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM dispatch_tile_moves ORDER BY moved_at DESC, id DESC LIMIT $1"
        )))
        .bind(limit)
        .fetch_all(db)
        .await
    }

    /// Nombre de déplacements et date du plus ancien.
    pub async fn summary(
        db: impl PgExecutor<'_>,
    ) -> sqlx::Result<(i64, Option<DateTime<Utc>>)> {
        sqlx::query_as("SELECT count(*), min(moved_at) FROM dispatch_tile_moves")
            .fetch_one(db)
            .await
    }

    /// Efface les déplacements (tous, ou ceux d'avant `before`) ; renvoie leur nombre.
    pub async fn clear(
        db: impl PgExecutor<'_>,
        before: Option<DateTime<Utc>>,
    ) -> sqlx::Result<u64> {
        Ok(sqlx::query(
            "DELETE FROM dispatch_tile_moves WHERE $1::timestamptz IS NULL OR moved_at < $1",
        )
        .bind(before)
        .execute(db)
        .await?
        .rows_affected())
    }

    pub async fn insert(
        db: impl PgExecutor<'_>,
        moved_by: &str,
        employee_id: i32,
        employee_name: &str,
        from_label: Option<&str>,
        to_label: Option<&str>,
    ) -> sqlx::Result<()> {
        sqlx::query(
            "INSERT INTO dispatch_tile_moves (moved_by, employee_id, employee_name, from_label, to_label) \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(moved_by)
        .bind(employee_id)
        .bind(employee_name)
        .bind(from_label)
        .bind(to_label)
        .execute(db)
        .await?;
        Ok(())
    }
}

/// Tempête du Dispatch : `triggered_by` vide = automatique.
#[derive(Clone, Debug, FromRow)]
pub struct StormLog {
    pub id: i32,
    pub triggered_at: DateTime<Utc>,
    pub triggered_by: Option<String>,
    pub people: Vec<String>,
    pub with_interventions: bool,
    pub deleted_interventions: i32,
}

const STORM_COLUMNS: &str =
    "id, triggered_at, triggered_by, people, with_interventions, deleted_interventions";

impl StormLog {
    /// Dernières Tempêtes, la plus récente d'abord.
    pub async fn latest(db: impl PgExecutor<'_>, limit: i64) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {STORM_COLUMNS} FROM dispatch_storm_logs \
             ORDER BY triggered_at DESC, id DESC LIMIT $1"
        )))
        .bind(limit)
        .fetch_all(db)
        .await
    }

    /// Nombre de Tempêtes et date de la plus ancienne.
    pub async fn summary(
        db: impl PgExecutor<'_>,
    ) -> sqlx::Result<(i64, Option<DateTime<Utc>>)> {
        sqlx::query_as("SELECT count(*), min(triggered_at) FROM dispatch_storm_logs")
            .fetch_one(db)
            .await
    }

    /// Efface les Tempêtes (toutes, ou celles d'avant `before`) ; renvoie leur nombre.
    pub async fn clear(
        db: impl PgExecutor<'_>,
        before: Option<DateTime<Utc>>,
    ) -> sqlx::Result<u64> {
        Ok(sqlx::query(
            "DELETE FROM dispatch_storm_logs WHERE $1::timestamptz IS NULL OR triggered_at < $1",
        )
        .bind(before)
        .execute(db)
        .await?
        .rows_affected())
    }

    /// Personnes en case juste avant la Tempête (nom et prénom, triés).
    pub async fn assigned_people(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<String>> {
        sqlx::query_scalar(
            "SELECT DISTINCT trim(e.first_name || ' ' || e.last_name) AS name \
             FROM dispatch_employee_assignments a JOIN employees e ON e.id = a.employee_id \
             ORDER BY name",
        )
        .fetch_all(db)
        .await
    }

    /// Interventions et consultations que la Tempête va supprimer.
    pub async fn intervention_count(db: impl PgExecutor<'_>) -> sqlx::Result<i64> {
        sqlx::query_scalar(
            "SELECT count(*) FROM dispatch_slots WHERE kind IN ('intervention', 'consultation')",
        )
        .fetch_one(db)
        .await
    }

    pub async fn insert(
        db: impl PgExecutor<'_>,
        triggered_by: Option<&str>,
        people: &[String],
        with_interventions: bool,
        deleted_interventions: i32,
    ) -> sqlx::Result<()> {
        sqlx::query(
            "INSERT INTO dispatch_storm_logs \
             (triggered_by, people, with_interventions, deleted_interventions) \
             VALUES ($1, $2, $3, $4)",
        )
        .bind(triggered_by)
        .bind(people)
        .bind(with_interventions)
        .bind(deleted_interventions)
        .execute(db)
        .await?;
        Ok(())
    }
}

/// Champ modifié : libellés lisibles (`None` = vide).
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema, PartialEq, Eq)]
pub struct SlotChange {
    pub field: String,
    pub from: Option<String>,
    pub to: Option<String>,
}

/// Intervention créée, modifiée ou supprimée, ou changement de la Centrale ou du
/// statut de l'hôpital.
#[derive(Clone, Debug, FromRow)]
pub struct SlotLog {
    pub id: i32,
    pub logged_at: DateTime<Utc>,
    pub logged_by: String,
    pub target: String,
    pub action: String,
    pub slot_id: Option<i32>,
    pub slot_label: String,
    pub changes: Json<Vec<SlotChange>>,
}

const SLOT_LOG_COLUMNS: &str =
    "id, logged_at, logged_by, target, action, slot_id, slot_label, changes";

/// Sujet du log : interventions (et consultations), Centrale ou statut de l'hôpital.
pub const TARGET_INTERVENTION: &str = "intervention";
pub const TARGET_CENTRALE: &str = "centrale";
pub const TARGET_HOSPITAL: &str = "hopital";

impl SlotLog {
    /// Dernières lignes (interventions et Centrale), la plus récente d'abord.
    pub async fn latest(db: impl PgExecutor<'_>, limit: i64) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {SLOT_LOG_COLUMNS} FROM dispatch_slot_logs \
             ORDER BY logged_at DESC, id DESC LIMIT $1"
        )))
        .bind(limit)
        .fetch_all(db)
        .await
    }

    /// Nombre de lignes et date de la plus ancienne : statut de l'hôpital (`hospital`),
    /// sinon interventions et Centrale.
    pub async fn summary(
        db: impl PgExecutor<'_>,
        hospital: bool,
    ) -> sqlx::Result<(i64, Option<DateTime<Utc>>)> {
        sqlx::query_as(
            "SELECT count(*), min(logged_at) FROM dispatch_slot_logs \
             WHERE (target = $1) = $2",
        )
        .bind(TARGET_HOSPITAL)
        .bind(hospital)
        .fetch_one(db)
        .await
    }

    /// Efface les lignes du même lot que `summary` (toutes, ou celles d'avant
    /// `before`) ; renvoie leur nombre.
    pub async fn clear(
        db: impl PgExecutor<'_>,
        hospital: bool,
        before: Option<DateTime<Utc>>,
    ) -> sqlx::Result<u64> {
        Ok(sqlx::query(
            "DELETE FROM dispatch_slot_logs WHERE (target = $2) = $3 \
             AND ($1::timestamptz IS NULL OR logged_at < $1)",
        )
        .bind(before)
        .bind(TARGET_HOSPITAL)
        .bind(hospital)
        .execute(db)
        .await?
        .rows_affected())
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn insert(
        db: impl PgExecutor<'_>,
        logged_by: &str,
        target: &str,
        action: &str,
        slot_id: Option<i32>,
        slot_label: &str,
        changes: &[SlotChange],
    ) -> sqlx::Result<()> {
        sqlx::query(
            "INSERT INTO dispatch_slot_logs \
             (logged_by, target, action, slot_id, slot_label, changes) \
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(logged_by)
        .bind(target)
        .bind(action)
        .bind(slot_id)
        .bind(slot_label)
        .bind(Json(changes))
        .execute(db)
        .await?;
        Ok(())
    }
}

/// Événement de l'Agenda créé, modifié ou supprimé.
#[derive(Clone, Debug, FromRow)]
pub struct AgendaLog {
    pub id: i32,
    pub logged_at: DateTime<Utc>,
    pub logged_by: String,
    pub action: String,
    pub event_id: Option<i32>,
    pub event_title: String,
    pub calendar_name: Option<String>,
    pub period: String,
    pub changes: Json<Vec<SlotChange>>,
}

/// Ligne à enregistrer : libellés figés au moment du log.
#[derive(Clone, Debug)]
pub struct NewAgendaLog<'a> {
    pub logged_by: &'a str,
    /// `created`, `updated` ou `deleted`.
    pub action: &'a str,
    pub event_id: i32,
    pub event_title: &'a str,
    pub calendar_name: Option<&'a str>,
    pub period: &'a str,
    pub changes: &'a [SlotChange],
}

impl AgendaLog {
    /// Dernières lignes, la plus récente d'abord.
    pub async fn latest(db: impl PgExecutor<'_>, limit: i64) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(
            "SELECT id, logged_at, logged_by, action, event_id, event_title, \
             calendar_name, period, changes FROM agenda_event_logs \
             ORDER BY logged_at DESC, id DESC LIMIT $1",
        )
        .bind(limit)
        .fetch_all(db)
        .await
    }

    /// Nombre de lignes et date de la plus ancienne.
    pub async fn summary(
        db: impl PgExecutor<'_>,
    ) -> sqlx::Result<(i64, Option<DateTime<Utc>>)> {
        sqlx::query_as("SELECT count(*), min(logged_at) FROM agenda_event_logs")
            .fetch_one(db)
            .await
    }

    /// Efface les lignes (toutes, ou celles d'avant `before`) ; renvoie leur nombre.
    pub async fn clear(
        db: impl PgExecutor<'_>,
        before: Option<DateTime<Utc>>,
    ) -> sqlx::Result<u64> {
        Ok(sqlx::query(
            "DELETE FROM agenda_event_logs WHERE $1::timestamptz IS NULL OR logged_at < $1",
        )
        .bind(before)
        .execute(db)
        .await?
        .rows_affected())
    }

    pub async fn insert(
        db: impl PgExecutor<'_>,
        log: NewAgendaLog<'_>,
    ) -> sqlx::Result<()> {
        sqlx::query(
            "INSERT INTO agenda_event_logs \
             (logged_by, action, event_id, event_title, calendar_name, period, changes) \
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(log.logged_by)
        .bind(log.action)
        .bind(log.event_id)
        .bind(log.event_title)
        .bind(log.calendar_name)
        .bind(log.period)
        .bind(Json(log.changes))
        .execute(db)
        .await?;
        Ok(())
    }
}

/// Action du site (voir `services::activity`) : « logged_by verb label ».
#[derive(Clone, Debug, FromRow)]
pub struct ActivityLog {
    pub id: i32,
    pub logged_at: DateTime<Utc>,
    pub logged_by: String,
    pub kind: String,
    pub action: String,
    pub verb: String,
    pub label: String,
    pub changes: Json<Vec<SlotChange>>,
}

#[derive(Clone, Debug)]
pub struct NewActivityLog {
    pub logged_by: String,
    pub kind: &'static str,
    /// `created`, `updated`, `deleted` ou `event`.
    pub action: &'static str,
    pub verb: String,
    /// Ligne concernée (`None` pour `event`).
    pub item_id: Option<String>,
    pub label: String,
    pub changes: Vec<SlotChange>,
}

/// Ajoute `new` aux changements d'un log récent : on garde la première valeur
/// d'avant et la dernière d'après. `None` si une valeur revient à son point de
/// départ : l'aller-retour garde alors ses deux lignes.
fn merge_changes(
    mut changes: Vec<SlotChange>,
    new: &[SlotChange],
) -> Option<Vec<SlotChange>> {
    for change in new {
        match changes.iter_mut().find(|c| c.field == change.field) {
            // Valeur cachée (des deux côtés) : le changement reste signalé.
            Some(_) if change.from == change.to => {}
            Some(old) if old.from == change.to => return None,
            Some(old) => old.to = change.to.clone(),
            None => changes.push(change.clone()),
        }
    }
    Some(changes)
}

impl ActivityLog {
    /// Enregistre ces actions. La même personne qui reprend la même chose dans les
    /// deux minutes (note en cours d'écriture, stock compté…) complète sa ligne.
    pub async fn record(db: &PgPool, logs: &[NewActivityLog]) -> sqlx::Result<()> {
        let mut tx = db.begin().await?;
        for log in logs {
            if matches!(log.action, "updated" | "event") {
                let recent: Option<(i32, String, Json<Vec<SlotChange>>, bool)> =
                    sqlx::query_as(
                        "SELECT id, logged_by, changes, logged_at > now() - interval '2 minutes' \
                         FROM activity_logs WHERE kind = $1 AND action = $2 AND verb = $3 \
                         AND item_id IS NOT DISTINCT FROM $4 AND ($4 IS NOT NULL OR label = $5) \
                         ORDER BY logged_at DESC, id DESC LIMIT 1 FOR UPDATE",
                    )
                    .bind(log.kind)
                    .bind(log.action)
                    .bind(&log.verb)
                    .bind(&log.item_id)
                    .bind(&log.label)
                    .fetch_optional(&mut *tx)
                    .await?;
                if let Some((id, by, changes, true)) = recent
                    && by == log.logged_by
                    && let Some(changes) = merge_changes(changes.0, &log.changes)
                {
                    sqlx::query(
                        "UPDATE activity_logs SET logged_at = now(), label = $2, changes = $3 \
                         WHERE id = $1",
                    )
                    .bind(id)
                    .bind(&log.label)
                    .bind(Json(changes))
                    .execute(&mut *tx)
                    .await?;
                    continue;
                }
            }
            sqlx::query(
                "INSERT INTO activity_logs (logged_by, kind, action, verb, item_id, label, changes) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7)",
            )
            .bind(&log.logged_by)
            .bind(log.kind)
            .bind(log.action)
            .bind(&log.verb)
            .bind(&log.item_id)
            .bind(&log.label)
            .bind(Json(&log.changes))
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await
    }

    /// Dernières lignes, `per_kind` au plus par type, la plus récente d'abord.
    pub async fn latest(
        db: impl PgExecutor<'_>,
        per_kind: i64,
    ) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(
            "SELECT id, logged_at, logged_by, kind, action, verb, label, changes FROM ( \
               SELECT *, row_number() OVER (PARTITION BY kind ORDER BY logged_at DESC, id DESC) AS rank \
               FROM activity_logs) AS ranked \
             WHERE rank <= $1 ORDER BY logged_at DESC, id DESC",
        )
        .bind(per_kind)
        .fetch_all(db)
        .await
    }

    /// Par type : nombre de lignes et date de la plus ancienne.
    pub async fn summary(
        db: impl PgExecutor<'_>,
    ) -> sqlx::Result<Vec<(String, i64, Option<DateTime<Utc>>)>> {
        sqlx::query_as(
            "SELECT kind, count(*), min(logged_at) FROM activity_logs GROUP BY kind",
        )
        .fetch_all(db)
        .await
    }

    /// Efface les lignes d'un type (toutes, ou celles d'avant `before`) ; renvoie
    /// leur nombre.
    pub async fn clear(
        db: impl PgExecutor<'_>,
        kind: &str,
        before: Option<DateTime<Utc>>,
    ) -> sqlx::Result<u64> {
        Ok(sqlx::query(
            "DELETE FROM activity_logs WHERE kind = $1 \
             AND ($2::timestamptz IS NULL OR logged_at < $2)",
        )
        .bind(kind)
        .bind(before)
        .execute(db)
        .await?
        .rows_affected())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_changes_are_merged() {
        let change = |field: &str, from: &str, to: &str| SlotChange {
            field: field.into(),
            from: Some(from.into()),
            to: Some(to.into()),
        };
        let start = vec![change("Stock", "1", "2")];
        let merged = merge_changes(
            start.clone(),
            &[change("Stock", "2", "5"), change("Nom", "a", "b")],
        );
        assert_eq!(
            merged,
            Some(vec![change("Stock", "1", "5"), change("Nom", "a", "b")])
        );
        assert_eq!(merge_changes(start, &[change("Stock", "2", "1")]), None);
        let hidden = vec![change("Droits", "•••", "•••")];
        assert_eq!(merge_changes(hidden.clone(), &hidden), Some(hidden));
    }
}
