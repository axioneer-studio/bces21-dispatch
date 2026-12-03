"""Contrôleur Dispatch : état, slots, affectations, radios, snapshot et WebSocket."""

import asyncio
import logging
from collections.abc import Sequence
from typing import Any

from fastapi import HTTPException
from sqlalchemy import delete, select, update
from sqlalchemy.ext.asyncio import AsyncSession
from sqlalchemy.orm import selectinload

from app.database import SessionLocal
from app.models import (
    ApplicationSetting,
    DispatchAssignment,
    DispatchNote,
    DispatchRadio,
    DispatchSlot,
    DispatchState,
    Employee,
    Grade,
    FleetEntry,
    InterventionStatus,
    ParkingSpot,
    User,
    Vehicle,
    intervention_status_order,
    utcnow,
)
from app.schemas import (
    AssignRequest,
    DispatchNoteUpdateRequest,
    DispatchResetRequest,
    DispatchSnapshot,
    FleetEntryOut,
    InterventionStatusOut,
    MessageResponse,
    ParkingSpotOut,
    RadioOut,
    RadioUpdateRequest,
    SlotCreateRequest,
    SlotOut,
    SlotUpdateRequest,
    StateOut,
    StateUpdateRequest,
    VehicleOut,
    mask_serial,
)
from app.services import crisis_link as cl
from app.services.astreinte_alert_settings import read_astreinte_alert_delays
from app.services.frequency_settings import read_all_bounds
from app.services.hospital_places import consultation_rooms, hospital_places
from app.services.google_sheets_service import (
    GoogleSheetsError,
    GoogleSheetsService,
    load_settings_from_db,
)
from app.services.grade_permissions import (
    user_has_grade_permission,
)

logger = logging.getLogger("bces.dispatch")


# --- Traduction des statuts pour l'affichage sur Google Sheets ---

_HOSPITAL_STATUS_LABELS = {
    "ouvert": "Ouvert",
    "ferme": "Fermé",
    "nuit": "Mode nuit",
}


def _hospital_status_label(value: str | None) -> str:
    """Retourne le libellé d'affichage du statut hôpital pour Google Sheets."""
    if not value:
        return ""
    return _HOSPITAL_STATUS_LABELS.get(value.strip().lower(), value)


async def _resolve_google_sheets_info_text(
    db: AsyncSession, settings: dict[str, Any]
) -> tuple[str, bool]:
    """Texte temporaire, puis le modèle si tous les grades présents sont activés."""
    manual_text = str(settings.get("write_info_text") or "")
    remaining = int(settings.get("write_info_remaining_count") or 0)
    if manual_text.strip() and remaining > 0:
        return manual_text, True

    automatic_template = str(settings.get("write_info_auto_text") or "").strip()
    if not automatic_template:
        return "", False

    assigned_grades = (
        await db.execute(
            select(
                Employee.grade_id,
                Grade.name,
                Grade.level,
                Grade.google_sheets_info_enabled,
            )
            .join(DispatchAssignment, DispatchAssignment.employee_id == Employee.id)
            .outerjoin(Grade, Grade.id == Employee.grade_id)
            .where(Employee.is_active.is_(True))
        )
    ).all()
    if not assigned_grades:
        return "", False

    if any(
        row.grade_id is None
        or not row.name
        or not row.google_sheets_info_enabled
        for row in assigned_grades
    ):
        return "", False

    grade_names = sorted(
        {row.name for row in assigned_grades},
        key=lambda name: next(
            row.level for row in assigned_grades if row.name == name
        ),
    )
    if len(grade_names) == 1:
        grade_label = grade_names[0]
    elif len(grade_names) == 2:
        grade_label = f"{grade_names[0]} et {grade_names[1]}"
    else:
        grade_label = f"{', '.join(grade_names[:-1])} et {grade_names[-1]}"
    return automatic_template.replace("{grade}", grade_label), False


async def _consume_google_sheets_info_write(current_remaining: int) -> None:
    """Décompte une écriture du message temporaire après succès de l'API."""
    async with SessionLocal() as db:
        setting = await db.get(
            ApplicationSetting, "google_sheets_write_info_remaining_count"
        )
        if setting is None:
            setting = ApplicationSetting(
                key="google_sheets_write_info_remaining_count",
                value=str(max(0, current_remaining - 1)),
            )
            db.add(setting)
            await db.commit()
            return
        try:
            remaining = int(setting.value)
        except (TypeError, ValueError):
            remaining = 0
        setting.value = str(max(0, remaining - 1))
        await db.commit()


