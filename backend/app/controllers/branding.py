"""Nom, logo et image de fond du site, modifiables depuis Administration › Paramètres.

Un seul fichier par image : le logo (barre latérale, page de connexion,
favicon…) est rangé dans `images/logos/`, l'image de fond dans
`images/backgrounds/` sur le S3. La base garde la clé de l'objet dans `application_settings`
(`branding_<kind>_key`). Le dossier `images/` du bucket est lisible
publiquement : les pages utilisent l'adresse S3 directe. Chaque envoi a un nom
unique, l'adresse change donc avec l'image. Sans image envoyée : les images par
défaut servies par le frontend (`/assets/img/logo.png`, `/assets/img/background.png`).
"""

import asyncio
import logging
import uuid
from io import BytesIO
from typing import Literal

from fastapi import HTTPException, UploadFile
from sqlalchemy.ext.asyncio import AsyncSession

from app.controllers.avatars import _sniff_image_type
from app.models import ApplicationSetting
from app.services.s3_service import S3ServiceError, s3_service

logger = logging.getLogger("bces.branding")

BrandingKind = Literal["logo", "background"]

_DEFAULTS: dict[str, str] = {
    # Fichiers servis par le frontend (frontend/public/assets/img/).
    "logo": "/assets/img/logo.png",
    "background": "/assets/img/background.png",
}
_PREFIXES: dict[str, str] = {
    "logo": "images/logos/",
    "background": "images/backgrounds/",
}
# Taille enregistrée sur le S3 : au-delà, le serveur réduit et compresse l'image.
_MAX_BYTES: dict[str, int] = {"logo": 1024 * 1024, "background": 8 * 1024 * 1024}
# Fichier reçu : au-delà, refusé sans être lu en entier.
_MAX_UPLOAD_BYTES = 25 * 1024 * 1024
# Plus grand côté après compression (le logo s'affiche petit, le fond en plein écran).
_MAX_SIDE: dict[str, int] = {"logo": 512, "background": 2560}
# Garde-fou contre les images « bombes » (dimensions énormes, fichier léger).
_MAX_PIXELS = 80_000_000
_EXTENSIONS = {"image/png": "png", "image/jpeg": "jpg", "image/webp": "webp"}


def _key_setting(kind: str) -> str:
    return f"branding_{kind}_key"


def _type_setting(kind: str) -> str:
    return f"branding_{kind}_type"


async def _stored(
    db: AsyncSession, kind: str
) -> tuple[ApplicationSetting | None, ApplicationSetting | None]:
    return (
        await db.get(ApplicationSetting, _key_setting(kind)),
        await db.get(ApplicationSetting, _type_setting(kind)),
    )


async def _describe(db: AsyncSession, kind: str) -> dict:
    key_row, _ = await _stored(db, kind)
    custom = key_row is not None and bool(key_row.value)
    return {
        "url": s3_service.public_url(key_row.value) if custom else _DEFAULTS[kind],
        "custom": custom,
    }


DEFAULT_NAME = "BCES"
NAME_SETTING = "branding_name"
NAME_MAX_LENGTH = 32


async def get_branding(db: AsyncSession) -> dict:
    logo = await _describe(db, "logo")
    background = await _describe(db, "background")
    name_row = await db.get(ApplicationSetting, NAME_SETTING)
    return {
        "name": name_row.value if name_row is not None and name_row.value else DEFAULT_NAME,
        "logo_url": logo["url"],
        "logo_custom": logo["custom"],
        "background_url": background["url"],
        "background_custom": background["custom"],
        "storage_available": s3_service.configured,
    }


async def _delete_object(key: str) -> None:
    try:
        await asyncio.to_thread(s3_service.delete_key, key)
    except S3ServiceError:
        logger.warning("Image du site non supprimée du S3 (clé=%s).", key)


def _set(db: AsyncSession, row: ApplicationSetting | None, name: str, value: str) -> None:
    if row is None:
        db.add(ApplicationSetting(key=name, value=value))
    else:
        row.value = value


