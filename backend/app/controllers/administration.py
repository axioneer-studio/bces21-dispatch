"""Contrôleur Administration : utilisateurs, rôles, paramètres, Google Sheets."""

import asyncio
import json
import logging
import re
from datetime import datetime, time

from fastapi import HTTPException, UploadFile, status
from sqlalchemy import delete, func, select
from sqlalchemy.exc import IntegrityError
from sqlalchemy.ext.asyncio import AsyncSession
from sqlalchemy.orm import selectinload

from app.config import get_settings
from app.controllers.avatars import delete_stored_object
from app.controllers.dispatch import (
    manager as ws_manager,
    push_employees_changed,
    push_snapshot,
    sync_google_sheets_now,
)
from app.deps import PAGE_KEYS, user_has_page_access
from app.services.account_cleanup import detach_accounts
from app.models import ApplicationSetting, Employee, Role, User, user_roles
from app.schemas import (
    BloodSheetConfigOut,
    BloodSheetConfigUpdateRequest,
    AdminUserOut,
    AdminUserRolesUpdateRequest,
    AdminUserStatusUpdateRequest,
    ApplicationSettingsOut,
    ApplicationSettingsUpdateRequest,
    GoogleSheetsConfigOut,
    GoogleSheetsConfigUpdateRequest,
    GoogleSheetsTestResponse,
    MessageResponse,
    RoleCreateRequest,
    RoleOut,
    RoleUpdateRequest,
    StormSettingsOut,
    StormSettingsUpdateRequest,
    SuperAdminUpdateRequest,
)
from app.services import blood_sheet, storm
from app.services.astreinte_alert_settings import (
    read_astreinte_alert_delays,
    write_astreinte_alert_delays,
)
from app.services.app_permissions import APP_PERMISSION_CATALOG, SPECTATOR_PERMISSIONS
from app.services.service_chief import chief_employees
from app.services.google_sheets_service import (
    GoogleSheetsError,
    build_from_db,
    invalidate_service_account_cache,
    load_settings_from_db,
)
from app.services.role_locks import (
    is_restricted,
    locked_labels,
    role_locks as account_role_locks,
)
from app.services.s3_service import S3ServiceError, s3_service

logger = logging.getLogger("bces.admin")


def _role_out(role: Role, users_count: int) -> RoleOut:
    try:
        pages = json.loads(role.pages)
    except (TypeError, ValueError):
        pages = []
    return RoleOut(
        id=role.id,
        name=role.name,
        pages=pages if isinstance(pages, list) else [],
        permissions=_parse_app_permissions(role.permissions),
        read_only=role.read_only,
        users_count=users_count,
    )


def _parse_app_permissions(value: str | None) -> list[str]:
    try:
        permissions = json.loads(value or "[]")
    except (TypeError, ValueError):
        return []
    if not isinstance(permissions, list):
        return []
    return [
        permission for permission in permissions if permission in APP_PERMISSION_CATALOG
    ]


def _discord_role_flags(discord_id: str) -> tuple[bool, bool]:
    settings = get_settings()
    dev_ids = settings.discord_dev_user_id_list
    staff_21_ids = settings.discord_staff_21_user_id_list
    return (discord_id in dev_ids, discord_id in staff_21_ids)


def _admin_user_out(
    user: User, chief_user_ids: set[int] | None = None
) -> AdminUserOut:
    if chief_user_ids is None:
        chief_user_ids = set()
    is_dev, is_staff_21 = _discord_role_flags(str(user.discord_id))
    return AdminUserOut(
        id=user.id,
        discord_username=user.discord_username,
        first_name=user.prenom_rp,
        last_name=user.nom_rp,
        status=user.status or "active",
        role_ids=[role.id for role in user.roles],
        role_names=[role.name for role in user.roles],
        is_super_admin=user.is_super_admin,
        super_admin_enabled=user.super_admin_enabled,
        is_service_chief=user.id in chief_user_ids,
        is_dev=is_dev,
        is_staff_21=is_staff_21,
        created_at=user.created_at,
    )


def _validate_pages(pages: list[str] | None) -> list[str]:
    if pages is None:
        return []
    unknown = set(pages) - PAGE_KEYS
    if unknown:
        raise HTTPException(
            status_code=422,
            detail=f"Pages inconnues : {', '.join(sorted(unknown))}.",
        )
    return list(dict.fromkeys(pages))


def _validate_app_permissions(permissions: list[str] | None) -> list[str]:
    if permissions is None:
        return []
    unknown = set(permissions) - APP_PERMISSION_CATALOG.keys()
    if unknown:
        raise HTTPException(
            status_code=422,
            detail=f"Permissions inconnues : {', '.join(sorted(unknown))}.",
        )
    return list(dict.fromkeys(permissions))


