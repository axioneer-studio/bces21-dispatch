//! Routes de l'Agenda.

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::controllers::agenda as c;
use crate::state::AppState;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(c::list_calendars, c::create_calendar))
        .routes(routes!(c::update_calendar, c::delete_calendar))
        .routes(routes!(c::list_events, c::create_event))
        .routes(routes!(c::update_event, c::delete_event))
        .routes(routes!(c::list_employees))
}
