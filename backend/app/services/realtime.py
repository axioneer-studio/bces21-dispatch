"""Temps réel : connexions WebSocket, diffusion et état du Dispatch en cache.

Sans Redis (dev, ou `REDIS_URL` vide), tout reste en mémoire dans ce
processus, comme avant. Avec Redis :
- chaque message diffusé passe par un canal Redis, que tous les processus du
  backend écoutent pour le transmettre à leurs propres écrans ;
- l'état du Dispatch (snapshot) est gardé en cache : un écran qui se connecte
  ou se recharge le lit dans Redis au lieu de refaire toutes les requêtes.

Les écritures vont toujours directement en base : Redis ne garde que des
copies, qu'on peut perdre sans perdre de données. S'il ne répond plus, on
repasse en mémoire le temps qu'il revienne.
"""

from __future__ import annotations

import asyncio
import contextlib
import json
import logging
from collections.abc import Coroutine
from typing import Any

from app.config import get_settings

logger = logging.getLogger("bces.realtime")

CHANNEL = "bces:realtime"
SNAPSHOT_KEY = "bces:dispatch:snapshot"
VERSION_KEY = "bces:dispatch:version"
# Le cache se recalcule de toute façon à chaque changement ; l'expiration
# borne seulement la durée de vie d'une copie oubliée.
SNAPSHOT_TTL_SECONDS = 300
# Un écran qui ne lit plus ses messages est déconnecté au bout de ce délai,
# au lieu de retarder les autres. Il se reconnecte et reçoit l'état complet.
SEND_TIMEOUT_SECONDS = 5.0

_redis: Any = None
_listener: asyncio.Task | None = None
_background: set[asyncio.Task] = set()
# Cache local (sans Redis) : (version, snapshot).
_local_version = 0
_local_snapshot: tuple[int, dict[str, Any]] | None = None


def run_in_background(coro: Coroutine[Any, Any, Any]) -> asyncio.Task:
    """Lance une tâche sans l'attendre, en gardant une référence jusqu'à sa fin."""
    task = asyncio.create_task(coro)
    _background.add(task)
    task.add_done_callback(_background.discard)
    return task


def _dumps(message: dict[str, Any]) -> str:
    # Même format que `WebSocket.send_json`, préparé une seule fois pour tous.
    return json.dumps(message, separators=(",", ":"), ensure_ascii=False)


class ConnectionManager:
    def __init__(self) -> None:
        self.active: set = set()
        self._lock = asyncio.Lock()
        self._send_locks: dict[Any, asyncio.Lock] = {}
        self._user_ids: dict[Any, int] = {}

    async def connect(self, ws, user_id: int | None = None) -> None:
        await ws.accept()
        async with self._lock:
            self.active.add(ws)
            self._send_locks[ws] = asyncio.Lock()
            if user_id is not None:
                self._user_ids[ws] = user_id

    async def disconnect(self, ws) -> None:
        async with self._lock:
            self.active.discard(ws)
            self._send_locks.pop(ws, None)
            self._user_ids.pop(ws, None)

    async def _send_text(self, ws, text: str) -> None:
        send_lock = self._send_locks.get(ws)
        if send_lock is None:
            return
        try:
            async with send_lock:
                await asyncio.wait_for(ws.send_text(text), SEND_TIMEOUT_SECONDS)
        except Exception:
            await self.disconnect(ws)
            with contextlib.suppress(Exception):
                await ws.close(code=1011, reason="Envoi WebSocket impossible")
            raise

    async def send(self, ws, message: dict[str, Any]) -> None:
        """Un message pour un seul écran (état initial, pong)."""
        await self._send_text(ws, _dumps(message))

    async def deliver_local(self, message: dict[str, Any]) -> None:
        """Envoie à tous les écrans de ce processus, en parallèle."""
        async with self._lock:
            clients = list(self.active)
        if not clients:
            return
        text = _dumps(message)
        await asyncio.gather(
            *(self._send_text(ws, text) for ws in clients), return_exceptions=True
        )

    async def broadcast(self, message: dict[str, Any]) -> None:
        """Envoie à tous les écrans, de tous les processus du backend."""
        if await _publish({"kind": "broadcast", "message": message}):
            return
        await self.deliver_local(message)

    async def revoke_local(self, user_id: int) -> None:
        async with self._lock:
            clients = [ws for ws, uid in self._user_ids.items() if uid == user_id]
        for ws in clients:
            try:
                await self.send(ws, {"type": "account_revoked"})
                await ws.close(code=4403, reason="Compte désactivé ou supprimé")
            except Exception:
                await self.disconnect(ws)

    async def revoke_user(self, user_id: int) -> None:
        """Déconnecte un compte partout (ses écrans peuvent être sur un autre processus)."""
        if await _publish({"kind": "revoke", "user_id": user_id}):
            return
        await self.revoke_local(user_id)


manager = ConnectionManager()


# --- Redis -----------------------------------------------------------------


async def _publish(envelope: dict[str, Any]) -> bool:
    """Publie sur Redis ; faux si Redis est absent ou injoignable."""
    if _redis is None:
        return False
    try:
        await _redis.publish(CHANNEL, _dumps(envelope))
        return True
    except Exception as exc:  # pylint: disable=broad-except
        logger.warning("Publication Redis impossible, envoi direct : %s", exc)
        return False


