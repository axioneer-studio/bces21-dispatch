//! Page Stock : articles, entreprises, emplacements, poches de sang et commandes.
//!
//! Toute la page demande l'accès « stock » ; la gestion (articles,
//! entreprises, commandes…) demande en plus le droit Stock.

pub mod requests;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;

use crate::controllers::fleet::requests::FleetRepairRequest;
use crate::errors::{AppError, AppResult, ErrorBody, ValidationIssue};
use crate::extractors::{Path, ValidJson};
use crate::middleware::auth::{Require, StockManager, StockPage};
use crate::services::stock;
use crate::state::AppState;
use crate::views::common::MessageResponse;
use crate::views::dispatch::FleetRepairOut;
use crate::views::stock::{
    BloodBagBatchOut, BloodDestructionOut, BloodSettingsOut, StockCompanyOut,
    StockItemOut, StockLocationOut, StockOrderOut, StockPageOut, StockPriceGroupOut,
    StockStaleOut,
};
use requests::{
    BloodBagBatchRequest, BloodDestroyerRequest, BloodDestructionCreate,
    BloodDonationRequest, BloodWindowRequest, LOCATIONS, StockCompanyRequest,
    StockCurrentRequest, StockItemRequest, StockLocationRequest, StockOrderApplyRequest,
    StockOrderCreate, StockOrderStatusRequest, StockPriceGroupRequest,
    StockReorderRequest, StockSortRequest,
};

/// Clé d'emplacement en chemin (`Literal["frigo", "placard", "sang"]`).
fn check_location_key(key: &str) -> AppResult<()> {
    if LOCATIONS.contains(&key) {
        return Ok(());
    }
    Err(AppError::Validation(vec![ValidationIssue::new(
        "literal_error",
        vec!["path".into(), "key".into()],
        "Input should be 'frigo', 'placard' or 'sang'",
        key.into(),
    )]))
}

#[utoipa::path(get, path = "/api/stock", tag = "stock", security(("session" = [])),
    responses((status = 200, body = StockPageOut), (status = 403, body = ErrorBody)))]
pub async fn get_page(
    State(state): State<AppState>,
    Require(user, ..): Require<StockPage>,
) -> AppResult<Json<StockPageOut>> {
    Ok(Json(stock::page(&state, &user).await?))
}

/// Emplacements sans mise à jour depuis plus de 24 h (pastille du menu).
#[utoipa::path(get, path = "/api/stock/stale", tag = "stock", security(("session" = [])),
    responses((status = 200, body = StockStaleOut), (status = 403, body = ErrorBody)))]
pub async fn get_stale(
    State(state): State<AppState>,
    _: Require<StockPage>,
) -> AppResult<Json<StockStaleOut>> {
    Ok(Json(stock::stale_locations(&state).await?))
}

// --- Groupes de prix de gros ---

#[utoipa::path(post, path = "/api/stock/price-groups", tag = "stock", security(("session" = [])),
    request_body = StockPriceGroupRequest,
    responses((status = 201, body = StockPriceGroupOut), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422)))]
pub async fn create_price_group(
    State(state): State<AppState>,
    _: Require<StockPage>,
    _: Require<StockManager>,
    ValidJson(p): ValidJson<StockPriceGroupRequest>,
) -> AppResult<(StatusCode, Json<StockPriceGroupOut>)> {
    Ok((
        StatusCode::CREATED,
        Json(stock::create_price_group(&state, &p.name, p.threshold).await?),
    ))
}

#[utoipa::path(put, path = "/api/stock/price-groups/{group_id}", tag = "stock", security(("session" = [])),
    params(("group_id" = i32, Path)), request_body = StockPriceGroupRequest,
    responses((status = 200, body = StockPriceGroupOut), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn update_price_group(
    State(state): State<AppState>,
    _: Require<StockPage>,
    _: Require<StockManager>,
    Path(group_id): Path<i32>,
    ValidJson(p): ValidJson<StockPriceGroupRequest>,
) -> AppResult<Json<StockPriceGroupOut>> {
    Ok(Json(stock::update_price_group(&state, group_id, &p.name, p.threshold).await?))
}

#[utoipa::path(delete, path = "/api/stock/price-groups/{group_id}", tag = "stock", security(("session" = [])),
    params(("group_id" = i32, Path)), responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody)))]
