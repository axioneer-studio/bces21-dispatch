"""Contrôleur de l'agenda : événements."""

import calendar
from datetime import date, datetime, time, timezone
from zoneinfo import ZoneInfo

from fastapi import HTTPException
from sqlalchemy import func, select
from sqlalchemy.ext.asyncio import AsyncSession

from app.config import get_settings
from app.models import AgendaCalendar, AgendaEvent, Employee
from app.schemas import (
    AgendaCalendarCreate,
    AgendaCalendarList,
    AgendaCalendarOut,
    AgendaCalendarUpdate,
    AgendaEventCreate,
    AgendaEventOut,
    AgendaEventUpdate,
    MessageResponse,
)


async def list_events(
    start: datetime | None,
    end: datetime | None,
    db: AsyncSession,
) -> list[AgendaEventOut]:
    query = select(AgendaEvent).order_by(AgendaEvent.starts_at)
    if start:
        query = query.where(AgendaEvent.starts_at >= start)
    if end:
        query = query.where(AgendaEvent.starts_at < end)
    events = (await db.execute(query)).scalars().all()
    result = [AgendaEventOut.model_validate(event) for event in events]

    timezone_info = ZoneInfo(get_settings().app_timezone)
    now = datetime.now(timezone_info)
    start_day = (
        start.astimezone(timezone_info).date()
        if start and start.tzinfo
        else start.date() if start else now.date()
    )
    end_day = (
        end.astimezone(timezone_info).date()
        if end and end.tzinfo
        else end.date() if end else date(now.year + 3, 1, 1)
    )
    employees = (
        (
            await db.execute(
                select(Employee).where(
                    Employee.is_active.is_(True), Employee.birth_date.is_not(None)
                )
            )
        )
        .scalars()
        .all()
    )
    generated_at = datetime.now(timezone.utc)
    for employee in employees:
        birth_date = employee.birth_date
        if birth_date is None:
            continue
        first_year = max(start_day.year, birth_date.year)
        for year in range(first_year, end_day.year + 1):
            month_end = min(
                birth_date.day, calendar.monthrange(year, birth_date.month)[1]
            )
            birthday = date(year, birth_date.month, month_end)
            if birthday < start_day or birthday >= end_day:
                continue
            age = year - birth_date.year
            name = f"{employee.first_name} {employee.last_name}".strip()
            result.append(
                AgendaEventOut(
                    id=-(employee.id * 10000 + year),
                    title=f"Anniversaire de {name}",
                    starts_at=datetime.combine(birthday, time(9), tzinfo=timezone_info),
                    ends_at=None,
                    all_day=True,
                    description=f"Anniversaire de {name} : {age} ans.",
                    color="#d69e38",
                    created_at=generated_at,
                    updated_at=generated_at,
                    is_automatic=True,
                )
            )
    return sorted(result, key=lambda event: (event.starts_at, event.id))


# --- Agendas ---


async def list_calendars(db: AsyncSession, can_manage: bool) -> AgendaCalendarList:
    calendars = (
        await db.execute(select(AgendaCalendar).order_by(AgendaCalendar.position, AgendaCalendar.id))
    ).scalars().all()
    counts = dict(
        (
            await db.execute(
                select(AgendaEvent.calendar_id, func.count()).group_by(AgendaEvent.calendar_id)
            )
        ).all()
    )
    return AgendaCalendarList(
        calendars=[
            AgendaCalendarOut(
                id=calendar_item.id,
                name=calendar_item.name,
                color=calendar_item.color,
                position=calendar_item.position,
                event_count=counts.get(calendar_item.id, 0),
            )
            for calendar_item in calendars
        ],
        can_manage=can_manage,
    )


async def _name_taken(db: AsyncSession, name: str, exclude_id: int | None = None) -> bool:
    query = select(AgendaCalendar.id).where(func.lower(AgendaCalendar.name) == name.lower())
    if exclude_id is not None:
        query = query.where(AgendaCalendar.id != exclude_id)
    return (await db.scalar(query)) is not None


