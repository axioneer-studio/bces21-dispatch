//! Liens importants du Dispatch (Administration › Liens). Le Dispatch les reçoit
//! avec son état ; le logo du site est récupéré à l'enregistrement.

use axum::Json;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use url::Url;
use utoipa::{IntoParams, ToSchema};

use crate::errors::{AppError, AppResult, ErrorBody};
use crate::extractors::{Path, Query, ValidJson};
use crate::middleware::auth::{Admin, Auth, Require};
use crate::models::dispatch_link::DispatchLink;
use crate::services::dispatch::push_snapshot;
use crate::services::site_logo::fetch_logos;
use crate::state::AppState;
use crate::utils::checks::{Checks, Input};
use crate::utils::fields::clean_required;
use crate::views::common::MessageResponse;
use crate::views::dispatch::DispatchLinkOut;

const MAX_LINKS: usize = 30;

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DispatchLinkRequest {
    pub title: String,
    /// Adresse web ; `https://` est ajouté s'il manque.
    pub url: String,
}

/// Adresse `http(s)` normalisée, sans identifiants.
fn web_address(text: &str) -> Option<String> {
    let text = text.trim();
    let address = if text.contains("://") {
        Url::parse(text)
    } else {
        Url::parse(&format!("https://{text}"))
    }
    .ok()?;
    let valid = matches!(address.scheme(), "http" | "https")
        && address.username().is_empty()
        && address.password().is_none();
    valid.then(|| address.into())
}

impl Input for DispatchLinkRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        if checks.length(&["title"], &self.title, 1, 64) {
            clean_required(checks, &["title"], &mut self.title, "Le titre");
        }
        if checks.length(&["url"], &self.url, 1, 2000) {
            match web_address(&self.url) {
                Some(url) => self.url = url,
                None => checks.error(
                    &["url"],
                    "L’adresse doit être un lien web (https://…).",
                    self.url.as_str(),
                ),
            }
        }
    }
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct MoveLinkParams {
    /// `-1` (vers le haut) ou `1` (vers le bas).
    pub direction: i32,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct LogoParams {
    /// `true` : logo pour un thème clair.
    #[serde(default)]
    pub light: bool,
}

fn not_found() -> AppError {
    AppError::not_found("Lien introuvable.")
}

async fn find(state: &AppState, id: i32) -> AppResult<DispatchLink> {
    DispatchLink::find(&state.db, id).await?.ok_or_else(not_found)
}

async fn ordered(state: &AppState) -> AppResult<Json<Vec<DispatchLinkOut>>> {
    let links = DispatchLink::all(&state.db).await?;
    Ok(Json(links.iter().map(DispatchLinkOut::from).collect()))
}

#[utoipa::path(get, path = "/api/admin/dispatch-links", tag = "administration", security(("session" = [])),
    responses((status = 200, body = [DispatchLinkOut]), (status = 403, body = ErrorBody)))]
pub async fn list_links(
    State(state): State<AppState>,
    _: Require<Admin>,
) -> AppResult<Json<Vec<DispatchLinkOut>>> {
    ordered(&state).await
}

/// Ajoute un lien ; sans logo si le site n'en donne pas.
#[utoipa::path(post, path = "/api/admin/dispatch-links", tag = "administration", security(("session" = [])),
    request_body = DispatchLinkRequest,
    responses((status = 201, body = DispatchLinkOut), (status = 409, body = ErrorBody), (status = 422)))]
pub async fn create_link(
    State(state): State<AppState>,
    _: Require<Admin>,
    ValidJson(p): ValidJson<DispatchLinkRequest>,
) -> AppResult<(StatusCode, Json<DispatchLinkOut>)> {
    if DispatchLink::all(&state.db).await?.len() >= MAX_LINKS {
        return Err(AppError::conflict(format!("{MAX_LINKS} liens au plus.")));
    }
    let logos = fetch_logos(&p.url).await;
    let link = DispatchLink::insert(&state.db, &p.title, &p.url, logos.as_ref()).await?;
    push_snapshot(&state).await;
    Ok((StatusCode::CREATED, Json(DispatchLinkOut::from(&link))))
}

/// Titre et adresse ; le logo est repris si l'adresse change.
#[utoipa::path(patch, path = "/api/admin/dispatch-links/{link_id}", tag = "administration", security(("session" = [])),
    params(("link_id" = i32, Path)), request_body = DispatchLinkRequest,
    responses((status = 200, body = DispatchLinkOut), (status = 404, body = ErrorBody), (status = 422)))]
