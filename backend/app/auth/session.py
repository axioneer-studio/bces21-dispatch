import hashlib
from datetime import UTC, datetime, timedelta

import jwt
from fastapi import Depends, HTTPException, Security, status
from fastapi.security import APIKeyCookie
from sqlalchemy.exc import IntegrityError
from sqlalchemy.ext.asyncio import AsyncSession

from app.config import get_settings
from app.database import get_db
from app.models import RevokedSession


session_cookie_scheme = APIKeyCookie(
    name=get_settings().session_cookie_name,
    scheme_name="BCESSessionCookie",
    description="Cookie de session HttpOnly obtenu après connexion à BCES Dispatch.",
    auto_error=False,
)


def issue_token(user_id: int) -> tuple[str, datetime]:
    settings = get_settings()
    expires = datetime.now(UTC) + timedelta(seconds=settings.session_ttl_seconds)
    payload = {
        "sub": str(user_id),
        "iat": int(datetime.now(UTC).timestamp()),
        "exp": int(expires.timestamp()),
        "type": "session",
    }
    token = jwt.encode(payload, settings.session_secret, algorithm="HS256")
    return token, expires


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


def decode_token(token: str) -> int:
    sub = _decode_payload(token).get("sub")
    if not sub:
        raise HTTPException(
            status_code=status.HTTP_401_UNAUTHORIZED,
            detail="Session invalide.",
        )
    try:
        return int(sub)
    except ValueError as exc:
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


async def current_user_id(
    bces_session: str | None = Security(session_cookie_scheme),
    db: AsyncSession = Depends(get_db),
) -> int:
    if not bces_session:
        raise HTTPException(
            status_code=status.HTTP_401_UNAUTHORIZED,
            detail="Non authentifié.",
        )
    user_id = decode_token(bces_session)
    if await is_token_revoked(db, bces_session):
        raise HTTPException(
            status_code=status.HTTP_401_UNAUTHORIZED,
            detail="Session terminée : reconnectez-vous.",
        )
    return user_id
