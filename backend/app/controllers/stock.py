"""Contrôleur de la page Stock : remplace le tableur « Gestion Stock BCES ».

Trois emplacements (Frigo, Placards, Poches de sang) contiennent des articles
liés à une ou plusieurs entreprises. Une commande se passe à une entreprise, à
partir des quantités à commander de ses articles, et s'enregistre dans
l'historique de l'entreprise (comme `CommandeV3.gs`).
"""

import json
from datetime import date, datetime, timedelta
from zoneinfo import ZoneInfo

from fastapi import HTTPException, status
from sqlalchemy import func, select
from sqlalchemy.ext.asyncio import AsyncSession

from app.config import get_settings
from app.models import (
    BloodBagBatch,
    BloodBagDestruction,
    BloodBagSettings,
    StockCompany,
    StockItem,
    StockLocation,
    StockOrder,
    StockPriceGroup,
    User,
    utcnow,
)
from app.schemas import MessageResponse
from app.schemas.stock import (
    BloodBagBatchOut,
    BloodBagBatchRequest,
    BloodDestroyerRequest,
    BloodDonationRequest,
    BloodDestructionCreate,
    BloodDestructionOut,
    BloodSettingsOut,
    BloodWindowRequest,
    StockCompanyOut,
    StockCompanyRequest,
    StockCurrentRequest,
    StockItemOut,
    StockItemRequest,
    StockLocationOut,
    StockLocationRequest,
    StockOrderCreate,
    StockOrderLine,
    StockOrderOut,
    StockOrderStatusRequest,
    StockPageOut,
    StockPriceGroupOut,
    StockPriceGroupRequest,
    StockReorderRequest,
    StockStaleOut,
    StockSortRequest,
)
from app.services.hospital_access import linked_employee
from app.services.training_rights import STOCK_PERMISSION, user_has_training_permission

# Capacités par défaut, reprises du tableur (Frigo 2 250 kg, Placard 4 000 kg).
DEFAULT_LOCATIONS = {"frigo": 2250.0, "placard": 4000.0, "sang": 0.0}
ORDER_HISTORY_LIMIT = 200
# Liste des poches de sang : 30 jours à partir de la date de recalage.
BLOOD_WINDOW_DAYS = 30
# Prix d'une poche périmée confiée à l'entreprise de destruction (DestructionPoche.gs).
DEFAULT_PRICE_PER_BAG = 100.0
# Seuil de dons au LSES par défaut (tableur : au-delà de 140 poches utilisables).
DEFAULT_DONATION_THRESHOLD = 140


def today() -> date:
    """Date du jour dans le fuseau de l'application (péremption des poches)."""
    return datetime.now(ZoneInfo(get_settings().app_timezone)).date()


def _sort_key(name: str) -> str:
    # Ordre ASCII strict (point de code) : chiffres, puis majuscules, puis
    # minuscules ; les lettres accentuées viennent après le « z ».
    return name


def _item_out(item: StockItem) -> StockItemOut:
    return StockItemOut(
        id=item.id,
        location=item.location,  # type: ignore[arg-type]
        position=item.position,
        name=item.name,
        emoji=item.emoji or "",
        image_url=item.image_url,
        unit_price=item.unit_price,
        unit_weight=item.unit_weight,
        base_stock=item.base_stock,
        current_stock=item.current_stock,
        out_of_stock=item.out_of_stock,
        is_blood=item.is_blood,
        price_group_id=item.price_group_id,
        bulk_price=item.bulk_price,
        day_price=item.day_price,
        day_price_days=_parse_days(item.day_price_days),
        company_ids=[company.id for company in item.companies],
        updated_at=item.updated_at,
    )


def _parse_days(value: str) -> list[int]:
    return [int(part) for part in (value or "").split(",") if part.strip().isdigit()]


