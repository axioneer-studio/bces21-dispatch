//! Routes du nom, du logo et de l'image de fond du site.

use axum::routing::get;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::controllers::branding as b;
use crate::state::AppState;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(b::get_branding))
        // `{size}.png` : le segment entier est lu puis découpé par le contrôleur.
        .route("/api/branding/icon/{file}", get(b::get_app_icon))
        .routes(routes!(b::update_branding_name))
        .routes(routes!(b::upload_branding, b::reset_branding))
}
