from functools import lru_cache

from pydantic import Field
from pydantic_settings import BaseSettings, SettingsConfigDict


class Settings(BaseSettings):
    model_config = SettingsConfigDict(
        env_file=".env",
        env_file_encoding="utf-8",
        case_sensitive=False,
        extra="ignore",
    )

    app_name: str = "BCES Dispatch API"
    app_version: str = "1.7.2"
    debug: bool = False

    app_timezone: str = "Europe/Paris"

    database_url: str = Field(
        default="sqlite+aiosqlite:///./BCES.db",
        description="SQLAlchemy async URL",
    )

    frontend_base_url: str = "http://localhost:3000"

    discord_client_id: str = ""
    discord_client_secret: str = ""
    discord_redirect_uri: str = "http://localhost:8000/api/auth/discord/callback"
    discord_scopes: str = "identify"
    required_discord_guild_id: str = ""
    discord_bypass_user_ids: str = ""
    discord_dev_user_ids: str = ""
    discord_staff_21_user_ids: str = ""

    session_secret: str = "change-me-in-production"
    session_cookie_name: str = "bces_session"
    session_ttl_seconds: int = 60 * 60 * 24 * 14
    session_cookie_domain: str | None = None
    session_cookie_secure: bool = False

    profile_deadline_seconds: int = 60 * 60 * 24

    cleanup_interval_seconds: int = 60 * 30

    # --- Stockage S3 (compatible) pour les credentials Google Service Account ---
    s3_endpoint: str = ""
    s3_region: str = "us-east-1"
    s3_bucket: str = ""
    s3_access_key: str = ""
    s3_secret_key: str = ""

    # --- Chiffrement des credentials Google Service Account ---
    google_sa_encryption_key: str = ""

    cors_allow_origins: str = "http://localhost:3000"

    # --- Temps réel ---
    # Vide : tout reste en mémoire dans le processus (dev). En prod, par ex.
    # redis://redis:6379/0 : cache de l'état du Dispatch et diffusion entre
    # processus (cf. services/realtime.py).
    redis_url: str = ""

    @property
    def cors_origins(self) -> list[str]:
        return [
            origin.strip()
            for origin in self.cors_allow_origins.split(",")
            if origin.strip()
        ]

    @property
    def effective_google_sa_encryption_key(self) -> str:
        return self.google_sa_encryption_key.strip()

    @property
    def discord_scope_list(self) -> list[str]:
        return [
            scope.strip() for scope in self.discord_scopes.split(",") if scope.strip()
        ]

    @property
    def discord_bypass_user_id_list(self) -> list[str]:
        return [
            uid.strip()
            for uid in self.discord_bypass_user_ids.split(",")
            if uid.strip()
        ]

    @property
    def discord_dev_user_id_list(self) -> list[str]:
        return [
            uid.strip()
            for uid in self.discord_dev_user_ids.split(",")
            if uid.strip()
        ]

    @property
    def discord_staff_21_user_id_list(self) -> list[str]:
        return [
            uid.strip()
            for uid in self.discord_staff_21_user_ids.split(",")
            if uid.strip()
        ]

    def requires_rp_name(self, discord_id: str | None, prenom_rp, nom_rp) -> bool:
        """Nom et prénom RP à remplir avant d'utiliser l'application. Tout le
        monde, Dev compris, sauf Staff 21 (staff du serveur, sans personnage)."""
        if prenom_rp and nom_rp:
            return False
        return str(discord_id) not in self.discord_staff_21_user_id_list


@lru_cache
def get_settings() -> Settings:
    return Settings()
