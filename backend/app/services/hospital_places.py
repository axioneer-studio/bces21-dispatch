"""Chambres et lits utilisés par les interventions du Dispatch.

- Cochés « Lieu d'intervention » dans la page Hôpital, ils s'ajoutent aux lieux
  d'Administration (InterventionStatus « place »), après eux. La clé enregistrée
  sur l'intervention (`dispatch_slots.status`) est « room:<id> » ou « bed:<id> ».
- Cochés « Lieu de consultation », ils sont proposés comme salle d'une
  intervention en consultation (statut de type « consultation »), à la place du
  ZIP ; la même clé est enregistrée dans `dispatch_slots.consultation_room`.

Le libellé suit le nom : celui de la chambre, ou « chambre - lit ».
"""

from collections.abc import Iterator

from fastapi import HTTPException
from sqlalchemy import or_, select
from sqlalchemy.ext.asyncio import AsyncSession

from app.models import DispatchSlot, HospitalBed, HospitalRoom
from app.schemas import ConsultationRoomOut, InterventionStatusOut

# Identifiants négatifs : ils ne croisent jamais ceux des statuts d'Administration.
_BED_ID_OFFSET = 1_000_000
# Le même emoji que les salles ajoutées à la main dans Administration.
PLACE_EMOJI = "\U0001f6cf️"


def room_place_key(room_id: int) -> str:
    return f"room:{room_id}"


def bed_place_key(bed_id: int) -> str:
    return f"bed:{bed_id}"


async def _rooms(db: AsyncSession) -> list[HospitalRoom]:
    return list(
        (
            await db.execute(
                select(HospitalRoom).order_by(HospitalRoom.order.asc(), HospitalRoom.id.asc())
            )
        ).scalars()
    )


def _walk(rooms: list[HospitalRoom]) -> Iterator[tuple[HospitalRoom, HospitalBed | None]]:
    """Chaque chambre, suivie de ses lits, dans l'ordre de la page Hôpital."""
    for room in rooms:
        yield room, None
        for bed in room.beds:
            yield room, bed


def _key_and_label(room: HospitalRoom, bed: HospitalBed | None) -> tuple[str, str]:
    if bed is None:
        return room_place_key(room.id), room.name
    return bed_place_key(bed.id), f"{room.name} - {bed.label}"


async def hospital_places(db: AsyncSession) -> list[InterventionStatusOut]:
    places: list[InterventionStatusOut] = []
    for room, bed in _walk(await _rooms(db)):
        if not (bed or room).is_place:
            continue
        key, label = _key_and_label(room, bed)
        places.append(
            InterventionStatusOut(
                id=-room.id if bed is None else -(_BED_ID_OFFSET + bed.id),
                key=key,
                label=label,
                emoji=PLACE_EMOJI,
                color=(bed.color if bed is not None else room.color),
                is_primo=False,
                kind="place",
            )
        )
    return places


async def consultation_rooms(db: AsyncSession) -> list[ConsultationRoomOut]:
    rooms: list[ConsultationRoomOut] = []
    for room, bed in _walk(await _rooms(db)):
        if (bed or room).is_consultation:
            key, _ = _key_and_label(room, bed)
            # Dans le sélecteur de consultation, le nom du lit suffit
            # (« Consultation 1 »), sans répéter le nom de la chambre.
            label = bed.label if bed is not None else room.name
            rooms.append(
                ConsultationRoomOut(
                    key=key,
                    label=label,
                )
            )
    return rooms


async def ensure_places_unused(
    db: AsyncSession,
    keys: list[str],
    what: str,
    *,
    as_place: bool = True,
    as_consultation: bool = True,
) -> None:
    """Comme pour un lieu d'Administration : on ne retire pas un lieu, ni une
    salle de consultation, qu'une intervention du Dispatch affiche encore."""
    if not keys:
        return
    conditions = []
    if as_place:
        conditions.append(DispatchSlot.status.in_(keys))
    if as_consultation:
        conditions.append(DispatchSlot.consultation_room.in_(keys))
    in_use = await db.scalar(select(DispatchSlot.id).where(or_(*conditions)).limit(1))
    if in_use is not None:
        role = (
            "pour lieu ou pour salle de consultation"
            if as_place and as_consultation
            else ("pour lieu" if as_place else "pour salle de consultation")
        )
        raise HTTPException(
            status_code=409,
            detail=f"Une intervention du Dispatch a {what} {role} : changez-le d'abord.",
        )
