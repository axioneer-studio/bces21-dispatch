import asyncio
import logging
from contextlib import asynccontextmanager

from fastapi import Depends, FastAPI, HTTPException, Request, Response
from fastapi.middleware.cors import CORSMiddleware
from sqlalchemy import select
from sqlalchemy.ext.asyncio import AsyncSession

from app.auth.router import router as auth_router
from app.config import get_settings
from app.controllers import agenda as agenda_controller
from app.controllers import avatars as avatars_controller
from app.controllers import documents as documents_controller
from app.controllers import human_resources as human_resources_controller
from app.controllers.dispatch import manager as ws_manager
from app.database import SessionLocal, get_db, init_db
from app.deps import get_current_user, user_role_pages
from app.models import Employee, Grade, User
from app.routes.administration import router as administration_router
from app.routes.affiliation_groups import router as affiliation_groups_router
from app.routes.agenda import router as agenda_router
from app.routes.agents import router as agents_router
from app.routes.branding import router as branding_router
from app.routes.on_duty import router as on_duty_router
from app.routes.crisis import router as crisis_router
from app.routes.direction import router as direction_router
from app.routes.documents import router as documents_router
from app.routes.dispatch import router as dispatch_router
from app.routes.temporary_tiles import router as temporary_tiles_router
from app.routes.fleet import router as fleet_router
from app.routes.formation import router as formation_router
from app.routes.frequencies import router as frequencies_router
from app.routes.hospital_rooms import router as hospital_rooms_router
from app.routes.human_resources import router as human_resources_router
from app.routes.intervention_statuses import router as intervention_statuses_router
from app.routes.morgue import router as morgue_router
from app.routes.stock import router as stock_router
from app.routes.trainings import router as trainings_router
from app.services import blood_sheet, realtime
from app.services.profile_moderation import user_can_moderate_profiles
from app.schemas import (
    AvatarOut,
    EmployeeOut,
    HealthResponse,
    MyTileUpdateRequest,
    ProfileMessageOut,
    ProfileMessageUpdateRequest,
    SuperAdminToggleRequest,
    UserResponse,
)
from app.services.app_permissions import spectator_permissions, user_role_permissions
from app.services.cleanup import cleanup_loop
from app.services.grade_permissions import parse_grade_permissions
from app.services.status_sync import status_sync_loop
from app.services.storm import storm_loop
from app.services.training_rights import user_has_hr_access, user_training_permissions

logging.basicConfig(
    level=logging.INFO,
    format="%(asctime)s %(levelname)s %(name)s - %(message)s",
)
logger = logging.getLogger("bces")


@asynccontextmanager
async def lifespan(app: FastAPI):
    settings = get_settings()
    # En production (cookie Secure), un secret vide ou d'exemple permettrait à
    # n'importe qui de fabriquer une session au nom de n'importe quel compte.
    if settings.session_cookie_secure and (
        len(settings.session_secret) < 32 or settings.session_secret.startswith("change-me")
    ):
        raise RuntimeError(
            "SESSION_SECRET absent ou trop faible : générez-en un (openssl rand -hex 32)."
        )
    logger.info("Initialisation de la base de données…")
    await init_db()
    await realtime.start()

    stop_event = asyncio.Event()
    tasks = [
        asyncio.create_task(cleanup_loop(stop_event), name="cleanup"),
        asyncio.create_task(status_sync_loop(stop_event), name="status-sync"),
        asyncio.create_task(storm_loop(stop_event), name="storm"),
        asyncio.create_task(
            blood_sheet.blood_sheet_loop(stop_event), name="blood-sheet"
        ),
        # Images et PDF scannés envoyés avant l'OCR : lus en arrière-plan.
        asyncio.create_task(
            documents_controller.index_pending_documents(), name="documents-ocr"
        ),
    ]
    logger.info(
        "Démarrage de l'API %s v%s (debug=%s)",
        settings.app_name,
        settings.app_version,
        settings.debug,
    )

    try:
        yield
    finally:
        stop_event.set()
        for task in tasks:
            try:
                await asyncio.wait_for(task, timeout=5)
            except TimeoutError:
                task.cancel()
        await realtime.stop()


settings = get_settings()
app = FastAPI(
    title=settings.app_name,
    version=settings.app_version,
    lifespan=lifespan,
)


@app.middleware("http")
async def notify_realtime_clients(request, call_next):
    response = await call_next(request)
    if request.url.path.startswith("/api/") and "cache-control" not in response.headers:
        # Réponses propres au compte connecté : aucun proxy ou CDN ne doit les
        # garder pour les servir à quelqu'un d'autre.
        response.headers["Cache-Control"] = "private, no-store"
    if (
        request.url.path.startswith("/api/")
        and request.method in {"POST", "PUT", "PATCH", "DELETE"}
        and response.status_code < 400
    ):
        # Une écriture peut toucher des données de l'état du Dispatch sans le
        # signaler : la copie en cache n'est plus sûre.
        await realtime.invalidate_snapshot()
        # Diffusion en tâche de fond : la réponse part tout de suite, et un
        # échec de diffusion ne fait jamais échouer l'écriture.
        realtime.run_in_background(_notify_data_changed(request.url.path))
        if request.url.path.startswith("/api/stock/"):
            # Poches de sang → Google Sheets (ignoré si rien n'a changé).
            blood_sheet.request_sync()
    return response


