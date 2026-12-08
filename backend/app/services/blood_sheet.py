"""Poches de sang → Google Sheets (Paramètres › Google Sheets).

Recopie dans une feuille :
- la dernière mise à jour du stock de sang (date/heure) ;
- le nombre de poches utilisables (non périmées) ;
- la liste des poches non périmées, jour par jour depuis aujourd'hui jusqu'à
  la dernière date en stock (les jours sans poche à 0) : date de péremption et
  quantité, par paires de colonnes (ex. D7:E45 : date en D, quantité en E ; une plage plus large,
  ex. D7:G45, continue sur la paire suivante quand la première est pleine).

La feuille est réécrite après chaque modification du stock (cf. main.py) et à
minuit, quand les poches du jour précédent deviennent périmées. Une écriture
identique à la précédente n'est pas renvoyée.
"""

from __future__ import annotations

import asyncio
import hashlib
import json
import logging
import re
from dataclasses import dataclass
from datetime import date, datetime, timedelta, timezone
from typing import Any
from zoneinfo import ZoneInfo

from sqlalchemy import select
from sqlalchemy.ext.asyncio import AsyncSession

from app.config import get_settings
from app.database import SessionLocal
from app.models import ApplicationSetting, BloodBagBatch, StockLocation
from app.services import realtime
from app.services.google_sheets_service import (
    GoogleSheetsError,
    GoogleSheetsService,
    load_settings_from_db,
)

logger = logging.getLogger("bces.blood_sheet")

KEY_PREFIX = "blood_sheet_"
DEFAULTS: dict[str, str] = {
    "enabled": "false",
    "spreadsheet_id": "",
    "sheet_name": "",
    "updated_cell": "D2",
    "usable_cell": "D4",
    "list_range": "D7:E45",
    "updated_label_cell": "D1",
    "usable_label_cell": "D3",
    "title_cell": "D5",
    "header_range": "D6:E6",
}
# Textes fixes écrits avec les valeurs (une cellule vide dans les réglages :
# le texte n'est pas écrit).
UPDATED_LABEL = "Mise a jour :"
USABLE_LABEL = "🩸 Poches utilisables"
LIST_TITLE = "Poches de Sangs BCES"
HEADER_DATE = "Date"
HEADER_QUANTITY = "Quantité"
# Cellules de titres : vides autorisées (rien n'est écrit).
LABEL_FIELDS = (
    "updated_label_cell",
    "usable_label_cell",
    "title_cell",
    "header_range",
)
# Vérification de secours : la boucle se réveille au moins toutes les heures
# (ordinateur en veille, changement d'heure…).
MAX_WAIT_SECONDS = 3600

CELL_RE = re.compile(r"^([A-Z]{1,3})([1-9][0-9]*)$")
RANGE_RE = re.compile(r"^([A-Z]{1,3})([1-9][0-9]*):([A-Z]{1,3})([1-9][0-9]*)$")


@dataclass
class BloodSheetConfig:
    enabled: bool
    spreadsheet_id: str
    sheet_name: str
    updated_cell: str
    usable_cell: str
    list_range: str
    updated_label_cell: str = DEFAULTS["updated_label_cell"]
    usable_label_cell: str = DEFAULTS["usable_label_cell"]
    title_cell: str = DEFAULTS["title_cell"]
    header_range: str = DEFAULTS["header_range"]


@dataclass
class SyncState:
    last_synced_at: datetime | None = None
    last_error: str | None = None
    truncated: int = 0


state = SyncState()
_lock = asyncio.Lock()
_last_signature: str | None = None
_pending = False
_force = False
_task: asyncio.Task | None = None


# --- Plages A1 ---------------------------------------------------------------


def _col_to_index(col: str) -> int:
    index = 0
    for char in col:
        index = index * 26 + (ord(char) - 64)
    return index


def _index_to_col(index: int) -> str:
    col = ""
    while index:
        index, rest = divmod(index - 1, 26)
        col = chr(65 + rest) + col
    return col


def normalize_cell(value: str) -> str:
    cell = value.strip().upper().replace("$", "")
    if not CELL_RE.match(cell):
        raise ValueError(f"« {value} » n'est pas une cellule (ex. D2).")
    return cell


def normalize_optional_cell(value: str) -> str:
    return normalize_cell(value) if value.strip() else ""


def normalize_header_range(value: str) -> str:
    """En-têtes « Date | Quantité » : une ligne, deux cellules côte à côte
    (ex. D6:E6). Vide : pas d'en-têtes."""
    if not value.strip():
        return ""
    message = (
        "« Date | Quantité » prend deux cellules côte à côte sur une ligne, "
        "ex. D6:E6."
    )
    try:
        header = normalize_range(value)
    except ValueError as exc:
        raise ValueError(message) from exc
    if _range_size(header)[0] != 1:
        raise ValueError(message)
    return header


