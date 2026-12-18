//! Routes : déclaration des endpoints, groupés par domaine.

mod administration;
mod agenda;
mod auth;
mod branding;
mod crisis;
mod direction;
mod dispatch;
mod documents;
mod fleet;
mod formation;
mod games;
mod hospital;
mod human_resources;
mod logs;
mod stock;
mod trainings;

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::controllers::system;
use crate::state::AppState;

/// Toutes les routes de l'API, avec leur documentation OpenAPI.
pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(system::root))
        .routes(routes!(system::health))
        .routes(routes!(crate::controllers::on_duty::on_duty_details))
        .routes(routes!(crate::controllers::on_duty::central))
        .routes(routes!(crate::controllers::on_duty::list_users))
        .routes(routes!(crate::websocket::handler::dispatch_ws))
        .merge(auth::router())
        .merge(agenda::router())
        .merge(dispatch::router())
        .merge(branding::router())
        .merge(crisis::router())
        .merge(direction::router())
        .merge(fleet::router())
        .merge(games::router())
        .merge(hospital::router())
        .merge(human_resources::router())
        .merge(logs::router())
        .merge(administration::router())
        .merge(documents::router())
        .merge(formation::router())
        .merge(stock::router())
        .merge(trainings::router())
}
