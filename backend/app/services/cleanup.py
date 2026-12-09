import asyncio
import logging
from datetime import UTC, datetime
from typing import cast

from sqlalchemy import delete, select
from sqlalchemy.engine import CursorResult

from app.config import get_settings
from app.controllers.avatars import delete_stored_object
from app.controllers.dispatch import push_employees_changed
from app.database import SessionLocal
from app.services import realtime
from app.services.account_cleanup import detach_accounts
from app.models import RevokedSession, User, UserAvatar

logger = logging.getLogger("bces.cleanup")


async def purge_uncompleted_accounts() -> int:
    now = datetime.now(UTC)
    # Staff 21 : dispensé du nom RP, jamais purgé pour ça.
    staff_21_ids = get_settings().discord_staff_21_user_id_list
    async with SessionLocal() as session:
        ids = list(
            (
                await session.execute(
                    select(User.id).where(
                        User.prenom_rp.is_(None),
                        User.nom_rp.is_(None),
                        User.rp_name_deadline.is_not(None),
                        User.rp_name_deadline <= now,
                        User.discord_id.not_in(staff_21_ids),
                    )
                )
            ).scalars()
        )
        if not ids:
            return 0
        # Rôles, tuile, image… : rien ne doit passer au prochain compte qui
        # recevrait le même identifiant (cf. account_cleanup).
        avatar_keys, tile_unlinked = await detach_accounts(session, ids)
        result = await session.execute(delete(User).where(User.id.in_(ids)))
        await session.commit()
        count = cast(CursorResult, result).rowcount or 0
    for key in avatar_keys:
        await delete_stored_object(key)
    for user_id in ids:
        await realtime.manager.revoke_user(user_id)
    if tile_unlinked:
        await push_employees_changed()
    if count:
        logger.info("Purged %s uncompleted account(s).", count)
    return count


async def purge_expired_revoked_sessions() -> int:
    """Un jeton révoqué n'est plus utile une fois expiré : il serait refusé de
    toute façon."""
    async with SessionLocal() as session:
        result = await session.execute(
            delete(RevokedSession).where(RevokedSession.expires_at <= datetime.now(UTC))
        )
        await session.commit()
        return cast(CursorResult, result).rowcount or 0


async def purge_orphan_avatars() -> int:
    """Images de comptes supprimés (purge des comptes jamais complétés) : SQLite
    n'applique pas la suppression en cascade. L'objet part aussi du S3."""
    async with SessionLocal() as session:
        orphans = (
            await session.execute(
                select(UserAvatar).where(UserAvatar.user_id.not_in(select(User.id)))
            )
        ).scalars().all()
        keys = [orphan.object_key for orphan in orphans]
        for orphan in orphans:
            await session.delete(orphan)
        await session.commit()
    for key in keys:
        await delete_stored_object(key)
    return len(keys)


async def cleanup_loop(stop_event: asyncio.Event) -> None:
    settings = get_settings()
    interval = max(30, settings.cleanup_interval_seconds)
    logger.info(
        "Background cleanup started (interval=%ss, deadline=%ss).",
        interval,
        settings.profile_deadline_seconds,
    )
    while not stop_event.is_set():
        try:
            purged = await purge_uncompleted_accounts()
            await purge_expired_revoked_sessions()
            await purge_orphan_avatars()
            if purged:
                # Inscriptions et comptes supprimés : Administration, compteurs.
                await realtime.notify_data_changed()
        except Exception:
            logger.exception("Cleanup iteration failed.")
        try:
            await asyncio.wait_for(stop_event.wait(), timeout=interval)
        except TimeoutError:
            continue
