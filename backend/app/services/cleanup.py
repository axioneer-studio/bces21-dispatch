import asyncio
import logging
from datetime import UTC, datetime
from typing import cast

from sqlalchemy import delete
from sqlalchemy.engine import CursorResult

from app.config import get_settings
from app.database import SessionLocal
from app.models import RevokedSession, User

logger = logging.getLogger("bces.cleanup")


async def purge_uncompleted_accounts() -> int:
    now = datetime.now(UTC)
    async with SessionLocal() as session:
        result = await session.execute(
            delete(User).where(
                User.prenom_rp.is_(None),
                User.nom_rp.is_(None),
                User.rp_name_deadline.is_not(None),
                User.rp_name_deadline <= now,
            )
        )
        await session.commit()
        count = cast(CursorResult, result).rowcount or 0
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
            await purge_uncompleted_accounts()
            await purge_expired_revoked_sessions()
        except Exception:
            logger.exception("Cleanup iteration failed.")
        try:
            await asyncio.wait_for(stop_event.wait(), timeout=interval)
        except TimeoutError:
            continue
