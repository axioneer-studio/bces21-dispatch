"""Routes du nom, du logo et de l'image de fond du site."""

from fastapi import APIRouter, Depends, File, Response, UploadFile
from pydantic import BaseModel
from pydantic import BaseModel
from sqlalchemy.ext.asyncio import AsyncSession

from app.controllers import app_icons
from app.controllers import branding as cbr
from app.controllers.branding import BrandingKind
from app.deps import get_db, require_admin
from app.models import User

router = APIRouter(tags=["branding"])


class SiteNameUpdateRequest(BaseModel):
    site_name: str


# Publique : la page de connexion la lit sans session.
@router.get("/api/branding")
async def get_branding(db: AsyncSession = Depends(get_db)) -> dict:
    return await cbr.get_branding(db)


# Publique : icônes de l'application installée sur l'écran d'accueil (manifeste,
# apple-touch-icon). L'adresse porte la version du logo : cache long sans risque.
@router.get("/api/branding/icon/{size}.png")
async def get_app_icon(size: int, db: AsyncSession = Depends(get_db)) -> Response:
    return Response(
        await app_icons.app_icon(size, db),
        media_type="image/png",
        headers={"Cache-Control": "public, max-age=86400"},
    )


class BrandingNameRequest(BaseModel):
    name: str


@router.put("/api/admin/settings/branding/name")
async def update_branding_name(
    payload: BrandingNameRequest,
    db: AsyncSession = Depends(get_db),
    _: User = Depends(require_admin),
) -> dict:
    return await cbr.update_name(payload.name, db)


@router.post("/api/admin/settings/branding/{kind}")
async def upload_branding(
    kind: BrandingKind,
    file: UploadFile = File(...),
    db: AsyncSession = Depends(get_db),
    _: User = Depends(require_admin),
) -> dict:
    return await cbr.upload_branding(kind, file, db)


@router.delete("/api/admin/settings/branding/{kind}")
async def reset_branding(
    kind: BrandingKind,
    db: AsyncSession = Depends(get_db),
    _: User = Depends(require_admin),
) -> dict:
    return await cbr.reset_branding(kind, db)


@router.put("/api/admin/settings/branding/name")
async def update_site_name(
    payload: SiteNameUpdateRequest,
    db: AsyncSession = Depends(get_db),
    _: User = Depends(require_admin),
) -> dict:
    return await cbr.update_site_name(payload.site_name, db)