pub async fn delete_price_group(
    State(state): State<AppState>,
    _: Require<StockPage>,
    _: Require<StockManager>,
    Path(group_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    stock::delete_price_group(&state, group_id).await?;
    Ok(Json(MessageResponse::new("Groupe de prix de gros supprimé.")))
}

// --- Entreprises ---

#[utoipa::path(post, path = "/api/stock/companies", tag = "stock", security(("session" = [])),
    request_body = StockCompanyRequest,
    responses((status = 201, body = StockCompanyOut), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422)))]
pub async fn create_company(
    State(state): State<AppState>,
    _: Require<StockPage>,
    _: Require<StockManager>,
    ValidJson(p): ValidJson<StockCompanyRequest>,
) -> AppResult<(StatusCode, Json<StockCompanyOut>)> {
    Ok((
        StatusCode::CREATED,
        Json(
            stock::create_company(
                &state,
                &p.name,
                &p.logo_url,
                p.orderable,
                p.fleet_repair,
            )
            .await?,
        ),
    ))
}

#[utoipa::path(put, path = "/api/stock/companies/{company_id}", tag = "stock", security(("session" = [])),
    params(("company_id" = i32, Path)), request_body = StockCompanyRequest,
    responses((status = 200, body = StockCompanyOut), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn update_company(
    State(state): State<AppState>,
    _: Require<StockPage>,
    _: Require<StockManager>,
    Path(company_id): Path<i32>,
    ValidJson(p): ValidJson<StockCompanyRequest>,
) -> AppResult<Json<StockCompanyOut>> {
    Ok(Json(
        stock::update_company(
            &state,
            company_id,
            &p.name,
            &p.logo_url,
            p.orderable,
            p.fleet_repair,
        )
        .await?,
    ))
}

#[utoipa::path(delete, path = "/api/stock/companies/{company_id}", tag = "stock", security(("session" = [])),
    params(("company_id" = i32, Path)), responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody)))]
pub async fn delete_company(
    State(state): State<AppState>,
    _: Require<StockPage>,
    _: Require<StockManager>,
    Path(company_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    stock::delete_company(&state, company_id).await?;
    Ok(Json(MessageResponse::new("Entreprise supprimée.")))
}

// --- Articles ---

#[utoipa::path(post, path = "/api/stock/items", tag = "stock", security(("session" = [])),
    request_body = StockItemRequest,
    responses((status = 201, body = StockItemOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 422)))]
pub async fn create_item(
    State(state): State<AppState>,
    _: Require<StockPage>,
    Require(user, ..): Require<StockManager>,
    ValidJson(p): ValidJson<StockItemRequest>,
) -> AppResult<(StatusCode, Json<StockItemOut>)> {
    Ok((StatusCode::CREATED, Json(stock::create_item(&state, p.into(), &user).await?)))
}

/// Nouvel ordre des articles d'un emplacement.
#[utoipa::path(put, path = "/api/stock/items/order", tag = "stock", security(("session" = [])),
    request_body = StockReorderRequest,
    responses((status = 200, body = MessageResponse), (status = 409, body = ErrorBody), (status = 422)))]
pub async fn reorder_items(
    State(state): State<AppState>,
    _: Require<StockPage>,
    _: Require<StockManager>,
    ValidJson(p): ValidJson<StockReorderRequest>,
) -> AppResult<Json<MessageResponse>> {
    stock::reorder_items(&state, &p.location, &p.item_ids).await?;
    Ok(Json(MessageResponse::new("Ordre enregistré.")))
}

/// Trie les articles d'un emplacement par ordre alphabétique.
#[utoipa::path(post, path = "/api/stock/items/sort", tag = "stock", security(("session" = [])),
    request_body = StockSortRequest, responses((status = 200, body = MessageResponse), (status = 422)))]
pub async fn sort_items(
    State(state): State<AppState>,
    _: Require<StockPage>,
    _: Require<StockManager>,
    ValidJson(p): ValidJson<StockSortRequest>,
) -> AppResult<Json<MessageResponse>> {
    stock::sort_items(&state, &p.location).await?;
    Ok(Json(MessageResponse::new("Articles triés par ordre alphabétique.")))
}

#[utoipa::path(put, path = "/api/stock/items/{item_id}", tag = "stock", security(("session" = [])),
    params(("item_id" = i32, Path)), request_body = StockItemRequest,
    responses((status = 200, body = StockItemOut), (status = 404, body = ErrorBody), (status = 422)))]
