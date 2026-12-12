//! Gestion de crise (page Crise).

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::Value;
use utoipa::ToSchema;

use crate::controllers::hospital::ensure_can_admit;
use crate::errors::{AppResult, ErrorBody};
use crate::extractors::{Path, ValidJson};
use crate::middleware::auth::{Auth, CrisisPage, Require};
use crate::services::crisis::{self, NewVictim, VictimChanges};
use crate::state::AppState;
use crate::utils::checks::{Checks, Input};
use crate::utils::patch::Patch;
use crate::views::common::MessageResponse;
use crate::views::crisis::{CrisisLiveOut, CrisisOut, CrisisVictimOut};

/// Remplace l'équipe : le Primo Intervenant (ou aucun) et ses assistants.
#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CrisisTeamRequest {
    #[serde(default)]
    pub primo_id: Option<i32>,
    #[serde(default)]
    pub helper_ids: Vec<i32>,
}

impl Input for CrisisTeamRequest {}

#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CrisisZipRequest {
    #[serde(default)]
    pub zip_code: Option<String>,
}

impl Input for CrisisZipRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        if let Some(zip) = &self.zip_code
            && !checks.max_len(&["zip_code"], zip, 16)
        {
            return;
        }
        self.zip_code = self
            .zip_code
            .as_deref()
            .map(str::trim)
            .filter(|z| !z.is_empty())
            .map(str::to_owned);
    }
}

#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CrisisVictimCreate {
    #[serde(default)]
    pub full_name: String,
    #[serde(default)]
    pub affiliation: String,
    #[serde(default)]
    pub coma: bool,
    #[serde(default)]
    pub severe: bool,
    #[serde(default)]
    pub unconscious: bool,
    #[serde(default)]
    pub injuries: String,
}

impl Input for CrisisVictimCreate {
    fn prepare(&mut self, checks: &mut Checks) {
        for (field, value, max) in [
            ("full_name", &mut self.full_name, 120),
            ("affiliation", &mut self.affiliation, 64),
            ("injuries", &mut self.injuries, 500),
        ] {
            if checks.max_len(&[field], value, max) {
                *value = value.trim().to_owned();
            }
        }
    }
}

/// Champs facultatifs : seuls ceux envoyés changent. `arrived` coche ou
/// décoche l'arrivée à l'hôpital (heure prise par le serveur).
#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CrisisVictimUpdate {
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub full_name: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub affiliation: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<bool>)]
    pub coma: Patch<bool>,
    #[serde(default)]
    #[schema(value_type = Option<bool>)]
    pub severe: Patch<bool>,
    #[serde(default)]
    #[schema(value_type = Option<bool>)]
    pub unconscious: Patch<bool>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub injuries: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub repatriating_doctor: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub treating_doctor: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<bool>)]
    pub arrived: Patch<bool>,
    #[serde(default)]
    #[schema(value_type = Option<bool>)]
    pub care_done: Patch<bool>,
    #[serde(default)]
    #[schema(value_type = Option<bool>)]
    pub channel_added: Patch<bool>,
    /// `null` : le blessé quitte son lit.
    #[serde(default)]
    #[schema(value_type = Option<i32>)]
    pub bed_id: Patch<i32>,
}

impl Input for CrisisVictimUpdate {
    fn prepare(&mut self, checks: &mut Checks) {
        for (field, value, max) in [
            ("full_name", &mut self.full_name, 120),
            ("affiliation", &mut self.affiliation, 64),
            ("injuries", &mut self.injuries, 500),
            ("repatriating_doctor", &mut self.repatriating_doctor, 120),
            ("treating_doctor", &mut self.treating_doctor, 120),
        ] {
            match value {
                Patch::Null => checks.error(
                    &[field],
                    "Ce champ ne peut pas être vide ; envoyez une chaîne vide.",
                    Value::Null,
                ),
                Patch::Value(text) => {
                    if checks.max_len(&[field], text, max) {
                        *text = text.trim().to_owned();
                    }
                }
                Patch::Missing => {}
            }
        }
        for (field, is_null) in [
            ("coma", matches!(self.coma, Patch::Null)),
            ("severe", matches!(self.severe, Patch::Null)),
            ("unconscious", matches!(self.unconscious, Patch::Null)),
            ("arrived", matches!(self.arrived, Patch::Null)),
            ("care_done", matches!(self.care_done, Patch::Null)),
            ("channel_added", matches!(self.channel_added, Patch::Null)),
        ] {
            if is_null {
                checks.error(
                    &[field],
                    &format!("Le champ {field} ne peut pas être vide."),
                    Value::Null,
                );
            }
        }
    }
}

#[utoipa::path(get, path = "/api/crisis", tag = "crisis", security(("session" = [])),
    responses((status = 200, body = CrisisOut), (status = 403, body = ErrorBody)))]
pub async fn get_crisis(
    State(state): State<AppState>,
    _: Require<CrisisPage>,
) -> AppResult<Json<CrisisOut>> {
    Ok(Json(crisis::crisis(&state).await?))
}

