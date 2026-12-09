"""Icônes de l'application installée (« Ajouter à l'écran d'accueil »).

Fabriquées à partir du logo du site (Administration › Paramètres, sinon le logo
par défaut) : carré opaque, logo centré avec une marge. iOS remplit la
transparence en noir et Android découpe l'icône en cercle ou en goutte : la
marge garde le logo entier dans les deux cas.
"""

import asyncio
import logging
from functools import lru_cache
from io import BytesIO
from pathlib import Path

from fastapi import HTTPException
from sqlalchemy.ext.asyncio import AsyncSession

from app.models import ApplicationSetting
from app.services.s3_service import S3ServiceError, s3_service

logger = logging.getLogger("bces.app_icons")

SIZES = (180, 192, 512)
# Fond de l'application (--dp-bg) : l'icône se fond dans l'écran de lancement.
BACKGROUND = (15, 18, 22)
# Le logo occupe 70 % du côté : dans la zone sûre des icônes « maskable » (80 %).
LOGO_RATIO = 0.7
_DEFAULT_LOGO = Path(__file__).resolve().parent.parent / "assets" / "logo.png"


async def _logo_key(db: AsyncSession) -> str | None:
    row = await db.get(ApplicationSetting, "branding_logo_key")
    return row.value if row is not None and row.value else None


@lru_cache(maxsize=16)
def _render(key: str | None, size: int) -> bytes:
    from PIL import Image

    if key is None:
        data = _DEFAULT_LOGO.read_bytes()
    else:
        data = s3_service.get_bytes(key)
        if data is None:
            data = _DEFAULT_LOGO.read_bytes()
    logo = Image.open(BytesIO(data)).convert("RGBA")
    side = round(size * LOGO_RATIO)
    logo.thumbnail((side, side), Image.Resampling.LANCZOS)
    icon = Image.new("RGBA", (size, size), (*BACKGROUND, 255))
    icon.alpha_composite(logo, ((size - logo.width) // 2, (size - logo.height) // 2))
    out = BytesIO()
    icon.convert("RGB").save(out, "PNG", optimize=True)
    return out.getvalue()


async def app_icon(size: int, db: AsyncSession) -> bytes:
    if size not in SIZES:
        raise HTTPException(status_code=404, detail="Taille d'icône inconnue.")
    key = await _logo_key(db)
    try:
        return await asyncio.to_thread(_render, key, size)
    except (S3ServiceError, OSError) as exc:
        logger.warning("Icône de l'application non générée (clé=%s) : %s", key, exc)
        if key is None:
            raise HTTPException(status_code=503, detail="Icône indisponible.") from exc
        # Logo personnalisé illisible : le logo par défaut.
        return await asyncio.to_thread(_render, None, size)
