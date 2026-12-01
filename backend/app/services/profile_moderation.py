"""Révocation du surnom et de l'image de profil d'un employé (page Ressources
humaines) : réservée à la Direction (tuile active d'un grade « Direction ») et
aux super-admins, pas à tout le droit RH."""

from fastapi import Depends, HTTPException, status
from sqlalchemy import select
from sqlalchemy.ext.asyncio import AsyncSession

from app.database import get_db
from app.deps import get_current_user
from app.models import Employee, User


async def user_can_moderate_profiles(db: AsyncSession, user: User) -> bool:
    if user.has_super_admin_rights:
        return True
    employee = await db.scalar(
        select(Employee).where(
            Employee.account_user_id == user.id, Employee.is_active.is_(True)
        )
    )
    return bool(employee and employee.grade and employee.grade.is_direction)


async def require_profile_moderator(
    user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> User:
    if await user_can_moderate_profiles(db, user):
        return user
    raise HTTPException(
        status_code=status.HTTP_403_FORBIDDEN,
        detail="Réservé à la Direction et aux super-admins.",
    )
