from fastapi import APIRouter, Depends
from sqlalchemy.ext.asyncio import AsyncSession

from app.controllers import temporary_tiles as ctt
from app.database import get_db
from app.deps import require_page_access
from app.models import User
from app.schemas import EmployeeOut, MessageResponse
from app.schemas.temporary_tiles import TemporaryTileEmojis, TemporaryTileRequest
from app.services.grade_permissions import require_grade_permission

router = APIRouter(prefix="/api/dispatch/temporary-tiles", tags=["dispatch"])

# Créer, modifier ou supprimer une tuile temporaire : comme placer les employés.
manager = require_grade_permission("dispatch.manage_assignments")


@router.post("", response_model=EmployeeOut, status_code=201)
async def create_tile(
    payload: TemporaryTileRequest,
    _: User = Depends(manager),
    db: AsyncSession = Depends(get_db),
) -> EmployeeOut:
    return await ctt.create_tile(db, payload)


@router.get("/emojis", response_model=TemporaryTileEmojis)
async def get_emojis(
    _: User = Depends(require_page_access("dispatch")),
    db: AsyncSession = Depends(get_db),
) -> TemporaryTileEmojis:
    return await ctt.get_emojis(db)


@router.put("/emojis", response_model=TemporaryTileEmojis)
async def set_emojis(
    payload: TemporaryTileEmojis,
    _: User = Depends(manager),
    db: AsyncSession = Depends(get_db),
) -> TemporaryTileEmojis:
    return await ctt.set_emojis(db, payload)


@router.put("/{employee_id}", response_model=EmployeeOut)
async def update_tile(
    employee_id: int,
    payload: TemporaryTileRequest,
    _: User = Depends(manager),
    db: AsyncSession = Depends(get_db),
) -> EmployeeOut:
    return await ctt.update_tile(db, employee_id, payload)


@router.delete("/{employee_id}", response_model=MessageResponse)
async def delete_tile(
    employee_id: int,
    _: User = Depends(manager),
    db: AsyncSession = Depends(get_db),
) -> MessageResponse:
    return await ctt.delete_tile(db, employee_id)