def _order_out(order: StockOrder) -> StockOrderOut:
    try:
        raw_lines = json.loads(order.lines or "[]")
    except (TypeError, ValueError):
        raw_lines = []
    return StockOrderOut(
        id=order.id,
        company_id=order.company_id,
        company_name=order.company_name,
        ordered_by=order.ordered_by,
        status=order.status,  # type: ignore[arg-type]
        lines=[StockOrderLine.model_validate(line) for line in raw_lines],
        total_price=order.total_price,
        total_weight=order.total_weight,
        created_at=order.created_at,
    )


async def _user_name(db: AsyncSession, user: User) -> str:
    employee = await linked_employee(db, user)
    if employee:
        name = f"{employee.first_name} {employee.last_name}".strip()
        if name:
            return name
    rp_name = f"{user.prenom_rp or ''} {user.nom_rp or ''}".strip()
    return rp_name or user.discord_username


async def ensure_locations(db: AsyncSession) -> list[StockLocation]:
    locations = {
        location.key: location
        for location in (await db.scalars(select(StockLocation))).all()
    }
    created = False
    for key, capacity in DEFAULT_LOCATIONS.items():
        if key not in locations:
            locations[key] = StockLocation(key=key, capacity_kg=capacity)
            db.add(locations[key])
            created = True
    if created:
        await db.commit()
    return [locations[key] for key in DEFAULT_LOCATIONS]


BLOOD_ITEM_NAME = "Perfusion sanguine"
# Ancien nom de l'article, renommé au prochain chargement de la page.
BLOOD_ITEM_OLD_NAMES = ("poche de sang",)
BLOOD_DESTRUCTION_LINE = "Destruction poches de sang périmées"
BLOOD_ITEM_IMAGE = "https://s3.21jumpclick.fr/21depot/fivem/items/perfusion.png"
BLOOD_ITEM_EMOJI = "🩸"


async def ensure_blood_item(db: AsyncSession) -> StockItem:
    """L'article « Perfusion sanguine » existe toujours, dans les Placards, et son
    stock actuel est le total des lots de poches (périmées comprises : elles
    restent dans le placard jusqu'à leur destruction). Son prix unitaire est
    le prix par poche de l'entreprise de destruction (onglet Poches de sang)."""
    item = await db.scalar(select(StockItem).where(StockItem.is_blood.is_(True)))
    if item is None:
        item = await db.scalar(
            select(StockItem).where(
                func.lower(StockItem.name).in_((BLOOD_ITEM_NAME.lower(), *BLOOD_ITEM_OLD_NAMES))
            )
        )
        if item is None:
            item = StockItem(
                name=BLOOD_ITEM_NAME,
                image_url=BLOOD_ITEM_IMAGE,
                unit_price=100,
                unit_weight=0.5,
            )
            bces = await db.scalar(
                select(StockCompany).where(func.lower(StockCompany.name) == "bces")
            )
            item.companies = [bces] if bces else []
            db.add(item)
        item.is_blood = True
    if item.name.strip().lower() in BLOOD_ITEM_OLD_NAMES:
        item.name = BLOOD_ITEM_NAME
    if not item.emoji:
        item.emoji = BLOOD_ITEM_EMOJI
    item.location = "placard"
    item.position = -1
    total = await db.scalar(select(func.coalesce(func.sum(BloodBagBatch.quantity), 0)))
    item.current_stock = int(total or 0)
    item.unit_price = (await _blood_settings(db)).price_per_bag
    return item


async def _touch_location(db: AsyncSession, user: User, key: str) -> None:
    await ensure_locations(db)
    location = await db.get(StockLocation, key)
    if location:
        location.updated_at = utcnow()
        location.updated_by = await _user_name(db, user)
    if key == "sang":
        await db.flush()
        await ensure_blood_item(db)


async def can_manage(db: AsyncSession, user: User) -> bool:
    return await user_has_training_permission(db, user, STOCK_PERMISSION)


