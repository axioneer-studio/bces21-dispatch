"""Contrôleur de gestion de crise : équipe sur place et liste des blessés."""

import asyncio
from datetime import datetime
from zoneinfo import ZoneInfo

from fastapi import HTTPException
from sqlalchemy import delete, func, select
from sqlalchemy.ext.asyncio import AsyncSession

from app.config import get_settings
from app.controllers import affiliation_groups as cg_affiliation
from app.controllers import hospital_rooms as chr_
from app.controllers.dispatch import (
    FIXED_SLOT_KINDS,
    _renumber_slot_orders,
    _sync_employee_to_google_sheets,
    push_snapshot,
)
from app.models import (
    CrisisMember,
    CrisisState,
    CrisisVictim,
    DispatchAssignment,
    DispatchSlot,
    Employee,
    HospitalBed,
    HospitalBedReason,
    HospitalRoom,
    User,
    utcnow,
)
from app.schemas import (
    CrisisBedOut,
    CrisisEmployeeOut,
    CrisisOut,
    CrisisTeamRequest,
    CrisisVictimCreate,
    CrisisVictimOut,
    CrisisVictimUpdate,
    CrisisZipRequest,
    MessageResponse,
)
from app.services.crisis_link import crisis_state, primo_slot, primo_status_keys
from app.services.hospital_access import linked_employee

SURGERY_REASON = "En attente d’opération"


def _employee_out(employee: Employee) -> CrisisEmployeeOut:
    return CrisisEmployeeOut(
        id=employee.id, name=f"{employee.first_name} {employee.last_name}".strip()
    )


async def _user_display_name(db: AsyncSession, user: User) -> str:
    """Nom de la tuile employé liée au compte, sinon son nom RP, sinon son pseudo Discord."""
    employee = await linked_employee(db, user)
    if employee:
        return _employee_out(employee).name
    rp_name = f"{user.prenom_rp or ''} {user.nom_rp or ''}".strip()
    return (rp_name or user.discord_username)[:120]


def _bed_patient_name(victim: CrisisVictim) -> str:
    return victim.full_name or "Blessé de la crise"


async def _release_bed(db: AsyncSession, victim: CrisisVictim) -> None:
    """Retire le blessé de son lit dans l'onglet Chambres : le lit redevient libre."""
    if victim.bed_id is None:
        return
    bed = await db.get(HospitalBed, victim.bed_id)
    if bed is not None:
        chr_.clear_patient(bed)
    victim.bed_id = None


async def _install_in_bed(db: AsyncSession, victim: CrisisVictim, bed_id: int) -> None:
    """Installe le blessé dans un lit libre de l'onglet Chambres, avec la raison
    « En attente d'opération », ajoutée à la liste des raisons si elle n'y est pas."""
    bed = await db.get(HospitalBed, bed_id)
    if bed is None:
        raise HTTPException(status_code=404, detail="Lit introuvable.")
    if bed.patient_name:
        raise HTTPException(status_code=409, detail="Ce lit est déjà occupé.")
    reason = await db.scalar(
        select(HospitalBedReason)
        .where(
            func.lower(HospitalBedReason.name).in_(
                {SURGERY_REASON.lower(), SURGERY_REASON.lower().replace("’", "'")}
            )
        )
        .limit(1)
    )
    if reason is None:
        reason = HospitalBedReason(name=SURGERY_REASON)
        db.add(reason)
    chr_.clear_patient(bed)
    bed.patient_name = _bed_patient_name(victim)
    bed.accident = (f"Crise : {victim.injuries}" if victim.injuries else "Crise")[:200]
    bed.arrival_date = datetime.now(ZoneInfo(get_settings().app_timezone)).date()
    bed.reason = reason.name
    victim.bed_id = bed.id


async def _assign_primo_on_dispatch(db: AsyncSession, employee_id: int) -> None:
    """Affecte le Primo à l'intervention « Primo » de la crise, créée au besoin avec
    le code postal de la crise et le premier statut coché « Primo Inter »."""
    state = await crisis_state(db)
    slot = await primo_slot(db, state)
    if slot is None:
        last_order = await db.scalar(select(func.max(DispatchSlot.order)))
        primo_keys = await primo_status_keys(db)
        slot = DispatchSlot(
            kind="intervention",
            title="Intervention",
            status=primo_keys[0] if primo_keys else None,
            zip_code=state.zip_code,
            order=(last_order + 1) if last_order is not None else 0,
        )
        db.add(slot)
        await db.flush()
        state.slot_id = slot.id
    assignment = await db.scalar(
        select(DispatchAssignment).where(DispatchAssignment.employee_id == employee_id)
    )
    if assignment is None:
        db.add(DispatchAssignment(employee_id=employee_id, slot_id=slot.id, order=0))
    elif assignment.slot_id != slot.id:
        assignment.slot_id = slot.id
        assignment.order = 0
        assignment.created_at = utcnow()
    await db.flush()
    await _renumber_slot_orders(db, slot.id)