async def _handle_envelope(raw: str) -> None:
    try:
        envelope = json.loads(raw)
    except ValueError:
        return
    kind = envelope.get("kind")
    if kind == "broadcast" and isinstance(envelope.get("message"), dict):
        await manager.deliver_local(envelope["message"])
    elif kind == "revoke" and isinstance(envelope.get("user_id"), int):
        await manager.revoke_local(envelope["user_id"])


async def _listen() -> None:
    """Relaie le canal Redis vers les écrans de ce processus, et se reconnecte."""
    delay = 1.0
    while True:
        pubsub = _redis.pubsub()
        try:
            await pubsub.subscribe(CHANNEL)
            delay = 1.0
            async for item in pubsub.listen():
                if item.get("type") == "message":
                    # Chaque message dans sa tâche : un envoi lent ne bloque
                    # pas la lecture du canal.
                    run_in_background(_handle_envelope(item["data"]))
        except asyncio.CancelledError:
            raise
        except Exception as exc:  # pylint: disable=broad-except
            logger.warning("Écoute Redis interrompue (%s), reprise dans %.0fs.", exc, delay)
        finally:
            with contextlib.suppress(Exception):
                await pubsub.aclose()
        await asyncio.sleep(delay)
        delay = min(delay * 2, 30.0)


async def start() -> None:
    """Au démarrage : se branche sur Redis si `REDIS_URL` est renseignée."""
    global _redis, _listener
    url = get_settings().redis_url.strip()
    if not url:
        logger.info("Temps réel en mémoire (REDIS_URL vide).")
        return
    try:
        from redis import asyncio as aioredis  # import tardif : optionnel en dev

        client = aioredis.from_url(url, decode_responses=True, health_check_interval=30)
        await client.ping()
    except Exception as exc:  # pylint: disable=broad-except
        logger.warning("Redis injoignable (%s) : temps réel en mémoire.", exc)
        return
    _redis = client
    _listener = asyncio.create_task(_listen(), name="realtime-redis")
    logger.info("Temps réel branché sur Redis.")


async def stop() -> None:
    global _redis, _listener
    if _listener is not None:
        _listener.cancel()
        with contextlib.suppress(asyncio.CancelledError, Exception):
            await _listener
        _listener = None
    if _redis is not None:
        with contextlib.suppress(Exception):
            await _redis.aclose()
        _redis = None


async def notify_data_changed(path: str = "*") -> None:
    """Changement fait hors requête HTTP (tâche de fond) : les pages ouvertes
    se mettent à jour, comme après une requête (cf. main.py). `path` : l'API
    concernée ; « * » : on ne sait pas précisément quoi, tout recharge."""
    await invalidate_snapshot()
    try:
        await manager.broadcast({"type": "data_changed", "path": path})
    except Exception as exc:  # pylint: disable=broad-except
        logger.warning("Broadcast data_changed échoué : %s", exc)


def using_redis() -> bool:
    return _redis is not None


# --- État du Dispatch en cache ---------------------------------------------


async def invalidate_snapshot() -> None:
    """Une donnée a changé : la copie en cache n'est plus valable."""
    global _local_version, _local_snapshot
    _local_version += 1
    _local_snapshot = None
    if _redis is None:
        return
    try:
        async with _redis.pipeline(transaction=True) as pipe:
            pipe.incr(VERSION_KEY)
            pipe.delete(SNAPSHOT_KEY)
            await pipe.execute()
    except Exception as exc:  # pylint: disable=broad-except
        logger.warning("Invalidation du cache Redis impossible : %s", exc)


async def snapshot_version() -> int:
    """Version à noter AVANT de reconstruire l'état (cf. `store_snapshot`)."""
    if _redis is not None:
        try:
            return int(await _redis.get(VERSION_KEY) or 0)
        except Exception:  # pylint: disable=broad-except
            pass
    return _local_version


async def cached_snapshot() -> dict[str, Any] | None:
    """L'état en cache, s'il correspond à la dernière version."""
    if _redis is not None:
        try:
            version, raw = await _redis.mget(VERSION_KEY, SNAPSHOT_KEY)
            if raw:
                stored = json.loads(raw)
                if stored.get("v") == int(version or 0):
                    return stored["data"]
        except Exception as exc:  # pylint: disable=broad-except
            logger.warning("Lecture du cache Redis impossible : %s", exc)
        return None
    if _local_snapshot is not None and _local_snapshot[0] == _local_version:
        return _local_snapshot[1]
    return None


async def store_snapshot(version: int, snapshot: dict[str, Any]) -> None:
    """Garde l'état construit à `version`, sauf si un changement est arrivé
    pendant sa construction (il serait déjà périmé)."""
    global _local_snapshot
    if _redis is not None:
        try:
            if int(await _redis.get(VERSION_KEY) or 0) == version:
                await _redis.set(
                    SNAPSHOT_KEY,
                    _dumps({"v": version, "data": snapshot}),
                    ex=SNAPSHOT_TTL_SECONDS,
                )
        except Exception as exc:  # pylint: disable=broad-except
            logger.warning("Écriture du cache Redis impossible : %s", exc)
        return
    if version == _local_version:
        _local_snapshot = (version, snapshot)