def _refuse_locked(action: str) -> None:
    raise HTTPException(
        status_code=status.HTTP_403_FORBIDDEN,
        detail=f"Vous avez « Gérer l’hôpital » : vous ne pouvez pas {action}.",
    )


def _ensure_unlocked(
    current_user: User,
    action: str,
    *,
    permissions: set[str] = frozenset(),
    pages: set[str] = frozenset(),
) -> None:
    """Refuse de changer ce que le compte ne peut pas toucher (voir
    services/role_locks.py). `action` reçoit les libellés concernés."""
    labels = locked_labels(current_user, permissions=set(permissions), pages=set(pages))
    if labels:
        _refuse_locked(action.format(" et ".join(labels)))


def _is_app_admin(user: User) -> bool:
    return user.is_super_admin or user_has_page_access(user, "administration")


async def _ensure_another_admin_remains(db: AsyncSession, target: User) -> None:
    if not _is_app_admin(target):
        return
    users = (await db.execute(select(User).where(User.id != target.id))).scalars().all()
    if any(
        _is_app_admin(user) and (user.status or "active") == "active" for user in users
    ):
        return
    raise HTTPException(
        status_code=409,
        detail="Impossible de retirer le dernier administrateur actif.",
    )


async def list_users(db: AsyncSession) -> list[AdminUserOut]:
    chiefs = await chief_employees(db)
    chief_user_ids = {
        employee.account_user_id
        for employee in chiefs
        if employee.account_user_id is not None
    }
    users = (
        (
            await db.execute(
                select(User).order_by(User.created_at.desc(), User.id.desc())
            )
        )
        .scalars()
        .all()
    )
    return [_admin_user_out(user, chief_user_ids) for user in users]


async def update_user_roles(
    user_id: int,
    payload: AdminUserRolesUpdateRequest,
    current_user: User,
    db: AsyncSession,
) -> AdminUserOut:
    """Remplace les rôles du compte : il cumule les pages et permissions de chacun."""
    target = await db.get(User, user_id)
    if target is None:
        raise HTTPException(status_code=404, detail="Utilisateur introuvable.")
    role_ids = list(dict.fromkeys(payload.role_ids))
    next_roles = (
        (await db.execute(select(Role).where(Role.id.in_(role_ids)))).scalars().all()
        if role_ids
        else []
    )
    if len(next_roles) != len(role_ids):
        raise HTTPException(status_code=404, detail="Rôle introuvable.")
    current_ids = {role.id for role in target.roles}
    changed_roles = [role for role in next_roles if role.id not in current_ids] + [
        role for role in target.roles if role.id not in set(role_ids)
    ]
    if changed_roles and target.id == current_user.id and is_restricted(current_user):
        _refuse_locked("changer vos propres rôles")
    for role in changed_roles:
        _ensure_unlocked(
            current_user,
            "donner ou retirer un rôle qui donne {}",
            pages=set(_parse_pages(role.pages)),
        )

    # Un rôle Spectateur l'emporte sur les autres : il retire Administration.
    removes_admin_access = _is_app_admin(target) and not (
        target.is_super_admin
        or (
            not any(role.read_only for role in next_roles)
            and any("administration" in _parse_pages(role.pages) for role in next_roles)
        )
    )
    if removes_admin_access:
        await _ensure_another_admin_remains(db, target)

    target.roles = sorted(next_roles, key=lambda role: role.name.lower())
    await db.commit()
    await db.refresh(target, ["roles"])
    return _admin_user_out(target)


async def _ensure_admin_outside_role(db: AsyncSession, role_id: int) -> None:
    """Passer un rôle en Spectateur retire Administration à ses comptes : il
    doit rester un administrateur actif en dehors de ce rôle."""
    users = (await db.execute(select(User))).scalars().all()
    admins = [
        user
        for user in users
        if (user.status or "active") == "active" and _is_app_admin(user)
    ]
    if admins and all(
        not user.is_super_admin and any(role.id == role_id for role in user.roles)
        for user in admins
    ):
        raise HTTPException(
            status_code=409,
            detail="Impossible de retirer le dernier administrateur actif.",
        )


async def update_super_admin(
    user_id: int, payload: SuperAdminUpdateRequest, db: AsyncSession
) -> MessageResponse:
    target = await db.get(User, user_id)
    if target is None:
        raise HTTPException(status_code=404, detail="Utilisateur introuvable.")
    if (
        target.is_super_admin
        and not payload.is_super_admin
        and not user_has_page_access(target, "administration")
    ):
        await _ensure_another_admin_remains(db, target)
    if payload.is_super_admin and not target.is_super_admin:
        target.super_admin_enabled = True
    target.is_super_admin = payload.is_super_admin
    await db.commit()
    return MessageResponse(message="Droits super-admin mis à jour.")