async def get_page(user: User, db: AsyncSession) -> StockPageOut:
    locations = await ensure_locations(db)
    await ensure_blood_item(db)
    if db.dirty or db.new:
        await db.commit()
    items = (
        await db.scalars(
            select(StockItem).order_by(StockItem.location, StockItem.position, StockItem.name)
        )
    ).all()
    companies = (
        await db.scalars(select(StockCompany).order_by(StockCompany.name))
    ).all()
    price_groups = (
        await db.scalars(select(StockPriceGroup).order_by(StockPriceGroup.name))
    ).all()
    batches = (
        await db.scalars(select(BloodBagBatch).order_by(BloodBagBatch.expires_on))
    ).all()
    blood_settings = await _blood_settings(db)
    destructions = (
        await db.scalars(
            select(BloodBagDestruction)
            .order_by(BloodBagDestruction.created_at.desc())
            .limit(ORDER_HISTORY_LIMIT)
        )
    ).all()
    orders = (
        await db.scalars(
            select(StockOrder)
            .order_by(StockOrder.created_at.desc())
            .limit(ORDER_HISTORY_LIMIT)
        )
    ).all()
    return StockPageOut(
        items=[_item_out(item) for item in items],
        price_groups=[StockPriceGroupOut.model_validate(group) for group in price_groups],
        companies=[StockCompanyOut.model_validate(company) for company in companies],
        locations=[StockLocationOut.model_validate(location) for location in locations],
        blood_batches=[BloodBagBatchOut.model_validate(batch) for batch in batches],
        blood_settings=_blood_settings_out(blood_settings),
        blood_destructions=[
            BloodDestructionOut.model_validate(entry) for entry in destructions
        ],
        orders=[_order_out(order) for order in orders],
        can_manage=await can_manage(db, user),
    )


# --- Entreprises -------------------------------------------------------------


async def _companies_by_ids(db: AsyncSession, ids: list[int]) -> list[StockCompany]:
    if not ids:
        return []
    companies = (
        await db.scalars(select(StockCompany).where(StockCompany.id.in_(set(ids))))
    ).all()
    if len(companies) != len(set(ids)):
        raise HTTPException(status_code=404, detail="Entreprise introuvable.")
    return list(companies)


async def _check_company_name(
    db: AsyncSession, name: str, exclude_id: int | None = None
) -> None:
    query = select(StockCompany.id).where(func.lower(StockCompany.name) == name.lower())
    if exclude_id is not None:
        query = query.where(StockCompany.id != exclude_id)
    if await db.scalar(query):
        raise HTTPException(
            status_code=status.HTTP_409_CONFLICT,
            detail="Une entreprise porte déjà ce nom.",
        )


async def create_company(payload: StockCompanyRequest, db: AsyncSession) -> StockCompanyOut:
    name = payload.name.strip()
    await _check_company_name(db, name)
    company = StockCompany(
        name=name, logo_url=payload.logo_url.strip(), orderable=payload.orderable
    )
    db.add(company)
    await db.commit()
    await db.refresh(company)
    return StockCompanyOut.model_validate(company)


async def update_company(
    company_id: int, payload: StockCompanyRequest, db: AsyncSession
) -> StockCompanyOut:
    company = await db.get(StockCompany, company_id)
    if not company:
        raise HTTPException(status_code=404, detail="Entreprise introuvable.")
    name = payload.name.strip()
    await _check_company_name(db, name, company_id)
    company.name = name
    company.logo_url = payload.logo_url.strip()
    company.orderable = payload.orderable
    await db.commit()
    await db.refresh(company)
    return StockCompanyOut.model_validate(company)


async def delete_company(company_id: int, db: AsyncSession) -> MessageResponse:
    company = await db.get(StockCompany, company_id)
    if not company:
        raise HTTPException(status_code=404, detail="Entreprise introuvable.")
    await db.delete(company)
    await db.commit()
    return MessageResponse(message="Entreprise supprimée.")


# --- Articles ----------------------------------------------------------------


async def _check_price_group(db: AsyncSession, group_id: int | None) -> None:
    if group_id is not None and await db.get(StockPriceGroup, group_id) is None:
        raise HTTPException(status_code=404, detail="Groupe de prix de gros introuvable.")


# --- Groupes de prix de gros -------------------------------------------------


