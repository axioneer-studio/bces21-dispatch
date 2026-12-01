"""Images de profil des comptes, stockées sur le S3 (dossier `images/profiles/`).

Le navigateur recadre et réduit l'image (carré de 256 px) avant l'envoi ; le
serveur n'accepte que du PNG, du JPEG ou du WebP, reconnus à leurs premiers
octets. Le SVG est exclu : il peut contenir du script. La base ne garde que la
clé de l'objet (table user_avatar_objects) ; l'API sert l'image aux comptes
connectés, les objets restent privés sur le S3.
"""

import asyncio
import logging
import uuid
from datetime import datetime

from fastapi import HTTPException, Request
from fastapi.responses import Response
from sqlalchemy import select
from sqlalchemy.ext.asyncio import AsyncSession

from app.models import User, UserAvatar, utcnow
from app.schemas import AvatarOut
from app.services.s3_service import S3ServiceError, s3_service

logger = logging.getLogger("bces.avatars")

MAX_AVATAR_BYTES = 512 * 1024
AVATAR_PREFIX = "images/profiles/"
_EXTENSIONS = {"image/png": "png", "image/jpeg": "jpg", "image/webp": "webp"}


def avatar_storage_available() -> bool:
    """Sans S3 configuré (`S3_*` dans la .env), l'envoi d'image est refusé avec une erreur."""
    return s3_service.configured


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


async def delete_stored_object(key: str) -> None:
    """Suppression sur le S3 sans faire échouer l'action en cours : un objet
    resté orphelin est sans effet, l'erreur est journalisée."""
    try:
        await asyncio.to_thread(s3_service.delete_key, key)
    except S3ServiceError:
        logger.warning("Image de profil non supprimée du S3 (clé=%s).", key)


def _ensure_storage() -> None:
    if not avatar_storage_available():
        raise HTTPException(
            status_code=503,
            detail="Envoi impossible : le stockage des images (S3) n'est pas configuré.",
        )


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
    _ensure_storage()
    data = await _read_limited(request)
    if not data:
        raise HTTPException(status_code=422, detail="Aucune image reçue.")
    content_type = _sniff_image_type(data)
    if content_type is None:
        raise HTTPException(
            status_code=415, detail="Format non pris en charge : PNG, JPEG ou WebP."
        )
    key = f"{AVATAR_PREFIX}{user.id}-{uuid.uuid4().hex}.{_EXTENSIONS[content_type]}"
    try:
        await asyncio.to_thread(s3_service.put_bytes, key, data, content_type)
    except S3ServiceError as exc:
        raise HTTPException(
            status_code=502, detail="Envoi de l'image impossible, réessayez."
        ) from exc

    avatar = await db.get(UserAvatar, user.id)
    previous_key = avatar.object_key if avatar else None
    if avatar is None:
        avatar = UserAvatar(user_id=user.id, object_key=key, content_type=content_type)
        db.add(avatar)
    else:
        avatar.object_key = key
        avatar.content_type = content_type
        avatar.updated_at = utcnow()
    try:
        await db.commit()
    except Exception:
        await delete_stored_object(key)
        raise
    await db.refresh(avatar)
    if previous_key and previous_key != key:
        await delete_stored_object(previous_key)
    return AvatarOut(avatar_url=_avatar_url(user.id, avatar.updated_at))


async def delete_user_avatar(db: AsyncSession, user_id: int) -> bool:
    """Retire l'image de profil du compte (base puis S3) ; faux s'il n'en avait pas."""
    avatar = await db.get(UserAvatar, user_id)
    if avatar is None:
        return False
    key = avatar.object_key
    await db.delete(avatar)
    await db.commit()
    await delete_stored_object(key)
    return True


async def delete_my_avatar(user: User, db: AsyncSession) -> AvatarOut:
    await delete_user_avatar(db, user.id)
    return AvatarOut(avatar_url=None)


async def get_avatar(user_id: int, db: AsyncSession) -> Response:
    avatar = await db.get(UserAvatar, user_id)
    if avatar is None or not avatar_storage_available():
        raise HTTPException(status_code=404, detail="Aucune image de profil.")
    try:
        data = await asyncio.to_thread(s3_service.get_bytes, avatar.object_key)
    except S3ServiceError as exc:
        raise HTTPException(
            status_code=502, detail="Image de profil indisponible pour le moment."
        ) from exc
    if data is None:
        raise HTTPException(status_code=404, detail="Aucune image de profil.")
    return Response(
        content=data,
        media_type=avatar.content_type,
        headers={
            "Cache-Control": "private, max-age=86400",
            "X-Content-Type-Options": "nosniff",
            "Content-Security-Policy": "default-src 'none'",
        },
    )
