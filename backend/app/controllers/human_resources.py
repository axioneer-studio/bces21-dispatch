"""Contrôleur des ressources humaines : employés, grades, comptes."""

import asyncio
import json
import unicodedata
from datetime import date, datetime
from zoneinfo import ZoneInfo

from fastapi import HTTPException
from sqlalchemy import select
from sqlalchemy.ext.asyncio import AsyncSession
from sqlalchemy.orm import selectinload

from app.config import get_settings
from app.controllers.avatars import delete_user_avatar, user_avatar_url
from app.controllers.dispatch import push_employees_changed, sync_google_sheets_now
from app.deps import get_current_user
from app.models import (
    DispatchAssignment,
    DispatchRadio,
    DispatchSlot,
    Employee,
    Grade,
    Training,
    TrainingMember,
    User,
)
from app.schemas import (
    EmployeeAccountLinkRequest,
    EmployeeCreateRequest,
    EmployeeOut,
    EmployeeProfileOut,
    EmployeeUpdateRequest,
    GradeOption,
    MessageResponse,
    MyTileUpdateRequest,
    ProfileMessageOut,
    ProfileMessageUpdateRequest,
    ProfileTrainingOut,
)
from app.services.grade_permissions import parse_grade_permissions
from app.services.training_rights import (
    emoji_key,
    employee_competencies,
    user_has_hr_access,
)


def _employee_out(
    employee: Employee, *, include_hr_details: bool = False
) -> EmployeeOut:
    try:
        competencies = json.loads(employee.competencies or "[]")
    except (TypeError, ValueError):
        competencies = []
    return EmployeeOut(
        id=employee.id,
        first_name=employee.first_name,
        last_name=employee.last_name,
        display_name=employee.display_name,
        astreinte_validated=employee.astreinte_validated,
        phone=employee.phone,
        email=employee.email if include_hr_details else None,
        arrival_date=employee.arrival_date,
        gender=employee.gender if include_hr_details else None,
        birth_date=employee.birth_date if include_hr_details else None,
        diploma=employee.diploma if include_hr_details else False,
        boat_license=employee.boat_license if include_hr_details else False,
        boat_license_date=employee.boat_license_date if include_hr_details else None,
        helicopter_license=employee.helicopter_license if include_hr_details else False,
        helicopter_license_date=(
            employee.helicopter_license_date if include_hr_details else None
        ),
        competencies=competencies if isinstance(competencies, list) else [],
        is_active=employee.is_active,
        is_temporary=employee.is_temporary,
        account_user_id=employee.account_user_id,
        account_username=(
            employee.account_user.discord_username if employee.account_user else None
        ),
        grade_id=employee.grade_id,
        grade_name=employee.grade.name if employee.grade else None,
        grade_level=employee.grade.level if employee.grade else None,
        grade_color=employee.grade.color if employee.grade else None,
        grade_is_direction=bool(employee.grade and employee.grade.is_direction),
        grade_permissions=parse_grade_permissions(
            employee.grade.permissions if employee.grade else None
        ),
        created_at=employee.created_at,
        updated_at=employee.updated_at,
    )


async def _own_tile(db: AsyncSession, user: User) -> Employee | None:
    return await db.scalar(
        select(Employee).where(
            Employee.account_user_id == user.id, Employee.is_active.is_(True)
        )
    )


def is_emoji_only(text: str) -> bool:
    """Rien que des emojis (et des espaces) : ils s'ajoutent après le prénom au
    lieu de le remplacer. Même règle que `isEmojiOnly` (frontend, utils/agent.ts)."""
    has_symbol = False
    for char in text:
        if char.isspace():
            continue
        category = unicodedata.category(char)
        if category == "So":
            has_symbol = True
        elif category in ("Sk", "Mn", "Me"):
            continue
        # Liant des emojis composés et marques des drapeaux de région.
        elif char == "‍" or "\U000e0020" <= char <= "\U000e007f":
            continue
        else:
            return False
    return has_symbol


def _shown_name(first_name: str, display_name: str | None) -> str:
    """Nom affiché sur la tuile : le nom choisi, ou le prénom suivi des emojis choisis."""
    first = (first_name or "").strip()
    chosen = (display_name or "").strip()
    if not chosen:
        return first
    return f"{first} {chosen}" if is_emoji_only(chosen) else chosen


def _tile_name(employee: Employee) -> str:
    return _shown_name(employee.first_name, employee.display_name)


