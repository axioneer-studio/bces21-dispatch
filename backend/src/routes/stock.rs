//! Routes de la page Stock.

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::controllers::stock as s;
use crate::state::AppState;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(s::get_page))
        .routes(routes!(s::get_stale))
        .routes(routes!(s::create_price_group))
        .routes(routes!(s::update_price_group, s::delete_price_group))
        .routes(routes!(s::create_company))
        .routes(routes!(s::update_company, s::delete_company))
        .routes(routes!(s::create_item))
        .routes(routes!(s::reorder_items))
        .routes(routes!(s::sort_items))
        .routes(routes!(s::update_item, s::delete_item))
        .routes(routes!(s::set_current_stock))
        .routes(routes!(s::update_location))
        .routes(routes!(s::mark_location_updated))
        .routes(routes!(s::upsert_blood_batch))
        .routes(routes!(s::update_blood_batch, s::delete_blood_batch))
        .routes(routes!(s::set_blood_window))
        .routes(routes!(s::set_blood_destroyer))
        .routes(routes!(s::set_blood_donation))
        .routes(routes!(s::create_blood_destruction))
        .routes(routes!(s::set_blood_destruction_status))
        .routes(routes!(s::delete_blood_destruction))
        .routes(routes!(s::create_order))
        .routes(routes!(s::set_order_status))
        .routes(routes!(s::apply_order))
        .routes(routes!(s::delete_order))
        .routes(routes!(s::repair_fleet))
        .routes(routes!(s::delete_fleet_repair))
}