async def _check_group_name(
    db: AsyncSession, name: str, exclude_id: int | None = None
) -> None:
    query = select(StockPriceGroup).where(func.lower(StockPriceGroup.name) == name.lower())
    if exclude_id is not None:
        query = query.where(StockPriceGroup.id != exclude_id)
    if await db.scalar(query):
        raise HTTPException(
            status_code=status.HTTP_409_CONFLICT,
            detail="Un groupe de prix de gros porte déjà ce nom.",
        )


async def create_price_group(
    payload: StockPriceGroupRequest, db: AsyncSession
) -> StockPriceGroupOut:
    name = payload.name.strip()
    await _check_group_name(db, name)
    group = StockPriceGroup(name=name, threshold=payload.threshold)
    db.add(group)
    await db.commit()
    await db.refresh(group)
    return StockPriceGroupOut.model_validate(group)


async def update_price_group(
    group_id: int, payload: StockPriceGroupRequest, db: AsyncSession
) -> StockPriceGroupOut:
    group = await db.get(StockPriceGroup, group_id)
    if not group:
        raise HTTPException(status_code=404, detail="Groupe de prix de gros introuvable.")
    name = payload.name.strip()
    await _check_group_name(db, name, group_id)
    group.name = name
    group.threshold = payload.threshold
    await db.commit()
    await db.refresh(group)
    return StockPriceGroupOut.model_validate(group)


async def delete_price_group(group_id: int, db: AsyncSession) -> MessageResponse:
    group = await db.get(StockPriceGroup, group_id)
    if not group:
        raise HTTPException(status_code=404, detail="Groupe de prix de gros introuvable.")
    for item in (
        await db.scalars(select(StockItem).where(StockItem.price_group_id == group_id))
    ).all():
        item.price_group_id = None
    await db.delete(group)
    await db.commit()
    return MessageResponse(message="Groupe de prix de gros supprimé.")


# --- Emplacements à mettre à jour -------------------------------------------

STALE_AFTER = timedelta(hours=24)


async def stale_locations(db: AsyncSession) -> StockStaleOut:
    """Emplacements sans mise à jour depuis plus de 24 h (pastille du menu)."""
    locations = await ensure_locations(db)
    limit = utcnow() - STALE_AFTER
    keys = [
        location.key
        for location in locations
        if location.updated_at is None or _aware(location.updated_at) < limit
    ]
    return StockStaleOut(count=len(keys), keys=keys)


def _aware(value: datetime) -> datetime:
    # SQLite rend des dates sans fuseau : on les considère en UTC.
    return value if value.tzinfo else value.replace(tzinfo=utcnow().tzinfo)


async def _location_items(db: AsyncSession, location: str) -> list[StockItem]:
    return list(
        (
            await db.scalars(
                select(StockItem)
                .where(StockItem.location == location, StockItem.is_blood.is_(False))
                .order_by(StockItem.position, StockItem.name)
            )
        ).all()
    )


def _renumber(items: list[StockItem]) -> None:
    for index, item in enumerate(items):
        item.position = index


async def _insert_alphabetically(
    db: AsyncSession, item: StockItem, location: str
) -> None:
    """Range l'article à sa place alphabétique, sans changer l'ordre des autres."""
    others = [other for other in await _location_items(db, location) if other.id != item.id]
    index = next(
        (
            i
            for i, other in enumerate(others)
            if _sort_key(other.name) > _sort_key(item.name)
        ),
        len(others),
    )
    others.insert(index, item)
    _renumber(others)


async def _get_item(
    db: AsyncSession, item_id: int, *, allow_blood: bool = False
) -> StockItem:
    """Article modifiable : l'article « Perfusion sanguine » est en lecture seule
    (sauf `allow_blood` : emoji, image, poids et stock de base restent modifiables)."""
    item = await db.get(StockItem, item_id)
    if not item:
        raise HTTPException(status_code=404, detail="Article introuvable.")
    if item.is_blood and not allow_blood:
        raise HTTPException(
            status_code=status.HTTP_400_BAD_REQUEST,
            detail="« Perfusion sanguine » est en lecture seule : son stock se met à jour depuis la liste des poches de sang.",
        )
    return item


