"""Personnes en service. Le nombre est public (page de connexion) ; le détail
(qui est où) est réservé aux comptes connectés.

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


class OnDutyGroup(BaseModel):
    # Case du Dispatch : centrale, intervention, hopital, astreinte, conges, ipt,
    # astreinte-fin ou pause (l'icône et la couleur de la page en dépendent).
    kind: str
    label: str
    # Statut de l'intervention (« 🚑 Inter »…), s'il y en a un.
    detail: str | None = None
    people: list[OnDutyPerson]


class OnDutyCountOut(BaseModel):
    count: int


class OnDutyOut(BaseModel):
    count: int
    groups: list[OnDutyGroup]


def _person(employee: Employee) -> OnDutyPerson:
    name = f"{employee.first_name} {employee.last_name}".strip()
    return OnDutyPerson(
        name=name,
        grade=employee.grade.name if employee.grade else None,
        grade_color=employee.grade.color if employee.grade else None,
    )


def _sort_people(employees: list[Employee]) -> list[Employee]:
    return sorted(
        employees,
        key=lambda e: (-(e.grade.level if e.grade else -1), e.first_name.casefold(), e.last_name.casefold()),
    )


# Publique : la page de connexion la lit sans session. Le nombre seulement.
@router.get("/api/on-duty", response_model=OnDutyCountOut)
async def on_duty_count(db: AsyncSession = Depends(get_db)) -> OnDutyCountOut:
    return OnDutyCountOut(count=(await _on_duty(db)).count)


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

    centrale = by_kind.get("centrale")
    if centrale:
        add("centrale", "Centrale", people(centrale))
    counts: dict[str, int] = {}
    for slot in interventions:
        cat = category(slot)
        counts[cat] = counts.get(cat, 0) + 1
        status = statuses.get(slot.status) if slot.status else None
        detail = f"{status.emoji} {status.label}".strip() if status else None
        add("intervention", f"{_CARD_TITLES[cat]} {counts[cat]}", people(slot), detail)
    for kind, label in _FIXED[1:]:
        slot = by_kind.get(kind)
        if slot:
            add(kind, label, people(slot))
    return OnDutyOut(count=len(seen), groups=groups)