def _compress(data: bytes, kind: str) -> tuple[bytes, str]:
    """Réduit l'image trop lourde et la réenregistre en WebP (transparence gardée),
    en baissant la qualité jusqu'à passer sous la limite."""
    from PIL import Image, ImageOps

    Image.MAX_IMAGE_PIXELS = _MAX_PIXELS
    try:
        image = Image.open(BytesIO(data))
        image = ImageOps.exif_transpose(image)
        image.load()
    except (Image.DecompressionBombError, OSError, ValueError) as exc:
        raise HTTPException(
            status_code=422, detail="Image illisible ou trop grande pour être compressée."
        ) from exc
    has_alpha = image.mode in ("RGBA", "LA", "PA") or (
        image.mode == "P" and "transparency" in image.info
    )
    image = image.convert("RGBA" if has_alpha else "RGB")
    side = _MAX_SIDE[kind]
    image.thumbnail((side, side), Image.Resampling.LANCZOS)
    for quality in (88, 80, 72, 64, 56, 48, 40):
        out = BytesIO()
        image.save(out, "WEBP", quality=quality, method=4)
        if out.tell() <= _MAX_BYTES[kind]:
            return out.getvalue(), "image/webp"
    raise HTTPException(
        status_code=413, detail="Image trop lourde, même après compression."
    )


async def upload_branding(kind: BrandingKind, file: UploadFile, db: AsyncSession) -> dict:
    if not s3_service.configured:
        raise HTTPException(
            status_code=503,
            detail="Envoi impossible : le stockage des images (S3) n'est pas configuré.",
        )
    data = await file.read(_MAX_UPLOAD_BYTES + 1)
    if not data:
        raise HTTPException(status_code=422, detail="Aucune image reçue.")
    if len(data) > _MAX_UPLOAD_BYTES:
        raise HTTPException(
            status_code=413,
            detail=f"Image trop lourde : {_MAX_UPLOAD_BYTES // (1024 * 1024)} Mo au plus.",
        )
    content_type = _sniff_image_type(data)
    if content_type is None:
        raise HTTPException(
            status_code=415, detail="Format non pris en charge : PNG, JPEG ou WebP."
        )
    if len(data) > _MAX_BYTES[kind]:
        data, content_type = await asyncio.to_thread(_compress, data, kind)
    key = f"{_PREFIXES[kind]}{kind}-{uuid.uuid4().hex}.{_EXTENSIONS[content_type]}"
    try:
        await asyncio.to_thread(s3_service.put_bytes, key, data, content_type)
    except S3ServiceError as exc:
        raise HTTPException(
            status_code=502, detail="Envoi de l'image impossible, réessayez."
        ) from exc

    key_row, type_row = await _stored(db, kind)
    previous_key = key_row.value if key_row is not None else None
    _set(db, key_row, _key_setting(kind), key)
    if type_row is not None:
        # Ancien réglage (type MIME), plus utilisé depuis l'adresse S3 directe.
        await db.delete(type_row)
    try:
        await db.commit()
    except Exception:
        await _delete_object(key)
        raise
    if previous_key and previous_key != key:
        await _delete_object(previous_key)
    return await get_branding(db)


async def reset_branding(kind: BrandingKind, db: AsyncSession) -> dict:
    key_row, type_row = await _stored(db, kind)
    previous_key = key_row.value if key_row is not None else None
    if key_row is not None:
        await db.delete(key_row)
    if type_row is not None:
        await db.delete(type_row)
    await db.commit()
    if previous_key:
        await _delete_object(previous_key)
    return await get_branding(db)


async def update_name(name: str, db: AsyncSession) -> dict:
    """Nom court du site (barre latérale, pages de connexion). Vide : le nom par défaut."""
    name = " ".join(name.split())
    if len(name) > NAME_MAX_LENGTH:
        raise HTTPException(
            status_code=422,
            detail=f"Nom trop long : {NAME_MAX_LENGTH} caractères au plus.",
        )
    row = await db.get(ApplicationSetting, NAME_SETTING)
    if not name or name == DEFAULT_NAME:
        if row is not None:
            await db.delete(row)
    else:
        _set(db, row, NAME_SETTING, name)
    await db.commit()
    return await get_branding(db)