async def _get_victim(db: AsyncSession, victim_id: int) -> CrisisVictim:
    victim = await db.get(CrisisVictim, victim_id)
    if not victim:
        raise HTTPException(status_code=404, detail="Blessé introuvable.")
    return victim


async def get_crisis(db: AsyncSession, user: User) -> CrisisOut:
    members = (
        (await db.execute(select(CrisisMember).order_by(CrisisMember.created_at)))
        .scalars()
        .all()
    )
    primo = next((member.employee for member in members if member.is_primo), None)
    victims = (
        (
            await db.execute(
                select(CrisisVictim).order_by(CrisisVictim.created_at, CrisisVictim.id)
            )
        )
        .scalars()
        .all()
    )
    employees = (
        (
            await db.execute(
                select(Employee)
                .where(Employee.is_active.is_(True), Employee.is_temporary.is_(False))
                .order_by(Employee.first_name, Employee.last_name)
            )
        )
        .scalars()
        .all()
    )
    beds = (
        await db.execute(
            select(HospitalBed, HospitalRoom.name)
            .join(HospitalRoom, HospitalRoom.id == HospitalBed.room_id)
            .order_by(HospitalRoom.order, HospitalRoom.id, HospitalBed.id)
        )
    ).all()
    state = await db.get(CrisisState, 1)
    slot = await primo_slot(db, state)
    return CrisisOut(
        zip_code=slot.zip_code if slot else (state.zip_code if state else None),
        primo=_employee_out(primo) if primo else None,
        helpers=[
            _employee_out(member.employee) for member in members if not member.is_primo
        ],
        victims=[CrisisVictimOut.model_validate(victim) for victim in victims],
        employees=[_employee_out(employee) for employee in employees],
        beds=[
            CrisisBedOut(
                id=bed.id,
                label=f"{room_name} · {bed.label}",
                patient_name=bed.patient_name,
            )
            for bed, room_name in beds
        ],
        groups=await cg_affiliation.group_choices(db),
    )


async def set_team(
    payload: CrisisTeamRequest, user: User, db: AsyncSession
) -> MessageResponse:
    """Remplace l'équipe. Le Primo n'est pas compté parmi les agents qui l'assistent.
    Un nouveau Primo est aussi affecté à l'intervention « Primo » du Dispatch."""
    previous_primo_id = await db.scalar(
        select(CrisisMember.employee_id).where(CrisisMember.is_primo.is_(True))
    )
    helper_ids = [
        employee_id
        for employee_id in dict.fromkeys(payload.helper_ids)
        if employee_id != payload.primo_id
    ]
    wanted = helper_ids + ([payload.primo_id] if payload.primo_id is not None else [])
    if wanted:
        found = set(
            (
                await db.execute(
                    select(Employee.id).where(
                        Employee.id.in_(wanted), Employee.is_active.is_(True)
                    )
                )
            ).scalars()
        )
        if found != set(wanted):
            raise HTTPException(
                status_code=404, detail="Employé introuvable ou inactif."
            )
    await db.execute(delete(CrisisMember))
    if payload.primo_id is not None:
        db.add(CrisisMember(employee_id=payload.primo_id, is_primo=True))
    for employee_id in helper_ids:
        db.add(CrisisMember(employee_id=employee_id, is_primo=False))
    on_dispatch = False
    if payload.primo_id is not None and payload.primo_id != previous_primo_id:
        await _assign_primo_on_dispatch(db, payload.primo_id)
        on_dispatch = True
    await db.commit()
    if on_dispatch:
        await push_snapshot(db)
        asyncio.create_task(_sync_employee_to_google_sheets())
    return MessageResponse(message="Équipe de crise mise à jour.")


async def set_zip(payload: CrisisZipRequest, db: AsyncSession) -> MessageResponse:
    """Code postal de la crise, repris sur l'intervention « Primo » du Dispatch."""
    state = await crisis_state(db)
    state.zip_code = payload.zip_code
    slot = await primo_slot(db, state)
    if slot is not None:
        slot.zip_code = payload.zip_code
    await db.commit()
    if slot is not None:
        await push_snapshot(db)
    return MessageResponse(message="Code postal de la crise mis à jour.")


async def create_victim(
    payload: CrisisVictimCreate, db: AsyncSession
) -> CrisisVictimOut:
    victim = CrisisVictim(**payload.model_dump())
    db.add(victim)
    await db.commit()
    await db.refresh(victim)
    return CrisisVictimOut.model_validate(victim)