async def set_user_activation(
    user_id: int,
    payload: AdminUserStatusUpdateRequest,
    current_user: User,
    db: AsyncSession,
) -> MessageResponse:
    target = await db.get(User, user_id)
    if target is None:
        raise HTTPException(status_code=404, detail="Utilisateur introuvable.")
    if target.id == current_user.id and not payload.is_active:
        raise HTTPException(
            status_code=409,
            detail="Vous ne pouvez pas désactiver votre propre compte.",
        )
    if target.status == "pending":
        raise HTTPException(
            status_code=409,
            detail="Validez ou refusez d’abord la demande d’inscription.",
        )
    if not payload.is_active and target.status == "active":
        await _ensure_another_admin_remains(db, target)
    target.status = "active" if payload.is_active else "disabled"
    await db.commit()
    if not payload.is_active:
        await ws_manager.revoke_user(target.id)
    return MessageResponse(
        message="Compte activé." if payload.is_active else "Compte désactivé."
    )


async def delete_user(
    user_id: int, current_user: User, db: AsyncSession
) -> MessageResponse:
    target = await db.get(User, user_id)
    if target is None:
        raise HTTPException(status_code=404, detail="Utilisateur introuvable.")
    if target.id == current_user.id:
        raise HTTPException(
            status_code=409,
            detail="Vous ne pouvez pas supprimer votre propre compte.",
        )
    await _ensure_another_admin_remains(db, target)

    # SQLite n'applique pas les clés étrangères : rôles, tuile, image… partent
    # explicitement avec le compte (cf. account_cleanup).
    avatar_keys, tile_unlinked = await detach_accounts(db, [target.id])
    await db.delete(target)
    await db.commit()
    for key in avatar_keys:
        await delete_stored_object(key)
    await ws_manager.revoke_user(user_id)
    if tile_unlinked:
        await push_employees_changed()
    return MessageResponse(message="Compte utilisateur supprimé.")


def _parse_pages(value: str | None) -> list[str]:
    try:
        pages = json.loads(value or "[]")
    except (TypeError, ValueError):
        return []
    return pages if isinstance(pages, list) else []


async def list_roles(db: AsyncSession) -> list[RoleOut]:
    roles = (await db.execute(select(Role).order_by(Role.name))).scalars().all()
    return [_role_out(role, await _role_users_count(db, role.id)) for role in roles]


async def _role_users_count(db: AsyncSession, role_id: int) -> int:
    count = await db.scalar(
        select(func.count())
        .select_from(user_roles)
        .where(user_roles.c.role_id == role_id)
    )
    return count or 0


async def list_app_permissions() -> list[dict]:
    return [
        {"key": key, "label": label, "spectator": key in SPECTATOR_PERMISSIONS}
        for key, label in APP_PERMISSION_CATALOG.items()
    ]


def role_locks(current_user: User) -> dict:
    return account_role_locks(current_user)


async def create_role(
    payload: RoleCreateRequest, current_user: User, db: AsyncSession
) -> RoleOut:
    # Un rôle Spectateur ne donne aucune page, et seulement les permissions qui
    # passent le mode spectateur (« Prendre en charge les blessés »).
    pages = [] if payload.read_only else _validate_pages(payload.pages)
    permissions = _validate_app_permissions(payload.permissions)
    if payload.read_only:
        permissions = [p for p in permissions if p in SPECTATOR_PERMISSIONS]
    _ensure_unlocked(
        current_user,
        "donner {} à un rôle",
        permissions=set(permissions),
        pages=set(pages),
    )
    name = payload.name.strip()
    existing = await db.scalar(
        select(Role.id).where(func.lower(Role.name) == name.lower())
    )
    if existing is not None:
        raise HTTPException(status_code=409, detail="Ce rôle existe déjà.")
    role = Role(
        name=name,
        pages=json.dumps(pages),
        permissions=json.dumps(permissions),
        read_only=payload.read_only,
    )
    db.add(role)
    try:
        await db.commit()
    except IntegrityError as exc:
        await db.rollback()
        raise HTTPException(status_code=409, detail="Ce rôle existe déjà.") from exc
    await db.refresh(role)
    return _role_out(role, 0)


