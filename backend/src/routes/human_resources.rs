//! Routes des ressources humaines et de la tuile du compte.

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::controllers::human_resources as c;
use crate::state::AppState;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(c::list_employees, c::create_employee))
        .routes(routes!(c::employee_profile))
        .routes(routes!(c::revoke_display_name))
        .routes(routes!(c::validate_astreinte))
        .routes(routes!(c::revoke_avatar))
        .routes(routes!(c::revoke_profile_message))
        .routes(routes!(c::list_employee_accounts))
        .routes(routes!(c::list_employee_grade_options))
        .routes(routes!(c::update_employee, c::delete_employee))
        .routes(routes!(c::link_employee_account))
        .routes(routes!(c::my_tile, c::update_my_tile))
        .routes(routes!(c::update_my_profile_message))
}