async def update_victim(
    victim_id: int, payload: CrisisVictimUpdate, user: User, db: AsyncSession
) -> CrisisVictimOut:
    """Celui qui coche « Arrivé » devient le médecin qui rapatrie, et celui qui coche
    « Soigné » le médecin soignant, si ces champs sont vides. « Canal » ne se coche
    qu'une fois le blessé soigné ; décocher « Soigné » décoche donc aussi « Canal »."""
    victim = await _get_victim(db, victim_id)
    data = payload.model_dump(exclude_unset=True)
    bed_requested = "bed_id" in data
    next_bed_id = data.pop("bed_id", None)

    arrived = data.pop("arrived", None)
    newly_arrived = arrived is True and victim.arrived_at is None
    newly_cared = data.get("care_done") is True and not victim.care_done
    for key, value in data.items():
        setattr(victim, key, value)
    if arrived is False:
        victim.arrived_at = None
    elif newly_arrived:
        victim.arrived_at = utcnow()
    if not victim.care_done:
        if data.get("channel_added"):
            raise HTTPException(
                status_code=409, detail="Cochez « Soigné » avant « Canal »."
            )
        victim.channel_added = False

    if (newly_arrived and not victim.repatriating_doctor) or (
        newly_cared and not victim.treating_doctor
    ):
        name = await _user_display_name(db, user)
        if newly_arrived and not victim.repatriating_doctor:
            victim.repatriating_doctor = name
        if newly_cared and not victim.treating_doctor:
            victim.treating_doctor = name

    if bed_requested and next_bed_id != victim.bed_id:
        if next_bed_id is not None and victim.care_done:
            raise HTTPException(
                status_code=409,
                detail="Ce blessé est déjà soigné : il n’a plus besoin de lit.",
            )
        await _release_bed(db, victim)
        if next_bed_id is not None:
            await _install_in_bed(db, victim, next_bed_id)
    elif victim.care_done:
        await _release_bed(db, victim)
    elif "full_name" in data and victim.bed_id is not None:
        bed = await db.get(HospitalBed, victim.bed_id)
        if bed is not None:
            bed.patient_name = _bed_patient_name(victim)
    await db.commit()
    await db.refresh(victim)
    return CrisisVictimOut.model_validate(victim)


async def delete_victim(victim_id: int, db: AsyncSession) -> MessageResponse:
    victim = await _get_victim(db, victim_id)
    await _release_bed(db, victim)
    await db.delete(victim)
    await db.commit()
    return MessageResponse(message="Blessé retiré de la liste.")


async def reset_crisis(db: AsyncSession) -> MessageResponse:
    """Tempête : vide la liste des blessés, l'équipe et le code postal de la crise,
    libère les lits où des blessés de la crise étaient installés et supprime
    l'intervention « Primo » du Dispatch si elle existe encore (ses assistants
    repartent dans la liste des disponibles et le Primo rejoint l'Hôpital). Une case fixe, comme la Centrale,
    ne se supprime pas : elle perd son statut, son lieu, son code postal et sa
    salle, et garde ses agents."""
    slot = await primo_slot(db, await db.get(CrisisState, 1))
    # Le Primo de la crise reprend son service à l'Hôpital après la Tempête.
    # Les assistants, eux, redeviennent disponibles dans « Hors service BCES ».
    primo_employee_id = await db.scalar(
        select(CrisisMember.employee_id).where(CrisisMember.is_primo.is_(True))
    )
    hospital_slot = await db.scalar(
        select(DispatchSlot)
        .where(DispatchSlot.kind == "hopital")
        .order_by(DispatchSlot.id)
        .limit(1)
    )
    if primo_employee_id is not None:
        await db.execute(
            delete(DispatchAssignment).where(
                DispatchAssignment.employee_id == primo_employee_id
            )
        )
        if hospital_slot is not None:
            hospital_order = await db.scalar(
                select(func.max(DispatchAssignment.order)).where(
                    DispatchAssignment.slot_id == hospital_slot.id
                )
            )
            db.add(
                DispatchAssignment(
                    employee_id=primo_employee_id,
                    slot_id=hospital_slot.id,
                    order=(hospital_order or -1) + 1,
                )
            )
    if slot is not None:
        if slot.kind in FIXED_SLOT_KINDS:
            slot.status = None
            slot.location = None
            slot.zip_code = None
            slot.consultation_room = None
        else:
            await db.delete(slot)
    for victim in (
        await db.execute(select(CrisisVictim).where(CrisisVictim.bed_id.is_not(None)))
    ).scalars():
        await _release_bed(db, victim)
    await db.execute(delete(CrisisVictim))
    await db.execute(delete(CrisisMember))
    await db.execute(delete(CrisisState))
    await db.commit()
    if slot is not None or (primo_employee_id is not None and hospital_slot is not None):
        await push_snapshot(db)
        asyncio.create_task(_sync_employee_to_google_sheets())
    return MessageResponse(message="Crise réinitialisée.")
