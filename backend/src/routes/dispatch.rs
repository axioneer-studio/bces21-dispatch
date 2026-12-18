//! Routes du Dispatch.

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::controllers::dispatch as c;
use crate::controllers::dispatch_links as l;
use crate::controllers::temporary_tiles as t;
use crate::state::AppState;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(c::get_snapshot))
        .routes(routes!(c::update_note))
        .routes(routes!(c::reset_assignments))
        .routes(routes!(c::create_slot))
        .routes(routes!(c::update_slot, c::delete_slot))
        .routes(routes!(c::assign_user))
        .routes(routes!(c::unassign_user))
        .routes(routes!(c::update_radio))
        .routes(routes!(c::update_state))
        .routes(routes!(t::create_tile))
        .routes(routes!(t::get_emojis, t::set_emojis))
        .routes(routes!(t::update_tile, t::delete_tile))
        .routes(routes!(t::randomize_frequency))
        .routes(routes!(l::list_links, l::create_link))
        .routes(routes!(l::update_link, l::delete_link))
        .routes(routes!(l::refresh_logo))
        .routes(routes!(l::move_link))
        .routes(routes!(l::get_logo))
}