async def create_calendar(payload: AgendaCalendarCreate, db: AsyncSession) -> AgendaCalendarOut:
    if await _name_taken(db, payload.name):
        raise HTTPException(status_code=409, detail="Un agenda porte déjà ce nom.")
    last = await db.scalar(select(func.max(AgendaCalendar.position)))
    calendar_item = AgendaCalendar(
        name=payload.name, color=payload.color, position=(last or 0) + 1
    )
    db.add(calendar_item)
    await db.commit()
    await db.refresh(calendar_item)
    return AgendaCalendarOut.model_validate(calendar_item)


async def update_calendar(
    calendar_id: int, payload: AgendaCalendarUpdate, db: AsyncSession
) -> AgendaCalendarOut:
    calendar_item = await db.get(AgendaCalendar, calendar_id)
    if not calendar_item:
        raise HTTPException(status_code=404, detail="Agenda introuvable.")
    if payload.name is not None:
        if await _name_taken(db, payload.name, calendar_id):
            raise HTTPException(status_code=409, detail="Un agenda porte déjà ce nom.")
        calendar_item.name = payload.name
    if payload.color is not None:
        calendar_item.color = payload.color
    await db.commit()
    await db.refresh(calendar_item)
    return AgendaCalendarOut.model_validate(calendar_item)


async def delete_calendar(calendar_id: int, db: AsyncSession) -> MessageResponse:
    """Supprime l'agenda et ses événements. Le dernier agenda reste."""
    calendar_item = await db.get(AgendaCalendar, calendar_id)
    if not calendar_item:
        raise HTTPException(status_code=404, detail="Agenda introuvable.")
    if (await db.scalar(select(func.count()).select_from(AgendaCalendar))) <= 1:
        raise HTTPException(
            status_code=409, detail="Gardez au moins un agenda pour les événements."
        )
    events = (
        await db.execute(select(AgendaEvent).where(AgendaEvent.calendar_id == calendar_id))
    ).scalars().all()
    for event in events:
        await db.delete(event)
    await db.delete(calendar_item)
    await db.commit()
    return MessageResponse(message="Agenda supprimé.")


async def _check_calendar(db: AsyncSession, calendar_id: int | None) -> int:
    """Agenda d'un événement : celui demandé, sinon le premier."""
    if calendar_id is not None:
        if not await db.get(AgendaCalendar, calendar_id):
            raise HTTPException(status_code=422, detail="Agenda introuvable.")
        return calendar_id
    first = await db.scalar(
        select(AgendaCalendar.id).order_by(AgendaCalendar.position, AgendaCalendar.id).limit(1)
    )
    if first is None:
        raise HTTPException(status_code=422, detail="Aucun agenda n’existe.")
    return first


# --- Événements ---


async def create_event(payload: AgendaEventCreate, db: AsyncSession) -> AgendaEventOut:
    if payload.ends_at and payload.ends_at < payload.starts_at:
        raise HTTPException(status_code=422, detail="La fin doit être après le début.")
    data = payload.model_dump()
    data["calendar_id"] = await _check_calendar(db, payload.calendar_id)
    event = AgendaEvent(**data)
    db.add(event)
    await db.commit()
    await db.refresh(event)
    return AgendaEventOut.model_validate(event)


async def update_event(
    event_id: int, payload: AgendaEventUpdate, db: AsyncSession
) -> AgendaEventOut:
    event = await db.get(AgendaEvent, event_id)
    if not event:
        raise HTTPException(status_code=404, detail="Événement introuvable.")
    changes = payload.model_dump(exclude_unset=True)
    if "calendar_id" in changes:
        changes["calendar_id"] = await _check_calendar(db, changes["calendar_id"])
    for key, value in changes.items():
        setattr(event, key, value)
    if event.ends_at and event.ends_at < event.starts_at:
        raise HTTPException(status_code=422, detail="La fin doit être après le début.")
    await db.commit()
    await db.refresh(event)
    return AgendaEventOut.model_validate(event)


async def delete_event(event_id: int, db: AsyncSession) -> MessageResponse:
    event = await db.get(AgendaEvent, event_id)
    if not event:
        raise HTTPException(status_code=404, detail="Événement introuvable.")
    await db.delete(event)
    await db.commit()
    return MessageResponse(message="Événement supprimé.")