# --- Verrou pour éviter les synchronisations simultanées ---

_sheets_sync_lock = asyncio.Lock()


async def _sync_employee_to_google_sheets() -> None:
    """Écrit le nom et le téléphone du premier employé affecté vers Google Sheets."""
    async with _sheets_sync_lock:
        async with SessionLocal() as db:
            settings = await load_settings_from_db(db)

            first_employee_name = ""
            first_employee_phone = ""
            result = await db.execute(
                select(Employee.first_name, Employee.last_name, Employee.phone)
                .join(DispatchAssignment, DispatchAssignment.employee_id == Employee.id)
                .join(DispatchSlot, DispatchSlot.id == DispatchAssignment.slot_id)
                .where(DispatchSlot.kind == "centrale")
                .order_by(DispatchAssignment.order.asc(), DispatchAssignment.created_at.asc())
                .limit(1)
            )
            row = result.first()
            if row:
                first_employee_name = f"{row.first_name} {row.last_name}".strip()
                first_employee_phone = row.phone or ""
            info_text, manual_info_active = await _resolve_google_sheets_info_text(
                db, settings
            )

        if not bool(settings["enabled"]):
            logger.debug("Synchronisation Google Sheets désactivée.")
            return

        spreadsheet_id = str(settings["spreadsheet_id"])
        sheet_name = str(settings["sheet_name"])
        if not spreadsheet_id or not sheet_name:
            logger.debug("Google Sheets non configuré, synchronisation ignorée.")
            return

        service = GoogleSheetsService(
            spreadsheet_id=spreadsheet_id,
            sheet_name=sheet_name,
            timeout_seconds=int(settings["timeout_seconds"]),
            s3_key=str(settings["s3_key"]),
        )
        if not service.configured:
            logger.debug("Google Sheets non configuré (credentials absents), synchronisation ignorée.")
            return

        try:
            name_cell = str(settings.get("write_name_cell") or "A1")
            phone_cell = str(settings.get("write_phone_cell") or "B1")
            info_cell = str(settings.get("write_info_cell") or "D1")
            await service.write_values_batch(
                ranges=[
                    (name_cell, [[first_employee_name]]),
                    (phone_cell, [[first_employee_phone]]),
                    (info_cell, [[info_text]]),
                ],
                value_input_option="USER_ENTERED",
            )
            if manual_info_active:
                await _consume_google_sheets_info_write(
                    int(settings["write_info_remaining_count"])
                )
            logger.debug(
                "Employé synchronisé vers Google Sheets : name=%s, phone=%s",
                first_employee_name,
                first_employee_phone,
            )
        except GoogleSheetsError as exc:
            logger.warning(
                "Échec de la synchronisation employé Google Sheets (non bloquant) : %s", exc
            )
        except Exception as exc:  # pylint: disable=broad-except
            logger.warning(
                "Erreur inattendue lors de la synchronisation employé Google Sheets : %s", exc
            )