async def update_role(
    role_id: int, payload: RoleUpdateRequest, current_user: User, db: AsyncSession
) -> RoleOut:
    role = await db.get(Role, role_id)
    if role is None:
        raise HTTPException(status_code=404, detail="Rôle introuvable.")
    data = payload.model_dump(exclude_unset=True)
    if data.get("read_only") is None:
        data.pop("read_only", None)
    if data.get("read_only", role.read_only):
        # Un rôle Spectateur ne donne aucune page, et seulement les permissions
        # qui passent le mode spectateur : on retire les autres.
        data["pages"] = []
        current = (
            data["permissions"]
            if data.get("permissions") is not None
            else _parse_app_permissions(role.permissions)
        )
        data["permissions"] = [p for p in current if p in SPECTATOR_PERMISSIONS]
    if data.get("read_only") and not role.read_only:
        await _ensure_admin_outside_role(db, role_id)
    if "name" in data and data["name"] is not None:
        data["name"] = data["name"].strip()
        existing = await db.scalar(
            select(Role.id).where(
                func.lower(Role.name) == data["name"].lower(), Role.id != role_id
            )
        )
        if existing is not None:
            raise HTTPException(status_code=409, detail="Ce rôle existe déjà.")
    if "pages" in data:
        next_pages = _validate_pages(data["pages"])
        _ensure_unlocked(
            current_user,
            "changer {} sur un rôle",
            pages=set(next_pages) ^ set(_parse_pages(role.pages)),
        )
        if (
            "administration" in _parse_pages(role.pages)
            and "administration" not in next_pages
        ):
            all_users = (await db.execute(select(User))).scalars().all()
            role_has_users = any(
                any(user_role.id == role_id for user_role in user.roles)
                for user in all_users
            )
            admin_remains = any(
                (user.status or "active") == "active"
                and (
                    user.is_super_admin
                    or any(
                        user_role.id != role_id
                        and "administration" in _parse_pages(user_role.pages)
                        for user_role in user.roles
                    )
                )
                for user in all_users
            )
            if role_has_users and not admin_remains:
                raise HTTPException(
                    status_code=409,
                    detail="Impossible de retirer le dernier administrateur actif.",
                )
        data["pages"] = json.dumps(next_pages)
    if "permissions" in data:
        next_permissions = _validate_app_permissions(data["permissions"])
        _ensure_unlocked(
            current_user,
            "changer {} sur un rôle",
            permissions=set(next_permissions)
            ^ set(_parse_app_permissions(role.permissions)),
        )
        data["permissions"] = json.dumps(next_permissions)
    for key, value in data.items():
        setattr(role, key, value)
    try:
        await db.commit()
    except IntegrityError as exc:
        await db.rollback()
        raise HTTPException(status_code=409, detail="Ce rôle existe déjà.") from exc
    await db.refresh(role)
    return _role_out(role, await _role_users_count(db, role_id))


async def delete_role(
    role_id: int, current_user: User, db: AsyncSession
) -> MessageResponse:
    role = await db.get(Role, role_id)
    if role is None:
        raise HTTPException(status_code=404, detail="Rôle introuvable.")
    _ensure_unlocked(
        current_user,
        "supprimer un rôle qui donne {}",
        permissions=set(_parse_app_permissions(role.permissions)),
        pages=set(_parse_pages(role.pages)),
    )

    if "administration" in _parse_pages(role.pages):
        users = (
            (await db.execute(select(User).options(selectinload(User.roles))))
            .scalars()
            .all()
        )
        admin_remains = any(
            (user.status or "active") == "active"
            and (
                user.is_super_admin
                or any(
                    user_role.id != role_id
                    and "administration" in _parse_pages(user_role.pages)
                    for user_role in user.roles
                )
            )
            for user in users
        )
        if not admin_remains:
            raise HTTPException(
                status_code=409,
                detail="Impossible de supprimer le dernier rôle administrateur actif.",
            )

    await db.execute(delete(user_roles).where(user_roles.c.role_id == role_id))
    await db.delete(role)
    await db.commit()
    return MessageResponse(message="Rôle retiré des comptes et supprimé.")


async def get_application_settings(db: AsyncSession) -> ApplicationSettingsOut:
    setting = await db.get(ApplicationSetting, "registration_open")
    (
        astreinte_delay,
        astreinte_fin_delay,
        astreinte_to_fin_delay,
        astreinte_fin_enabled,
        astreinte_to_fin_enabled,
        astreinte_enabled,
    ) = await read_astreinte_alert_delays(db)
    return ApplicationSettingsOut(
        registration_open=setting is None or setting.value == "true",
        astreinte_alert_delay_minutes=astreinte_delay,
        astreinte_fin_alert_delay_minutes=astreinte_fin_delay,
        astreinte_to_fin_alert_delay_minutes=astreinte_to_fin_delay,
        astreinte_fin_alert_enabled=astreinte_fin_enabled,
        astreinte_to_fin_alert_enabled=astreinte_to_fin_enabled,
        astreinte_alert_enabled=astreinte_enabled,
    )


