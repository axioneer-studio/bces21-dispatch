//! Routes de la page Administration.

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::controllers::administration as a;
use crate::controllers::api_keys as k;
use crate::state::AppState;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(a::list_users))
        .routes(routes!(a::update_user_roles))
        .routes(routes!(a::update_super_admin))
        .routes(routes!(a::set_user_activation))
        .routes(routes!(a::delete_user))
        .routes(routes!(a::list_roles, a::create_role))
        .routes(routes!(a::list_app_permissions))
        .routes(routes!(a::role_locks))
        .routes(routes!(a::update_role, a::delete_role))
        .routes(routes!(a::get_application_settings, a::update_application_settings))
        .routes(routes!(a::get_storm_settings, a::update_storm_settings))
        .routes(routes!(a::get_google_sheets_config, a::update_google_sheets_config))
        .routes(routes!(
            a::upload_google_service_account,
            a::delete_google_service_account
        ))
        .routes(routes!(a::test_google_sheets_connection))
        .routes(routes!(a::get_google_sheets_status))
        .routes(routes!(a::get_blood_sheet_config, a::update_blood_sheet_config))
        .routes(routes!(a::sync_blood_sheet))
        .routes(routes!(a::approve_registration))
        .routes(routes!(a::reject_registration))
        .routes(routes!(k::api_docs))
        .routes(routes!(k::list_api_keys, k::create_api_key))
        .routes(routes!(k::update_api_key, k::delete_api_key))
}
