"""Routes de la page Stock (couche transport mince).

Tout compte qui a accès à la page Stock met à jour le stock actuel, les
poches de sang (et recale leur liste) et les emplacements. Gérer les articles,
les entreprises, les commandes et la destruction des poches périmées est
réservé au droit Stock (formation « Stock » / pôle Stock).
"""

from fastapi import APIRouter, Depends, status
from sqlalchemy.ext.asyncio import AsyncSession

from app.controllers import stock as cg
from app.deps import get_current_user, get_db, require_page_access
from app.models import User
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
    StockLocationKey,
    StockLocationOut,
    StockLocationRequest,
    StockOrderCreate,
    StockOrderOut,
    StockOrderStatusRequest,
    StockPageOut,
    StockPriceGroupOut,
    StockPriceGroupRequest,
    StockStaleOut,
    StockReorderRequest,
    StockSortRequest,
)
from app.services.training_rights import STOCK_PERMISSION, require_training_permission

router = APIRouter(
    prefix="/api/stock",
    tags=["stock"],
    dependencies=[Depends(require_page_access("stock"))],
)

# Droit Stock : gérer les articles, les entreprises et les commandes.
manager = require_training_permission(STOCK_PERMISSION)


@router.get("", response_model=StockPageOut)
async def get_stock(
    user: User = Depends(get_current_user), db: AsyncSession = Depends(get_db)
) -> StockPageOut:
    return await cg.get_page(user, db)


@router.get("/stale", response_model=StockStaleOut)
async def get_stale_locations(
    _: User = Depends(get_current_user), db: AsyncSession = Depends(get_db)
) -> StockStaleOut:
    return await cg.stale_locations(db)


# --- Groupes de prix de gros ---


@router.post(
    "/price-groups", response_model=StockPriceGroupOut, status_code=status.HTTP_201_CREATED
)
async def create_price_group(
    payload: StockPriceGroupRequest,
    _: User = Depends(manager),
    db: AsyncSession = Depends(get_db),
) -> StockPriceGroupOut:
    return await cg.create_price_group(payload, db)


@router.put("/price-groups/{group_id}", response_model=StockPriceGroupOut)
async def update_price_group(
    group_id: int,
    payload: StockPriceGroupRequest,
    _: User = Depends(manager),
    db: AsyncSession = Depends(get_db),
) -> StockPriceGroupOut:
    return await cg.update_price_group(group_id, payload, db)


@router.delete("/price-groups/{group_id}", response_model=MessageResponse)
async def delete_price_group(
    group_id: int,
    _: User = Depends(manager),
    db: AsyncSession = Depends(get_db),
) -> MessageResponse:
    return await cg.delete_price_group(group_id, db)


# --- Entreprises ---


@router.post("/companies", response_model=StockCompanyOut, status_code=status.HTTP_201_CREATED)
async def create_company(
    payload: StockCompanyRequest,
    _: User = Depends(manager),
    db: AsyncSession = Depends(get_db),
) -> StockCompanyOut:
    return await cg.create_company(payload, db)


@router.put("/companies/{company_id}", response_model=StockCompanyOut)
async def update_company(
    company_id: int,
    payload: StockCompanyRequest,
    _: User = Depends(manager),
    db: AsyncSession = Depends(get_db),
) -> StockCompanyOut:
    return await cg.update_company(company_id, payload, db)


@router.delete("/companies/{company_id}", response_model=MessageResponse)
async def delete_company(
    company_id: int,
    _: User = Depends(manager),
    db: AsyncSession = Depends(get_db),
) -> MessageResponse:
    return await cg.delete_company(company_id, db)


# --- Articles ---


@router.post("/items", response_model=StockItemOut, status_code=status.HTTP_201_CREATED)
async def create_item(
    payload: StockItemRequest,
    user: User = Depends(manager),
    db: AsyncSession = Depends(get_db),
) -> StockItemOut:
    return await cg.create_item(payload, user, db)


@router.put("/items/order", response_model=MessageResponse)
async def reorder_items(
    payload: StockReorderRequest,
    _: User = Depends(manager),
    db: AsyncSession = Depends(get_db),
) -> MessageResponse:
    return await cg.reorder_items(payload, db)


@router.post("/items/sort", response_model=MessageResponse)
async def sort_items(
    payload: StockSortRequest,
    _: User = Depends(manager),
    db: AsyncSession = Depends(get_db),
) -> MessageResponse:
    return await cg.sort_items(payload, db)


@router.put("/items/{item_id}", response_model=StockItemOut)
async def update_item(
    item_id: int,
    payload: StockItemRequest,
    user: User = Depends(manager),
    db: AsyncSession = Depends(get_db),
) -> StockItemOut:
    return await cg.update_item(item_id, payload, user, db)


