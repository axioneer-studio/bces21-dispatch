//! Routes des Logs.

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::controllers::logs as c;
use crate::state::AppState;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(c::list_tile_moves, c::clear_tile_moves))
        .routes(routes!(c::list_storms, c::clear_storms))
        .routes(routes!(c::list_intervention_logs, c::clear_intervention_logs))
        .routes(routes!(c::clear_hospital_logs))
        .routes(routes!(c::list_agenda_logs, c::clear_agenda_logs))
        .routes(routes!(c::list_activity_logs))
        .routes(routes!(c::clear_activity_logs))
        .routes(routes!(c::logs_summary))
}
