import logging
import secrets
from datetime import UTC, datetime, timedelta
from urllib.parse import urlencode

from fastapi import APIRouter, Depends, HTTPException, Request, Response
from fastapi.responses import RedirectResponse
from pydantic import BaseModel
from sqlalchemy import func, select
from sqlalchemy.ext.asyncio import AsyncSession

from app.auth.discord import (
    DiscordAPIError,
    build_authorize_url,
    exchange_code,
    fetch_me,
    fetch_user_guilds,
)
from app.auth.session import (
    current_user_id,
    get_session_cookie_name,
    issue_token,
    issue_ws_ticket,
    revoke_token,
)
from app.config import get_settings
from app.database import get_db
from app.deps import get_current_user, require_admin
from app.models import ApplicationSetting, User
from app.schemas import (
    PendingListResponse,
    PendingUserItem,
    ProfileUpdateRequest,
    UserResponse,
)

logger = logging.getLogger("bces.auth")

router = APIRouter(prefix="/api/auth", tags=["auth"])

_PENDING_TTL_SECONDS = 60 * 10
_OAUTH_STATE_COOKIE_PREFIX = "bces_oauth_state_"


def _state_cookie_name(state_value: str) -> str:
    return f"{_OAUTH_STATE_COOKIE_PREFIX}{state_value}"


def _frontend_redirect(path: str, **params: str | None) -> str:
    base = get_settings().frontend_base_url.rstrip("/")
    query = urlencode({k: v for k, v in params.items() if v is not None})
    return f"{base}{path}?{query}" if query else f"{base}{path}"


def _set_session_cookie(response: Response, token: str, expires: datetime) -> None:
    settings = get_settings()
    response.set_cookie(
        key=get_session_cookie_name(),
        value=token,
        expires=expires,
        httponly=True,
        secure=settings.session_cookie_secure,
        samesite="lax",
        path="/",
        domain=settings.session_cookie_domain,
    )


def _clear_session_cookie(response: Response) -> None:
    response.delete_cookie(
        key=get_session_cookie_name(),
        path="/",
        domain=get_settings().session_cookie_domain,
        secure=get_settings().session_cookie_secure,
        httponly=True,
        samesite="lax",
    )


async def _is_bootstrap_user(user: User, db: AsyncSession) -> bool:
    """Vrai si l'utilisateur est le tout premier compte créé (le fondateur).

    Le compte fondateur est validé automatiquement et ne repasse jamais
    en attente de validation.
    """
    result = await db.execute(
        select(User.id).order_by(User.created_at.asc(), User.id.asc()).limit(1)
    )
    founder_id = result.scalar_one_or_none()
    return founder_id is not None and user.id == founder_id


async def _check_guild_membership(
    access_token: str, user_id: str | None = None
) -> None:
    """Vérifie que l'utilisateur est membre du serveur Discord requis.

    Lève une HTTPException 403 s'il n'est pas membre.
    Les IDs listés dans DISCORD_BYPASS_USER_IDS contournent la vérification.
    """
    settings = get_settings()
    if not settings.required_discord_guild_id:
        return
    if user_id and user_id in settings.discord_bypass_user_id_list:
        return
    guilds = await fetch_user_guilds(access_token)
    if not any(str(g.get("id")) == settings.required_discord_guild_id for g in guilds):
        raise HTTPException(
            status_code=403,
            detail="Vous devez être membre du serveur Discord BCES pour vous connecter.",
        )


@router.get("/discord/start")
async def discord_start() -> RedirectResponse:
    settings = get_settings()
    if not settings.discord_client_id:
        return RedirectResponse(
            _frontend_redirect(
                "/",
                error="discord_misconfigured",
                error_description="Identifiants Discord manquants côté serveur.",
            ),
            status_code=302,
        )

    state = secrets.token_urlsafe(24)
    authorize_url = build_authorize_url(state)
    response = RedirectResponse(authorize_url, status_code=302)
    response.set_cookie(
        key=_state_cookie_name(state),
        value=state,
        max_age=_PENDING_TTL_SECONDS,
        httponly=True,
        secure=settings.session_cookie_secure,
        samesite="lax",
        path="/",
        domain=settings.session_cookie_domain,
    )
    return response


class DiscordAuthorizeUrl(BaseModel):
    authorize_url: str


