"""Suppression d'un compte : rien de ce qui lui était lié ne doit lui survivre.

SQLite n'applique pas les clés étrangères (ON DELETE CASCADE / SET NULL) et
peut redonner l'identifiant d'un compte supprimé au prochain inscrit : sans ce
nettoyage, le nouveau venu hériterait des rôles, de la tuile et de la photo de
l'ancien compte.
"""

from collections.abc import Collection

from sqlalchemy import delete, select, update
from sqlalchemy.ext.asyncio import AsyncSession

from app.models import (
    DispatchRadio,
    Document,
    DocumentFolder,
    Employee,
    UserAvatar,
    user_roles,
)


async def detach_accounts(db: AsyncSession, user_ids: Collection[int]) -> tuple[list[str], bool]:
    """Retire tout ce qui pointe vers ces comptes, avant leur suppression (même
    transaction). Renvoie les images à effacer du stockage une fois la
    transaction validée, et si une tuile a perdu son compte."""
    ids = list(user_ids)
    if not ids:
        return [], False
    await db.execute(delete(user_roles).where(user_roles.c.user_id.in_(ids)))
    unlinked = await db.execute(
        update(Employee)
        .where(Employee.account_user_id.in_(ids))
        .values(account_user_id=None)
    )
    await db.execute(
        update(DispatchRadio).where(DispatchRadio.doctor_id.in_(ids)).values(doctor_id=None)
    )
    await db.execute(
        update(DocumentFolder)
        .where(DocumentFolder.created_by_user_id.in_(ids))
        .values(created_by_user_id=None)
    )
    await db.execute(
        update(Document)
        .where(Document.created_by_user_id.in_(ids))
        .values(created_by_user_id=None)
    )
    await db.execute(
        update(Document)
        .where(Document.updated_by_user_id.in_(ids))
        .values(updated_by_user_id=None)
    )
    avatar_keys = list(
        (
            await db.execute(
                select(UserAvatar.object_key).where(UserAvatar.user_id.in_(ids))
            )
        ).scalars()
    )
    await db.execute(delete(UserAvatar).where(UserAvatar.user_id.in_(ids)))
    return avatar_keys, bool(getattr(unlinked, "rowcount", 0))
