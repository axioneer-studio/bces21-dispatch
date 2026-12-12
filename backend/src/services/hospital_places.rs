//! Chambres et lits utilisés par les interventions du Dispatch.
//!
//! Cochés « Lieu d'intervention », ils s'ajoutent aux lieux d'Administration
//! (clé « room:<id> » ou « bed:<id> » dans `dispatch_slots.status`). Cochés
//! « Lieu de consultation », ils sont proposés comme salle d'une consultation
//! (même clé dans `dispatch_slots.consultation_room`).

use sqlx::PgPool;

use crate::errors::{AppError, AppResult};
use crate::models::dispatch::DispatchSlot;
use crate::models::hospital::{HospitalBed, HospitalRoom, RoomWithBeds};
use crate::views::dispatch::{ConsultationRoomOut, InterventionStatusOut};

/// Identifiants négatifs : ils ne croisent jamais ceux des statuts d'Administration.
const BED_ID_OFFSET: i32 = 1_000_000;
/// Le même emoji que les salles ajoutées à la main dans Administration.
pub const PLACE_EMOJI: &str = "\u{1f6cf}\u{fe0f}";

pub fn room_place_key(room_id: i32) -> String {
    format!("room:{room_id}")
}

pub fn bed_place_key(bed_id: i32) -> String {
    format!("bed:{bed_id}")
}

/// Chaque chambre suivie de ses lits, dans l'ordre de la page Hôpital.
fn walk(
    rooms: &[RoomWithBeds],
) -> impl Iterator<Item = (&HospitalRoom, Option<&HospitalBed>)> {
    rooms.iter().flat_map(|entry| {
        std::iter::once((&entry.room, None))
            .chain(entry.beds.iter().map(move |bed| (&entry.room, Some(bed))))
    })
}

pub fn places_from(rooms: &[RoomWithBeds]) -> Vec<InterventionStatusOut> {
    walk(rooms)
        .filter(|(room, bed)| bed.map_or(room.is_place, |bed| bed.is_place))
        .map(|(room, bed)| match bed {
            None => InterventionStatusOut {
                id: -room.id,
                key: room_place_key(room.id),
                label: room.name.clone(),
                emoji: PLACE_EMOJI.into(),
                color: room.color.clone(),
                is_primo: false,
                kind: "place".into(),
            },
            Some(bed) => InterventionStatusOut {
                id: -(BED_ID_OFFSET + bed.id),
                key: bed_place_key(bed.id),
                label: format!("{} - {}", room.name, bed.label),
                emoji: PLACE_EMOJI.into(),
                color: bed.color.clone(),
                is_primo: false,
                kind: "place".into(),
            },
        })
        .collect()
}

pub fn consultation_rooms_from(rooms: &[RoomWithBeds]) -> Vec<ConsultationRoomOut> {
    walk(rooms)
        .filter(|(room, bed)| bed.map_or(room.is_consultation, |bed| bed.is_consultation))
        .map(|(room, bed)| match bed {
            None => ConsultationRoomOut {
                key: room_place_key(room.id),
                label: room.name.clone(),
            },
            // Le nom du lit suffit, sans répéter celui de la chambre.
            Some(bed) => ConsultationRoomOut {
                key: bed_place_key(bed.id),
                label: bed.label.clone(),
            },
        })
        .collect()
}

pub async fn consultation_rooms(db: &PgPool) -> sqlx::Result<Vec<ConsultationRoomOut>> {
    Ok(consultation_rooms_from(&RoomWithBeds::all(db).await?))
}

/// On ne retire pas un lieu, ni une salle, qu'une intervention affiche encore.
pub async fn ensure_places_unused(
    db: &PgPool,
    keys: &[String],
    what: &str,
    as_place: bool,
    as_consultation: bool,
) -> AppResult<()> {
    if keys.is_empty() {
        return Ok(());
    }
    if DispatchSlot::uses_any(db, keys, as_place, as_consultation).await? {
        let role = match (as_place, as_consultation) {
            (true, true) => "pour lieu ou pour salle de consultation",
            (true, false) => "pour lieu",
            _ => "pour salle de consultation",
        };
        return Err(AppError::conflict(format!(
            "Une intervention du Dispatch a {what} {role} : changez-le d'abord."
        )));
    }
    Ok(())
}
