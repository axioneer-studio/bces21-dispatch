"""Direction : les employés dont le grade a « Fait partie de la Direction »
(`grades.is_direction`, page Direction › Grades). Plusieurs grades et plusieurs
personnes peuvent en faire partie.

Le compte lié à la tuile d'un membre de la Direction a les droits super-admin
tant qu'il a un de ces grades, même sans le statut super-admin du compte
(`users.is_super_admin`) : s'il change pour un grade hors Direction, il ne les
garde que si son compte a ce statut. Avec les super-admins, la Direction donne
et retire ce statut aux autres comptes (page Direction, onglet Super-admins),
jamais le sien.

(Le module et le champ `is_service_chief` gardent leur ancien nom, « chef de
service », du temps où seul le grade le plus élevé comptait.)
"""

from sqlalchemy import select
from sqlalchemy.ext.asyncio import AsyncSession

from app.models import Employee, Grade, User


async def direction_grade_names(db: AsyncSession) -> list[str]:
    """Grades de la Direction, du plus haut au plus bas."""
    return list(
        (
            await db.execute(
                select(Grade.name)
                .where(Grade.is_direction.is_(True))
                .order_by(Grade.level.asc(), Grade.name.asc())
            )
        ).scalars().all()
    )


async def chief_employees(db: AsyncSession) -> list[Employee]:
    """Employés actifs dont le grade fait partie de la Direction."""
    return list(
        (
            await db.execute(
                select(Employee)
                .join(Grade, Employee.grade_id == Grade.id)
                .where(Grade.is_direction.is_(True), Employee.is_active.is_(True))
                .order_by(Employee.id)
            )
        ).scalars().all()
    )


async def is_service_chief(db: AsyncSession, user: User) -> bool:
    """Le compte a une tuile active d'un grade de la Direction."""
    employee_id = await db.scalar(
        select(Employee.id)
        .join(Grade, Employee.grade_id == Grade.id)
        .where(
            Employee.account_user_id == user.id,
            Employee.is_active.is_(True),
            Grade.is_direction.is_(True),
        )
        .limit(1)
    )
    return employee_id is not None