@router.patch("/items/{item_id}/current", response_model=StockItemOut)
async def set_current_stock(
    item_id: int,
    payload: StockCurrentRequest,
    user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> StockItemOut:
    return await cg.set_current_stock(item_id, payload, user, db)


@router.delete("/items/{item_id}", response_model=MessageResponse)
async def delete_item(
    item_id: int,
    _: User = Depends(manager),
    db: AsyncSession = Depends(get_db),
) -> MessageResponse:
    return await cg.delete_item(item_id, db)


# --- Emplacements ---


@router.put("/locations/{key}", response_model=StockLocationOut)
async def update_location(
    key: StockLocationKey,
    payload: StockLocationRequest,
    _: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> StockLocationOut:
    return await cg.update_location(key, payload, db)


@router.post("/locations/{key}/updated", response_model=StockLocationOut)
async def mark_location_updated(
    key: StockLocationKey,
    user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> StockLocationOut:
    return await cg.mark_location_updated(key, user, db)


# --- Poches de sang ---


@router.post("/blood-batches", response_model=BloodBagBatchOut)
async def upsert_blood_batch(
    payload: BloodBagBatchRequest,
    user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> BloodBagBatchOut:
    return await cg.upsert_blood_batch(payload, user, db)


@router.put("/blood-batches/{batch_id}", response_model=BloodBagBatchOut)
async def update_blood_batch(
    batch_id: int,
    payload: BloodBagBatchRequest,
    user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> BloodBagBatchOut:
    return await cg.update_blood_batch(batch_id, payload, user, db)


@router.delete("/blood-batches/{batch_id}", response_model=MessageResponse)
async def delete_blood_batch(
    batch_id: int,
    _: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> MessageResponse:
    return await cg.delete_blood_batch(batch_id, db)


@router.put("/blood/window", response_model=BloodSettingsOut)
async def set_blood_window(
    payload: BloodWindowRequest,
    user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> BloodSettingsOut:
    return await cg.set_blood_window(payload, user, db)


@router.put("/blood/destroyer", response_model=BloodSettingsOut)
async def set_blood_destroyer(
    payload: BloodDestroyerRequest,
    _: User = Depends(manager),
    db: AsyncSession = Depends(get_db),
) -> BloodSettingsOut:
    return await cg.set_blood_destroyer(payload, db)


@router.put("/blood/donation", response_model=BloodSettingsOut)
async def set_blood_donation(
    payload: BloodDonationRequest,
    _: User = Depends(manager),
    db: AsyncSession = Depends(get_db),
) -> BloodSettingsOut:
    return await cg.set_blood_donation(payload, db)


@router.post(
    "/blood/destructions",
    response_model=BloodDestructionOut,
    status_code=status.HTTP_201_CREATED,
)
async def create_blood_destruction(
    payload: BloodDestructionCreate,
    user: User = Depends(manager),
    db: AsyncSession = Depends(get_db),
) -> BloodDestructionOut:
    return await cg.create_blood_destruction(payload, user, db)


@router.put("/blood/destructions/{entry_id}/status", response_model=BloodDestructionOut)
async def set_blood_destruction_status(
    entry_id: int,
    payload: StockOrderStatusRequest,
    _: User = Depends(manager),
    db: AsyncSession = Depends(get_db),
) -> BloodDestructionOut:
    return await cg.set_blood_destruction_status(entry_id, payload, db)


@router.delete("/blood/destructions/{entry_id}", response_model=MessageResponse)
async def delete_blood_destruction(
    entry_id: int,
    _: User = Depends(manager),
    db: AsyncSession = Depends(get_db),
) -> MessageResponse:
    return await cg.delete_blood_destruction(entry_id, db)


# --- Commandes ---


@router.post("/orders", response_model=StockOrderOut, status_code=status.HTTP_201_CREATED)
async def create_order(
    payload: StockOrderCreate,
    user: User = Depends(manager),
    db: AsyncSession = Depends(get_db),
) -> StockOrderOut:
    return await cg.create_order(payload, user, db)


@router.put("/orders/{order_id}/status", response_model=StockOrderOut)
async def set_order_status(
    order_id: int,
    payload: StockOrderStatusRequest,
    _: User = Depends(manager),
    db: AsyncSession = Depends(get_db),
) -> StockOrderOut:
    return await cg.set_order_status(order_id, payload, db)


@router.delete("/orders/{order_id}", response_model=MessageResponse)
async def delete_order(
    order_id: int,
    _: User = Depends(manager),
    db: AsyncSession = Depends(get_db),
) -> MessageResponse:
    return await cg.delete_order(order_id, db)