async def update_application_settings(
    payload: ApplicationSettingsUpdateRequest, db: AsyncSession
) -> ApplicationSettingsOut:
    setting = await db.get(ApplicationSetting, "registration_open")
    if setting is None:
        setting = ApplicationSetting(
            key="registration_open",
            value="true" if payload.registration_open else "false",
        )
        db.add(setting)
    else:
        setting.value = "true" if payload.registration_open else "false"
    await write_astreinte_alert_delays(
        db,
        payload.astreinte_alert_delay_minutes,
        payload.astreinte_fin_alert_delay_minutes,
        payload.astreinte_to_fin_alert_delay_minutes,
        payload.astreinte_fin_alert_enabled,
        payload.astreinte_to_fin_alert_enabled,
        payload.astreinte_alert_enabled,
    )
    await db.commit()
    await push_snapshot(db)
    return ApplicationSettingsOut(
        registration_open=payload.registration_open,
        astreinte_alert_delay_minutes=payload.astreinte_alert_delay_minutes,
        astreinte_fin_alert_delay_minutes=payload.astreinte_fin_alert_delay_minutes,
        astreinte_to_fin_alert_delay_minutes=payload.astreinte_to_fin_alert_delay_minutes,
        astreinte_fin_alert_enabled=payload.astreinte_fin_alert_enabled,
        astreinte_to_fin_alert_enabled=payload.astreinte_to_fin_alert_enabled,
        astreinte_alert_enabled=payload.astreinte_alert_enabled,
    )


def _storm_settings_out(schedule: storm.StormSchedule) -> StormSettingsOut:
    zone = storm.storm_zone()
    return StormSettingsOut(
        enabled=schedule.enabled,
        time=schedule.at.strftime("%H:%M"),
        timezone=zone.key,
        next_storm_at=(
            storm.next_storm(datetime.now(zone), schedule.at)
            if schedule.enabled
            else None
        ),
    )


async def get_storm_settings(db: AsyncSession) -> StormSettingsOut:
    return _storm_settings_out(await storm.read_schedule(db))


async def update_storm_settings(
    payload: StormSettingsUpdateRequest, db: AsyncSession
) -> StormSettingsOut:
    schedule = storm.StormSchedule(
        enabled=payload.enabled, at=time.fromisoformat(payload.time)
    )
    await storm.write_schedule(db, schedule)
    return _storm_settings_out(schedule)


async def get_google_sheets_config(db: AsyncSession) -> GoogleSheetsConfigOut:
    """Récupère la configuration Google Sheets (sans données sensibles)."""
    settings = await load_settings_from_db(db)
    service = await build_from_db(db)
    configured = service.configured

    spreadsheet_id = str(settings["spreadsheet_id"])
    sheet_name = str(settings["sheet_name"])
    timeout_seconds = int(settings["timeout_seconds"])
    s3_key = str(settings["s3_key"])

    read_spreadsheet_id = str(settings["read_spreadsheet_id"])
    read_sheet_name = str(settings["read_sheet_name"])
    read_lses_cell = str(settings["read_lses_cell"])
    read_safd_cell = str(settings["read_safd_cell"])
    write_name_cell = str(settings["write_name_cell"])
    write_phone_cell = str(settings["write_phone_cell"])
    write_hospital_cell = str(settings["write_hospital_cell"])
    write_info_cell = str(settings["write_info_cell"])
    write_info_text = str(settings["write_info_text"])
    write_info_auto_text = str(settings["write_info_auto_text"])

    try:
        service_account_configured = s3_service.object_exists(
            s3_key, prefix="credentials/"
        )
    except S3ServiceError:
        service_account_configured = False

    connection_status = "non_configuré"
    connection_error: str | None = None

    if not spreadsheet_id:
        connection_error = "Spreadsheet ID manquant."
    elif not sheet_name:
        connection_error = "Nom d'onglet manquant."
    elif not service_account_configured:
        connection_error = "Credentials du compte de service introuvables sur S3."
    else:
        connection_status = "connecté"
        try:
            test = await asyncio.wait_for(service.test_connection(), timeout=5.0)
            if not test["connected"]:
                connection_status = "erreur"
                connection_error = test.get("error") or "Erreur de connexion inconnue."
        except TimeoutError:
            logger.warning("Test de connexion Google Sheets dépassé (timeout 5s).")
            connection_status = "erreur"
            connection_error = "Connexion Google Sheets dépassée (timeout)."
        except Exception as exc:  # pylint: disable=broad-except
            logger.exception("Erreur lors du test de connexion Google Sheets.")
            connection_status = "erreur"
            connection_error = str(exc)

    return GoogleSheetsConfigOut(
        configured=configured,
        enabled=bool(settings["enabled"]),
        spreadsheet_id=spreadsheet_id,
        sheet_name=sheet_name,
        timeout_seconds=timeout_seconds,
        service_account_configured=service_account_configured,
        connection_status=connection_status,
        connection_error=connection_error,
        read_enabled=bool(settings["read_enabled"]),
        read_spreadsheet_id=read_spreadsheet_id,
        read_sheet_name=read_sheet_name,
        read_lses_cell=read_lses_cell,
        read_safd_cell=read_safd_cell,
        write_name_cell=write_name_cell,
        write_phone_cell=write_phone_cell,
        write_hospital_cell=write_hospital_cell,
        write_info_cell=write_info_cell,
        write_info_text=write_info_text,
        write_info_auto_text=write_info_auto_text,
    )