async def _sync_all_to_google_sheets(state: DispatchState) -> None:
    """Synchronise employé (centrale) + état (hôpital/info) en UNE seule requête batch."""
    async with _sheets_sync_lock:
        async with SessionLocal() as db:
            settings = await load_settings_from_db(db)

            first_employee_name = ""
            first_employee_phone = ""
            result = await db.execute(
                select(Employee.first_name, Employee.last_name, Employee.phone)
                .join(DispatchAssignment, DispatchAssignment.employee_id == Employee.id)
                .join(DispatchSlot, DispatchSlot.id == DispatchAssignment.slot_id)
                .where(DispatchSlot.kind == "centrale")
                .order_by(DispatchAssignment.order.asc(), DispatchAssignment.created_at.asc())
                .limit(1)
            )
            row = result.first()
            if row:
                first_employee_name = f"{row.first_name} {row.last_name}".strip()
                first_employee_phone = row.phone or ""
            info_text, manual_info_active = await _resolve_google_sheets_info_text(
                db, settings
            )

        if not bool(settings["enabled"]):
            logger.debug("Synchronisation Google Sheets désactivée.")
            return

        spreadsheet_id = str(settings["spreadsheet_id"])
        sheet_name = str(settings["sheet_name"])
        if not spreadsheet_id or not sheet_name:
            logger.debug("Google Sheets non configuré, synchronisation ignorée.")
            return

        service = GoogleSheetsService(
            spreadsheet_id=spreadsheet_id,
            sheet_name=sheet_name,
            timeout_seconds=int(settings["timeout_seconds"]),
            s3_key=str(settings["s3_key"]),
        )
        if not service.configured:
            logger.debug("Google Sheets non configuré (credentials absents), synchronisation ignorée.")
            return

        try:
            name_cell = str(settings.get("write_name_cell") or "A1")
            phone_cell = str(settings.get("write_phone_cell") or "B1")
            hospital_cell = str(settings.get("write_hospital_cell") or "C1")
            info_cell = str(settings.get("write_info_cell") or "D1")
            await service.write_values_batch(
                ranges=[
                    (name_cell, [[first_employee_name]]),
                    (phone_cell, [[first_employee_phone]]),
                    (hospital_cell, [[_hospital_status_label(state.hospital_status)]]),
                    (info_cell, [[info_text]]),
                ],
                value_input_option="USER_ENTERED",
            )
            if manual_info_active:
                await _consume_google_sheets_info_write(
                    int(settings["write_info_remaining_count"])
                )
            logger.debug(
                "Dispatch synchronisé vers Google Sheets (batch) : hospital=%s, name=%s, phone=%s",
                state.hospital_status,
                first_employee_name,
                first_employee_phone,
            )
        except GoogleSheetsError as exc:
            logger.warning(
                "Échec de la synchronisation Google Sheets (non bloquant) : %s", exc
            )
        except Exception as exc:  # pylint: disable=broad-except
            logger.warning(
                "Erreur inattendue lors de la synchronisation Google Sheets : %s", exc
            )


async def _sync_state_to_google_sheets(state: DispatchState) -> None:
    """Synchronise l'état du Dispatch vers Google Sheets (non-bloquant)."""
    async with _sheets_sync_lock:
        async with SessionLocal() as db:
            settings = await load_settings_from_db(db)
            info_text, manual_info_active = await _resolve_google_sheets_info_text(
                db, settings
            )

        if not bool(settings["enabled"]):
            logger.debug("Synchronisation Google Sheets désactivée.")
            return

        spreadsheet_id = str(settings["spreadsheet_id"])
        sheet_name = str(settings["sheet_name"])
        if not spreadsheet_id or not sheet_name:
            logger.debug("Google Sheets non configuré, synchronisation ignorée.")
            return

        service = GoogleSheetsService(
            spreadsheet_id=spreadsheet_id,
            sheet_name=sheet_name,
            timeout_seconds=int(settings["timeout_seconds"]),
            s3_key=str(settings["s3_key"]),
        )
        if not service.configured:
            logger.debug("Google Sheets non configuré (credentials absents), synchronisation ignorée.")
            return

        try:
            hospital_cell = str(settings.get("write_hospital_cell") or "C1")
            info_cell = str(settings.get("write_info_cell") or "D1")
            await service.write_values_batch(
                ranges=[
                    (hospital_cell, [[_hospital_status_label(state.hospital_status)]]),
                    (info_cell, [[info_text]]),
                ],
                value_input_option="USER_ENTERED",
            )
            if manual_info_active:
                await _consume_google_sheets_info_write(
                    int(settings["write_info_remaining_count"])
                )
            logger.debug(
                "État Dispatch synchronisé vers Google Sheets : hospital=%s",
                state.hospital_status,
            )
        except GoogleSheetsError as exc:
            logger.warning(
                "Échec de la synchronisation Google Sheets (non bloquant) : %s", exc
            )
        except Exception as exc:  # pylint: disable=broad-except
            logger.warning(
                "Erreur inattendue lors de la synchronisation Google Sheets : %s", exc
            )


async def sync_google_sheets_now() -> None:
    """Synchronise l'état courant après une modification d'un modèle de grade."""
    async with SessionLocal() as db:
        state = await db.get(DispatchState, 1)
    if state is not None:
        await _sync_all_to_google_sheets(state)


# --- WebSocket connection manager ---