pub async fn update_link(
    State(state): State<AppState>,
    _: Require<Admin>,
    Path(link_id): Path<i32>,
    ValidJson(p): ValidJson<DispatchLinkRequest>,
) -> AppResult<Json<DispatchLinkOut>> {
    let previous = find(&state, link_id).await?;
    DispatchLink::update(&state.db, link_id, &p.title, &p.url).await?;
    if previous.url != p.url {
        let logos = fetch_logos(&p.url).await;
        DispatchLink::set_logo(&state.db, link_id, &p.url, logos.as_ref()).await?;
    }
    push_snapshot(&state).await;
    Ok(Json(DispatchLinkOut::from(&find(&state, link_id).await?)))
}

/// Récupère de nouveau le logo du site ; l'ancien reste s'il est introuvable.
#[utoipa::path(post, path = "/api/admin/dispatch-links/{link_id}/logo", tag = "administration", security(("session" = [])),
    params(("link_id" = i32, Path)),
    responses((status = 200, body = DispatchLinkOut), (status = 404, body = ErrorBody), (status = 502, body = ErrorBody)))]
pub async fn refresh_logo(
    State(state): State<AppState>,
    _: Require<Admin>,
    Path(link_id): Path<i32>,
) -> AppResult<Json<DispatchLinkOut>> {
    let link = find(&state, link_id).await?;
    let logos = fetch_logos(&link.url)
        .await
        .ok_or_else(|| AppError::bad_gateway("Aucun logo trouvé sur ce site."))?;
    DispatchLink::set_logo(&state.db, link_id, &link.url, Some(&logos)).await?;
    push_snapshot(&state).await;
    Ok(Json(DispatchLinkOut::from(&find(&state, link_id).await?)))
}

/// Déplace le lien d'un cran ; renvoie la liste dans son nouvel ordre.
#[utoipa::path(post, path = "/api/admin/dispatch-links/{link_id}/move", tag = "administration", security(("session" = [])),
    params(("link_id" = i32, Path), MoveLinkParams),
    responses((status = 200, body = [DispatchLinkOut]), (status = 404, body = ErrorBody), (status = 422)))]
pub async fn move_link(
    State(state): State<AppState>,
    _: Require<Admin>,
    Path(link_id): Path<i32>,
    Query(params): Query<MoveLinkParams>,
) -> AppResult<Json<Vec<DispatchLinkOut>>> {
    let mut links = DispatchLink::all(&state.db).await?;
    let index = links.iter().position(|l| l.id == link_id).ok_or_else(not_found)?;
    let target = match params.direction {
        -1 => index.checked_sub(1),
        1 => Some(index + 1).filter(|target| *target < links.len()),
        _ => return Err(AppError::unprocessable("La direction doit être -1 ou 1.")),
    };
    if let Some(target) = target {
        links.swap(index, target);
        let mut tx = state.db.begin().await?;
        for (order, link) in links.iter().enumerate() {
            DispatchLink::set_order(&mut *tx, link.id, order as i32).await?;
        }
        tx.commit().await?;
        push_snapshot(&state).await;
    }
    ordered(&state).await
}

#[utoipa::path(delete, path = "/api/admin/dispatch-links/{link_id}", tag = "administration", security(("session" = [])),
    params(("link_id" = i32, Path)),
    responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody)))]
pub async fn delete_link(
    State(state): State<AppState>,
    _: Require<Admin>,
    Path(link_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    if !DispatchLink::delete(&state.db, link_id).await? {
        return Err(not_found());
    }
    push_snapshot(&state).await;
    Ok(Json(MessageResponse::new("Lien supprimé.")))
}

/// Logo PNG du lien. L'adresse change avec lui (`?v=`) : gardé en cache.
#[utoipa::path(get, path = "/api/dispatch/links/{link_id}/logo", tag = "dispatch", security(("session" = [])),
    params(("link_id" = i32, Path), LogoParams),
    responses((status = 200, content_type = "image/png", body = Vec<u8>), (status = 404, body = ErrorBody)))]
pub async fn get_logo(
    State(state): State<AppState>,
    _: Auth,
    Path(link_id): Path<i32>,
    Query(params): Query<LogoParams>,
) -> AppResult<Response> {
    let logo = DispatchLink::logo(&state.db, link_id, params.light)
        .await?
        .ok_or_else(|| AppError::not_found("Aucun logo."))?;
    Ok((
        [
            (header::CONTENT_TYPE, "image/png"),
            (header::CACHE_CONTROL, "private, max-age=31536000, immutable"),
        ],
        logo,
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_web_links() {
        assert_eq!(web_address(" example.com ").unwrap(), "https://example.com/");
        assert_eq!(web_address("http://a.fr/b?c=d#e").unwrap(), "http://a.fr/b?c=d#e");
        for bad in [
            "javascript:alert(1)",
            "javascript://x/%0aalert(1)",
            "ftp://a.fr",
            "https://user:pass@a.fr/",
            "deux mots",
        ] {
            assert!(web_address(bad).is_none(), "{bad}");
        }
    }
}