pub async fn update_item(
    State(state): State<AppState>,
    _: Require<StockPage>,
    Require(user, ..): Require<StockManager>,
    Path(item_id): Path<i32>,
    ValidJson(p): ValidJson<StockItemRequest>,
) -> AppResult<Json<StockItemOut>> {
    Ok(Json(stock::update_item(&state, item_id, p.into(), &user).await?))
}

#[utoipa::path(delete, path = "/api/stock/items/{item_id}", tag = "stock", security(("session" = [])),
    params(("item_id" = i32, Path)),
    responses((status = 200, body = MessageResponse), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn delete_item(
    State(state): State<AppState>,
    _: Require<StockPage>,
    _: Require<StockManager>,
    Path(item_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    stock::delete_item(&state, item_id).await?;
    Ok(Json(MessageResponse::new("Article supprimé.")))
}

/// Mise à jour rapide du stock actuel (ouverte à toute la page).
#[utoipa::path(patch, path = "/api/stock/items/{item_id}/current", tag = "stock", security(("session" = [])),
    params(("item_id" = i32, Path)), request_body = StockCurrentRequest,
    responses((status = 200, body = StockItemOut), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn set_current_stock(
    State(state): State<AppState>,
    Require(user, ..): Require<StockPage>,
    Path(item_id): Path<i32>,
    ValidJson(p): ValidJson<StockCurrentRequest>,
) -> AppResult<Json<StockItemOut>> {
    Ok(Json(stock::set_current_stock(&state, item_id, p.current_stock, &user).await?))
}

// --- Emplacements ---

#[utoipa::path(put, path = "/api/stock/locations/{key}", tag = "stock", security(("session" = [])),
    params(("key" = String, Path, description = "frigo, placard ou sang")), request_body = StockLocationRequest,
    responses((status = 200, body = StockLocationOut), (status = 404, body = ErrorBody), (status = 422)))]
pub async fn update_location(
    State(state): State<AppState>,
    _: Require<StockPage>,
    _: Require<StockManager>,
    Path(key): Path<String>,
    ValidJson(p): ValidJson<StockLocationRequest>,
) -> AppResult<Json<StockLocationOut>> {
    check_location_key(&key)?;
    Ok(Json(stock::update_location(&state, &key, p.capacity_kg).await?))
}

/// Note l'heure du dernier inventaire de l'emplacement.
#[utoipa::path(post, path = "/api/stock/locations/{key}/updated", tag = "stock", security(("session" = [])),
    params(("key" = String, Path, description = "frigo, placard ou sang")),
    responses((status = 200, body = StockLocationOut), (status = 404, body = ErrorBody), (status = 422)))]
pub async fn mark_location_updated(
    State(state): State<AppState>,
    Require(user, ..): Require<StockPage>,
    Path(key): Path<String>,
) -> AppResult<Json<StockLocationOut>> {
    check_location_key(&key)?;
    Ok(Json(stock::mark_location_updated(&state, &key, &user).await?))
}

// --- Poches de sang ---

/// Un lot par date de péremption : la quantité remplace celle du lot ; 0 le retire.
#[utoipa::path(post, path = "/api/stock/blood-batches", tag = "stock", security(("session" = [])),
    request_body = BloodBagBatchRequest, responses((status = 200, body = BloodBagBatchOut), (status = 422)))]
pub async fn upsert_blood_batch(
    State(state): State<AppState>,
    Require(user, ..): Require<StockPage>,
    ValidJson(p): ValidJson<BloodBagBatchRequest>,
) -> AppResult<Json<BloodBagBatchOut>> {
    Ok(Json(stock::upsert_blood_batch(&state, p.expires_on, p.quantity, &user).await?))
}

#[utoipa::path(put, path = "/api/stock/blood-batches/{batch_id}", tag = "stock", security(("session" = [])),
    params(("batch_id" = i32, Path)), request_body = BloodBagBatchRequest,
    responses((status = 200, body = BloodBagBatchOut), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn update_blood_batch(
    State(state): State<AppState>,
    Require(user, ..): Require<StockPage>,
    Path(batch_id): Path<i32>,
    ValidJson(p): ValidJson<BloodBagBatchRequest>,
) -> AppResult<Json<BloodBagBatchOut>> {
    Ok(Json(
        stock::update_blood_batch(&state, batch_id, p.expires_on, p.quantity, &user)
            .await?,
    ))
}

#[utoipa::path(delete, path = "/api/stock/blood-batches/{batch_id}", tag = "stock", security(("session" = [])),
    params(("batch_id" = i32, Path)), responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody)))]