class ConnectionManager:
    def __init__(self) -> None:
        self.active: set = set()
        self._lock = asyncio.Lock()
        self._send_locks: dict[Any, asyncio.Lock] = {}
        self._user_ids: dict[Any, int] = {}

    async def connect(self, ws, user_id: int | None = None) -> None:
        await ws.accept()
        async with self._lock:
            self.active.add(ws)
            self._send_locks[ws] = asyncio.Lock()
            if user_id is not None:
                self._user_ids[ws] = user_id

    async def disconnect(self, ws) -> None:
        async with self._lock:
            self.active.discard(ws)
            self._send_locks.pop(ws, None)
            self._user_ids.pop(ws, None)

    async def send(self, ws, message: dict[str, Any]) -> None:
        async with self._lock:
            send_lock = self._send_locks.get(ws)
        if send_lock is None:
            return

        try:
            async with send_lock:
                await ws.send_json(message)
        except Exception:
            await self.disconnect(ws)
            try:
                await ws.close(code=1011, reason="Envoi WebSocket impossible")
            except Exception:
                pass
            raise

    async def broadcast(self, message: dict[str, Any]) -> None:
        async with self._lock:
            clients = list(self.active)
        for ws in clients:
            try:
                await self.send(ws, message)
            except Exception:
                pass

    async def revoke_user(self, user_id: int) -> None:
        async with self._lock:
            clients = [ws for ws, connected_user_id in self._user_ids.items() if connected_user_id == user_id]
        for ws in clients:
            try:
                await self.send(ws, {"type": "account_revoked"})
                await ws.close(code=4403, reason="Compte désactivé ou supprimé")
            except Exception:
                await self.disconnect(ws)


manager = ConnectionManager()
snapshot_lock = asyncio.Lock()


def sorted_radios(radios: Sequence) -> list:
    """Ordre par numéro de série, sans tenir compte de la casse."""
    return sorted(radios, key=lambda r: (r.serial.casefold(), r.serial, r.id))


def dispatch_radio_out(radio) -> RadioOut:
    """Radio telle que la voit le Dispatch : numéro de série masqué."""
    out = RadioOut.model_validate(radio)
    out.serial = mask_serial(radio.serial)
    return out


async def build_snapshot(db: AsyncSession) -> dict[str, Any]:
    slots_q = (
        select(DispatchSlot)
        .options(selectinload(DispatchSlot.assignments))
        .order_by(DispatchSlot.order.asc(), DispatchSlot.id.asc())
        # Mutation handlers may already have loaded these slots before commit.
        # With expire_on_commit=False, refresh their relationships so the
        # first broadcast reflects the committed assignments immediately.
        .execution_options(populate_existing=True)
    )
    slots = (await db.execute(slots_q)).scalars().all()

    radios = sorted_radios((await db.execute(select(DispatchRadio))).scalars().all())

    state = await db.get(DispatchState, 1)
    if not state:
        state = DispatchState(id=1)
        db.add(state)
        await db.commit()
    note = await db.get(DispatchNote, 1)

    fleet = (
        await db.execute(select(FleetEntry).order_by(FleetEntry.order.asc(), FleetEntry.id.asc()))
    ).scalars().all()
    vehicles = (
        await db.execute(select(Vehicle).order_by(Vehicle.name.asc(), Vehicle.plate.asc(), Vehicle.id.asc()))
    ).scalars().all()
    parking_spots = (
        await db.execute(select(ParkingSpot).order_by(ParkingSpot.name.asc()))
    ).scalars().all()
    statuses = [
        InterventionStatusOut.model_validate(s).model_dump(mode="json")
        for s in (
            await db.execute(select(InterventionStatus).order_by(*intervention_status_order()))
        ).scalars()
    ]
    # Chambres et lits cochés « Lieu d'intervention » : après les lieux
    # d'Administration, qui ferment la liste.
    statuses += [place.model_dump(mode="json") for place in await hospital_places(db)]
    (
        astreinte_alert_delay,
        astreinte_fin_alert_delay,
        astreinte_to_fin_alert_delay,
        astreinte_fin_alert_enabled,
        astreinte_to_fin_alert_enabled,
        astreinte_alert_enabled,
    ) = (
        await read_astreinte_alert_delays(db)
    )

    return {
        "slots": [SlotOut.model_validate(s).model_dump(mode="json") for s in slots],
        "radios": [dispatch_radio_out(r).model_dump(mode="json") for r in radios],
        "state": StateOut.model_validate(state).model_dump(mode="json"),
        "note": note.content if note else "",
        "fleet": [FleetEntryOut.model_validate(f).model_dump(mode="json") for f in fleet],
        "vehicles": [VehicleOut.model_validate(v).model_dump(mode="json") for v in vehicles],
        "parking_spots": [ParkingSpotOut.model_validate(p).model_dump(mode="json") for p in parking_spots],
        "statuses": statuses,
        "consultation_rooms": [room.model_dump(mode="json") for room in await consultation_rooms(db)],
        "frequency_bounds": {
            kind: bounds.model_dump(mode="json") for kind, bounds in (await read_all_bounds(db)).items()
        },
        "astreinte_alert_delay_minutes": astreinte_alert_delay,
        "astreinte_fin_alert_delay_minutes": astreinte_fin_alert_delay,
        "astreinte_to_fin_alert_delay_minutes": astreinte_to_fin_alert_delay,
        "astreinte_fin_alert_enabled": astreinte_fin_alert_enabled,
        "astreinte_to_fin_alert_enabled": astreinte_to_fin_alert_enabled,
        "astreinte_alert_enabled": astreinte_alert_enabled,
    }


