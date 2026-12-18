//! Routes des jeux cachés.

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::controllers::games as c;
use crate::state::AppState;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(c::list_scores, c::submit_score))
}
