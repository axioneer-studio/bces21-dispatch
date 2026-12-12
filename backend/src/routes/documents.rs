//! Routes de la page Documents (`/api/documents`).

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::controllers::documents as c;
use crate::state::AppState;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(c::get_page))
        .routes(routes!(c::search))
        .routes(routes!(c::download))
        .routes(routes!(c::download_archive))
        .routes(routes!(c::bulk_move))
        .routes(routes!(c::bulk_delete))
        .routes(routes!(c::create_folder))
        .routes(routes!(c::update_folder, c::delete_folder))
        .routes(routes!(c::upload))
        .routes(routes!(c::replace_content))
        .routes(routes!(c::update_document, c::delete_document))
}