def _apply_item(item: StockItem, payload: StockItemRequest) -> None:
    item.name = payload.name.strip()
    item.emoji = payload.emoji.strip()
    item.image_url = payload.image_url.strip()
    item.unit_price = payload.unit_price
    item.unit_weight = payload.unit_weight
    item.base_stock = payload.base_stock
    item.current_stock = payload.current_stock
    item.out_of_stock = payload.out_of_stock
    item.price_group_id = payload.price_group_id
    item.bulk_price = payload.bulk_price
    item.day_price = payload.day_price
    item.day_price_days = ",".join(str(day) for day in sorted(set(payload.day_price_days)))


async def create_item(
    payload: StockItemRequest, user: User, db: AsyncSession
) -> StockItemOut:
    item = StockItem(location=payload.location)
    await _check_price_group(db, payload.price_group_id)
    _apply_item(item, payload)
    item.companies = await _companies_by_ids(db, payload.company_ids)
    db.add(item)
    await _insert_alphabetically(db, item, payload.location)
    if item.current_stock:
        # Un article arrive avec du stock : l'inventaire de l'emplacement change.
        await _touch_location(db, user, payload.location)
    await db.commit()
    await db.refresh(item)
    return _item_out(item)


async def update_item(
    item_id: int, payload: StockItemRequest, user: User, db: AsyncSession
) -> StockItemOut:
    item = await _get_item(db, item_id, allow_blood=True)
    if item.is_blood:
        # Le reste est calculé : stock depuis les lots, prix depuis l'entreprise
        # de destruction. Se modifient : emoji, image, poids, stock de base et
        # entreprises qui le vendent.
        item.emoji = payload.emoji.strip() or BLOOD_ITEM_EMOJI
        item.image_url = payload.image_url.strip() or BLOOD_ITEM_IMAGE
        item.unit_weight = payload.unit_weight
        item.base_stock = payload.base_stock
        item.companies = await _companies_by_ids(db, payload.company_ids)
        # Rien ne touche au stock actuel : la date de mise à jour ne bouge pas.
        await db.commit()
        await db.refresh(item)
        return _item_out(item)
    previous_location = item.location
    previous_stock = item.current_stock
    await _check_price_group(db, payload.price_group_id)
    _apply_item(item, payload)
    item.companies = await _companies_by_ids(db, payload.company_ids)
    if payload.location != previous_location:
        # Déplacé : il prend sa place alphabétique dans son nouvel emplacement.
        item.location = payload.location
        await _insert_alphabetically(db, item, payload.location)
        _renumber(
            [other for other in await _location_items(db, previous_location) if other.id != item.id]
        )
    # La date de mise à jour ne suit que le stock actuel (pas le nom, le prix…).
    if item.current_stock != previous_stock:
        await _touch_location(db, user, payload.location)
    await db.commit()
    await db.refresh(item)
    return _item_out(item)


async def set_current_stock(
    item_id: int, payload: StockCurrentRequest, user: User, db: AsyncSession
) -> StockItemOut:
    item = await _get_item(db, item_id)
    item.current_stock = payload.current_stock
    await _touch_location(db, user, item.location)
    await db.commit()
    await db.refresh(item)
    return _item_out(item)


async def delete_item(item_id: int, db: AsyncSession) -> MessageResponse:
    item = await _get_item(db, item_id)
    location = item.location
    await db.delete(item)
    await db.flush()
    _renumber(await _location_items(db, location))
    await db.commit()
    return MessageResponse(message="Article supprimé.")


async def reorder_items(payload: StockReorderRequest, db: AsyncSession) -> MessageResponse:
    items = await _location_items(db, payload.location)
    by_id = {item.id: item for item in items}
    if set(payload.item_ids) != set(by_id) or len(payload.item_ids) != len(by_id):
        raise HTTPException(
            status_code=status.HTTP_409_CONFLICT,
            detail="La liste a changé entre-temps : rechargez la page.",
        )
    _renumber([by_id[item_id] for item_id in payload.item_ids])
    await db.commit()
    return MessageResponse(message="Ordre enregistré.")