/// Crise en cours ou non, pour la pastille du menu : ouvert à tout compte
/// connecté, même sans accès à la page Crise (aucun détail n'est donné).
#[utoipa::path(get, path = "/api/crisis/live", tag = "crisis", security(("session" = [])),
    responses((status = 200, body = CrisisLiveOut), (status = 401, body = ErrorBody)))]
pub async fn get_live(
    State(state): State<AppState>,
    _: Auth,
) -> AppResult<Json<CrisisLiveOut>> {
    let live = crate::models::crisis::CrisisVictim::any_uncared(&state.db).await?;
    Ok(Json(CrisisLiveOut {
        live,
    }))
}

/// Remplace l'équipe ; un nouveau Primo est affecté à l'intervention « Primo ».
#[utoipa::path(put, path = "/api/crisis/team", tag = "crisis", security(("session" = [])),
    request_body = CrisisTeamRequest, responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody)))]
pub async fn set_team(
    State(state): State<AppState>,
    _: Require<CrisisPage>,
    ValidJson(p): ValidJson<CrisisTeamRequest>,
) -> AppResult<Json<MessageResponse>> {
    crisis::set_team(&state, p.primo_id, &p.helper_ids).await?;
    Ok(Json(MessageResponse::new("Équipe de crise mise à jour.")))
}

/// Code postal de la crise, repris sur l'intervention « Primo ».
#[utoipa::path(put, path = "/api/crisis/zip", tag = "crisis", security(("session" = [])),
    request_body = CrisisZipRequest, responses((status = 200, body = MessageResponse), (status = 422)))]
pub async fn set_zip(
    State(state): State<AppState>,
    _: Require<CrisisPage>,
    ValidJson(p): ValidJson<CrisisZipRequest>,
) -> AppResult<Json<MessageResponse>> {
    crisis::set_zip(&state, p.zip_code).await?;
    Ok(Json(MessageResponse::new("Code postal de la crise mis à jour.")))
}

#[utoipa::path(post, path = "/api/crisis/victims", tag = "crisis", security(("session" = [])),
    request_body = CrisisVictimCreate, responses((status = 201, body = CrisisVictimOut), (status = 422)))]
pub async fn create_victim(
    State(state): State<AppState>,
    _: Require<CrisisPage>,
    ValidJson(p): ValidJson<CrisisVictimCreate>,
) -> AppResult<(StatusCode, Json<CrisisVictimOut>)> {
    let victim = crisis::create_victim(
        &state,
        NewVictim {
            full_name: p.full_name,
            affiliation: p.affiliation,
            coma: p.coma,
            severe: p.severe,
            unconscious: p.unconscious,
            injuries: p.injuries,
        },
    )
    .await?;
    Ok((StatusCode::CREATED, Json(CrisisVictimOut::from(&victim))))
}

/// Modifie un blessé (un spectateur a besoin de « Prendre en charge les blessés »).
#[utoipa::path(patch, path = "/api/crisis/victims/{victim_id}", tag = "crisis", security(("session" = [])),
    params(("victim_id" = i32, Path)), request_body = CrisisVictimUpdate,
    responses((status = 200, body = CrisisVictimOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody), (status = 422)))]
pub async fn update_victim(
    State(state): State<AppState>,
    Require(user, ..): Require<CrisisPage>,
    Path(victim_id): Path<i32>,
    ValidJson(p): ValidJson<CrisisVictimUpdate>,
) -> AppResult<Json<CrisisVictimOut>> {
    ensure_can_admit(&user)?;
    let changes = VictimChanges {
        full_name: p.full_name.into_value(),
        affiliation: p.affiliation.into_value(),
        coma: p.coma.into_value(),
        severe: p.severe.into_value(),
        unconscious: p.unconscious.into_value(),
        injuries: p.injuries.into_value(),
        repatriating_doctor: p.repatriating_doctor.into_value(),
        treating_doctor: p.treating_doctor.into_value(),
        arrived: p.arrived.into_value(),
        care_done: p.care_done.into_value(),
        channel_added: p.channel_added.into_value(),
        bed_id: p.bed_id.is_set().then(|| p.bed_id.into_value()),
    };
    let victim = crisis::update_victim(&state, victim_id, changes, &user).await?;
    Ok(Json(CrisisVictimOut::from(&victim)))
}

#[utoipa::path(delete, path = "/api/crisis/victims/{victim_id}", tag = "crisis", security(("session" = [])),
    params(("victim_id" = i32, Path)), responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody)))]
pub async fn delete_victim(
    State(state): State<AppState>,
    _: Require<CrisisPage>,
    Path(victim_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    crisis::delete_victim(&state, victim_id).await?;
    Ok(Json(MessageResponse::new("Blessé retiré de la liste.")))
}

/// Tempête : réinitialise la crise.
#[utoipa::path(post, path = "/api/crisis/reset", tag = "crisis", security(("session" = [])),
    responses((status = 200, body = MessageResponse)))]
pub async fn reset_crisis(
    State(state): State<AppState>,
    _: Require<CrisisPage>,
) -> AppResult<Json<MessageResponse>> {
    crisis::reset_crisis(&state).await?;
    Ok(Json(MessageResponse::new("Crise réinitialisée.")))
}
