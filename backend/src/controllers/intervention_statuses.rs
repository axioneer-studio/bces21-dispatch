//! Statuts d'intervention du Dispatch (statuts, rendez-vous, formations,
//! lieux, consultations) et ordre des cartes (Administration).

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::errors::{AppError, AppResult, ErrorBody};
use crate::extractors::{Path, Query, ValidJson};
use crate::middleware::auth::{Admin, Require};
use crate::models::dispatch::DispatchSlot;
use crate::models::intervention_status::InterventionStatus;
use crate::services::dispatch::push_snapshot;
use crate::services::dispatch_settings::{CARD_CATEGORIES, read_card_order, write_card_order};
use crate::state::AppState;
use crate::utils::checks::{Checks, Input};
use crate::utils::fields::{clean_required, optional_color, slug};
use crate::views::common::MessageResponse;
use crate::views::dispatch::InterventionStatusOut;

pub const KINDS: [&str; 5] = ["status", "appointment", "training", "place", "consultation"];

fn default_kind() -> String {
    "status".into()
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct InterventionStatusRequest {
    pub label: String,
    #[serde(default)]
    pub emoji: String,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub is_primo: bool,
    /// `status`, `appointment`, `training`, `place` ou `consultation`.
    #[serde(default = "default_kind")]
    #[serde(deserialize_with = "crate::utils::fields::literal")]
    pub kind: String,
}

impl Input for InterventionStatusRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        if checks.length(&["label"], &self.label, 1, 64) {
            clean_required(checks, &["label"], &mut self.label, "Le libellé du statut");
        }
        if checks.max_len(&["emoji"], &self.emoji, 16) {
            self.emoji = self.emoji.trim().to_owned();
        }
        optional_color(checks, &["color"], &mut self.color);
        checks.one_of(&["kind"], &self.kind, &KINDS);
    }
}

/// Ordre des cartes du Dispatch (« status » regroupe les Inter).
#[derive(Debug, Deserialize, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct InterventionCardOrder {
    pub order: Vec<String>,
}

impl Input for InterventionCardOrder {
    fn prepare(&mut self, checks: &mut Checks) {
        if self.order.is_empty() {
            checks.raw(
                &["order"],
                "too_short",
                "List should have at least 1 item after validation, not 0",
                &self.order,
            );
            return;
        }
        if !checks.max_items(&["order"], &self.order, 4) {
            return;
        }
        for (index, item) in self.order.iter().enumerate() {
            let index = index.to_string();
            checks.one_of(&["order", index.as_str()], item, &CARD_CATEGORIES);
        }
    }
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct MoveParams {
    /// `-1` (vers le haut) ou `1` (vers le bas).
    pub direction: Option<i32>,
    /// Position voulue (1 = en tête).
    pub position: Option<i32>,
}

async fn get_status(state: &AppState, id: i32) -> AppResult<InterventionStatus> {
    InterventionStatus::find(&state.db, id)
        .await?
        .ok_or_else(|| AppError::not_found("Statut introuvable."))
}

async fn ordered(state: &AppState) -> AppResult<Vec<InterventionStatusOut>> {
    Ok(InterventionStatus::all(&state.db)
        .await?
        .iter()
        .map(InterventionStatusOut::from)
        .collect())
}

/// Clé stable dérivée du libellé, rendue unique.
async fn new_key(state: &AppState, label: &str) -> AppResult<String> {
    let base = slug(label, 28, "statut");
    let taken: Vec<String> =
        sqlx::query_scalar("SELECT key FROM intervention_statuses WHERE key LIKE $1")
            .bind(format!("{base}%"))
            .fetch_all(&state.db)
            .await?;
    let (mut key, mut number) = (base.clone(), 2);
    while taken.contains(&key) {
        key = format!("{base}_{number}");
        number += 1;
    }
    Ok(key)
}

/// Statuts puis lieux, chacun dans son ordre.
#[utoipa::path(get, path = "/api/admin/intervention-statuses", tag = "administration", security(("session" = [])),
    responses((status = 200, body = Vec<InterventionStatusOut>), (status = 403, body = ErrorBody)))]
pub async fn list_statuses(
    State(state): State<AppState>,
    _: Require<Admin>,
) -> AppResult<Json<Vec<InterventionStatusOut>>> {
    Ok(Json(ordered(&state).await?))
}

#[utoipa::path(get, path = "/api/admin/intervention-statuses/card-order", tag = "administration", security(("session" = [])),
    responses((status = 200, body = InterventionCardOrder)))]
pub async fn get_card_order(
    State(state): State<AppState>,
    _: Require<Admin>,
) -> AppResult<Json<InterventionCardOrder>> {
    Ok(Json(InterventionCardOrder {
        order: read_card_order(&state.db).await?,
    }))
}

/// Ordre des cartes ; les types oubliés vont à la fin.
#[utoipa::path(put, path = "/api/admin/intervention-statuses/card-order", tag = "administration", security(("session" = [])),
    request_body = InterventionCardOrder, responses((status = 200, body = InterventionCardOrder), (status = 422)))]