async def sort_items(payload: StockSortRequest, db: AsyncSession) -> MessageResponse:
    items = await _location_items(db, payload.location)
    _renumber(sorted(items, key=lambda item: _sort_key(item.name)))
    await db.commit()
    return MessageResponse(message="Articles triés par ordre alphabétique.")


# --- Emplacements ------------------------------------------------------------


async def update_location(
    key: str, payload: StockLocationRequest, db: AsyncSession
) -> StockLocationOut:
    await ensure_locations(db)
    location = await db.get(StockLocation, key)
    if not location:
        raise HTTPException(status_code=404, detail="Emplacement introuvable.")
    location.capacity_kg = payload.capacity_kg
    await db.commit()
    await db.refresh(location)
    return StockLocationOut.model_validate(location)


async def mark_location_updated(key: str, user: User, db: AsyncSession) -> StockLocationOut:
    """« Mise à jour » du tableur : note l'heure du dernier inventaire."""
    if key not in DEFAULT_LOCATIONS:
        raise HTTPException(status_code=404, detail="Emplacement introuvable.")
    await _touch_location(db, user, key)
    await db.commit()
    location = await db.get(StockLocation, key)
    return StockLocationOut.model_validate(location)


# --- Poches de sang ----------------------------------------------------------


async def upsert_blood_batch(
    payload: BloodBagBatchRequest, user: User, db: AsyncSession
) -> BloodBagBatchOut:
    """Un lot par date de péremption : la quantité remplace celle du lot
    existant ; 0 retire le lot."""
    batch = await db.scalar(
        select(BloodBagBatch).where(BloodBagBatch.expires_on == payload.expires_on)
    )
    if payload.quantity == 0:
        if batch is not None:
            await db.delete(batch)
        await _touch_location(db, user, "sang")
        await db.commit()
        return BloodBagBatchOut(id=0, expires_on=payload.expires_on, quantity=0)
    if batch is None:
        batch = BloodBagBatch(expires_on=payload.expires_on)
        db.add(batch)
    batch.quantity = payload.quantity
    await _touch_location(db, user, "sang")
    await db.commit()
    await db.refresh(batch)
    return BloodBagBatchOut.model_validate(batch)


async def update_blood_batch(
    batch_id: int, payload: BloodBagBatchRequest, user: User, db: AsyncSession
) -> BloodBagBatchOut:
    batch = await db.get(BloodBagBatch, batch_id)
    if not batch:
        raise HTTPException(status_code=404, detail="Lot introuvable.")
    other = await db.scalar(
        select(BloodBagBatch).where(
            BloodBagBatch.expires_on == payload.expires_on, BloodBagBatch.id != batch_id
        )
    )
    if other:
        raise HTTPException(
            status_code=status.HTTP_409_CONFLICT,
            detail="Un lot existe déjà à cette date de péremption.",
        )
    batch.expires_on = payload.expires_on
    batch.quantity = payload.quantity
    await _touch_location(db, user, "sang")
    await db.commit()
    await db.refresh(batch)
    return BloodBagBatchOut.model_validate(batch)


async def delete_blood_batch(batch_id: int, db: AsyncSession) -> MessageResponse:
    batch = await db.get(BloodBagBatch, batch_id)
    if not batch:
        raise HTTPException(status_code=404, detail="Lot introuvable.")
    await db.delete(batch)
    await db.commit()
    return MessageResponse(message="Lot supprimé.")


async def _blood_settings(db: AsyncSession) -> BloodBagSettings:
    settings = await db.get(BloodBagSettings, 1)
    if settings is None:
        settings = BloodBagSettings(
            id=1,
            price_per_bag=DEFAULT_PRICE_PER_BAG,
            donation_threshold=DEFAULT_DONATION_THRESHOLD,
        )
        db.add(settings)
        await db.flush()
    return settings


