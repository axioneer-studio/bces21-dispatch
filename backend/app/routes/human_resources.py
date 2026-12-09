"""Routes des ressources humaines (couche transport mince).

Tout compte validé voit la liste des employés (Dispatch) ; le reste de la page
est réservé au droit RH (formation qui le donne, ou grade de la Direction), qui
permet toutes ses actions.
"""

from fastapi import APIRouter, Depends, status
from sqlalchemy.ext.asyncio import AsyncSession

from app.controllers import human_resources as chr_
from app.deps import get_current_user, get_db, require_page_access
from app.models import User
from app.schemas import (
    EmployeeAccountLinkRequest,
    EmployeeCreateRequest,
    EmployeeOut,
    EmployeeProfileOut,
    EmployeeUpdateRequest,
    GradeOption,
    MessageResponse,
)
from app.services.profile_moderation import require_profile_moderator
from app.services.training_rights import require_hr_access

router = APIRouter(prefix="/api", tags=["human resources"])


@router.get(
    "/employees",
    response_model=list[EmployeeOut],
)
async def list_employees(
    db: AsyncSession = Depends(get_db),
    current_user: User = Depends(require_page_access("dispatch")),
) -> list[EmployeeOut]:
    return await chr_.list_employees(db, current_user)


@router.get(
    "/employees/{employee_id}/profile",
    response_model=EmployeeProfileOut,
)
async def employee_profile(
    employee_id: int,
    db: AsyncSession = Depends(get_db),
    current_user: User = Depends(require_page_access("dispatch")),
) -> EmployeeProfileOut:
    return await chr_.get_employee_profile(employee_id, db, current_user)


@router.delete(
    "/employees/{employee_id}/display-name",
    response_model=EmployeeOut,
    dependencies=[Depends(require_profile_moderator)],
)
async def revoke_display_name(
    employee_id: int, db: AsyncSession = Depends(get_db)
) -> EmployeeOut:
    return await chr_.revoke_display_name(employee_id, db)


@router.patch(
    "/employees/{employee_id}/astreinte-validate",
    response_model=EmployeeOut,
)
async def validate_astreinte(
    employee_id: int,
    current_user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> EmployeeOut:
    return await chr_.validate_astreinte(employee_id, current_user, db)


@router.delete(
    "/employees/{employee_id}/avatar",
    response_model=MessageResponse,
    dependencies=[Depends(require_profile_moderator)],
)
async def revoke_avatar(
    employee_id: int, db: AsyncSession = Depends(get_db)
) -> MessageResponse:
    return await chr_.revoke_avatar(employee_id, db)


@router.delete(
    "/employees/{employee_id}/profile-message",
    response_model=MessageResponse,
    dependencies=[Depends(require_profile_moderator)],
)
async def revoke_profile_message(
    employee_id: int, db: AsyncSession = Depends(get_db)
) -> MessageResponse:
    return await chr_.revoke_profile_message(employee_id, db)


@router.get(
    "/employee-accounts",
    dependencies=[Depends(require_hr_access)],
)
async def list_employee_accounts(db: AsyncSession = Depends(get_db)) -> list[dict]:
    return await chr_.list_employee_accounts(db)


@router.get(
    "/employee-grades",
    response_model=list[GradeOption],
    dependencies=[Depends(require_hr_access)],
)
async def list_employee_grade_options(
    db: AsyncSession = Depends(get_db),
) -> list[GradeOption]:
    return await chr_.list_employee_grade_options(db)


@router.post(
    "/employees",
    response_model=EmployeeOut,
    status_code=status.HTTP_201_CREATED,
    dependencies=[Depends(require_hr_access)],
)
async def create_employee(
    payload: EmployeeCreateRequest,
    db: AsyncSession = Depends(get_db),
) -> EmployeeOut:
    return await chr_.create_employee(payload, db)


@router.patch(
    "/employees/{employee_id}",
    response_model=EmployeeOut,
    dependencies=[Depends(require_hr_access)],
)
async def update_employee(
    employee_id: int,
    payload: EmployeeUpdateRequest,
    db: AsyncSession = Depends(get_db),
) -> EmployeeOut:
    return await chr_.update_employee(employee_id, payload, db)


@router.patch(
    "/employees/{employee_id}/account",
    response_model=EmployeeOut,
    dependencies=[Depends(require_hr_access)],
)
async def link_employee_account(
    employee_id: int,
    payload: EmployeeAccountLinkRequest,
    db: AsyncSession = Depends(get_db),
) -> EmployeeOut:
    return await chr_.link_employee_account(employee_id, payload, db)


@router.delete(
    "/employees/{employee_id}",
    response_model=MessageResponse,
    dependencies=[Depends(require_hr_access)],
)
async def delete_employee(
    employee_id: int, db: AsyncSession = Depends(get_db)
) -> MessageResponse:
    return await chr_.delete_employee(employee_id, db)