async def update_google_sheets_config(
    payload: GoogleSheetsConfigUpdateRequest, db: AsyncSession
) -> GoogleSheetsConfigOut:
    """Met à jour la configuration Google Sheets (Spreadsheet ID, nom d'onglet, activation, délai)."""

    logger.info(
        "Saving Google Sheets config: "
        f"spreadsheet_id={payload.spreadsheet_id}, "
        f"sheet_name={payload.sheet_name}, enabled={payload.enabled}"
    )
    logger.info(
        "Payload received: "
        f"read_spreadsheet_id={payload.read_spreadsheet_id}, "
        f"read_sheet_name={payload.read_sheet_name}, "
        f"read_lses_cell={payload.read_lses_cell}, "
        f"read_safd_cell={payload.read_safd_cell}, "
        f"read_enabled={payload.read_enabled}"
    )
    logger.info(
        "Payload write: "
        f"write_name_cell={payload.write_name_cell}, "
        f"write_phone_cell={payload.write_phone_cell}, "
        f"write_hospital_cell={payload.write_hospital_cell}, "
        f"write_info_cell={payload.write_info_cell}, "
        f"write_info_text={payload.write_info_text}"
    )

    current_settings = await load_settings_from_db(db)
    write_settings_changed = (
        current_settings["enabled"] != payload.enabled
        or current_settings["spreadsheet_id"] != payload.spreadsheet_id
        or current_settings["sheet_name"] != payload.sheet_name
        or current_settings["timeout_seconds"]
        != max(1, int(payload.timeout_seconds or 15))
        or current_settings["write_name_cell"] != payload.write_name_cell
        or current_settings["write_phone_cell"] != payload.write_phone_cell
        or current_settings["write_hospital_cell"] != payload.write_hospital_cell
        or current_settings["write_info_cell"] != payload.write_info_cell
        or current_settings["write_info_text"] != payload.write_info_text
        or current_settings["write_info_auto_text"] != payload.write_info_auto_text
    )

    async def _upsert(key: str, value: str) -> None:
        setting = await db.get(ApplicationSetting, key)
        if setting is None:
            db.add(ApplicationSetting(key=key, value=value))
        else:
            setting.value = value

    await _upsert("google_sheets_spreadsheet_id", payload.spreadsheet_id)
    await _upsert("google_sheets_sheet_name", payload.sheet_name)
    await _upsert("google_sheets_enabled", "true" if payload.enabled else "false")
    await _upsert(
        "google_sheets_timeout_seconds",
        str(max(1, int(payload.timeout_seconds or 15))),
    )
    await _upsert("google_sheets_read_spreadsheet_id", payload.read_spreadsheet_id)
    await _upsert("google_sheets_read_sheet_name", payload.read_sheet_name)
    await _upsert("google_sheets_read_lses_cell", payload.read_lses_cell)
    await _upsert("google_sheets_read_safd_cell", payload.read_safd_cell)
    await _upsert(
        "google_sheets_read_enabled", "true" if payload.read_enabled else "false"
    )
    await _upsert("google_sheets_write_name_cell", payload.write_name_cell)
    await _upsert("google_sheets_write_phone_cell", payload.write_phone_cell)
    await _upsert("google_sheets_write_hospital_cell", payload.write_hospital_cell)
    await _upsert("google_sheets_write_info_cell", payload.write_info_cell)
    await _upsert("google_sheets_write_info_text", payload.write_info_text)
    await _upsert("google_sheets_write_info_auto_text", payload.write_info_auto_text)

    await db.commit()
    logger.info("Google Sheets config saved successfully")
    if write_settings_changed:
        asyncio.create_task(sync_google_sheets_now())

    return await get_google_sheets_config(db)


async def _blood_sheet_out(db: AsyncSession) -> BloodSheetConfigOut:
    config = await blood_sheet.read_config(db)
    return BloodSheetConfigOut(
        enabled=config.enabled,
        spreadsheet_id=config.spreadsheet_id,
        sheet_name=config.sheet_name,
        updated_cell=config.updated_cell,
        usable_cell=config.usable_cell,
        list_range=config.list_range,
        updated_label_cell=config.updated_label_cell,
        usable_label_cell=config.usable_label_cell,
        title_cell=config.title_cell,
        header_range=config.header_range,
        last_synced_at=blood_sheet.state.last_synced_at,
        last_error=blood_sheet.state.last_error if config.enabled else None,
        truncated=blood_sheet.state.truncated if config.enabled else 0,
    )