async def push_snapshot(db: AsyncSession) -> None:
    async with snapshot_lock:
        snap = await build_snapshot(db)
        await manager.broadcast({"type": "snapshot", "data": snap})


async def push_employees_changed() -> None:
    await manager.broadcast({"type": "employees_changed"})


# --- Handlers REST ---


async def get_snapshot(db: AsyncSession) -> DispatchSnapshot:
    return await build_snapshot(db)


async def update_dispatch_note(
    payload: DispatchNoteUpdateRequest, db: AsyncSession
) -> DispatchSnapshot:
    note = await db.get(DispatchNote, 1)
    if note is None:
        note = DispatchNote(id=1, content=payload.content)
        db.add(note)
    else:
        note.content = payload.content
    await db.commit()
    snapshot = await build_snapshot(db)
    await manager.broadcast({"type": "snapshot", "data": snapshot})
    return snapshot


async def reset_assignments(
    payload: DispatchResetRequest, current_user: User, db: AsyncSession
) -> DispatchSnapshot:
    if not await user_has_grade_permission(current_user, db, "dispatch.manage_assignments"):
        raise HTTPException(
            status_code=403,
            detail="Votre grade ne vous autorise pas à gérer les affectations.",
        )
    if payload.delete_interventions and not await user_has_grade_permission(
        current_user, db, "dispatch.manage_slots"
    ):
        raise HTTPException(
            status_code=403,
            detail="Votre grade ne vous autorise pas à supprimer les interventions.",
        )
    return await reset_dispatch(db, payload.delete_interventions)


async def reset_dispatch(db: AsyncSession, delete_interventions: bool = False) -> DispatchSnapshot:
    """Tempête : retire les affectations, éteint les radios, ferme l'hôpital et,
    sur demande, supprime les interventions. Lancée par le bouton « Tempête »
    ou chaque nuit par `services/storm.py`."""
    linked_id = await cl.linked_slot_id(db)
    if linked_id is not None:
        await cl.slot_emptied(db, linked_id)
    await db.execute(delete(DispatchAssignment))
    await db.execute(
        update(DispatchRadio)
        .where((DispatchRadio.is_on.is_(True)) | (DispatchRadio.is_loading.is_(True)))
        .values(is_on=False, is_loading=False)
    )
    if delete_interventions:
        await db.execute(
            delete(DispatchSlot).where(
                DispatchSlot.kind.in_(("intervention", "consultation"))
            )
        )
        await db.execute(
            update(DispatchSlot)
            .where(DispatchSlot.kind == "centrale")
            .values(status=None, location=None, zip_code=None, consultation_room=None)
        )
    state = await db.get(DispatchState, 1)
    if state is None:
        state = DispatchState(id=1)
        db.add(state)
    state.hospital_status = "ferme"
    await db.commit()
    snapshot = await build_snapshot(db)
    await manager.broadcast({"type": "assignments_reset", "data": snapshot})
    asyncio.create_task(_sync_all_to_google_sheets(state))
    return snapshot


FIXED_SLOT_KINDS = {
    "centrale",
    "hopital",
    "astreinte",
    "conges",
    "ipt",
    "astreinte-fin",
    "pause",
}


async def create_slot(
    payload: SlotCreateRequest, db: AsyncSession
) -> SlotOut:
    result = await db.execute(select(DispatchSlot).order_by(DispatchSlot.order.desc()).limit(1))
    last = result.scalar_one_or_none()
    order = (last.order + 1) if last else 0
    slot = DispatchSlot(
        kind=payload.kind,
        title=payload.kind.capitalize(),
        order=order,
    )
    db.add(slot)
    await db.commit()
    await db.refresh(slot)
    result = await db.execute(
        select(DispatchSlot)
        .options(selectinload(DispatchSlot.assignments))
        .where(DispatchSlot.id == slot.id)
    )
    slot = result.scalar_one()
    await push_snapshot(db)
    return SlotOut.model_validate(slot)


