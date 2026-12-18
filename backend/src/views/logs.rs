//! Vues des Logs.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::Serialize;
use utoipa::ToSchema;

use crate::models::logs::{
    ActivityLog, AgendaLog, SlotChange, SlotLog, StormLog, TileMove,
};
use crate::utils::time;

/// Volume d'un type de logs.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct LogsKindSummary {
    pub count: i64,
    /// Plus ancienne ligne ; `null` s'il n'y en a aucune.
    #[serde(serialize_with = "time::opt_utc")]
    pub oldest: Option<DateTime<Utc>>,
}

/// Volume de chaque type de logs (onglet de nettoyage).
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct LogsSummaryOut {
    pub tile_moves: LogsKindSummary,
    pub storms: LogsKindSummary,
    /// Interventions et Centrale.
    pub interventions: LogsKindSummary,
    /// Statut de l'hôpital.
    pub hospital: LogsKindSummary,
    pub agenda: LogsKindSummary,
    /// Autres actions du site, par type (`services::activity::rules::KINDS`).
    pub activity: BTreeMap<String, LogsKindSummary>,
}

/// Action du site : « logged_by verb label ».
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct ActivityLogOut {
    pub id: i32,
    #[serde(serialize_with = "time::utc")]
    pub logged_at: DateTime<Utc>,
    pub logged_by: String,
    /// `radios`, `stock`, `documents`…
    pub kind: String,
    /// `created`, `updated`, `deleted` ou `event`.
    pub action: String,
    /// Début de phrase : « a modifié le produit ».
    pub verb: String,
    /// Ce qui est concerné, au moment du log.
    pub label: String,
    pub changes: Vec<SlotChange>,
}

impl From<&ActivityLog> for ActivityLogOut {
    fn from(l: &ActivityLog) -> Self {
        Self {
            id: l.id,
            logged_at: l.logged_at,
            logged_by: l.logged_by.clone(),
            kind: l.kind.clone(),
            action: l.action.clone(),
            verb: l.verb.clone(),
            label: l.label.clone(),
            changes: l.changes.0.clone(),
        }
    }
}

/// Événement de l'Agenda créé, modifié ou supprimé.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct AgendaLogOut {
    pub id: i32,
    #[serde(serialize_with = "time::utc")]
    pub logged_at: DateTime<Utc>,
    pub logged_by: String,
    /// `created`, `updated` ou `deleted`.
    pub action: String,
    pub event_id: Option<i32>,
    pub event_title: String,
    /// Agenda de l'événement au moment du log.
    pub calendar_name: Option<String>,
    /// Dates de l'événement, déjà mises en forme.
    pub period: String,
    /// Champs modifiés (vide pour une création ou une suppression).
    pub changes: Vec<SlotChange>,
}

impl From<&AgendaLog> for AgendaLogOut {
    fn from(l: &AgendaLog) -> Self {
        Self {
            id: l.id,
            logged_at: l.logged_at,
            logged_by: l.logged_by.clone(),
            action: l.action.clone(),
            event_id: l.event_id,
            event_title: l.event_title.clone(),
            calendar_name: l.calendar_name.clone(),
            period: l.period.clone(),
            changes: l.changes.0.clone(),
        }
    }
}

/// Intervention créée, modifiée ou supprimée, ou changement de la Centrale.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct SlotLogOut {
    pub id: i32,
    #[serde(serialize_with = "time::utc")]
    pub logged_at: DateTime<Utc>,
    pub logged_by: String,
    /// `intervention`, `centrale` ou `hopital`.
    pub target: String,
    /// `created`, `updated` ou `deleted`.
    pub action: String,
    pub slot_id: Option<i32>,
    /// Nom de la case au moment du log.
    pub slot_label: String,
    /// Champs modifiés (vide pour une création ou une suppression).
    pub changes: Vec<SlotChange>,
}

impl From<&SlotLog> for SlotLogOut {
    fn from(l: &SlotLog) -> Self {
        Self {
            id: l.id,
            logged_at: l.logged_at,
            logged_by: l.logged_by.clone(),
            target: l.target.clone(),
            action: l.action.clone(),
            slot_id: l.slot_id,
            slot_label: l.slot_label.clone(),
            changes: l.changes.0.clone(),
        }
    }
}

/// Tempête du Dispatch.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct StormLogOut {
    pub id: i32,
    #[serde(serialize_with = "time::utc")]
    pub triggered_at: DateTime<Utc>,
    /// Qui l'a lancée ; `null` = Tempête automatique.
    pub triggered_by: Option<String>,
    /// Personnes retirées de leur case.
    pub people: Vec<String>,
    /// Tempête lancée avec la suppression des interventions.
    pub with_interventions: bool,
    pub deleted_interventions: i32,
}

impl From<&StormLog> for StormLogOut {
    fn from(s: &StormLog) -> Self {
        Self {
            id: s.id,
            triggered_at: s.triggered_at,
            triggered_by: s.triggered_by.clone(),
            people: s.people.clone(),
            with_interventions: s.with_interventions,
            deleted_interventions: s.deleted_interventions,
        }
    }
}

/// Lignes effacées.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct LogsClearedOut {
    pub deleted: u64,
}

/// Déplacement d'une tuile du Dispatch.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct TileMoveOut {
    pub id: i32,
    #[serde(serialize_with = "time::utc")]
    pub moved_at: DateTime<Utc>,
    /// Qui a déplacé la tuile.
    pub moved_by: String,
    pub employee_id: Option<i32>,
    /// Personne de la tuile.
    pub employee_name: String,
    /// Case de départ ; `null` = « Hors service ».
    pub from_label: Option<String>,
    /// Case d'arrivée ; `null` = « Hors service ».
    pub to_label: Option<String>,
}

impl From<&TileMove> for TileMoveOut {
    fn from(m: &TileMove) -> Self {
        Self {
            id: m.id,
            moved_at: m.moved_at,
            moved_by: m.moved_by.clone(),
            employee_id: m.employee_id,
            employee_name: m.employee_name.clone(),
            from_label: m.from_label.clone(),
            to_label: m.to_label.clone(),
        }
    }
}
