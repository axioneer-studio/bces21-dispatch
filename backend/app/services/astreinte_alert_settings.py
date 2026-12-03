"""Délais des alertes d'astreinte configurés dans les paramètres de l'application."""

from sqlalchemy.ext.asyncio import AsyncSession

from app.models import ApplicationSetting

ASTREINTE_ALERT_DELAY_KEY = "astreinte_alert_delay_minutes"
ASTREINTE_FIN_ALERT_DELAY_KEY = "astreinte_fin_alert_delay_minutes"
ASTREINTE_TO_FIN_ALERT_DELAY_KEY = "astreinte_to_fin_alert_delay_minutes"

DEFAULT_ASTREINTE_ALERT_DELAY_MINUTES = 15
DEFAULT_ASTREINTE_FIN_ALERT_DELAY_MINUTES = 45
DEFAULT_ASTREINTE_TO_FIN_ALERT_DELAY_MINUTES = 15


async def read_astreinte_alert_delays(
    db: AsyncSession,
) -> tuple[int, int, int, bool, bool, bool]:
    astreinte = await db.get(ApplicationSetting, ASTREINTE_ALERT_DELAY_KEY)
    astreinte_fin = await db.get(ApplicationSetting, ASTREINTE_FIN_ALERT_DELAY_KEY)
    astreinte_to_fin = await db.get(
        ApplicationSetting, ASTREINTE_TO_FIN_ALERT_DELAY_KEY
    )
    astreinte_fin_enabled = await db.get(
        ApplicationSetting, "astreinte_fin_alert_enabled"
    )
    astreinte_to_fin_enabled = await db.get(
        ApplicationSetting, "astreinte_to_fin_alert_enabled"
    )
    astreinte_enabled = await db.get(
        ApplicationSetting, "astreinte_alert_enabled"
    )
    return (
        int(astreinte.value)
        if astreinte is not None
        else DEFAULT_ASTREINTE_ALERT_DELAY_MINUTES,
        int(astreinte_fin.value)
        if astreinte_fin is not None
        else DEFAULT_ASTREINTE_FIN_ALERT_DELAY_MINUTES,
        max(
            0,
            int(astreinte_to_fin.value)
            if astreinte_to_fin is not None
            else DEFAULT_ASTREINTE_TO_FIN_ALERT_DELAY_MINUTES,
        ),
        astreinte_fin_enabled is None
        or astreinte_fin_enabled.value.strip().lower() in ("1", "true", "yes", "on"),
        astreinte_to_fin_enabled is None
        or astreinte_to_fin_enabled.value.strip().lower()
        in ("1", "true", "yes", "on"),
        astreinte_enabled is None
        or astreinte_enabled.value.strip().lower() in ("1", "true", "yes", "on"),
    )


async def write_astreinte_alert_delays(
    db: AsyncSession,
    astreinte_minutes: int,
    astreinte_fin_minutes: int,
    astreinte_to_fin_minutes: int,
    astreinte_fin_enabled: bool,
    astreinte_to_fin_enabled: bool,
    astreinte_enabled: bool,
) -> None:
    for key, value in (
        (ASTREINTE_ALERT_DELAY_KEY, astreinte_minutes),
        (ASTREINTE_FIN_ALERT_DELAY_KEY, astreinte_fin_minutes),
        (
            ASTREINTE_TO_FIN_ALERT_DELAY_KEY,
            max(0, astreinte_to_fin_minutes),
        ),
        ("astreinte_fin_alert_enabled", "true" if astreinte_fin_enabled else "false"),
        (
            "astreinte_to_fin_alert_enabled",
            "true" if astreinte_to_fin_enabled else "false",
        ),
        ("astreinte_alert_enabled", "true" if astreinte_enabled else "false"),
    ):
        setting = await db.get(ApplicationSetting, key)
        if setting is None:
            db.add(ApplicationSetting(key=key, value=str(value)))
        else:
            setting.value = str(value)
