//! Morgue (page Hôpital).

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use utoipa::ToSchema;

use crate::errors::{AppResult, ErrorBody};
use crate::extractors::{Path, ValidJson};
use crate::middleware::auth::{Auth, Forensic, HospitalPage, Require};
use crate::models::morgue::NewMorgueEntry;
use crate::services::morgue::{self, MorgueChanges};
use crate::state::AppState;
use crate::utils::checks::{Checks, Input};
use crate::utils::patch::Patch;
use crate::utils::time::InputDate;
use crate::views::common::MessageResponse;
use crate::views::morgue::{MorgueEntryOut, MorgueOut};

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct MorgueEntryCreate {
    pub death_date: InputDate,
    #[serde(default)]
    pub identity: String,
    #[serde(default)]
    pub cid: String,
    #[serde(default)]
    pub affiliation: String,
    #[serde(default)]
    pub info_shareable: bool,
    #[serde(default)]
    pub emergency_contacts: String,
}

impl Input for MorgueEntryCreate {
    fn prepare(&mut self, checks: &mut Checks) {
        for (field, value, max) in [
            ("identity", &mut self.identity, 120),
            ("cid", &mut self.cid, 32),
            ("affiliation", &mut self.affiliation, 64),
            ("emergency_contacts", &mut self.emergency_contacts, 500),
        ] {
            if checks.max_len(&[field], value, max) {
                *value = value.trim().to_owned();
            }
        }
    }
}

/// La récupération se renseigne après l'ajout ; l'autopsie et le légiste ont
/// leurs propres routes.
#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct MorgueEntryUpdate {
    #[serde(default)]
    #[schema(value_type = Option<String>, format = Date)]
    pub death_date: Patch<InputDate>,
    #[serde(default)]
    pub identity: Option<String>,
    #[serde(default)]
    pub cid: Option<String>,
    #[serde(default)]
    pub affiliation: Option<String>,
    #[serde(default)]
    #[schema(value_type = Option<bool>)]
    pub info_shareable: Patch<bool>,
    #[serde(default)]
    pub emergency_contacts: Option<String>,
    #[serde(default)]
    #[schema(value_type = Option<bool>)]
    pub recoverable: Patch<bool>,
}

impl Input for MorgueEntryUpdate {
    fn prepare(&mut self, checks: &mut Checks) {
        for (field, value, max) in [
            ("identity", &mut self.identity, 120),
            ("cid", &mut self.cid, 32),
            ("affiliation", &mut self.affiliation, 64),
            ("emergency_contacts", &mut self.emergency_contacts, 500),
        ] {
            if let Some(text) = value
                && checks.max_len(&[field], text, max)
            {
                *text = text.trim().to_owned();
            }
        }
        for (field, is_null) in [
            ("death_date", matches!(self.death_date, Patch::Null)),
            ("info_shareable", matches!(self.info_shareable, Patch::Null)),
            ("recoverable", matches!(self.recoverable, Patch::Null)),
        ] {
            if is_null {
                checks.error(
                    &[field],
                    &format!("Le champ {field} ne peut pas être vide."),
                    serde_json::Value::Null,
                );
            }
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct MorgueAutopsyRequest {
    pub done: bool,
}

impl Input for MorgueAutopsyRequest {}

#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct MorgueExaminerRequest {
    #[serde(default)]
    pub examiner_id: Option<i32>,
}

impl Input for MorgueExaminerRequest {}

#[utoipa::path(get, path = "/api/hospital/morgue", tag = "hospital", security(("session" = [])),
    responses((status = 200, body = MorgueOut), (status = 403, body = ErrorBody)))]
pub async fn get_morgue(
    State(state): State<AppState>,
    Require(user, ..): Require<HospitalPage>,
) -> AppResult<Json<MorgueOut>> {
    Ok(Json(morgue::morgue(&state, &user).await?))
}

#[utoipa::path(post, path = "/api/hospital/morgue", tag = "hospital", security(("session" = [])),
    request_body = MorgueEntryCreate, responses((status = 201, body = MorgueEntryOut), (status = 422)))]
pub async fn create_entry(
    State(state): State<AppState>,
    _: Require<HospitalPage>,
    ValidJson(p): ValidJson<MorgueEntryCreate>,
) -> AppResult<(StatusCode, Json<MorgueEntryOut>)> {
    let entry = NewMorgueEntry {
        death_date: p.death_date.0,
        identity: p.identity,
        cid: p.cid,
        affiliation: p.affiliation,
        info_shareable: p.info_shareable,
        emergency_contacts: p.emergency_contacts,
    };
    Ok((
        StatusCode::CREATED,
        Json(morgue::create_entry(&state, entry).await?),
    ))
}