async def get_my_tile(db: AsyncSession, user: User) -> EmployeeOut | None:
    """Tuile active liée au compte connecté, ou None s'il n'en a pas."""
    employee = await _own_tile(db, user)
    return _employee_out(employee) if employee else None


async def update_my_tile(
    payload: MyTileUpdateRequest, db: AsyncSession, user: User
) -> EmployeeOut:
    """Le titulaire change le nom affiché sur sa tuile : un nom remplace le
    prénom, des emojis seuls s'y ajoutent. Deux tuiles actives ne peuvent pas
    afficher le même nom : c'est justement ce qui les distingue."""
    employee = await _own_tile(db, user)
    if employee is None:
        raise HTTPException(
            status_code=404, detail="Aucune tuile n'est liée à votre compte."
        )
    name = payload.display_name
    if name and name.casefold() != employee.first_name.strip().casefold():
        shown = _shown_name(employee.first_name, name)
        others = (
            await db.execute(
                select(Employee).where(
                    Employee.is_active.is_(True), Employee.id != employee.id
                )
            )
        ).scalars()
        taken = next(
            (other for other in others if _tile_name(other).casefold() == shown.casefold()),
            None,
        )
        if taken is not None:
            raise HTTPException(
                status_code=409,
                detail=f"« {shown} » est déjà affiché sur une autre tuile. Choisissez un autre nom.",
            )
    employee.display_name = None if name == employee.first_name.strip() else name
    await db.commit()
    await db.refresh(employee)
    await push_employees_changed()
    return _employee_out(employee)


def _age(birth_date: date | None) -> int | None:
    if birth_date is None:
        return None
    today = datetime.now(ZoneInfo(get_settings().app_timezone)).date()
    before_birthday = (today.month, today.day) < (birth_date.month, birth_date.day)
    return today.year - birth_date.year - before_birthday


async def _profile_trainings(
    db: AsyncSession, employee: Employee
) -> list[ProfileTrainingOut]:
    """Formations de Pôles & Spé tenues par l'employé. Son rôle vient de sa ligne
    TrainingMember ; sans ligne, l'emoji de la formation dans ses compétences
    vaut « Validé ». Une formation sans emoji n'est donc listée que par sa ligne."""
    statuses = {
        member.training_id: member.status
        for member in (
            await db.execute(
                select(TrainingMember).where(TrainingMember.employee_id == employee.id)
            )
        ).scalars()
    }
    owned = {emoji_key(item) for item in employee_competencies(employee)}
    trainings = (
        await db.execute(
            select(Training)
            .where(Training.kind == "general")
            .order_by(Training.category.asc(), Training.name.asc())
        )
    ).scalars()
    result = []
    for training in trainings:
        status = statuses.get(training.id)
        if status is None and training.emoji and emoji_key(training.emoji) in owned:
            status = "validated"
        if status is not None:
            result.append(
                ProfileTrainingOut(
                    id=training.id,
                    name=training.name,
                    emoji=training.emoji,
                    category=training.category,
                    status=status,
                )
            )
    return result


async def get_employee_profile(
    employee_id: int, db: AsyncSession, current_user: User
) -> EmployeeProfileOut:
    """Profil d'une tuile pour la fenêtre « Détail » : identité, image du compte
    lié, téléphone, naissance et formations. Visible par tout compte validé ; une
    tuile désactivée reste réservée au droit RH, comme dans la liste."""
    employee = await db.get(Employee, employee_id)
    if employee is None or (
        not employee.is_active and not await user_has_hr_access(db, current_user)
    ):
        raise HTTPException(status_code=404, detail="Employé introuvable.")
    current_employee_id = await db.scalar(
        select(Employee.id).where(Employee.account_user_id == current_user.id)
    )
    centrale_slot_id = await db.scalar(
        select(DispatchSlot.id).where(DispatchSlot.kind == "centrale")
    )
    can_validate_astreinte = bool(
        current_employee_id is not None
        and centrale_slot_id is not None
        and await db.scalar(
            select(DispatchAssignment.id).where(
                DispatchAssignment.slot_id == centrale_slot_id,
                DispatchAssignment.employee_id == current_employee_id,
            )
        )
    )
    return EmployeeProfileOut(
        id=employee.id,
        first_name=employee.first_name,
        last_name=employee.last_name,
        display_name=employee.display_name,
        phone=employee.phone,
        birth_date=employee.birth_date,
        age=_age(employee.birth_date),
        grade_name=employee.grade.name if employee.grade else None,
        grade_color=employee.grade.color if employee.grade else None,
        competencies=employee_competencies(employee),
        avatar_url=(
            await user_avatar_url(db, employee.account_user_id)
            if employee.account_user_id
            else None
        ),
        profile_message=(
            employee.account_user.profile_message if employee.account_user else None
        ),
        trainings=await _profile_trainings(db, employee),
        astreinte_validated=employee.astreinte_validated,
        can_validate_astreinte=can_validate_astreinte,
    )


