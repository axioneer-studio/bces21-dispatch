"""Schémas de la page Stock : articles, entreprises, poches de sang, commandes."""

from datetime import date, datetime
from typing import Annotated, Literal

from pydantic import BaseModel, ConfigDict, Field

StockLocationKey = Literal["frigo", "placard", "sang"]
StockOrderStatus = Literal["pending", "delivered", "unknown"]


class StockCompanyOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: int
    name: str
    logo_url: str
    orderable: bool


class StockCompanyRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    name: str = Field(min_length=1, max_length=80)
    logo_url: str = Field(default="", max_length=500)
    orderable: bool = True


class StockPriceGroupOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: int
    name: str
    threshold: int


class StockPriceGroupRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    name: str = Field(min_length=1, max_length=80)
    threshold: int = Field(default=100, ge=0)


class StockItemOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: int
    location: StockLocationKey
    position: int
    name: str
    emoji: str
    image_url: str
    unit_price: float
    unit_weight: float
    base_stock: int
    current_stock: int
    out_of_stock: bool
    # Article système « Perfusion sanguine » : lecture seule, stock calculé.
    is_blood: bool
    price_group_id: int | None
    bulk_price: float
    day_price: float
    # Jours ISO (1 = lundi … 7 = dimanche) où `day_price` s'applique.
    day_price_days: list[int]
    company_ids: list[int]
    updated_at: datetime


class StockItemRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    location: StockLocationKey
    name: str = Field(min_length=1, max_length=120)
    emoji: str = Field(default="", max_length=16)
    image_url: str = Field(default="", max_length=500)
    unit_price: float = Field(default=0, ge=0)
    unit_weight: float = Field(default=0, ge=0)
    base_stock: int = Field(default=0, ge=0)
    current_stock: int = Field(default=0, ge=0)
    out_of_stock: bool = False
    price_group_id: int | None = None
    bulk_price: float = Field(default=0, ge=0)
    day_price: float = Field(default=0, ge=0)
    day_price_days: list[Annotated[int, Field(ge=1, le=7)]] = Field(default_factory=list)
    company_ids: list[int] = Field(default_factory=list)


class StockCurrentRequest(BaseModel):
    """Mise à jour rapide du stock actuel d'un article."""

    model_config = ConfigDict(extra="forbid")

    current_stock: int = Field(ge=0)


class StockReorderRequest(BaseModel):
    """Nouvel ordre des articles d'un emplacement (tous ses identifiants)."""

    model_config = ConfigDict(extra="forbid")

    location: StockLocationKey
    item_ids: list[int]


class StockSortRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    location: StockLocationKey


class StockLocationOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    key: StockLocationKey
    capacity_kg: float
    updated_at: datetime | None
    updated_by: str


class StockLocationRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    capacity_kg: float = Field(ge=0)


class BloodBagBatchOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: int
    expires_on: date
    quantity: int


class BloodBagBatchRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    expires_on: date
    quantity: int = Field(ge=0)


class BloodSettingsOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    window_start: date
    window_days: int
    destroyer_company_id: int | None
    price_per_bag: float
    donation_threshold: int


class BloodWindowRequest(BaseModel):
    """Recalage : la date choisie devient le premier jour de la liste."""

    model_config = ConfigDict(extra="forbid")

    start: date


class BloodDestroyerRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    company_id: int | None
    price_per_bag: float = Field(ge=0)


class BloodDonationRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    threshold: int = Field(ge=0, le=100000)


class BloodDestructionCreate(BaseModel):
    model_config = ConfigDict(extra="forbid")

    quantity: int = Field(gt=0)


class BloodDestructionOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: int
    company_id: int | None
    company_name: str
    quantity: int
    unit_price: float
    destroyed_by: str
    status: Literal["pending", "delivered", "unknown"]
    created_at: datetime


class StockOrderLine(BaseModel):
    model_config = ConfigDict(extra="forbid")

    item_id: int | None = None
    name: str = Field(min_length=1, max_length=120)
    image_url: str = Field(default="", max_length=500)
    quantity: int = Field(gt=0)
    unit_price: float = Field(ge=0)
    unit_weight: float = Field(ge=0)


class StockOrderCreate(BaseModel):
    model_config = ConfigDict(extra="forbid")

    company_id: int
    lines: list[StockOrderLine] = Field(default_factory=list)
    # Poches périmées confiées à l'entreprise avec la commande (si c'est elle
    # qui détruit les poches) : elles sortent du stock et s'ajoutent à la commande.
    destroy_blood: int = Field(default=0, ge=0)


class StockOrderStatusRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    status: StockOrderStatus


class StockOrderOut(BaseModel):
    id: int
    company_id: int | None
    company_name: str
    ordered_by: str
    status: StockOrderStatus
    lines: list[StockOrderLine]
    total_price: float
    total_weight: float
    created_at: datetime


class StockPageOut(BaseModel):
    items: list[StockItemOut]
    price_groups: list[StockPriceGroupOut]
    companies: list[StockCompanyOut]
    locations: list[StockLocationOut]
    blood_batches: list[BloodBagBatchOut]
    blood_settings: BloodSettingsOut
    blood_destructions: list[BloodDestructionOut]
    orders: list[StockOrderOut]
    # Droit Stock (formation « Stock » ou super-admin) : ajouter, modifier,
    # supprimer et réordonner les articles, gérer les entreprises et les
    # commandes. Le stock actuel et le reste sont ouverts à tous ceux qui ont
    # accès à la page.
    can_manage: bool


class StockStaleOut(BaseModel):
    """Emplacements dont le stock n'a pas été mis à jour depuis plus de 24 h."""

    count: int
    keys: list[str]