pub async fn delete_blood_batch(
    State(state): State<AppState>,
    _: Require<StockPage>,
    Path(batch_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    stock::delete_blood_batch(&state, batch_id).await?;
    Ok(Json(MessageResponse::new("Lot supprimé.")))
}

/// Recalage de la liste des poches.
#[utoipa::path(put, path = "/api/stock/blood/window", tag = "stock", security(("session" = [])),
    request_body = BloodWindowRequest,
    responses((status = 200, body = BloodSettingsOut), (status = 403, body = ErrorBody), (status = 422)))]
pub async fn set_blood_window(
    State(state): State<AppState>,
    Require(user, ..): Require<StockPage>,
    ValidJson(p): ValidJson<BloodWindowRequest>,
) -> AppResult<Json<BloodSettingsOut>> {
    Ok(Json(stock::set_blood_window(&state, p.start, &user).await?))
}

/// Entreprise qui détruit les poches périmées, et prix par poche.
#[utoipa::path(put, path = "/api/stock/blood/destroyer", tag = "stock", security(("session" = [])),
    request_body = BloodDestroyerRequest,
    responses((status = 200, body = BloodSettingsOut), (status = 404, body = ErrorBody), (status = 422)))]
pub async fn set_blood_destroyer(
    State(state): State<AppState>,
    _: Require<StockPage>,
    _: Require<StockManager>,
    ValidJson(p): ValidJson<BloodDestroyerRequest>,
) -> AppResult<Json<BloodSettingsOut>> {
    Ok(Json(stock::set_blood_destroyer(&state, p.company_id, p.price_per_bag).await?))
}

/// Seuil de dons au LSES.
#[utoipa::path(put, path = "/api/stock/blood/donation", tag = "stock", security(("session" = [])),
    request_body = BloodDonationRequest, responses((status = 200, body = BloodSettingsOut), (status = 422)))]
pub async fn set_blood_donation(
    State(state): State<AppState>,
    _: Require<StockPage>,
    _: Require<StockManager>,
    ValidJson(p): ValidJson<BloodDonationRequest>,
) -> AppResult<Json<BloodSettingsOut>> {
    Ok(Json(stock::set_blood_donation(&state, p.threshold).await?))
}

/// Sort du stock les poches périmées les plus anciennes, « En attente ».
#[utoipa::path(post, path = "/api/stock/blood/destructions", tag = "stock", security(("session" = [])),
    request_body = BloodDestructionCreate,
    responses((status = 201, body = BloodDestructionOut), (status = 400, body = ErrorBody), (status = 422)))]
pub async fn create_blood_destruction(
    State(state): State<AppState>,
    _: Require<StockPage>,
    Require(user, ..): Require<StockManager>,
    ValidJson(p): ValidJson<BloodDestructionCreate>,
) -> AppResult<(StatusCode, Json<BloodDestructionOut>)> {
    Ok((
        StatusCode::CREATED,
        Json(stock::create_blood_destruction(&state, p.quantity, &user).await?),
    ))
}

#[utoipa::path(put, path = "/api/stock/blood/destructions/{entry_id}/status", tag = "stock", security(("session" = [])),
    params(("entry_id" = i32, Path)), request_body = StockOrderStatusRequest,
    responses((status = 200, body = BloodDestructionOut), (status = 404, body = ErrorBody), (status = 422)))]
pub async fn set_blood_destruction_status(
    State(state): State<AppState>,
    _: Require<StockPage>,
    _: Require<StockManager>,
    Path(entry_id): Path<i32>,
    ValidJson(p): ValidJson<StockOrderStatusRequest>,
) -> AppResult<Json<BloodDestructionOut>> {
    Ok(Json(stock::set_blood_destruction_status(&state, entry_id, &p.status).await?))
}

/// Retire la destruction de l'historique (les poches ne reviennent pas en stock).
#[utoipa::path(delete, path = "/api/stock/blood/destructions/{entry_id}", tag = "stock", security(("session" = [])),
    params(("entry_id" = i32, Path)), responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody)))]
