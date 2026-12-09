from pydantic import BaseModel, ConfigDict, Field


class TemporaryTileRequest(BaseModel):
    """Tuile temporaire du Dispatch : nom, téléphone et emojis affichés."""

    model_config = ConfigDict(extra="forbid")

    first_name: str = Field(min_length=1, max_length=64)
    last_name: str = Field(default="", max_length=64)
    phone: str | None = Field(default=None, max_length=20)
    emojis: list[str] = Field(default_factory=list, max_length=24)


class TemporaryTileEmojis(BaseModel):
    """Emojis proposés en un clic pour les tuiles temporaires."""

    model_config = ConfigDict(extra="forbid")

    emojis: list[str] = Field(default_factory=list, max_length=40)
