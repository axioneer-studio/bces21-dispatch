//! Routes de la page Formation (`/api/formation`).

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::controllers::formation as c;
use crate::state::AppState;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(c::get_page))
        .routes(routes!(c::create_module))
        .routes(routes!(c::update_module, c::delete_module))
        .routes(routes!(c::create_question))
        .routes(routes!(c::update_question, c::delete_question))
        .routes(routes!(c::create_criterion))
        .routes(routes!(c::update_criterion, c::delete_criterion))
        .routes(routes!(c::update_thresholds))
        .routes(routes!(c::update_record))
        .routes(routes!(c::set_module_level))
        .routes(routes!(c::set_answer))
        .routes(routes!(c::pass_training_grade, c::cancel_training_grade))
        .routes(routes!(c::complete_formation, c::cancel_completion))
}