async def get_blood_sheet_config(db: AsyncSession) -> BloodSheetConfigOut:
    return await _blood_sheet_out(db)


async def update_blood_sheet_config(
    payload: BloodSheetConfigUpdateRequest, db: AsyncSession
) -> BloodSheetConfigOut:
    try:
        config = blood_sheet.BloodSheetConfig(
            enabled=payload.enabled,
            spreadsheet_id=_spreadsheet_id(payload.spreadsheet_id),
            sheet_name=payload.sheet_name.strip(),
            updated_cell=blood_sheet.normalize_cell(payload.updated_cell),
            usable_cell=blood_sheet.normalize_cell(payload.usable_cell),
            list_range=blood_sheet.normalize_range(payload.list_range),
            updated_label_cell=blood_sheet.normalize_optional_cell(
                payload.updated_label_cell
            ),
            usable_label_cell=blood_sheet.normalize_optional_cell(
                payload.usable_label_cell
            ),
            title_cell=blood_sheet.normalize_optional_cell(payload.title_cell),
            header_range=blood_sheet.normalize_header_range(payload.header_range),
        )
    except ValueError as exc:
        raise HTTPException(
            status_code=status.HTTP_422_UNPROCESSABLE_ENTITY, detail=str(exc)
        ) from exc
    if config.enabled and (not config.spreadsheet_id or not config.sheet_name):
        raise HTTPException(
            status_code=status.HTTP_422_UNPROCESSABLE_ENTITY,
            detail="Renseignez le Spreadsheet ID et le nom de l'onglet.",
        )
    await blood_sheet.write_config(db, config)
    blood_sheet.forget_last_write()
    blood_sheet.state.last_error = None
    if config.enabled:
        await blood_sheet.sync_now(force=True)
    return await _blood_sheet_out(db)


async def sync_blood_sheet(db: AsyncSession) -> BloodSheetConfigOut:
    """« Envoyer maintenant » : réécrit la feuille, même sans changement."""
    config = await blood_sheet.read_config(db)
    if not config.enabled:
        raise HTTPException(
            status_code=status.HTTP_400_BAD_REQUEST,
            detail="Activez d'abord l'envoi des poches de sang.",
        )
    await blood_sheet.sync_now(force=True)
    return await _blood_sheet_out(db)


def _spreadsheet_id(value: str) -> str:
    """Accepte l'ID ou le lien complet du Google Sheets."""
    text = value.strip()
    match = re.search(r"/spreadsheets/d/([a-zA-Z0-9_-]+)", text)
    return match.group(1) if match else text


async def upload_google_service_account(
    file: UploadFile, db: AsyncSession
) -> MessageResponse:
    """Upload le fichier JSON du compte de service Google vers S3."""
    settings = await load_settings_from_db(db)
    s3_key = str(settings["s3_key"])

    content = await file.read()
    try:
        json.loads(content)
    except json.JSONDecodeError as exc:
        raise HTTPException(
            status_code=status.HTTP_422_UNPROCESSABLE_ENTITY,
            detail=f"Le fichier n'est pas un JSON valide : {exc}",
        ) from exc

    try:
        s3_service.upload_service_account(s3_key, content, prefix="credentials/")
    except S3ServiceError as exc:
        raise HTTPException(
            status_code=status.HTTP_500_INTERNAL_SERVER_ERROR,
            detail=f"Échec de l'upload vers S3 : {exc}",
        ) from exc

    invalidate_service_account_cache(s3_key)

    logger.info(
        "Compte de service Google uploadé vers S3 (clé=credentials/%s).", s3_key
    )
    asyncio.create_task(sync_google_sheets_now())
    return MessageResponse(
        message="Compte de service Google uploadé vers S3 avec succès."
    )


async def delete_google_service_account(db: AsyncSession) -> MessageResponse:
    """Supprime le fichier JSON du compte de service de S3."""
    settings = await load_settings_from_db(db)
    s3_key = str(settings["s3_key"])

    try:
        s3_service.delete_service_account(s3_key, prefix="credentials/")
    except S3ServiceError as exc:
        raise HTTPException(
            status_code=status.HTTP_500_INTERNAL_SERVER_ERROR,
            detail=f"Échec de la suppression depuis S3 : {exc}",
        ) from exc

    invalidate_service_account_cache(s3_key)

    logger.info("Compte de service Google supprimé de S3 (clé=credentials/%s).", s3_key)
    return MessageResponse(
        message="Compte de service Google supprimé de S3 avec succès."
    )