async def revoke_display_name(employee_id: int, db: AsyncSession) -> EmployeeOut:
    """Direction ou super-admin : la tuile revient au prénom. Son titulaire peut
    ensuite en choisir un autre."""
    employee = await db.get(Employee, employee_id)
    if employee is None:
        raise HTTPException(status_code=404, detail="Employé introuvable.")
    if employee.display_name is not None:
        employee.display_name = None
        await db.commit()
        await db.refresh(employee)
        await push_employees_changed()
    return _employee_out(employee, include_hr_details=True)


async def validate_astreinte(
    employee_id: int,
    current_user: User,
    db: AsyncSession,
) -> EmployeeOut:
    """Seule la Centrale valide l'astreinte d'un employé venant du pool."""
    # Lier le compte utilisateur à l'employé via account_user_id
    db_employee = (
        await db.execute(
            select(Employee).where(Employee.account_user_id == current_user.id)
        )
    ).scalar_one_or_none()
    if not db_employee:
        raise HTTPException(
            status_code=403,
            detail="Votre compte n'est lié à aucun employé.",
        )
    # Vérifier que l'employé est affecté au slot Centrale
    centrale_slot = (
        await db.execute(select(DispatchSlot).where(DispatchSlot.kind == "centrale"))
    ).scalar_one_or_none()
    if not centrale_slot:
        raise HTTPException(
            status_code=403,
            detail="Aucun slot Centrale trouvé.",
        )
    is_in_centrale = (
        await db.execute(
            select(DispatchAssignment).where(
                DispatchAssignment.slot_id == centrale_slot.id,
                DispatchAssignment.employee_id == db_employee.id,
            )
        )
    ).scalar_one_or_none()
    if not is_in_centrale:
        raise HTTPException(
            status_code=403,
            detail="Seul Centrale peut valider une astreinte.",
        )
    target = await db.get(Employee, employee_id)
    if target is None:
        raise HTTPException(status_code=404, detail="Employé introuvable.")
    target_assignment = await db.scalar(
        select(DispatchAssignment).where(DispatchAssignment.employee_id == target.id)
    )
    target_slot = (
        await db.get(DispatchSlot, target_assignment.slot_id)
        if target_assignment is not None
        else None
    )
    if target_slot is None or target_slot.kind != "astreinte":
        raise HTTPException(
            status_code=409,
            detail="Cet employé n'est pas actuellement d'astreinte.",
        )
    target.astreinte_validated = True
    await db.commit()
    await db.refresh(target)
    await push_employees_changed()
    return _employee_out(target, include_hr_details=True)


async def revoke_avatar(employee_id: int, db: AsyncSession) -> MessageResponse:
    """Direction ou super-admin : retire l'image de profil du compte lié à la tuile."""
    employee = await db.get(Employee, employee_id)
    if employee is None:
        raise HTTPException(status_code=404, detail="Employé introuvable.")
    if employee.account_user_id is None or not await delete_user_avatar(
        db, employee.account_user_id
    ):
        raise HTTPException(
            status_code=404, detail="Ce compte n'a pas d'image de profil."
        )
    await push_employees_changed()
    return MessageResponse(message="Image de profil retirée.")


async def revoke_profile_message(employee_id: int, db: AsyncSession) -> MessageResponse:
    """Direction ou super-admin : retire la description du compte lié à la tuile.
    Son titulaire peut ensuite en écrire une autre."""
    employee = await db.get(Employee, employee_id)
    if employee is None:
        raise HTTPException(status_code=404, detail="Employé introuvable.")
    account = (
        await db.get(User, employee.account_user_id)
        if employee.account_user_id is not None
        else None
    )
    if account is None or not account.profile_message:
        raise HTTPException(
            status_code=404, detail="Ce compte n'a pas de description."
        )
    account.profile_message = None
    await db.commit()
    await push_employees_changed()
    return MessageResponse(message="Description retirée.")


