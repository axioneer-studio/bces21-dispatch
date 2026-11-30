"""Images de profil des comptes, stockées en base (table user_avatars).

Le navigateur recadre et réduit l'image (carré de 256 px) avant l'envoi ; le
serveur n'accepte que du PNG, du JPEG ou du WebP, reconnus à leurs premiers
octets. Le SVG est exclu : il peut contenir du script.
"""

from datetime import datetime

from fastapi import HTTPException, Request
from fastapi.responses import Response
from sqlalchemy import delete, select
from sqlalchemy.ext.asyncio import AsyncSession

from app.models import User, UserAvatar, utcnow
from app.schemas import AvatarOut

MAX_AVATAR_BYTES = 512 * 1024


def _sniff_image_type(data: bytes) -> str | None:
    if data.startswith(b"\x89PNG\r\n\x1a\n"):
        return "image/png"
    if data.startswith(b"\xff\xd8\xff"):
        return "image/jpeg"
    if len(data) >= 12 and data[:4] == b"RIFF" and data[8:12] == b"WEBP":
        return "image/webp"
    return None


def _avatar_url(user_id: int, updated_at: datetime) -> str:
    """Adresse versionnée : une nouvelle image change l'adresse, le cache du navigateur suit."""
    return f"/api/users/{user_id}/avatar?v={int(updated_at.timestamp() * 1000)}"


async def user_avatar_url(db: AsyncSession, user_id: int) -> str | None:
    updated_at = await db.scalar(
        select(UserAvatar.updated_at).where(UserAvatar.user_id == user_id)
    )
    return _avatar_url(user_id, updated_at) if updated_at else None


async def _read_limited(request: Request) -> bytes:
    declared = request.headers.get("content-length")
    if declared and declared.isdigit() and int(declared) > MAX_AVATAR_BYTES:
        raise HTTPException(status_code=413, detail="Image trop lourde : 512 Ko au plus.")
    chunks: list[bytes] = []
    size = 0
    async for chunk in request.stream():
        size += len(chunk)
        if size > MAX_AVATAR_BYTES:
            raise HTTPException(status_code=413, detail="Image trop lourde : 512 Ko au plus.")
        chunks.append(chunk)
    return b"".join(chunks)


async def save_my_avatar(request: Request, user: User, db: AsyncSession) -> AvatarOut:
    data = await _read_limited(request)
    if not data:
        raise HTTPException(status_code=422, detail="Aucune image reçue.")
    content_type = _sniff_image_type(data)
    if content_type is None:
        raise HTTPException(
            status_code=415, detail="Format non pris en charge : PNG, JPEG ou WebP."
        )
    avatar = await db.get(UserAvatar, user.id)
    if avatar is None:
        avatar = UserAvatar(user_id=user.id, content_type=content_type, data=data)
        db.add(avatar)
    else:
        avatar.content_type = content_type
        avatar.data = data
        avatar.updated_at = utcnow()
    await db.commit()
    await db.refresh(avatar)
    return AvatarOut(avatar_url=_avatar_url(user.id, avatar.updated_at))


async def delete_my_avatar(user: User, db: AsyncSession) -> AvatarOut:
    await db.execute(delete(UserAvatar).where(UserAvatar.user_id == user.id))
    await db.commit()
    return AvatarOut(avatar_url=None)


async def get_avatar(user_id: int, db: AsyncSession) -> Response:
    avatar = await db.get(UserAvatar, user_id)
    if avatar is None:
        raise HTTPException(status_code=404, detail="Aucune image de profil.")
    return Response(
        content=avatar.data,
        media_type=avatar.content_type,
        headers={
            "Cache-Control": "private, max-age=86400",
            "X-Content-Type-Options": "nosniff",
            "Content-Security-Policy": "default-src 'none'",
        },
    )
