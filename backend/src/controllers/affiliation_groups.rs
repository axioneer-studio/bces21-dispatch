//! Groupes d'appartenance (Administration).

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use utoipa::ToSchema;

use crate::errors::{AppError, AppResult, ErrorBody};
use crate::extractors::{Path, ValidJson};
use crate::middleware::auth::{Admin, Require};
use crate::models::affiliation_group::AffiliationGroup;
use crate::services::morgue::group_choices;
use crate::state::AppState;
use crate::utils::checks::{Checks, Input};
use crate::utils::fields::{clean_required, optional_color};
use crate::views::affiliation::AffiliationGroupOut;
use crate::views::common::MessageResponse;

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AffiliationGroupRequest {
    pub name: String,
    #[serde(default)]
    pub color: Option<String>,
}

impl Input for AffiliationGroupRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        if checks.length(&["name"], &self.name, 1, 64) {
            clean_required(checks, &["name"], &mut self.name, "Le nom du groupe");
        }
        optional_color(checks, &["color"], &mut self.color);
    }
}

async fn ensure_name_available(
    state: &AppState,
    name: &str,
    except: Option<i32>,
) -> AppResult<()> {
    if AffiliationGroup::name_taken(&state.db, name, except).await? {
        return Err(AppError::conflict("Ce groupe existe déjà."));
    }
    Ok(())
}

async fn get_group(state: &AppState, id: i32) -> AppResult<AffiliationGroup> {
    AffiliationGroup::find(&state.db, id)
        .await?
        .ok_or_else(|| AppError::not_found("Groupe introuvable."))
}

/// Groupes triés par nom.
#[utoipa::path(get, path = "/api/admin/groups", tag = "administration", security(("session" = [])),
    responses((status = 200, body = Vec<AffiliationGroupOut>), (status = 403, body = ErrorBody)))]
pub async fn list_groups(
    State(state): State<AppState>,
    _: Require<Admin>,
) -> AppResult<Json<Vec<AffiliationGroupOut>>> {
    Ok(Json(group_choices(&state).await?))
}

#[utoipa::path(post, path = "/api/admin/groups", tag = "administration", security(("session" = [])),
    request_body = AffiliationGroupRequest,
    responses((status = 201, body = AffiliationGroupOut), (status = 409, body = ErrorBody), (status = 422)))]
pub async fn create_group(
    State(state): State<AppState>,
    _: Require<Admin>,
    ValidJson(p): ValidJson<AffiliationGroupRequest>,
) -> AppResult<(StatusCode, Json<AffiliationGroupOut>)> {
    ensure_name_available(&state, &p.name, None).await?;
    let group = AffiliationGroup::insert(&state.db, &p.name, p.color.as_deref()).await?;
    Ok((StatusCode::CREATED, Json(AffiliationGroupOut::from(&group))))
}

/// Renomme le groupe et change sa couleur.
#[utoipa::path(patch, path = "/api/admin/groups/{group_id}", tag = "administration", security(("session" = [])),
    params(("group_id" = i32, Path)), request_body = AffiliationGroupRequest,
    responses((status = 200, body = AffiliationGroupOut), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn update_group(
    State(state): State<AppState>,
    _: Require<Admin>,
    Path(group_id): Path<i32>,
    ValidJson(p): ValidJson<AffiliationGroupRequest>,
) -> AppResult<Json<AffiliationGroupOut>> {
    let group = get_group(&state, group_id).await?;
    ensure_name_available(&state, &p.name, Some(group.id)).await?;
    let group =
        AffiliationGroup::update(&state.db, group.id, &p.name, p.color.as_deref())
            .await?;
    Ok(Json(AffiliationGroupOut::from(&group)))
}

#[utoipa::path(delete, path = "/api/admin/groups/{group_id}", tag = "administration", security(("session" = [])),
    params(("group_id" = i32, Path)), responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody)))]
pub async fn delete_group(
    State(state): State<AppState>,
    _: Require<Admin>,
    Path(group_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    let group = get_group(&state, group_id).await?;
    AffiliationGroup::delete(&state.db, group.id).await?;
    Ok(Json(MessageResponse::new("Groupe supprimé.")))
}
