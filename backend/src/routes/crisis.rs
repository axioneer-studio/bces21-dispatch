//! Routes de la gestion de crise.

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::controllers::crisis as c;
use crate::state::AppState;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(c::get_crisis))
        .routes(routes!(c::get_live))
        .routes(routes!(c::set_team))
        .routes(routes!(c::set_zip))
        .routes(routes!(c::create_victim))
        .routes(routes!(c::update_victim, c::delete_victim))
        .routes(routes!(c::reset_crisis))
}