#[utoipa::path(patch, path = "/api/hospital/morgue/{entry_id}", tag = "hospital", security(("session" = [])),
    params(("entry_id" = i32, Path)), request_body = MorgueEntryUpdate,
    responses((status = 200, body = MorgueEntryOut), (status = 404, body = ErrorBody), (status = 422)))]
pub async fn update_entry(
    State(state): State<AppState>,
    _: Require<HospitalPage>,
    Path(entry_id): Path<i32>,
    ValidJson(p): ValidJson<MorgueEntryUpdate>,
) -> AppResult<Json<MorgueEntryOut>> {
    let changes = MorgueChanges {
        death_date: p.death_date.into_value().map(|d| d.0),
        identity: p.identity,
        cid: p.cid,
        affiliation: p.affiliation,
        info_shareable: p.info_shareable.into_value(),
        emergency_contacts: p.emergency_contacts,
        recoverable: p.recoverable.into_value(),
    };
    Ok(Json(morgue::update_entry(&state, entry_id, changes).await?))
}

/// Déclare l'autopsie faite ou non (légistes, Direction, EM).
#[utoipa::path(put, path = "/api/hospital/morgue/{entry_id}/autopsy", tag = "hospital", security(("session" = [])),
    params(("entry_id" = i32, Path)), request_body = MorgueAutopsyRequest,
    responses((status = 200, body = MorgueEntryOut), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn set_autopsy(
    State(state): State<AppState>,
    _: Require<HospitalPage>,
    Auth(user): Auth,
    Path(entry_id): Path<i32>,
    ValidJson(p): ValidJson<MorgueAutopsyRequest>,
) -> AppResult<Json<MorgueEntryOut>> {
    Ok(Json(
        morgue::set_autopsy(&state, entry_id, p.done, &user).await?,
    ))
}

/// Change le légiste du défunt (légistes, Direction, EM).
#[utoipa::path(put, path = "/api/hospital/morgue/{entry_id}/examiner", tag = "hospital", security(("session" = [])),
    params(("entry_id" = i32, Path)), request_body = MorgueExaminerRequest,
    responses((status = 200, body = MorgueEntryOut), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn set_examiner(
    State(state): State<AppState>,
    _: Require<HospitalPage>,
    Auth(user): Auth,
    Path(entry_id): Path<i32>,
    ValidJson(p): ValidJson<MorgueExaminerRequest>,
) -> AppResult<Json<MorgueEntryOut>> {
    Ok(Json(
        morgue::set_examiner(&state, entry_id, p.examiner_id, &user).await?,
    ))
}

/// Incinère le corps (médecins légistes, après l'autopsie).
#[utoipa::path(post, path = "/api/hospital/morgue/{entry_id}/incinerate", tag = "hospital", security(("session" = [])),
    params(("entry_id" = i32, Path)),
    responses((status = 200, body = MorgueEntryOut), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn incinerate_entry(
    State(state): State<AppState>,
    _: Require<HospitalPage>,
    _: Require<Forensic>,
    Path(entry_id): Path<i32>,
) -> AppResult<Json<MorgueEntryOut>> {
    Ok(Json(morgue::incinerate(&state, entry_id).await?))
}

/// Met le corps en cercueil (médecins légistes, après l'autopsie).
#[utoipa::path(post, path = "/api/hospital/morgue/{entry_id}/coffin", tag = "hospital", security(("session" = [])),
    params(("entry_id" = i32, Path)),
    responses((status = 200, body = MorgueEntryOut), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn coffin_entry(
    State(state): State<AppState>,
    _: Require<HospitalPage>,
    _: Require<Forensic>,
    Path(entry_id): Path<i32>,
) -> AppResult<Json<MorgueEntryOut>> {
    Ok(Json(morgue::coffin(&state, entry_id).await?))
}

#[utoipa::path(delete, path = "/api/hospital/morgue/{entry_id}", tag = "hospital", security(("session" = [])),
    params(("entry_id" = i32, Path)), responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody)))]
pub async fn delete_entry(
    State(state): State<AppState>,
    _: Require<HospitalPage>,
    Path(entry_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    morgue::delete_entry(&state, entry_id).await?;
    Ok(Json(MessageResponse::new("Défunt retiré de la morgue.")))
}