async def _notify_data_changed(path: str) -> None:
    # Le chemin dit ce qui a changé : chaque page ne recharge que ce qui la
    # concerne (cf. useLiveRefresh côté navigateur).
    try:
        await ws_manager.broadcast({"type": "data_changed", "path": path})
    except Exception as exc:  # pylint: disable=broad-except
        logger.warning("Broadcast data_changed échoué: %s", exc)
    if path.startswith("/api/agenda/"):
        try:
            async with SessionLocal() as db:
                events = await agenda_controller.list_events(None, None, db)
            await ws_manager.broadcast({
                "type": "agenda_events",
                "data": [event.model_dump(mode="json") for event in events],
            })
        except Exception as exc:  # pylint: disable=broad-except
            logger.warning("Broadcast agenda_events échoué: %s", exc)

app.add_middleware(
    CORSMiddleware,
    allow_origins=settings.cors_origins,
    allow_credentials=True,
    allow_methods=["*"],
    allow_headers=["*"],
)


@app.get("/", response_model=dict)
def read_root() -> dict:
    return {"message": settings.app_name, "version": settings.app_version}


@app.get("/health", response_model=HealthResponse)
def healthcheck() -> HealthResponse:
    return HealthResponse(
        status="ok", version=settings.app_version, timezone=settings.app_timezone
    )


@app.get("/api/me", response_model=UserResponse)
async def me(
    user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> UserResponse:
    return await _me_response(db, user)


@app.get("/api/me/tile", response_model=EmployeeOut | None)
async def my_tile(
    user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> EmployeeOut | None:
    return await human_resources_controller.get_my_tile(db, user)


@app.patch("/api/me/tile", response_model=EmployeeOut)
async def update_my_tile(
    payload: MyTileUpdateRequest,
    user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> EmployeeOut:
    return await human_resources_controller.update_my_tile(payload, db, user)


@app.put("/api/me/profile-message", response_model=ProfileMessageOut)
async def update_my_profile_message(
    payload: ProfileMessageUpdateRequest,
    user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> ProfileMessageOut:
    return await human_resources_controller.update_my_profile_message(
        payload, db, user
    )


@app.put("/api/me/avatar", response_model=AvatarOut)
async def upload_my_avatar(
    request: Request,
    user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> AvatarOut:
    """Corps de la requête : l'image elle-même (PNG, JPEG ou WebP, 512 Ko au plus)."""
    return await avatars_controller.save_my_avatar(request, user, db)


@app.delete("/api/me/avatar", response_model=AvatarOut)
async def delete_my_avatar(
    user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> AvatarOut:
    return await avatars_controller.delete_my_avatar(user, db)


@app.get("/api/users/{user_id}/avatar")
async def user_avatar(
    user_id: int,
    _: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> Response:
    return await avatars_controller.get_avatar(user_id, db)


@app.patch("/api/me/super-admin", response_model=UserResponse)
async def toggle_own_super_admin(
    payload: SuperAdminToggleRequest,
    user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> UserResponse:
    # Statut réel, pas les droits actifs : un super-admin désactivé doit
    # toujours pouvoir se réactiver. La Direction a les mêmes droits.
    if not (user.is_super_admin or user.is_service_chief):
        raise HTTPException(status_code=403, detail="Réservé aux super-admins.")
    user.super_admin_enabled = payload.enabled
    await db.commit()
    await db.refresh(user)
    return await _me_response(db, user)


async def _me_response(db: AsyncSession, user: User) -> UserResponse:
    response = UserResponse.model_validate(user)
    grade_permissions = await db.scalar(
        select(Grade.permissions)
        .join(Employee, Employee.grade_id == Grade.id)
        .where(Employee.account_user_id == user.id)
    )
    # Ressources humaines ne se coche pas dans un rôle : elle suit les droits RH.
    page_access = [page for page in user_role_pages(user) if page != "human-resources"]
    if await user_has_hr_access(db, user):
        page_access.append("human-resources")
    if user.is_spectator:
        page_access = []
        grade_permissions = None
    has_tile = (
        await db.scalar(
            select(Employee.id).where(
                Employee.account_user_id == user.id, Employee.is_active.is_(True)
            )
        )
    ) is not None
    return response.model_copy(
        update={
            "role_names": [role.name for role in user.roles],
            "needs_rp_name": get_settings().requires_rp_name(
                user.discord_id, user.prenom_rp, user.nom_rp
            ),
            "is_super_admin": user.has_super_admin_rights,
            "super_admin_available": user.is_super_admin or user.is_service_chief,
            "is_service_chief": user.is_service_chief,
            "has_tile": has_tile,
            "avatar_url": await avatars_controller.user_avatar_url(db, user.id),
            "can_moderate_profiles": await user_can_moderate_profiles(db, user),
            "super_admin_enabled": user.super_admin_enabled,
            "page_access": page_access,
            "is_spectator": user.is_spectator,
            "app_permissions": (
                spectator_permissions(user) if user.is_spectator else user_role_permissions(user)
            ),
            "grade_permissions": parse_grade_permissions(grade_permissions),
            "training_permissions": await user_training_permissions(db, user),
        }
    )


app.include_router(auth_router)
app.include_router(administration_router)
app.include_router(branding_router)
app.include_router(on_duty_router)
app.include_router(direction_router)
app.include_router(agents_router)
app.include_router(agenda_router)
app.include_router(documents_router)
app.include_router(temporary_tiles_router)
app.include_router(dispatch_router)
app.include_router(fleet_router)
app.include_router(frequencies_router)
app.include_router(human_resources_router)
app.include_router(hospital_rooms_router)
app.include_router(morgue_router)
app.include_router(stock_router)
app.include_router(crisis_router)
app.include_router(affiliation_groups_router)
app.include_router(intervention_statuses_router)
app.include_router(trainings_router)
app.include_router(formation_router)