def _blood_settings_out(settings: BloodBagSettings) -> BloodSettingsOut:
    return BloodSettingsOut(
        window_start=settings.window_start or today(),
        window_days=BLOOD_WINDOW_DAYS,
        destroyer_company_id=settings.destroyer_company_id,
        price_per_bag=settings.price_per_bag,
        donation_threshold=settings.donation_threshold,
    )


async def set_blood_window(
    payload: BloodWindowRequest, user: User, db: AsyncSession
) -> BloodSettingsOut:
    """Recalage (RecalageDate.gs) : la date choisie devient le premier jour de
    la liste. Les quantités restent attachées à leur vraie date.

    Hors pôle Stock, on ne peut pas recaler après des poches encore en stock :
    elles sortiraient du début de la liste."""
    if not await can_manage(db, user):
        before = await db.scalar(
            select(func.coalesce(func.sum(BloodBagBatch.quantity), 0)).where(
                BloodBagBatch.expires_on < payload.start, BloodBagBatch.quantity > 0
            )
        )
        if before:
            raise HTTPException(
                status_code=status.HTTP_403_FORBIDDEN,
                detail=(
                    f"Il reste {before} poche{'s' if before > 1 else ''} avant le "
                    f"{payload.start.strftime('%d/%m/%Y')} : seul le pôle Stock peut "
                    "recaler après des poches."
                ),
            )
    settings = await _blood_settings(db)
    settings.window_start = payload.start
    # Recaler la liste ne change pas le stock : la date de mise à jour ne bouge pas.
    await db.commit()
    return _blood_settings_out(settings)


async def set_blood_destroyer(
    payload: BloodDestroyerRequest, db: AsyncSession
) -> BloodSettingsOut:
    if payload.company_id is not None and not await db.get(
        StockCompany, payload.company_id
    ):
        raise HTTPException(status_code=404, detail="Entreprise introuvable.")
    settings = await _blood_settings(db)
    settings.destroyer_company_id = payload.company_id
    settings.price_per_bag = payload.price_per_bag
    # Le prix de l'article « Perfusion sanguine » suit le prix par poche.
    await ensure_blood_item(db)
    await db.commit()
    return _blood_settings_out(settings)


async def set_blood_donation(
    payload: BloodDonationRequest, db: AsyncSession
) -> BloodSettingsOut:
    settings = await _blood_settings(db)
    settings.donation_threshold = payload.threshold
    await db.commit()
    return _blood_settings_out(settings)


async def _destroy_expired(
    db: AsyncSession, user: User, quantity: int, company_id: int | None = None
) -> BloodBagDestruction:
    """Sort du stock les `quantity` poches périmées les plus anciennes et note la
    destruction, « En attente ». Sans commit."""
    settings = await _blood_settings(db)
    company = (
        await db.get(StockCompany, settings.destroyer_company_id)
        if settings.destroyer_company_id
        else None
    )
    if company is None:
        raise HTTPException(
            status_code=status.HTTP_400_BAD_REQUEST,
            detail="Choisissez d’abord l’entreprise qui détruit les poches périmées.",
        )
    if company_id is not None and company.id != company_id:
        raise HTTPException(
            status_code=status.HTTP_400_BAD_REQUEST,
            detail=f"C’est {company.name} qui détruit les poches périmées.",
        )
    expired = list(
        (
            await db.scalars(
                select(BloodBagBatch)
                .where(BloodBagBatch.expires_on < today())
                .order_by(BloodBagBatch.expires_on)
            )
        ).all()
    )
    available = sum(batch.quantity for batch in expired)
    if quantity > available:
        raise HTTPException(
            status_code=status.HTTP_400_BAD_REQUEST,
            detail=f"Il n’y a que {available} poche{'s' if available > 1 else ''} périmée{'s' if available > 1 else ''}.",
        )
    remaining = quantity
    for batch in expired:
        if remaining <= 0:
            break
        taken = min(batch.quantity, remaining)
        remaining -= taken
        if taken == batch.quantity:
            await db.delete(batch)
        else:
            batch.quantity -= taken
    entry = BloodBagDestruction(
        company_id=company.id,
        company_name=company.name,
        quantity=quantity,
        unit_price=settings.price_per_bag,
        destroyed_by=await _user_name(db, user),
        status="pending",
    )
    db.add(entry)
    await _touch_location(db, user, "sang")
    return entry