pub async fn set_card_order(
    State(state): State<AppState>,
    _: Require<Admin>,
    ValidJson(payload): ValidJson<InterventionCardOrder>,
) -> AppResult<Json<InterventionCardOrder>> {
    let order = write_card_order(&state.db, &payload.order).await?;
    push_snapshot(&state).await;
    Ok(Json(InterventionCardOrder { order }))
}

#[utoipa::path(post, path = "/api/admin/intervention-statuses", tag = "administration", security(("session" = [])),
    request_body = InterventionStatusRequest, responses((status = 201, body = InterventionStatusOut), (status = 422)))]
pub async fn create_status(
    State(state): State<AppState>,
    _: Require<Admin>,
    ValidJson(p): ValidJson<InterventionStatusRequest>,
) -> AppResult<(StatusCode, Json<InterventionStatusOut>)> {
    let item = InterventionStatus {
        id: 0,
        key: new_key(&state, &p.label).await?,
        order: InterventionStatus::next_order(&state.db, &p.kind).await?,
        label: p.label,
        emoji: p.emoji,
        color: p.color,
        is_primo: p.is_primo,
        kind: p.kind,
    };
    let item = InterventionStatus::insert(&state.db, &item).await?;
    push_snapshot(&state).await;
    Ok((
        StatusCode::CREATED,
        Json(InterventionStatusOut::from(&item)),
    ))
}

/// Libellé, emoji, couleur, « Primo Inter » et type ; la clé ne change pas.
#[utoipa::path(patch, path = "/api/admin/intervention-statuses/{status_id}", tag = "administration", security(("session" = [])),
    params(("status_id" = i32, Path)), request_body = InterventionStatusRequest,
    responses((status = 200, body = InterventionStatusOut), (status = 404, body = ErrorBody)))]
pub async fn update_status(
    State(state): State<AppState>,
    _: Require<Admin>,
    Path(status_id): Path<i32>,
    ValidJson(p): ValidJson<InterventionStatusRequest>,
) -> AppResult<Json<InterventionStatusOut>> {
    let mut item = get_status(&state, status_id).await?;
    let mut tx = state.db.begin().await?;
    if p.kind != item.kind {
        if item.kind == "consultation" {
            // Plus une consultation : ses interventions perdent leur salle.
            sqlx::query("UPDATE dispatch_slots SET consultation_room = NULL, updated_at = now() WHERE status = $1")
                .bind(&item.key)
                .execute(&mut *tx)
                .await?;
        }
        item.order = InterventionStatus::next_order(&mut *tx, &p.kind).await?;
        item.kind = p.kind;
    }
    item.label = p.label;
    item.emoji = p.emoji;
    item.color = p.color;
    item.is_primo = p.is_primo;
    let item = item.save(&mut *tx).await?;
    tx.commit().await?;
    push_snapshot(&state).await;
    Ok(Json(InterventionStatusOut::from(&item)))
}

/// Déplace l'entrée dans la liste de son type, d'un cran ou à une position.
#[utoipa::path(post, path = "/api/admin/intervention-statuses/{status_id}/move", tag = "administration",
    security(("session" = [])), params(("status_id" = i32, Path), MoveParams),
    responses((status = 200, body = Vec<InterventionStatusOut>), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn move_status(
    State(state): State<AppState>,
    _: Require<Admin>,
    Path(status_id): Path<i32>,
    Query(params): Query<MoveParams>,
) -> AppResult<Json<Vec<InterventionStatusOut>>> {
    if params.position.is_none() && !matches!(params.direction, Some(-1 | 1)) {
        return Err(AppError::unprocessable("La direction doit être -1 ou 1."));
    }
    let moved = get_status(&state, status_id).await?;
    let mut items: Vec<InterventionStatus> = InterventionStatus::all(&state.db)
        .await?
        .into_iter()
        .filter(|item| item.kind == moved.kind)
        .collect();
    let index = items
        .iter()
        .position(|item| item.id == moved.id)
        .unwrap_or(0) as i64;
    let len = items.len() as i64;
    let target = match params.position {
        Some(position) => i64::from(position).clamp(1, len.max(1)) - 1,
        None => index + i64::from(params.direction.unwrap_or(0)),
    };
    if (0..len).contains(&target) && target != index {
        let item = items.remove(index as usize);
        items.insert(target as usize, item);
        let mut tx = state.db.begin().await?;
        for (order, item) in items.iter().enumerate() {
            InterventionStatus::set_order(&mut *tx, item.id, order as i32).await?;
        }
        tx.commit().await?;
        push_snapshot(&state).await;
    }
    Ok(Json(ordered(&state).await?))
}

#[utoipa::path(delete, path = "/api/admin/intervention-statuses/{status_id}", tag = "administration", security(("session" = [])),
    params(("status_id" = i32, Path)),
    responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn delete_status(
    State(state): State<AppState>,
    _: Require<Admin>,
    Path(status_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    let item = get_status(&state, status_id).await?;
    if DispatchSlot::uses_any(&state.db, std::slice::from_ref(&item.key), true, false).await? {
        return Err(AppError::conflict(
            "Une intervention du Dispatch a ce statut : changez-le avant de supprimer le statut.",
        ));
    }
    InterventionStatus::delete(&state.db, item.id).await?;
    push_snapshot(&state).await;
    Ok(Json(MessageResponse::new("Statut supprimé.")))
}