async def update_my_profile_message(
    payload: ProfileMessageUpdateRequest, db: AsyncSession, user: User
) -> ProfileMessageOut:
    """Description du compte connecté, visible par tous dans le détail de sa tuile."""
    user.profile_message = payload.message
    await db.commit()
    return ProfileMessageOut(profile_message=user.profile_message)


async def _validate_account_link(
    db: AsyncSession, account_user_id: int | None, employee_id: int | None = None
) -> User | None:
    if account_user_id is None:
        return None
    user = await db.get(User, account_user_id)
    if user is None:
        raise HTTPException(status_code=404, detail="Compte utilisateur introuvable.")
    if user.status != "active":
        raise HTTPException(status_code=409, detail="Ce compte n’est pas actif.")
    filters = [Employee.account_user_id == account_user_id]
    if employee_id is not None:
        filters.append(Employee.id != employee_id)
    existing = await db.execute(select(Employee.id).where(*filters))
    if existing.scalar_one_or_none() is not None:
        raise HTTPException(
            status_code=409, detail="Ce compte est déjà lié à un employé."
        )
    return user


async def list_employees(db: AsyncSession, current_user: User) -> list[EmployeeOut]:
    employees_query = select(Employee).order_by(
        Employee.is_active.desc(), Employee.first_name.asc(), Employee.last_name.asc()
    )
    # Tout le monde voit la liste des employés (Dispatch) ; les employés
    # désactivés et les détails RH sont réservés au droit RH (formation ou Direction).
    include_hr_details = await user_has_hr_access(db, current_user)
    if not include_hr_details:
        employees_query = employees_query.where(Employee.is_active.is_(True))
    employees = (await db.execute(employees_query)).scalars().all()
    return [
        _employee_out(employee, include_hr_details=include_hr_details)
        for employee in employees
    ]


async def list_employee_accounts(db: AsyncSession) -> list[dict]:
    users = (
        (
            await db.execute(
                select(User)
                .where(User.status == "active")
                .order_by(
                    User.prenom_rp.asc().nulls_last(), User.discord_username.asc()
                )
            )
        )
        .scalars()
        .all()
    )
    return [
        {
            "id": user.id,
            "name": f"{user.prenom_rp or ''} {user.nom_rp or ''}".strip()
            or user.discord_username,
            "discord_username": user.discord_username,
        }
        for user in users
    ]


async def list_employee_grade_options(db: AsyncSession) -> list[GradeOption]:
    grades = (
        (await db.execute(select(Grade).order_by(Grade.level.asc(), Grade.name.asc())))
        .scalars()
        .all()
    )
    return [
        GradeOption(id=grade.id, name=grade.name, level=grade.level, color=grade.color)
        for grade in grades
    ]


async def create_employee(
    payload: EmployeeCreateRequest, db: AsyncSession
) -> EmployeeOut:
    grade = (
        await db.get(Grade, payload.grade_id) if payload.grade_id is not None else None
    )
    if payload.grade_id is not None and grade is None:
        raise HTTPException(status_code=404, detail="Grade introuvable.")
    if payload.account_user_id is not None:
        await _validate_account_link(db, payload.account_user_id)

    employee = Employee(
        first_name=payload.first_name.strip(),
        last_name=payload.last_name.strip(),
        phone=payload.phone.strip() if payload.phone else None,
        email=payload.email,
        arrival_date=payload.arrival_date,
        gender=payload.gender,
        birth_date=payload.birth_date,
        diploma=payload.diploma,
        boat_license=payload.boat_license,
        boat_license_date=payload.boat_license_date if payload.boat_license else None,
        helicopter_license=payload.helicopter_license,
        helicopter_license_date=(
            payload.helicopter_license_date if payload.helicopter_license else None
        ),
        competencies=json.dumps(payload.competencies, ensure_ascii=False),
        grade_id=payload.grade_id,
        grade=grade,
        account_user_id=payload.account_user_id,
    )
    db.add(employee)
    await db.commit()
    await db.refresh(employee)
    await push_employees_changed()
    return _employee_out(employee, include_hr_details=True)