@router.get("/discord/url", response_model=DiscordAuthorizeUrl)
async def discord_authorize_url(response: Response) -> DiscordAuthorizeUrl:
    """Retourne l'URL d'autorisation Discord pour un appel depuis le frontend.

    Le navigateur reste sur le frontend (localhost:3000) : il appelle cette
    API, puis redirige l'utilisateur vers Discord. Le cookie d'état OAuth est
    posé par cette réponse sur le domaine partagé `localhost` et relu par
    `/api/auth/discord/callback` au retour de Discord.
    """
    settings = get_settings()
    if not settings.discord_client_id:
        raise HTTPException(
            status_code=500,
            detail="DISCORD_CLIENT_ID non configuré côté serveur.",
        )

    state = secrets.token_urlsafe(24)
    authorize_url = build_authorize_url(state)
    response.set_cookie(
        key=_state_cookie_name(state),
        value=state,
        max_age=_PENDING_TTL_SECONDS,
        httponly=True,
        secure=settings.session_cookie_secure,
        samesite="lax",
        path="/",
        domain=settings.session_cookie_domain,
    )
    return DiscordAuthorizeUrl(authorize_url=authorize_url)


class DiscordExchangeRequest(BaseModel):
    code: str
    state: str


class DiscordExchangeResponse(BaseModel):
    message: str
    redirect: str
    token: str | None = None
    expires: str | None = None


@router.post("/discord/exchange", response_model=DiscordExchangeResponse)
async def discord_exchange(
    payload: DiscordExchangeRequest,
    request: Request,
    response: Response,
    db: AsyncSession = Depends(get_db),
) -> DiscordExchangeResponse:
    """Échange le code OAuth Discord contre une session (appelé depuis le frontend).

    Le frontend reçoit un JSON avec l'URL de redirection finale et le cookie
    de session est posé dans la réponse HTTP.
    """
    settings = get_settings()
    state_cookie_name = _state_cookie_name(payload.state)
    state_cookie = request.cookies.get(state_cookie_name)

    if not state_cookie or not secrets.compare_digest(payload.state, state_cookie):
        logger.warning(
            "Discord OAuth exchange rejected: state cookie is missing or invalid."
        )
        raise HTTPException(
            status_code=400,
            detail="Session OAuth expirée ou invalide.",
        )

    try:
        token_payload = await exchange_code(payload.code)
        me = await fetch_me(token_payload["access_token"])
    except DiscordAPIError as exc:
        logger.warning("Discord OAuth error: %s", exc)
        if "rate limit" in str(exc).casefold():
            raise HTTPException(
                status_code=429,
                detail="Discord limite temporairement les connexions. Réessaie dans quelques minutes.",
            ) from exc
        raise HTTPException(
            status_code=400,
            detail="Connexion Discord refusée.",
        )

    discord_id = str(me.get("id") or "")
    if not discord_id:
        raise HTTPException(
            status_code=400,
            detail="Profil Discord indisponible.",
        )

    existing = await db.execute(select(User).where(User.discord_id == discord_id))
    user = existing.scalar_one_or_none()
    now = datetime.now(UTC)

    if user is None:
        registration_setting = await db.get(ApplicationSetting, "registration_open")
        if registration_setting is not None and registration_setting.value == "false":
            raise HTTPException(
                status_code=403,
                detail="Inscriptions fermées.",
            )
    elif user.status in {"disabled", "rejected"}:
        _clear_session_cookie(response)
        response.delete_cookie(
            key=state_cookie_name,
            path="/",
            domain=settings.session_cookie_domain,
            secure=settings.session_cookie_secure,
            httponly=True,
            samesite="lax",
        )
        return DiscordExchangeResponse(
            message="Compte refusé ou désactivé.",
            redirect="/compte-refuse",
        )

    await _check_guild_membership(token_payload["access_token"], discord_id)

    if user is None:
        deadline = now + timedelta(seconds=get_settings().profile_deadline_seconds)
        total_users = (
            await db.execute(select(func.count()).select_from(User))
        ).scalar_one()
        is_first_user = int(total_users or 0) == 0

        settings = get_settings()
        discord_dev_ids = settings.discord_dev_user_id_list
        discord_staff_21_ids = settings.discord_staff_21_user_id_list
        is_dev_or_staff_21 = discord_id in discord_dev_ids or discord_id in discord_staff_21_ids
        is_super_admin = is_first_user or is_dev_or_staff_21

        user = User(
            discord_id=discord_id,
            discord_username=me.get("username") or "Discord",
            discord_avatar=me.get("avatar"),
            # Staff 21 : dispensé du nom RP, donc jamais purgé faute de l'avoir.
            rp_name_deadline=None if discord_id in discord_staff_21_ids else deadline,
            status="active",
            is_super_admin=is_super_admin,
        )
        db.add(user)
        if is_first_user:
            logger.info(
                "Bootstrap: premier compte (%s) validé automatiquement.", discord_id
            )
        elif is_dev_or_staff_21:
            logger.info(
                "Super-admin automatique: compte (%s) dans Discord Dev/Staff 21.", discord_id
            )

    user.discord_username = me.get("username") or user.discord_username
    avatar = me.get("avatar")
    if avatar:
        user.discord_avatar = avatar
    user.last_login_at = now

    await db.commit()
    await db.refresh(user)

    token, expires = issue_token(user)
    _set_session_cookie(response, token, expires)

    response.delete_cookie(
        key=state_cookie_name,
        path="/",
        domain=settings.session_cookie_domain,
        secure=settings.session_cookie_secure,
        httponly=True,
        samesite="lax",
    )

    return DiscordExchangeResponse(
        message="Connecté.",
        redirect=_status_redirect_target_path(user),
        token=token,
        expires=expires.isoformat(),
    )