def _header_pairs(header: str) -> int:
    return _range_size(header)[1] // 2 if RANGE_RE.match(header) else 1


def normalize_range(value: str) -> str:
    """Plage de la liste : au moins 2 colonnes, en nombre pair (date, quantité)."""
    text = value.strip().upper().replace("$", "")
    match = RANGE_RE.match(text)
    if not match:
        raise ValueError(f"« {value} » n'est pas une plage (ex. D7:E45).")
    c1, r1, c2, r2 = match.groups()
    start_col, end_col = sorted((_col_to_index(c1), _col_to_index(c2)))
    start_row, end_row = sorted((int(r1), int(r2)))
    width = end_col - start_col + 1
    if width < 2 or width % 2:
        raise ValueError(
            "La plage de la liste doit avoir un nombre pair de colonnes "
            "(date puis quantité), ex. D7:E45."
        )
    return f"{_index_to_col(start_col)}{start_row}:{_index_to_col(end_col)}{end_row}"


def _range_size(list_range: str) -> tuple[int, int]:
    c1, r1, c2, r2 = RANGE_RE.match(list_range).groups()  # type: ignore[union-attr]
    return int(r2) - int(r1) + 1, _col_to_index(c2) - _col_to_index(c1) + 1


# --- Réglages ----------------------------------------------------------------


async def read_config(db: AsyncSession) -> BloodSheetConfig:
    values = dict(DEFAULTS)
    rows = await db.scalars(
        select(ApplicationSetting).where(ApplicationSetting.key.startswith(KEY_PREFIX))
    )
    for row in rows:
        name = row.key.removeprefix(KEY_PREFIX)
        if name in values:
            values[name] = row.value
    return BloodSheetConfig(
        enabled=values["enabled"].strip().lower() in ("1", "true", "yes", "on"),
        spreadsheet_id=values["spreadsheet_id"].strip(),
        sheet_name=values["sheet_name"].strip(),
        updated_cell=values["updated_cell"] or DEFAULTS["updated_cell"],
        usable_cell=values["usable_cell"] or DEFAULTS["usable_cell"],
        list_range=values["list_range"] or DEFAULTS["list_range"],
        **{name: values[name].strip() for name in LABEL_FIELDS},
    )


async def write_config(db: AsyncSession, config: BloodSheetConfig) -> None:
    values = {
        "enabled": "true" if config.enabled else "false",
        "spreadsheet_id": config.spreadsheet_id,
        "sheet_name": config.sheet_name,
        "updated_cell": config.updated_cell,
        "usable_cell": config.usable_cell,
        "list_range": config.list_range,
        **{name: getattr(config, name) for name in LABEL_FIELDS},
    }
    for name, value in values.items():
        key = KEY_PREFIX + name
        row = await db.get(ApplicationSetting, key)
        if row is None:
            db.add(ApplicationSetting(key=key, value=value))
        else:
            row.value = value
    await db.commit()


# --- Contenu de la feuille ---------------------------------------------------


def _zone() -> ZoneInfo:
    return ZoneInfo(get_settings().app_timezone)


def _today() -> date:
    return datetime.now(_zone()).date()