async def update_employee(
    employee_id: int, payload: EmployeeUpdateRequest, db: AsyncSession
) -> EmployeeOut:
    employee = await db.get(Employee, employee_id)
    if employee is None:
        raise HTTPException(status_code=404, detail="Employé introuvable.")

    data = payload.model_dump(exclude_unset=True)
    grade_changed = "grade_id" in data and data["grade_id"] != employee.grade_id
    if data.get("boat_license") is False:
        data["boat_license_date"] = None
    if data.get("helicopter_license") is False:
        data["helicopter_license_date"] = None
    if "account_user_id" in data and data["account_user_id"] is not None:
        await _validate_account_link(db, data["account_user_id"], employee_id)
    if "grade_id" in data:
        target_grade = (
            await db.get(Grade, data["grade_id"])
            if data["grade_id"] is not None
            else None
        )
        if data["grade_id"] is not None and target_grade is None:
            raise HTTPException(status_code=404, detail="Grade introuvable.")
    if "grade_id" in data:
        employee.grade = target_grade
    target_account_id = employee.account_user_id
    if data.get("is_active") is True and target_account_id is not None:
        linked_user = await db.get(User, target_account_id)
        if linked_user is not None and linked_user.status == "pending":
            raise HTTPException(
                status_code=409,
                detail="Le compte lié est en attente de validation.",
            )
    if data.get("is_active") is False:
        assignment = await db.execute(
            select(DispatchAssignment.id).where(
                DispatchAssignment.employee_id == employee_id
            )
        )
        radio = await db.execute(
            select(DispatchRadio.id).where(DispatchRadio.employee_id == employee_id)
        )
        if (
            assignment.scalar_one_or_none() is not None
            or radio.scalar_one_or_none() is not None
        ):
            raise HTTPException(
                status_code=409,
                detail="Retirez cet employé des postes et des radios avant de le désactiver.",
            )
    if "display_name" in data:
        name = data["display_name"]
        if name and name.casefold() != employee.first_name.strip().casefold():
            others = (
                await db.execute(
                    select(Employee).where(
                        Employee.is_active.is_(True), Employee.id != employee.id
                    )
                )
            ).scalars()
            taken = next(
                (
                    other
                    for other in others
                    if (other.display_name or other.first_name).casefold()
                    == name.casefold()
                ),
                None,
            )
            if taken is not None:
                raise HTTPException(
                    status_code=409,
                    detail=f"« {name} » est déjà affiché sur une autre tuile. Choisissez un autre nom.",
                )
    for key, value in data.items():
        if key == "competencies":
            value = json.dumps(value, ensure_ascii=False)
        elif key in {"first_name", "last_name"} and value is not None:
            value = value.strip()
        elif key == "phone" and value is not None:
            value = value.strip() or None
        setattr(employee, key, value)
    await db.commit()
    await db.refresh(employee)
    await push_employees_changed()
    if grade_changed:
        asyncio.create_task(sync_google_sheets_now())
    return _employee_out(employee, include_hr_details=True)


async def link_employee_account(
    employee_id: int, payload: EmployeeAccountLinkRequest, db: AsyncSession
) -> EmployeeOut:
    employee = await db.get(Employee, employee_id)
    if employee is None:
        raise HTTPException(status_code=404, detail="Employé introuvable.")
    account = await _validate_account_link(db, payload.account_user_id, employee_id)
    employee.account_user = account
    await db.commit()
    await db.refresh(employee)
    await push_employees_changed()
    return _employee_out(employee, include_hr_details=True)


async def delete_employee(employee_id: int, db: AsyncSession) -> MessageResponse:
    employee = await db.get(Employee, employee_id)
    if employee is None:
        raise HTTPException(status_code=404, detail="Employé introuvable.")
    if employee.account_user_id is not None:
        raise HTTPException(
            status_code=409,
            detail="Déliez le compte utilisateur avant de supprimer cet employé.",
        )
    assignment = await db.execute(
        select(DispatchAssignment.id).where(
            DispatchAssignment.employee_id == employee_id
        )
    )
    radio = await db.execute(
        select(DispatchRadio.id).where(DispatchRadio.employee_id == employee_id)
    )
    if (
        assignment.scalar_one_or_none() is not None
        or radio.scalar_one_or_none() is not None
    ):
        raise HTTPException(
            status_code=409,
            detail="Retirez d’abord cet employé des postes et des radios.",
        )
    await db.delete(employee)
    await db.commit()
    await push_employees_changed()
    return MessageResponse(message="Employé supprimé.")
