//! Routes de l'authentification et du compte connecté.

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::controllers::{auth as a, me as m};
use crate::state::AppState;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(a::discord::discord_start))
        .routes(routes!(a::discord::discord_authorize_url))
        .routes(routes!(a::discord::discord_exchange))
        .routes(routes!(a::discord::discord_callback))
        .routes(routes!(a::complete_profile))
        .routes(routes!(a::logout))
        .routes(routes!(a::list_pending))
        .routes(routes!(a::ws_ticket))
        .routes(routes!(a::account_status))
        .routes(routes!(m::me))
        .routes(routes!(m::toggle_own_super_admin))
        .routes(routes!(m::upload_my_avatar, m::delete_my_avatar))
        .routes(routes!(m::user_avatar))
}