def _status_redirect_target_path(user: User) -> str:
    if user.status == "pending":
        return "/attente"
    if not get_settings().requires_rp_name(user.discord_id, user.prenom_rp, user.nom_rp):
        return "/dispatch"
    deadline_iso = user.rp_name_deadline.isoformat() if user.rp_name_deadline else None
    if deadline_iso:
        return f"/complete-profile?deadline={deadline_iso}"
    return "/complete-profile"


async def _handle_callback(
    code: str,
    state_value: str,
    state_cookie: str | None,
    db: AsyncSession,
) -> RedirectResponse:
    if not state_cookie or not secrets.compare_digest(state_value, state_cookie):
        logger.warning(
            "Discord OAuth callback rejected: state cookie is missing or invalid."
        )
        return RedirectResponse(
            _frontend_redirect(
                "/",
                error="invalid_state",
                error_description="Session OAuth expirée ou invalide.",
            ),
            status_code=302,
        )

    try:
        token_payload = await exchange_code(code)
        me = await fetch_me(token_payload["access_token"])
        discord_id = str(me.get("id") or "")
    except DiscordAPIError as exc:
        logger.warning("Discord OAuth error: %s", exc)
        if "rate limit" in str(exc).casefold():
            return RedirectResponse(
                _frontend_redirect("/", error="discord_rate_limited"),
                status_code=302,
            )
        return RedirectResponse(
            _frontend_redirect(
                "/",
                error="discord_failed",
                error_description="Connexion Discord refusée.",
            ),
            status_code=302,
        )

    discord_id = str(me.get("id") or "")
    if not discord_id:
        return RedirectResponse(
            _frontend_redirect("/", error="discord_profile_unavailable"),
            status_code=302,
        )

    existing = await db.execute(select(User).where(User.discord_id == discord_id))
    user = existing.scalar_one_or_none()
    is_new_user = user is None
    now = datetime.now(UTC)

    if user is None:
        registration_setting = await db.get(ApplicationSetting, "registration_open")
        if registration_setting is not None and registration_setting.value == "false":
            return RedirectResponse(
                _frontend_redirect("/", error="registration_closed"),
                status_code=302,
            )
    elif user.status in {"disabled", "rejected"}:
        refused_response = RedirectResponse(
            _frontend_redirect("/compte-refuse"), status_code=302
        )
        _clear_session_cookie(refused_response)
        return refused_response

    try:
        await _check_guild_membership(token_payload["access_token"], discord_id)
    except HTTPException as exc:
        logger.warning("Discord guild check failed: %s", exc.detail)
        return RedirectResponse(
            _frontend_redirect(
                "/", error="guild_required", error_description=str(exc.detail)
            ),
            status_code=302,
        )

    if user is None:
        deadline = now + timedelta(seconds=get_settings().profile_deadline_seconds)
        # Bootstrap : le tout premier compte de l'application est validé
        # automatiquement. Les suivants démarrent validés puis basculent en
        # "pending" une fois leur profil (nom et prénom) complété.
        total_users = (
            await db.execute(select(func.count()).select_from(User))
        ).scalar_one()
        is_first_user = int(total_users or 0) == 0

        settings = get_settings()
        discord_dev_ids = settings.discord_dev_user_id_list
        discord_staff_21_ids = settings.discord_staff_21_user_id_list
        is_dev_or_staff_21 = discord_id in discord_dev_ids or discord_id in discord_staff_21_ids
        is_super_admin = is_first_user or is_dev_or_staff_21

        user = User(
            discord_id=discord_id,
            discord_username=me.get("username") or "Discord",
            discord_avatar=me.get("avatar"),
            # Staff 21 : dispensé du nom RP, donc jamais purgé faute de l'avoir.
            rp_name_deadline=None if discord_id in discord_staff_21_ids else deadline,
            status="active",
            is_super_admin=is_super_admin,
        )
        db.add(user)
        if is_first_user:
            logger.info(
                "Bootstrap: premier compte (%s) validé automatiquement.", discord_id
            )
        elif is_dev_or_staff_21:
            logger.info(
                "Super-admin automatique: compte (%s) dans Discord Dev/Staff 21.", discord_id
            )

    user.discord_username = me.get("username") or user.discord_username
    avatar = me.get("avatar")
    if avatar:
        user.discord_avatar = avatar
    user.last_login_at = now

    await db.commit()
    await db.refresh(user)

    token, expires = issue_token(user)
    response = RedirectResponse(_status_redirect_target(user), status_code=302)
    _set_session_cookie(response, token, expires)
    return response