async def test_google_sheets_connection(db: AsyncSession) -> GoogleSheetsTestResponse:
    """Teste la connexion au Google Sheets configuré."""
    try:
        service = await build_from_db(db)
        test = await service.test_connection()
        return GoogleSheetsTestResponse(
            connected=test["connected"],
            error=test.get("error"),
            spreadsheet_title=test.get("spreadsheet_title"),
            sheet_names=test.get("sheet_names", []),
            target_sheet_found=test.get("target_sheet_found", False),
        )
    except GoogleSheetsError as exc:
        return GoogleSheetsTestResponse(
            connected=False,
            error=str(exc),
            spreadsheet_title=None,
            sheet_names=[],
            target_sheet_found=False,
        )
    except Exception as exc:  # pylint: disable=broad-except
        logger.exception("Erreur inattendue lors du test de connexion.")
        return GoogleSheetsTestResponse(
            connected=False,
            error=f"Erreur inattendue : {type(exc).__name__}",
            spreadsheet_title=None,
            sheet_names=[],
            target_sheet_found=False,
        )


async def get_google_sheets_status(db: AsyncSession) -> GoogleSheetsConfigOut:
    """Retourne uniquement l'état de connexion Google Sheets."""
    settings = await load_settings_from_db(db)
    service = await build_from_db(db)
    configured = service.configured

    spreadsheet_id = str(settings["spreadsheet_id"])
    sheet_name = str(settings["sheet_name"])
    timeout_seconds = int(settings["timeout_seconds"])
    s3_key = str(settings["s3_key"])

    read_spreadsheet_id = str(settings["read_spreadsheet_id"])
    read_sheet_name = str(settings["read_sheet_name"])
    read_lses_cell = str(settings["read_lses_cell"])
    read_safd_cell = str(settings["read_safd_cell"])
    write_name_cell = str(settings["write_name_cell"])
    write_phone_cell = str(settings["write_phone_cell"])
    write_hospital_cell = str(settings["write_hospital_cell"])
    write_info_cell = str(settings["write_info_cell"])
    write_info_text = str(settings["write_info_text"])
    write_info_auto_text = str(settings["write_info_auto_text"])

    try:
        service_account_configured = s3_service.object_exists(
            s3_key, prefix="credentials/"
        )
    except S3ServiceError:
        service_account_configured = False

    connection_status = "non_configuré"
    connection_error: str | None = None

    if not spreadsheet_id:
        connection_error = "Spreadsheet ID manquant."
    elif not sheet_name:
        connection_error = "Nom d'onglet manquant."
    elif not service_account_configured:
        connection_error = "Credentials du compte de service introuvables sur S3."
    else:
        connection_status = "connecté"

    return GoogleSheetsConfigOut(
        configured=configured,
        enabled=bool(settings["enabled"]),
        spreadsheet_id=spreadsheet_id,
        sheet_name=sheet_name,
        timeout_seconds=timeout_seconds,
        service_account_configured=service_account_configured,
        connection_status=connection_status,
        connection_error=connection_error,
        read_enabled=bool(settings["read_enabled"]),
        read_spreadsheet_id=read_spreadsheet_id,
        read_sheet_name=read_sheet_name,
        read_lses_cell=read_lses_cell,
        read_safd_cell=read_safd_cell,
        write_name_cell=write_name_cell,
        write_phone_cell=write_phone_cell,
        write_hospital_cell=write_hospital_cell,
        write_info_cell=write_info_cell,
        write_info_text=write_info_text,
        write_info_auto_text=write_info_auto_text,
    )


async def approve_registration(user_id: int, db: AsyncSession) -> MessageResponse:
    target = await db.get(User, user_id)
    if target is None or target.status != "pending":
        raise HTTPException(status_code=404, detail="Demande en attente introuvable.")
    target.status = "active"
    employee = (
        await db.execute(select(Employee).where(Employee.account_user_id == target.id))
    ).scalar_one_or_none()
    if employee is not None:
        employee.is_active = True
    await db.commit()
    if employee is not None:
        await push_employees_changed()
    return MessageResponse(message=f"{target.discord_username} validé.")


async def reject_registration(user_id: int, db: AsyncSession) -> MessageResponse:
    target = await db.get(User, user_id)
    if target is None or target.status != "pending":
        raise HTTPException(status_code=404, detail="Demande en attente introuvable.")
    target.status = "rejected"
    employee = (
        await db.execute(select(Employee).where(Employee.account_user_id == target.id))
    ).scalar_one_or_none()
    if employee is not None:
        employee.is_active = False
    await db.commit()
    if employee is not None:
        await push_employees_changed()
    return MessageResponse(message=f"Demande de {target.discord_username} refusée.")
