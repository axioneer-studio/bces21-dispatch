import hashlib
import secrets
from datetime import UTC, datetime, timedelta

import jwt
from fastapi import Depends, HTTPException, Security, status
from fastapi.security import APIKeyCookie
from sqlalchemy.exc import IntegrityError
from sqlalchemy.ext.asyncio import AsyncSession

from app.config import get_settings
from app.database import get_db
from app.models import RevokedSession, User

# Ticket du WebSocket : passé dans l'URL de connexion, il ne vit que le temps
# de l'ouvrir (le jeton de session, lui, ne quitte jamais le cookie HttpOnly).
WS_TICKET_TTL_SECONDS = 60


session_cookie_scheme = APIKeyCookie(
    name=get_settings().session_cookie_name,
    scheme_name="BCESSessionCookie",
    description="Cookie de session HttpOnly obtenu après connexion à BCES Dispatch.",
    auto_error=False,
)


def _encode(user: User, token_type: str, ttl_seconds: int) -> tuple[str, datetime]:
    settings = get_settings()
    now = datetime.now(UTC)
    expires = now + timedelta(seconds=ttl_seconds)
    payload = {
        "sub": str(user.id),
        # Compte Discord du titulaire : si l'identifiant interne est un jour
        # réattribué (compte supprimé, SQLite réutilise l'id), le jeton de
        # l'ancien compte ne donne pas accès au nouveau.
        "did": user.discord_id,
        "iat": int(now.timestamp()),
        "exp": int(expires.timestamp()),
        "type": token_type,
    }
    token = jwt.encode(payload, settings.session_secret, algorithm="HS256")
    return token, expires


def issue_token(user: User) -> tuple[str, datetime]:
    return _encode(user, "session", get_settings().session_ttl_seconds)


def issue_ws_ticket(user: User) -> str:
    return _encode(user, "ws", WS_TICKET_TTL_SECONDS)[0]


def _decode_payload(token: str) -> dict:
    settings = get_settings()
    try:
        return jwt.decode(
            token,
            settings.session_secret,
            algorithms=["HS256"],
        )
    except jwt.ExpiredSignatureError as exc:
        raise HTTPException(
            status_code=status.HTTP_401_UNAUTHORIZED,
            detail="Session expirée.",
        ) from exc
    except jwt.InvalidTokenError as exc:
        raise HTTPException(
            status_code=status.HTTP_401_UNAUTHORIZED,
            detail="Session invalide.",
        ) from exc


def _token_digest(token: str) -> str:
    return hashlib.sha256(token.encode()).hexdigest()


async def is_token_revoked(db: AsyncSession, token: str) -> bool:
    return await db.get(RevokedSession, _token_digest(token)) is not None


async def revoke_token(db: AsyncSession, token: str) -> None:
    """Déconnexion : le jeton est refusé jusqu'à son expiration, même s'il a été
    copié ailleurs que dans le cookie. Un jeton déjà expiré ou invalide est
    ignoré : il ne passe plus de toute façon."""
    try:
        expires = datetime.fromtimestamp(int(_decode_payload(token)["exp"]), UTC)
    except (HTTPException, KeyError, TypeError, ValueError):
        return
    digest = _token_digest(token)
    if await db.get(RevokedSession, digest) is not None:
        return
    db.add(RevokedSession(token_hash=digest, expires_at=expires))
    try:
        await db.commit()
    except IntegrityError:
        # Deux déconnexions simultanées du même jeton : il est déjà révoqué.
        await db.rollback()


def get_session_cookie_name() -> str:
    return get_settings().session_cookie_name


def _invalid_session() -> HTTPException:
    return HTTPException(
        status_code=status.HTTP_401_UNAUTHORIZED,
        detail="Session invalide : reconnectez-vous.",
    )


async def authenticate_token(
    db: AsyncSession, token: str, token_type: str = "session"
) -> User:
    """Compte du jeton, seulement s'il est bien celui pour lequel le jeton a été
    émis (même compte Discord) et que le jeton n'a pas été révoqué."""
    payload = _decode_payload(token)
    if payload.get("type") != token_type:
        raise _invalid_session()
    try:
        user_id = int(payload.get("sub") or "")
    except ValueError as exc:
        raise _invalid_session() from exc
    if token_type == "session" and await is_token_revoked(db, token):
        raise HTTPException(
            status_code=status.HTTP_401_UNAUTHORIZED,
            detail="Session terminée : reconnectez-vous.",
        )
    user = await db.get(User, user_id)
    if user is None:
        raise _invalid_session()
    discord_id = payload.get("did")
    if discord_id:
        if not secrets.compare_digest(str(user.discord_id), str(discord_id)):
            raise _invalid_session()
    elif not _issued_after_creation(payload, user):
        # Jeton d'avant la liaison au compte Discord, plus ancien que le compte :
        # il appartenait à un compte supprimé dont l'identifiant a été réattribué.
        raise _invalid_session()
    return user


def _issued_after_creation(payload: dict, user: User) -> bool:
    created_at = user.created_at
    if created_at is None:
        return False
    if created_at.tzinfo is None:  # SQLite : UTC sans fuseau.
        created_at = created_at.replace(tzinfo=UTC)
    try:
        issued_at = int(payload["iat"])
    except (KeyError, TypeError, ValueError):
        return False
    # iat est arrondi à la seconde : le jeton du tout premier login peut dater
    # de la même seconde que le compte.
    return issued_at + 1 >= int(created_at.timestamp())


async def current_user_id(
    bces_session: str | None = Security(session_cookie_scheme),
    db: AsyncSession = Depends(get_db),
) -> int:
    if not bces_session:
        raise HTTPException(
            status_code=status.HTTP_401_UNAUTHORIZED,
            detail="Non authentifié.",
        )
    return (await authenticate_token(db, bces_session)).id
