"""Personnes en service et où (page « En service », comptes connectés seulement).

Tout le monde placé sur le Dispatch compte, sauf « Hors service BCES » (les
agents qui ne sont dans aucune case) : Centrale, interventions, Hôpital,
Astreinte, Congés, IPT, Astreinte fin de service et Pause."""

from fastapi import APIRouter, Depends
from pydantic import BaseModel
from sqlalchemy import select
from sqlalchemy.ext.asyncio import AsyncSession
from sqlalchemy.orm import selectinload

from app.deps import get_current_user, get_db
from app.models import DispatchAssignment, DispatchSlot, Employee, InterventionStatus, User
from app.services.intervention_card_order import read_card_order
from app.services.hospital_places import consultation_rooms

router = APIRouter(tags=["on-duty"])

# Cases fixes, dans l'ordre du Dispatch ; les interventions suivent la Centrale.
_FIXED = [
    ("centrale", "Centrale"),
    ("hopital", "Hôpital"),
    ("astreinte", "Astreinte"),
    ("conges", "Congés"),
    ("ipt", "IPT"),
    ("astreinte-fin", "Astreinte fin de service"),
    ("pause", "Pause"),
]
_CARD_TITLES = {"status": "Inter.", "consultation": "Consult.", "appointment": "RDV.", "training": "Forma."}


class OnDutyPerson(BaseModel):
    name: str
    grade: str | None
    grade_color: str | None
    # Tuile temporaire du Dispatch (renfort LSES…).
    is_temporary: bool = False


class OnDutyGroup(BaseModel):
    # Case du Dispatch : centrale, intervention, hopital, astreinte, conges, ipt,
    # astreinte-fin ou pause (l'icône et la couleur de la page en dépendent).
    kind: str
    label: str
    # Statut de l'intervention (« 🚑 Inter »…), s'il y en a un.
    detail: str | None = None
    people: list[OnDutyPerson]


class OnDutyOut(BaseModel):
    count: int
    groups: list[OnDutyGroup]


def _person(employee: Employee) -> OnDutyPerson:
    name = f"{employee.first_name} {employee.last_name}".strip()
    return OnDutyPerson(
        name=name,
        grade=employee.grade.name if employee.grade else None,
        grade_color=employee.grade.color if employee.grade else None,
        is_temporary=employee.is_temporary,
    )


def _sort_people(employees: list[Employee]) -> list[Employee]:
    """Grade (le plus haut d'abord : niveau le plus petit ; sans grade en
    dernier), date d'arrivée (la plus ancienne d'abord), puis ordre alphabétique."""
    return sorted(
        employees,
        key=lambda e: (
            e.grade.level if e.grade else float("inf"),
            e.arrival_date is None,
            str(e.arrival_date or ""),
            e.first_name.casefold(),
            e.last_name.casefold(),
        ),
    )


# Qui est en service et où : comptes connectés seulement.
@router.get("/api/on-duty/details", response_model=OnDutyOut)
async def on_duty_details(
    _: User = Depends(get_current_user), db: AsyncSession = Depends(get_db)
) -> OnDutyOut:
    return await _on_duty(db)


async def _on_duty(db: AsyncSession) -> OnDutyOut:
    slots = (
        await db.execute(
            select(DispatchSlot).options(
                selectinload(DispatchSlot.assignments)
                .selectinload(DispatchAssignment.employee)
                .selectinload(Employee.grade)
            )
        )
    ).scalars().all()
    statuses = {
        status.key: status for status in (await db.execute(select(InterventionStatus))).scalars()
    }
    card_order = await read_card_order(db)
    # « bed:34 » → nom affiché de la salle, comme dans le choix de la carte.
    room_labels = {room.key: room.label for room in await consultation_rooms(db)}

    def people(slot: DispatchSlot) -> list[Employee]:
        return [a.employee for a in sorted(slot.assignments, key=lambda a: a.order) if a.employee and a.employee.is_active]

    def category(slot: DispatchSlot) -> str:
        kind = statuses[slot.status].kind if slot.status in statuses else "status"
        return kind if kind in _CARD_TITLES else "status"

    by_kind = {slot.kind: slot for slot in slots}
    interventions = sorted(
        (slot for slot in slots if slot.kind in ("intervention", "consultation")),
        key=lambda slot: (
            card_order.index(category(slot)) if category(slot) in card_order else len(card_order),
            slot.order,
            slot.id,
        ),
    )
    groups: list[OnDutyGroup] = []
    seen: set[int] = set()

    def add(kind: str, label: str, employees: list[Employee], detail: str | None = None) -> None:
        fresh = [e for e in employees if e.id not in seen]
        seen.update(e.id for e in fresh)
        if fresh:
            groups.append(
                OnDutyGroup(
                    kind=kind, label=label, detail=detail, people=[_person(e) for e in _sort_people(fresh)]
                )
            )

    def status_detail(slot: DispatchSlot) -> str | None:
        """Statut, puis ZIP (salle pour une consultation), comme sur la carte du
        Dispatch : c'est le statut de la carte qui en fait une consultation."""
        status = statuses.get(slot.status) if slot.status else None
        parts = [f"{status.emoji} {status.label}".strip()] if status else []
        if status is not None and status.kind == "consultation":
            if slot.consultation_room:
                room = room_labels.get(slot.consultation_room)
                if room:
                    parts.append(room)
        elif slot.zip_code:
            parts.append(slot.zip_code)
        return " · ".join(parts) or None

    centrale = by_kind.get("centrale")
    if centrale:
        # Statut de la Centrale, comme pour les interventions.
        add("centrale", "Centrale", people(centrale), status_detail(centrale))
    counts: dict[str, int] = {}
    for slot in interventions:
        cat = category(slot)
        counts[cat] = counts.get(cat, 0) + 1
        add("intervention", f"{_CARD_TITLES[cat]} {counts[cat]}", people(slot), status_detail(slot))
    for kind, label in _FIXED[1:]:
        slot = by_kind.get(kind)
        if slot:
            add(kind, label, people(slot))
    return OnDutyOut(count=len(seen), groups=groups)
