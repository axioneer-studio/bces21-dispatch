"""Ce qu'un compte qui a « Gérer l'hôpital » ne peut pas changer dans Administration.

Un compte qui tient « Gérer l'hôpital » d'un de ses rôles, hors super-admin :
- ne peut ni ajouter ni retirer « Gérer l'hôpital » ou la page Direction à un
  rôle, ni supprimer un rôle qui les donne ;
- ne peut ni donner ni retirer à un compte un rôle qui donne la page Direction ;
- ne peut pas changer ses propres rôles.

La Direction n'a « Gérer l'hôpital » que par son grade, pas par un rôle : elle
n'est pas concernée.
"""

from app.models import User
from app.services.app_permissions import APP_PERMISSION_CATALOG, user_role_permissions

MANAGE_PERMISSION = "hospital.manage"
LOCKED_PERMISSIONS = frozenset({MANAGE_PERMISSION})
LOCKED_PAGES = {"direction": "la page Direction"}


def is_restricted(user: User) -> bool:
    return not user.has_super_admin_rights and MANAGE_PERMISSION in user_role_permissions(
        user
    )


def locked_permissions(user: User) -> set[str]:
    return set(LOCKED_PERMISSIONS) if is_restricted(user) else set()


def locked_pages(user: User) -> set[str]:
    return set(LOCKED_PAGES) if is_restricted(user) else set()


def locked_labels(user: User, *, permissions: set[str], pages: set[str]) -> list[str]:
    """Libellés de ce que le compte ne peut pas changer parmi ces permissions et pages."""
    return [
        f"« {APP_PERMISSION_CATALOG[key]} »"
        for key in sorted(permissions & locked_permissions(user))
    ] + [LOCKED_PAGES[key] for key in sorted(pages & locked_pages(user))]


def role_locks(user: User) -> dict:
    """Verrous du compte pour la page Administration (`GET /api/admin/role-locks`)."""
    return {
        "user_id": user.id,
        "permissions": sorted(locked_permissions(user)),
        "pages": sorted(locked_pages(user)),
        "own_roles": is_restricted(user),
    }
