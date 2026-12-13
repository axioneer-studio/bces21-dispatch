//! Routes de la flotte et des statuts d'intervention (Administration).

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::controllers::affiliation_groups as g;
use crate::controllers::fleet as c;
use crate::controllers::intervention_statuses as s;
use crate::state::AppState;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(c::create_fleet_entry))
        .routes(routes!(c::repair_fleet))
        .routes(routes!(c::list_repair_companies))
        .routes(routes!(c::update_fleet_entry, c::delete_fleet_entry))
        .routes(routes!(c::list_vehicles, c::create_vehicle))
        .routes(routes!(c::import_vehicles))
        .routes(routes!(c::update_vehicle, c::delete_vehicle))
        .routes(routes!(c::list_parking_spots, c::create_parking_spot))
        .routes(routes!(c::update_parking_spot, c::delete_parking_spot))
        .routes(routes!(s::list_statuses, s::create_status))
        .routes(routes!(s::get_card_order, s::set_card_order))
        .routes(routes!(s::update_status, s::delete_status))
        .routes(routes!(s::move_status))
        .routes(routes!(g::list_groups, g::create_group))
        .routes(routes!(g::update_group, g::delete_group))
}