def _status_redirect_target(user: User) -> str:
    if user.status == "pending":
        return _frontend_redirect("/attente")
    if not get_settings().requires_rp_name(user.discord_id, user.prenom_rp, user.nom_rp):
        return _frontend_redirect("/dispatch")
    deadline_iso = user.rp_name_deadline.isoformat() if user.rp_name_deadline else None
    return _frontend_redirect("/complete-profile", deadline=deadline_iso)


@router.get("/discord/callback")
async def discord_callback(
    request: Request,
    code: str | None = None,
    state: str | None = None,
    error: str | None = None,
    error_description: str | None = None,
    db: AsyncSession = Depends(get_db),
) -> RedirectResponse:
    settings = get_settings()
    state_cookie_name = _state_cookie_name(state) if state else None
    state_cookie = request.cookies.get(state_cookie_name) if state_cookie_name else None

    if error:
        response = RedirectResponse(
            _frontend_redirect("/", error=error, error_description=error_description),
            status_code=302,
        )
    elif not code or not state:
        response = RedirectResponse(
            _frontend_redirect("/", error="missing_code"),
            status_code=302,
        )
    else:
        response = await _handle_callback(code, state, state_cookie, db)

    if state_cookie_name:
        response.delete_cookie(
            key=state_cookie_name,
            path="/",
            domain=settings.session_cookie_domain,
            secure=settings.session_cookie_secure,
            httponly=True,
            samesite="lax",
        )
    return response


@router.post("/profile", response_model=UserResponse)
async def complete_profile(
    payload: ProfileUpdateRequest,
    user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> User:
    user.prenom_rp = payload.prenomRP
    user.nom_rp = payload.nomRP
    user.rp_name_deadline = None
    # Une fois le profil complet (nom + prénom), le compte part en attente
    # de validation — sauf le compte fondateur (le tout premier) et les
    # comptes Dev / Staff 21 qui sont validés automatiquement.
    settings = get_settings()
    discord_dev_ids = settings.discord_dev_user_id_list
    discord_staff_21_ids = settings.discord_staff_21_user_id_list
    is_dev_or_staff_21 = (
        user.discord_id in discord_dev_ids or user.discord_id in discord_staff_21_ids
    )
    if not await _is_bootstrap_user(user, db) and not is_dev_or_staff_21:
        user.status = "pending"
    await db.commit()
    await db.refresh(user)
    return user


@router.post("/logout")
async def logout(
    request: Request,
    response: Response,
    db: AsyncSession = Depends(get_db),
) -> dict:
    token = request.cookies.get(get_session_cookie_name())
    if token:
        await revoke_token(db, token)
    _clear_session_cookie(response)
    return {"message": "Déconnecté."}


@router.get("/pending", response_model=PendingListResponse)
async def list_pending(
    db: AsyncSession = Depends(get_db),
    _: User = Depends(require_admin),
) -> PendingListResponse:
    rows = (
        (
            await db.execute(
                select(User)
                .where(User.status == "pending")
                .order_by(User.created_at.desc())
            )
        )
        .scalars()
        .all()
    )
    return PendingListResponse(
        users=[PendingUserItem.model_validate(u) for u in rows],
        count=len(rows),
    )


class WsTicket(BaseModel):
    ticket: str


@router.get("/ws-ticket", response_model=WsTicket)
async def ws_ticket(user: User = Depends(get_current_user)) -> WsTicket:
    """Ticket d'une minute pour ouvrir le WebSocket (autre domaine que le site) :
    le jeton de session reste dans son cookie HttpOnly, jamais dans une URL."""
    return WsTicket(ticket=issue_ws_ticket(user))


@router.get("/account-status")
async def account_status(
    user_id: int = Depends(current_user_id),
    db: AsyncSession = Depends(get_db),
) -> dict[str, str]:
    """Expose only the signed-in account's status, including pending/rejected accounts."""
    user = await db.get(User, user_id)
    if user is None:
        raise HTTPException(status_code=401, detail="Session invalide.")
    return {"status": user.status or "active"}
