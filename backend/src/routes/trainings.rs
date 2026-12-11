//! Routes de Pôles & Spé.

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::controllers::trainings as t;
use crate::state::AppState;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(t::training_page, t::create_training))
        .routes(routes!(t::update_training, t::delete_training))
        .routes(routes!(t::validate_training, t::unvalidate_training))
}
