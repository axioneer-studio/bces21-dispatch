"""Tuiles temporaires du Dispatch (renfort LSES…) : créées, modifiées et
supprimées depuis le Dispatch, sans fiche RH ni formation.

Ce sont des employés marqués `is_temporary` : glisser-déposer, radios et page
« En service » fonctionnent comme pour les autres tuiles.
"""

import json

from fastapi import HTTPException
from sqlalchemy import delete, update
from sqlalchemy.ext.asyncio import AsyncSession

from app.controllers.dispatch import push_employees_changed, push_snapshot
from app.controllers.human_resources import _employee_out
from app.models import (
    ApplicationSetting,
    CrisisMember,
    DispatchAssignment,
    DispatchRadio,
    Employee,
    MorgueEntry,
)
from app.schemas import EmployeeOut, MessageResponse
from app.schemas.temporary_tiles import TemporaryTileEmojis, TemporaryTileRequest

EMOJIS_KEY = "temporary_tile_emojis"
# Proposés tant que personne n'a réglé la liste.
DEFAULT_EMOJIS = ["🏥", "🚑", "🩺", "💉", "🧠", "🦴", "🩸", "🚁", "⛵", "📻", "⭐", "🎓"]


def _clean_emojis(values: list[str]) -> list[str]:
    """Sans vide ni doublon, dans l'ordre donné."""
    return list(dict.fromkeys(value.strip() for value in values if value.strip()))


async def _get_temporary(db: AsyncSession, employee_id: int) -> Employee:
    employee = await db.get(Employee, employee_id)
    if employee is None or not employee.is_temporary:
        raise HTTPException(status_code=404, detail="Tuile temporaire introuvable.")
    return employee


def _apply(employee: Employee, payload: TemporaryTileRequest) -> None:
    employee.first_name = payload.first_name.strip()
    employee.last_name = payload.last_name.strip()
    employee.phone = (payload.phone or "").strip() or None
    employee.competencies = json.dumps(
        _clean_emojis(payload.emojis), ensure_ascii=False
    )


async def create_tile(db: AsyncSession, payload: TemporaryTileRequest) -> EmployeeOut:
    employee = Employee(is_temporary=True, is_active=True)
    _apply(employee, payload)
    db.add(employee)
    await db.commit()
    await db.refresh(employee)
    await push_employees_changed()
    return _employee_out(employee)


async def update_tile(
    db: AsyncSession, employee_id: int, payload: TemporaryTileRequest
) -> EmployeeOut:
    employee = await _get_temporary(db, employee_id)
    _apply(employee, payload)
    await db.commit()
    await db.refresh(employee)
    await push_employees_changed()
    return _employee_out(employee)


async def delete_tile(db: AsyncSession, employee_id: int) -> MessageResponse:
    employee = await _get_temporary(db, employee_id)
    # SQLite n'applique pas les clés étrangères : on détache tout à la main.
    await db.execute(
        delete(DispatchAssignment).where(DispatchAssignment.employee_id == employee.id)
    )
    await db.execute(
        update(DispatchRadio)
        .where(DispatchRadio.employee_id == employee.id)
        .values(employee_id=None, is_on=False, is_loading=False)
    )
    await db.execute(
        update(MorgueEntry)
        .where(MorgueEntry.examiner_id == employee.id)
        .values(examiner_id=None)
    )
    await db.execute(delete(CrisisMember).where(CrisisMember.employee_id == employee.id))
    await db.delete(employee)
    await db.commit()
    await push_employees_changed()
    await push_snapshot(db)
    return MessageResponse(message="Tuile temporaire supprimée.")


async def get_emojis(db: AsyncSession) -> TemporaryTileEmojis:
    setting = await db.get(ApplicationSetting, EMOJIS_KEY)
    if setting is None:
        return TemporaryTileEmojis(emojis=DEFAULT_EMOJIS)
    try:
        value = json.loads(setting.value)
    except (TypeError, ValueError):
        value = None
    emojis = [item for item in value if isinstance(item, str)] if isinstance(value, list) else []
    return TemporaryTileEmojis(emojis=emojis)


async def set_emojis(db: AsyncSession, payload: TemporaryTileEmojis) -> TemporaryTileEmojis:
    emojis = _clean_emojis(payload.emojis)
    value = json.dumps(emojis, ensure_ascii=False)
    setting = await db.get(ApplicationSetting, EMOJIS_KEY)
    if setting is None:
        db.add(ApplicationSetting(key=EMOJIS_KEY, value=value))
    else:
        setting.value = value
    await db.commit()
    return TemporaryTileEmojis(emojis=emojis)