async def build_ranges(
    db: AsyncSession, config: BloodSheetConfig, today: date | None = None
) -> tuple[list[tuple[str, list[list[Any]]]], int]:
    """Plages à écrire, et le nombre de jours qui ne tiennent pas dans la liste."""
    today = today or _today()
    batches = list(
        await db.scalars(
            select(BloodBagBatch)
            .where(BloodBagBatch.expires_on >= today, BloodBagBatch.quantity > 0)
            .order_by(BloodBagBatch.expires_on)
        )
    )
    location = await db.get(StockLocation, "sang")
    updated = ""
    if location is not None and location.updated_at is not None:
        stamp = location.updated_at
        if stamp.tzinfo is None:
            stamp = stamp.replace(tzinfo=timezone.utc)
        updated = stamp.astimezone(_zone()).strftime("%d/%m/%Y %H:%M")

    rows, width = _range_size(config.list_range)
    grid: list[list[Any]] = [[""] * width for _ in range(rows)]
    capacity = rows * (width // 2)
    # Chaque jour d'aujourd'hui à la dernière date en stock, même à 0 : la
    # liste se lit comme un calendrier, sans trou (12/12 : 0, 13/12 : 1).
    quantities: dict[date, int] = {}
    for batch in batches:
        quantities[batch.expires_on] = quantities.get(batch.expires_on, 0) + batch.quantity
    days = (
        [today + timedelta(days=offset) for offset in range((max(quantities) - today).days + 1)]
        if quantities
        else []
    )
    for index, day in enumerate(days[:capacity]):
        pair, row = divmod(index, rows)
        grid[row][pair * 2] = day.strftime("%d/%m")
        grid[row][pair * 2 + 1] = quantities.get(day, 0)

    ranges = [
        (config.updated_cell, [[updated]]),
        (config.usable_cell, [[sum(batch.quantity for batch in batches)]]),
        (config.list_range, grid),
    ]
    labels = [
        (config.updated_label_cell, [[UPDATED_LABEL]]),
        (config.usable_label_cell, [[USABLE_LABEL]]),
        (config.title_cell, [[LIST_TITLE]]),
        # « Date | Quantité » sur toute la plage : D6:E6, ou D6:G6 pour une
        # liste sur deux paires de colonnes (en-têtes répétés).
        (
            config.header_range,
            [[HEADER_DATE, HEADER_QUANTITY] * _header_pairs(config.header_range)],
        ),
    ]
    ranges += [(cell, values) for cell, values in labels if cell]
    return ranges, max(0, len(days) - capacity)


def _signature(config: BloodSheetConfig, ranges: list) -> str:
    raw = json.dumps(
        [config.spreadsheet_id, config.sheet_name, ranges],
        ensure_ascii=False,
        default=str,
    )
    return hashlib.sha256(raw.encode()).hexdigest()


# --- Envoi -------------------------------------------------------------------


async def sync_now(force: bool = False) -> SyncState:
    """Réécrit la feuille si l'envoi est activé et si le contenu a changé."""
    global _last_signature
    async with _lock:
        async with SessionLocal() as db:
            config = await read_config(db)
            if not config.enabled:
                return state
            if not config.spreadsheet_id or not config.sheet_name:
                state.last_error = "Spreadsheet ID ou nom d'onglet manquant."
                return state
            ranges, truncated = await build_ranges(db, config)
            general = await load_settings_from_db(db)
        signature = _signature(config, ranges)
        if not force and signature == _last_signature:
            return state
        service = GoogleSheetsService(
            spreadsheet_id=config.spreadsheet_id,
            sheet_name=config.sheet_name,
            timeout_seconds=int(general["timeout_seconds"]),
            s3_key=str(general["s3_key"]),
        )
        try:
            # RAW : « 07/12 » reste un texte, tel quel, sans conversion en date.
            await service.write_values_batch(ranges, value_input_option="RAW")
        except GoogleSheetsError as exc:
            state.last_error = str(exc)
            logger.warning("Poches de sang → Google Sheets : %s", exc)
            return state
        _last_signature = signature
        state.last_synced_at = datetime.now(timezone.utc)
        state.last_error = None
        state.truncated = truncated
        if truncated:
            logger.warning(
                "Poches de sang → Google Sheets : %s lot(s) ne tiennent pas dans %s.",
                truncated,
                config.list_range,
            )
        return state


def request_sync(force: bool = False) -> None:
    """Demande une réécriture, sans attendre. Plusieurs demandes rapprochées
    n'en font qu'une (ou deux : celle en cours, puis la dernière)."""
    global _pending, _force, _task
    _pending = True
    _force = _force or force
    if _task is None or _task.done():
        _task = realtime.run_in_background(_drain())


async def _drain() -> None:
    global _pending, _force
    while _pending:
        _pending = False
        force, _force = _force, False
        try:
            await sync_now(force)
        except Exception:  # pylint: disable=broad-except
            logger.exception("Poches de sang → Google Sheets : échec de l'envoi.")


def forget_last_write() -> None:
    """Réglages modifiés : le prochain envoi part même si le contenu est identique."""
    global _last_signature
    _last_signature = None


async def blood_sheet_loop(stop_event: asyncio.Event) -> None:
    """Au démarrage, puis à chaque minuit (fuseau de l'application)."""
    request_sync()
    while not stop_event.is_set():
        now = datetime.now(_zone())
        midnight = datetime.combine(
            now.date() + timedelta(days=1), datetime.min.time(), tzinfo=_zone()
        ) + timedelta(seconds=1)
        # Écart calculé en UTC (changement d'heure), cf. storm.py.
        remaining = (midnight - datetime.now(timezone.utc)).total_seconds()
        try:
            await asyncio.wait_for(
                stop_event.wait(), timeout=max(1.0, min(remaining, MAX_WAIT_SECONDS))
            )
        except TimeoutError:
            # Sans changement (pas encore minuit), l'envoi est ignoré.
            request_sync()