async def create_blood_destruction(
    payload: BloodDestructionCreate, user: User, db: AsyncSession
) -> BloodDestructionOut:
    """Destruction (DestructionPoche.gs) : les poches périmées les plus anciennes
    sortent du stock et la destruction s'ajoute à l'historique, « En attente »."""
    entry = await _destroy_expired(db, user, payload.quantity)
    await db.commit()
    await db.refresh(entry)
    return BloodDestructionOut.model_validate(entry)


async def set_blood_destruction_status(
    entry_id: int, payload: StockOrderStatusRequest, db: AsyncSession
) -> BloodDestructionOut:
    entry = await db.get(BloodBagDestruction, entry_id)
    if not entry:
        raise HTTPException(status_code=404, detail="Destruction introuvable.")
    entry.status = payload.status
    await db.commit()
    await db.refresh(entry)
    return BloodDestructionOut.model_validate(entry)


async def delete_blood_destruction(entry_id: int, db: AsyncSession) -> MessageResponse:
    """Retire la destruction de l'historique (les poches ne reviennent pas en stock)."""
    entry = await db.get(BloodBagDestruction, entry_id)
    if not entry:
        raise HTTPException(status_code=404, detail="Destruction introuvable.")
    await db.delete(entry)
    await db.commit()
    return MessageResponse(message="Destruction retirée de l’historique.")


# --- Commandes ---------------------------------------------------------------


async def create_order(
    payload: StockOrderCreate, user: User, db: AsyncSession
) -> StockOrderOut:
    company = await db.get(StockCompany, payload.company_id)
    if not company:
        raise HTTPException(status_code=404, detail="Entreprise introuvable.")
    lines = [line for line in payload.lines if line.quantity > 0]
    if not lines and not payload.destroy_blood:
        raise HTTPException(
            status_code=status.HTTP_400_BAD_REQUEST,
            detail="Sélectionnez au moins un article.",
        )
    if payload.destroy_blood:
        # Même transaction : la destruction n'existe que si la commande passe.
        entry = await _destroy_expired(db, user, payload.destroy_blood, company.id)
        lines.append(
            StockOrderLine(
                name=BLOOD_DESTRUCTION_LINE,
                image_url=BLOOD_ITEM_IMAGE,
                quantity=entry.quantity,
                unit_price=entry.unit_price,
                unit_weight=0,
            )
        )
    order = StockOrder(
        company_id=company.id,
        company_name=company.name,
        ordered_by=await _user_name(db, user),
        status="pending",
        lines=json.dumps([line.model_dump() for line in lines], ensure_ascii=False),
        total_price=round(sum(line.quantity * line.unit_price for line in lines), 2),
        total_weight=round(sum(line.quantity * line.unit_weight for line in lines), 3),
    )
    db.add(order)
    await db.commit()
    await db.refresh(order)
    return _order_out(order)


async def set_order_status(
    order_id: int, payload: StockOrderStatusRequest, db: AsyncSession
) -> StockOrderOut:
    order = await db.get(StockOrder, order_id)
    if not order:
        raise HTTPException(status_code=404, detail="Commande introuvable.")
    order.status = payload.status
    await db.commit()
    await db.refresh(order)
    return _order_out(order)


async def delete_order(order_id: int, db: AsyncSession) -> MessageResponse:
    order = await db.get(StockOrder, order_id)
    if not order:
        raise HTTPException(status_code=404, detail="Commande introuvable.")
    await db.delete(order)
    await db.commit()
    return MessageResponse(message="Commande supprimée.")