pub async fn delete_blood_destruction(
    State(state): State<AppState>,
    _: Require<StockPage>,
    _: Require<StockManager>,
    Path(entry_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    stock::delete_blood_destruction(&state, entry_id).await?;
    Ok(Json(MessageResponse::new("Destruction retirée de l’historique.")))
}

// --- Commandes ---

#[utoipa::path(post, path = "/api/stock/orders", tag = "stock", security(("session" = [])),
    request_body = StockOrderCreate,
    responses((status = 201, body = StockOrderOut), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody), (status = 422)))]
pub async fn create_order(
    State(state): State<AppState>,
    _: Require<StockPage>,
    Require(user, ..): Require<StockManager>,
    ValidJson(p): ValidJson<StockOrderCreate>,
) -> AppResult<(StatusCode, Json<StockOrderOut>)> {
    let lines = p.order_lines();
    Ok((
        StatusCode::CREATED,
        Json(
            stock::create_order(&state, p.company_id, lines, p.destroy_blood, &user)
                .await?,
        ),
    ))
}

#[utoipa::path(put, path = "/api/stock/orders/{order_id}/status", tag = "stock", security(("session" = [])),
    params(("order_id" = i32, Path)), request_body = StockOrderStatusRequest,
    responses((status = 200, body = StockOrderOut), (status = 404, body = ErrorBody), (status = 422)))]
pub async fn set_order_status(
    State(state): State<AppState>,
    _: Require<StockPage>,
    _: Require<StockManager>,
    Path(order_id): Path<i32>,
    ValidJson(p): ValidJson<StockOrderStatusRequest>,
) -> AppResult<Json<StockOrderOut>> {
    Ok(Json(stock::set_order_status(&state, order_id, &p.status).await?))
}

#[utoipa::path(post, path = "/api/stock/orders/{order_id}/apply", tag = "stock", security(("session" = [])),
    params(("order_id" = i32, Path)), request_body = StockOrderApplyRequest,
    responses((status = 200, body = StockOrderOut), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody), (status = 422)))]
pub async fn apply_order(
    State(state): State<AppState>,
    _: Require<StockPage>,
    Require(user, ..): Require<StockManager>,
    Path(order_id): Path<i32>,
    ValidJson(p): ValidJson<StockOrderApplyRequest>,
) -> AppResult<Json<StockOrderOut>> {
    Ok(Json(stock::apply_order(&state, order_id, p.blood_expires_on, &user).await?))
}

#[utoipa::path(delete, path = "/api/stock/orders/{order_id}", tag = "stock", security(("session" = [])),
    params(("order_id" = i32, Path)), responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody)))]
pub async fn delete_order(
    State(state): State<AppState>,
    _: Require<StockPage>,
    _: Require<StockManager>,
    Path(order_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    stock::delete_order(&state, order_id).await?;
    Ok(Json(MessageResponse::new("Commande supprimée.")))
}

// --- Répa flotte ---

/// Répa flotte depuis la page Stock (même effet que depuis le Dispatch).
#[utoipa::path(post, path = "/api/stock/fleet-repairs", tag = "stock", security(("session" = [])),
    request_body = FleetRepairRequest,
    responses((status = 201, body = FleetRepairOut), (status = 400, body = ErrorBody), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn repair_fleet(
    State(state): State<AppState>,
    Require(user, ..): Require<StockPage>,
    ValidJson(p): ValidJson<FleetRepairRequest>,
) -> AppResult<(StatusCode, Json<FleetRepairOut>)> {
    let repair = crate::services::fleet::repair(&state, p.company_id, &user).await?;
    Ok((StatusCode::CREATED, Json(FleetRepairOut::from(&repair))))
}

/// Retire une répa de l'historique (pôle Stock et super admins).
#[utoipa::path(delete, path = "/api/stock/fleet-repairs/{repair_id}", tag = "stock", security(("session" = [])),
    params(("repair_id" = i32, Path)), responses((status = 200, body = MessageResponse), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn delete_fleet_repair(
    State(state): State<AppState>,
    _: Require<StockPage>,
    _: Require<StockManager>,
    Path(repair_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    crate::services::fleet::delete_repair(&state, repair_id).await?;
    Ok(Json(MessageResponse::new("Répa supprimée de l'historique.")))
}
