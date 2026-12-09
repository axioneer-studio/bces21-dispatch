"""Ordre des cartes d'intervention sur le Dispatch, réglé dans Administration.

Chaque carte est rangée selon le type de son statut : « status » regroupe les
Inter (sans statut, statut ou lieu), puis les consultations, rendez-vous et
formations."""

import json

from sqlalchemy.ext.asyncio import AsyncSession

from app.models import ApplicationSetting

CARD_ORDER_KEY = "intervention_card_order"
CARD_CATEGORIES: tuple[str, ...] = ("status", "consultation", "appointment", "training")


def _complete(order: list[str]) -> list[str]:
    """Garde les catégories connues, sans doublon, et ajoute les manquantes à la fin."""
    seen = [item for i, item in enumerate(order) if item in CARD_CATEGORIES and item not in order[:i]]
    return seen + [item for item in CARD_CATEGORIES if item not in seen]


async def read_card_order(db: AsyncSession) -> list[str]:
    setting = await db.get(ApplicationSetting, CARD_ORDER_KEY)
    if setting is None:
        return list(CARD_CATEGORIES)
    try:
        value = json.loads(setting.value)
    except ValueError:
        return list(CARD_CATEGORIES)
    return _complete([str(item) for item in value] if isinstance(value, list) else [])


async def write_card_order(db: AsyncSession, order: list[str]) -> list[str]:
    order = _complete(order)
    setting = await db.get(ApplicationSetting, CARD_ORDER_KEY)
    if setting is None:
        db.add(ApplicationSetting(key=CARD_ORDER_KEY, value=json.dumps(order)))
    else:
        setting.value = json.dumps(order)
    return order