async def update_slot(
    slot_id: int, payload: SlotUpdateRequest, db: AsyncSession
) -> SlotOut:
    result = await db.execute(
        select(DispatchSlot)
        .options(selectinload(DispatchSlot.assignments))
        .where(DispatchSlot.id == slot_id)
    )
    slot = result.scalar_one_or_none()
    if not slot:
        raise HTTPException(status_code=404, detail="Slot introuvable")

    data = payload.model_dump(exclude_unset=True)
    if data.get("consultation_room") is not None and data["consultation_room"] not in {
        room.key for room in await consultation_rooms(db)
    }:
        raise HTTPException(
            status_code=422,
            detail="Cette salle n'est pas proposée en consultation.",
        )
    for k, v in data.items():
        setattr(slot, k, v)
    if "status" in data:
        # La salle ne vaut que pour une consultation : un autre statut la retire.
        kind = (
            await db.scalar(
                select(InterventionStatus.kind).where(InterventionStatus.key == slot.status)
            )
            if slot.status
            else None
        )
        if kind != "consultation":
            slot.consultation_room = None
        await cl.sync_crisis_from_slot(db, slot)
    await db.commit()
    await db.refresh(slot)
    await push_snapshot(db)
    return SlotOut.model_validate(slot)


async def delete_slot(slot_id: int, db: AsyncSession) -> MessageResponse:
    slot = await db.get(DispatchSlot, slot_id)
    if not slot:
        raise HTTPException(status_code=404, detail="Slot introuvable")
    if slot.kind in FIXED_SLOT_KINDS:
        raise HTTPException(status_code=400, detail="Case fixe — non supprimable")
    await cl.slot_emptied(db, slot.id)
    await db.delete(slot)
    await db.commit()
    await push_snapshot(db)
    return MessageResponse(message="Supprimé")


async def _renumber_slot_orders(db: AsyncSession, slot_id: int) -> None:
    """Renumérote séquentiellement (0, 1, 2…) les orders des affectations d'un slot."""
    result = await db.execute(
        select(DispatchAssignment)
        .where(DispatchAssignment.slot_id == slot_id)
        .order_by(DispatchAssignment.created_at.asc(), DispatchAssignment.id.asc())
    )
    for index, assignment in enumerate(result.scalars().all()):
        assignment.order = index


async def assign_user(
    slot_id: int, payload: AssignRequest, db: AsyncSession
) -> SlotOut:
    slot_q = await db.execute(
        select(DispatchSlot)
        .options(selectinload(DispatchSlot.assignments))
        .where(DispatchSlot.id == slot_id)
    )
    slot = slot_q.scalar_one_or_none()
    if not slot:
        raise HTTPException(status_code=404, detail="Slot introuvable")

    employee = await db.get(Employee, payload.employee_id)
    if not employee:
        raise HTTPException(status_code=404, detail="Employé introuvable")
    if not employee.is_active:
        raise HTTPException(status_code=409, detail="Cet employé est inactif.")

    result = await db.execute(
        select(DispatchAssignment).where(DispatchAssignment.employee_id == employee.id)
    )
    assignment = result.scalar_one_or_none()
    from_pool = assignment is None
    joined = assignment is None or assignment.slot_id != slot.id
    if assignment is not None and joined:
        previous_slot = await db.get(DispatchSlot, assignment.slot_id)
        assignment.astreinte_fin_from_astreinte = bool(
            previous_slot is not None
            and previous_slot.kind == "astreinte"
            and slot.kind == "astreinte-fin"
        )
        await cl.employee_left_slot(db, assignment.slot_id, employee.id)
    if joined and slot.kind == "astreinte":
        # La validation ne s'applique qu'à l'entrée en astreinte depuis le
        # pool « Hors service BCES ». Une personne déplacée depuis une autre
        # case est déjà en service et ne doit pas déclencher cette alerte.
        employee.astreinte_validated = not from_pool
    if assignment is None:
        assignment = DispatchAssignment(employee_id=employee.id, order=0)
        assignment.slot_id = slot.id
        db.add(assignment)
        await db.flush()
    elif assignment.slot_id != slot.id:
        assignment.slot_id = slot.id
        assignment.order = 0
        assignment.created_at = utcnow()

    if joined:
        await cl.sync_crisis_from_slot(db, slot, joined_id=employee.id)
    await db.commit()
    if joined and slot.kind == "astreinte":
        await push_employees_changed()
    await _renumber_slot_orders(db, slot_id)
    await db.commit()
    await db.refresh(slot)
    await push_snapshot(db)
    asyncio.create_task(_sync_employee_to_google_sheets())
    result = await db.execute(
        select(DispatchSlot)
        .options(selectinload(DispatchSlot.assignments))
        .where(DispatchSlot.id == slot_id)
    )
    slot = result.scalar_one()
    return SlotOut.model_validate(slot)


