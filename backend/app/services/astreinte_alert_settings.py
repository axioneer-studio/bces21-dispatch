"""Délais des alertes d'astreinte configurés dans les paramètres de l'application."""

from sqlalchemy.ext.asyncio import AsyncSession

from app.models import ApplicationSetting

ASTREINTE_ALERT_DELAY_KEY = "astreinte_alert_delay_minutes"
ASTREINTE_FIN_ALERT_DELAY_KEY = "astreinte_fin_alert_delay_minutes"
ASTREINTE_TO_FIN_ALERT_DELAY_KEY = "astreinte_to_fin_alert_delay_minutes"

DEFAULT_ASTREINTE_ALERT_DELAY_MINUTES = 15
DEFAULT_ASTREINTE_FIN_ALERT_DELAY_MINUTES = 45
DEFAULT_ASTREINTE_TO_FIN_ALERT_DELAY_MINUTES = 15


async def read_astreinte_alert_delays(db: AsyncSession) -> tuple[int, int, int]:
    astreinte = await db.get(ApplicationSetting, ASTREINTE_ALERT_DELAY_KEY)
    astreinte_fin = await db.get(ApplicationSetting, ASTREINTE_FIN_ALERT_DELAY_KEY)
    astreinte_to_fin = await db.get(
        ApplicationSetting, ASTREINTE_TO_FIN_ALERT_DELAY_KEY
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
    )


async def write_astreinte_alert_delays(
    db: AsyncSession,
    astreinte_minutes: int,
    astreinte_fin_minutes: int,
    astreinte_to_fin_minutes: int,
) -> None:
    for key, value in (
        (ASTREINTE_ALERT_DELAY_KEY, astreinte_minutes),
        (ASTREINTE_FIN_ALERT_DELAY_KEY, astreinte_fin_minutes),
        (
            ASTREINTE_TO_FIN_ALERT_DELAY_KEY,
            max(0, astreinte_to_fin_minutes),
        ),
    ):
        setting = await db.get(ApplicationSetting, key)
        if setting is None:
            db.add(ApplicationSetting(key=key, value=str(value)))
        else:
            setting.value = str(value)
