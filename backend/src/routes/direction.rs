//! Routes de la page Direction.

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::controllers::direction as d;
use crate::state::AppState;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(d::list_grade_permissions))
        .routes(routes!(d::list_grades, d::create_grade))
        .routes(routes!(d::list_grade_colors))
        .routes(routes!(d::update_grade, d::delete_grade))
        .routes(routes!(d::list_radios, d::create_radio))
        .routes(routes!(d::update_radio, d::delete_radio))
        .routes(routes!(d::list_frequencies))
        .routes(routes!(d::update_frequency))
        .routes(routes!(d::list_super_admins))
        .routes(routes!(d::update_super_admin_status))
}