async def unassign_user(
    slot_id: int, employee_id: int, db: AsyncSession
) -> SlotOut:
    slot = await db.get(DispatchSlot, slot_id)
    if not slot:
        raise HTTPException(status_code=404, detail="Slot introuvable")
    result = await db.execute(
        select(DispatchAssignment).where(
            DispatchAssignment.slot_id == slot_id,
            DispatchAssignment.employee_id == employee_id,
        )
    )
    a = result.scalar_one_or_none()
    if a:
        await db.delete(a)
        radio = await db.scalar(
            select(DispatchRadio).where(DispatchRadio.employee_id == employee_id).limit(1)
        )
        if radio is not None and (radio.is_on or radio.is_loading):
            radio.is_on = False
            radio.is_loading = False
        await db.flush()
        await cl.employee_left_slot(db, slot_id, employee_id)
        await db.commit()
        await _renumber_slot_orders(db, slot_id)
        await db.commit()
    result = await db.execute(
        select(DispatchSlot)
        .options(selectinload(DispatchSlot.assignments))
        .where(DispatchSlot.id == slot_id)
    )
    slot = result.scalar_one()
    await push_snapshot(db)
    asyncio.create_task(_sync_employee_to_google_sheets())
    return SlotOut.model_validate(slot)


async def update_radio(
    radio_id: int, payload: RadioUpdateRequest, db: AsyncSession
) -> RadioOut:
    radio = await db.get(DispatchRadio, radio_id)
    if not radio:
        raise HTTPException(status_code=404, detail="Radio introuvable")
    data = payload.model_dump(exclude_unset=True)
    if data.get("employee_id") is not None:
        employee = await db.get(Employee, data["employee_id"])
        if employee is None or not employee.is_active:
            raise HTTPException(status_code=404, detail="Employé actif introuvable.")
        other_radio = await db.scalar(
            select(DispatchRadio.serial).where(
                DispatchRadio.employee_id == employee.id,
                DispatchRadio.id != radio_id,
            ).limit(1)
        )
        if other_radio is not None:
            raise HTTPException(
                status_code=409,
                detail=f"Cet employé a déjà une radio ({mask_serial(other_radio) or 'sans numéro'}).",
            )
    if "employee_id" in data:
        radio.doctor_id = None

    next_employee_id = data.get("employee_id", radio.employee_id)
    if next_employee_id is None:
        if data.get("is_on") or data.get("is_loading"):
            raise HTTPException(
                status_code=409,
                detail="Affectez la radio à un employé avant de l’allumer.",
            )
        data["is_on"] = False
        data["is_loading"] = False
    elif data.get("is_on") and data.get("is_loading"):
        raise HTTPException(
            status_code=422, detail="Une radio ne peut pas être à la fois ON et indisponible."
        )
    elif data.get("is_on"):
        data["is_loading"] = False
    elif data.get("is_loading"):
        data["is_on"] = False

    for k, v in data.items():
        setattr(radio, k, v)
    await db.commit()
    await db.refresh(radio)
    await push_snapshot(db)
    return dispatch_radio_out(radio)


async def update_state(
    payload: StateUpdateRequest, db: AsyncSession
) -> StateOut:
    state = await db.get(DispatchState, 1)
    if not state:
        state = DispatchState(id=1)
        db.add(state)
    data = payload.model_dump(exclude_unset=True)
    for k, v in data.items():
        setattr(state, k, v)
    await db.commit()
    await db.refresh(state)
    asyncio.create_task(_sync_state_to_google_sheets(state))
    await push_snapshot(db)
    return StateOut.model_validate(state)
