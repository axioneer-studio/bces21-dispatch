//! Routes de l'hôpital (chambres, lits, patients, raisons ; morgue).

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::controllers::hospital as h;
use crate::controllers::hospital::autopsy as a;
use crate::controllers::hospital::morgue as m;
use crate::state::AppState;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(h::get_rooms, h::create_room))
        .routes(routes!(h::rename_room, h::delete_room))
        .routes(routes!(h::create_bed))
        .routes(routes!(h::rename_bed, h::delete_bed))
        .routes(routes!(h::set_patient, h::release_bed))
        .routes(routes!(h::set_bed_flags))
        .routes(routes!(h::create_reason))
        .routes(routes!(h::delete_reason, h::update_reason_color))
        .routes(routes!(m::get_morgue, m::create_entry))
        .routes(routes!(m::update_entry, m::delete_entry))
        .routes(routes!(m::set_autopsy))
        .routes(routes!(m::set_examiner))
        .routes(routes!(m::incinerate_entry))
        .routes(routes!(m::coffin_entry))
        .routes(routes!(a::get_report, a::save_report))
        .routes(routes!(a::get_map, a::set_map, a::delete_map))
        .routes(routes!(a::preview))
        .routes(routes!(a::generate))
}
