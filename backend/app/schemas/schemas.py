import re
from datetime import UTC, date, datetime
from typing import Literal, overload

from pydantic import (
    BaseModel,
    ConfigDict,
    Field,
    ValidationInfo,
    field_validator,
    model_validator,
)

_NAME_PATTERN = re.compile(r"^[A-Za-zÀ-ÖØ-öø-ÿ' \-]+$")
_PHONE_PATTERN = re.compile(r"^[\d\-\+\(\) ]{6,20}$")


class HealthResponse(BaseModel):
    status: str
    version: str
    timezone: str


class ProfileUpdateRequest(BaseModel):
    prenomRP: str = Field(min_length=2, max_length=120)
    nomRP: str = Field(min_length=2, max_length=120)

    @field_validator("prenomRP", "nomRP")
    @classmethod
    def _validate_name(cls, value: str) -> str:
        trimmed = value.strip()
        if not _NAME_PATTERN.match(trimmed):
            raise ValueError(
                "Caractères autorisés : lettres, espaces, tirets, apostrophes."
            )
        return trimmed

class UserResponse(BaseModel):
    id: int
    discord_id: str
    discord_username: str
    discord_avatar: str | None
    prenom_rp: str | None
    nom_rp: str | None
    phone: str | None
    # Description affichée dans le détail de sa tuile.
    profile_message: str | None = None
    status: str | None = "active"
    competencies: list[str]
    rp_name_deadline: datetime | None
    # Nom et prénom RP manquants : l'application renvoie vers /complete-profile
    # (sauf Staff 21, dispensé).
    needs_rp_name: bool = False
    created_at: datetime
    role_names: list[str] = Field(default_factory=list)
    # Droits super-admin actifs : faux quand le super-admin les a désactivés.
    is_super_admin: bool = False
    # Statut super-admin, actif ou non : affiche le bouton « Superadmin ».
    super_admin_available: bool = False
    super_admin_enabled: bool = True
    # Direction (grade « Fait partie de la Direction ») : super-admin par son grade.
    is_service_chief: bool = False
    # Une tuile active est liée au compte : son titulaire peut en changer le nom.
    has_tile: bool = False
    # Image de profil choisie (adresse versionnée) ; absente : les initiales.
    avatar_url: str | None = None
    # Direction ou super-admin : peut retirer le surnom et l'image de n'importe qui (page RH).
    can_moderate_profiles: bool = False
    page_access: list[str] = Field(default_factory=list)
    # Rôle « Spectateur » : Dispatch et Hôpital en lecture seule, rien d'autre.
    is_spectator: bool = False
    app_permissions: list[str] = Field(default_factory=list)
    grade_permissions: list[str] = Field(default_factory=list)
    # Droits donnés par les formations (et droits RH de la Direction).
    training_permissions: list[str] = Field(default_factory=list)

    model_config = {"from_attributes": True}

    @field_validator("status", mode="before")
    @classmethod
    def _default_status(cls, value):
        return value or "active"

    @field_validator("rp_name_deadline", "created_at", mode="before")
    @classmethod
    def _ensure_utc(cls, value):
        if isinstance(value, datetime) and value.tzinfo is None:
            return value.replace(tzinfo=UTC)
        return value

    @field_validator("competencies", mode="before")
    @classmethod
    def _parse_competencies(cls, value):
        if isinstance(value, str):
            import json

            try:
                parsed = json.loads(value)
                return parsed if isinstance(parsed, list) else []
            except Exception:
                return []
        if isinstance(value, list):
            return value
        return []


class AgentSummary(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: int
    discord_id: str
    discord_username: str
    discord_avatar: str | None
    prenom_rp: str | None
    nom_rp: str | None
    phone: str | None
    status: str | None = "active"
    competencies: list[str]

    @field_validator("status", mode="before")
    @classmethod
    def _default_status(cls, value):
        return value or "active"

    @field_validator("competencies", mode="before")
    @classmethod
    def _parse_competencies(cls, value):
        if isinstance(value, str):
            import json

            try:
                parsed = json.loads(value)
                return parsed if isinstance(parsed, list) else []
            except Exception:
                return []
        return value if isinstance(value, list) else []


class AgentListResponse(BaseModel):
    agents: list[AgentSummary]
    count: int
    generated_at: datetime


class EmployeeOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: int
    first_name: str
    last_name: str
    # Nom choisi par le titulaire pour sa tuile ; vide : le prénom.
    display_name: str | None = None
    astreinte_validated: bool = False
    phone: str | None
    email: str | None = None
    arrival_date: date | None = None
    gender: Literal["homme", "femme", "autre"] | None = None
    birth_date: date | None = None
    diploma: bool = False
    boat_license: bool = False
    boat_license_date: date | None = None
    helicopter_license: bool = False
    helicopter_license_date: date | None = None
    competencies: list[str]
    is_active: bool
    # Tuile temporaire créée depuis le Dispatch (renfort LSES…).
    is_temporary: bool = False
    account_user_id: int | None
    account_username: str | None = None
    grade_id: int | None = None
    grade_name: str | None = None
    grade_level: int | None = None
    grade_color: str | None = None
    grade_is_direction: bool = False
    grade_permissions: list[str] = Field(default_factory=list)
    created_at: datetime
    updated_at: datetime

    @field_validator("competencies", mode="before")
    @classmethod
    def _parse_employee_competencies(cls, value):
        if isinstance(value, str):
            import json

            try:
                parsed = json.loads(value)
                return parsed if isinstance(parsed, list) else []
            except (TypeError, ValueError):
                return []
        return value if isinstance(value, list) else []


class EmployeeCreateRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    first_name: str = Field(max_length=64)
    last_name: str = Field(default="", max_length=64)
    phone: str | None = Field(default=None, max_length=20)
    email: str | None = Field(default=None, max_length=254)
    arrival_date: date | None = None
    gender: Literal["homme", "femme", "autre"] | None = None
    birth_date: date | None = None
    diploma: bool = False
    boat_license: bool = False
    boat_license_date: date | None = None
    helicopter_license: bool = False
    helicopter_license_date: date | None = None
    competencies: list[str] = Field(default_factory=list, max_length=20)
    grade_id: int | None = None
    account_user_id: int | None = None

    @field_validator("first_name", "last_name")
    @classmethod
    def _trim_employee_name(cls, value: str, info: ValidationInfo) -> str:
        trimmed = value.strip()
        if not trimmed and info.field_name == "first_name":
            raise ValueError("Le prénom est obligatoire.")
        return trimmed

    @field_validator("competencies")
    @classmethod
    def _clean_competencies(cls, value: list[str]) -> list[str]:
        cleaned = [item.strip() for item in value if item.strip()]
        if any(len(item) > 40 for item in cleaned):
            raise ValueError("Chaque compétence doit faire 40 caractères maximum.")
        return list(dict.fromkeys(cleaned))

    @field_validator("phone")
    @classmethod
    def _validate_employee_phone(cls, value: str | None) -> str | None:
        trimmed = value.strip() if value else ""
        if trimmed and not _PHONE_PATTERN.match(trimmed):
            raise ValueError("Numéro de téléphone invalide.")
        return trimmed or None

    @field_validator("email")
    @classmethod
    def _validate_employee_email(cls, value: str | None) -> str | None:
        trimmed = value.strip() if value else ""
        if not trimmed:
            return None
        if not re.fullmatch(r"[^@\s]+@[^@\s]+\.[^@\s]+", trimmed):
            raise ValueError("Adresse e-mail invalide.")
        return trimmed


class EmployeeUpdateRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    first_name: str | None = Field(default=None, max_length=64)
    last_name: str | None = Field(default=None, max_length=64)
    phone: str | None = Field(default=None, max_length=20)
    email: str | None = Field(default=None, max_length=254)
    arrival_date: date | None = None
    gender: Literal["homme", "femme", "autre"] | None = None
    birth_date: date | None = None
    diploma: bool | None = None
    boat_license: bool | None = None
    boat_license_date: date | None = None
    helicopter_license: bool | None = None
    helicopter_license_date: date | None = None
    competencies: list[str] | None = Field(default=None, max_length=20)
    is_active: bool | None = None
    grade_id: int | None = None
    account_user_id: int | None = None
    display_name: str | None = Field(default=None, max_length=64)

    @field_validator("first_name", "last_name")
    @classmethod
    def _trim_updated_employee_name(
        cls, value: str | None, info: ValidationInfo
    ) -> str | None:
        if value is None:
            return None
        trimmed = value.strip()
        if not trimmed and info.field_name == "first_name":
            raise ValueError("Le prénom ne peut pas être vide.")
        return trimmed

    @field_validator("display_name")
    @classmethod
    def _trim_updated_display_name(cls, value: str | None) -> str | None:
        if value is None:
            return None
        trimmed = value.strip()
        return trimmed or None

    @field_validator("competencies")
    @classmethod
    def _clean_updated_competencies(cls, value: list[str] | None) -> list[str] | None:
        if value is None:
            return None
        cleaned = [item.strip() for item in value if item.strip()]
        if any(len(item) > 40 for item in cleaned):
            raise ValueError("Chaque compétence doit faire 40 caractères maximum.")
        return list(dict.fromkeys(cleaned))

    @field_validator("phone")
    @classmethod
    def _validate_updated_employee_phone(cls, value: str | None) -> str | None:
        trimmed = value.strip() if value else ""
        if trimmed and not _PHONE_PATTERN.match(trimmed):
            raise ValueError("Numéro de téléphone invalide.")
        return trimmed or None

    @field_validator("email")
    @classmethod
    def _validate_updated_employee_email(cls, value: str | None) -> str | None:
        trimmed = value.strip() if value else ""
        if not trimmed:
            return None
        if not re.fullmatch(r"[^@\s]+@[^@\s]+\.[^@\s]+", trimmed):
            raise ValueError("Adresse e-mail invalide.")
        return trimmed


class EmployeeAccountLinkRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    account_user_id: int | None


class RoleOut(BaseModel):
    id: int
    name: str
    pages: list[str]
    permissions: list[str]
    # « Spectateur » : Dispatch et Hôpital en lecture seule, sans page ni permission.
    read_only: bool = False
    users_count: int


class RoleCreateRequest(BaseModel):
    name: str = Field(min_length=1, max_length=64)
    pages: list[str] = Field(default_factory=list)
    permissions: list[str] = Field(default_factory=list)
    read_only: bool = False

    @field_validator("name")
    @classmethod
    def _trim_role_name(cls, value: str) -> str:
        trimmed = value.strip()
        if not trimmed:
            raise ValueError("Le nom du rôle est obligatoire.")
        return trimmed


class RoleUpdateRequest(BaseModel):
    name: str | None = Field(default=None, min_length=1, max_length=64)
    pages: list[str] | None = None
    permissions: list[str] | None = None
    read_only: bool | None = None

    @field_validator("name")
    @classmethod
    def _trim_updated_role_name(cls, value: str | None) -> str | None:
        if value is None:
            return None
        trimmed = value.strip()
        if not trimmed:
            raise ValueError("Le nom du rôle est obligatoire.")
        return trimmed


class GradeOut(BaseModel):
    id: int
    name: str
    level: int
    color: str
    permissions: list[str]
    is_direction: bool
    google_sheets_info_enabled: bool = False
    is_trial: bool
    is_training: bool
    employees_count: int
    # Grade de la Direction (= is_direction) : super-admin par son grade
    # (services/service_chief).
    is_service_chief: bool = False


class GradeOption(BaseModel):
    id: int
    name: str
    level: int
    color: str


class GradeCreateRequest(BaseModel):
    name: str = Field(min_length=1, max_length=64)
    level: int = Field(ge=1)
    color: str = Field(default="#46996d", pattern=r"^#[0-9A-Fa-f]{6}$")
    permissions: list[str] = Field(default_factory=list, max_length=32)
    is_direction: bool = False
    google_sheets_info_enabled: bool = False
    is_trial: bool = False
    is_training: bool = False

    @field_validator("name")
    @classmethod
    def _trim_grade_name(cls, value: str) -> str:
        trimmed = value.strip()
        if not trimmed:
            raise ValueError("Le nom du grade est obligatoire.")
        return trimmed


class GradeUpdateRequest(BaseModel):
    name: str | None = Field(default=None, min_length=1, max_length=64)
    level: int | None = Field(default=None, ge=1)
    color: str = Field(default="#46996d", pattern=r"^#[0-9A-Fa-f]{6}$")
    permissions: list[str] | None = Field(default=None, max_length=32)
    is_direction: bool | None = None
    google_sheets_info_enabled: bool | None = None
    is_trial: bool | None = None
    is_training: bool | None = None

    @field_validator("name")
    @classmethod
    def _trim_updated_grade_name(cls, value: str | None) -> str | None:
        if value is None:
            return None
        trimmed = value.strip()
        if not trimmed:
            raise ValueError("Le nom du grade est obligatoire.")
        return trimmed


class UserRoleUpdateRequest(BaseModel):
    role_id: int | None = None


class SuperAdminUpdateRequest(BaseModel):
    is_super_admin: bool


class SuperAdminAccountOut(BaseModel):
    """Compte de l'onglet Super-admins (page Direction)."""

    id: int
    name: str
    discord_username: str
    discord_avatar: str | None
    # Tuile liée au compte, s'il y en a une.
    employee_name: str | None
    grade_name: str | None
    grade_color: str | None
    # Statut du compte, donné ou retiré dans l'onglet.
    is_super_admin: bool
    # Direction : super-admin par son grade, même sans le statut.
    is_service_chief: bool
    # Le compte connecté : son propre statut ne se change pas.
    is_self: bool
    # Rôles Discord spéciaux : super-admin automatique via le .env.
    is_dev: bool = False
    is_staff_21: bool = False


class DirectionSuperAdminsOut(BaseModel):
    accounts: list[SuperAdminAccountOut]
    # Grades de la Direction et nombre d'employés actifs qui en ont un.
    direction_grade_names: list[str] = Field(default_factory=list)
    chief_count: int


class SuperAdminToggleRequest(BaseModel):
    enabled: bool


class ProfileTrainingOut(BaseModel):
    """Formation de Pôles & Spé tenue par l'employé, avec ou sans emoji."""

    id: int
    name: str
    emoji: str | None
    # « pole » ou « specialty ».
    category: str
    # « lead » (Responsable), « second », « validated » (Validé) ou « in_progress » (En cours).
    status: str


class EmployeeProfileOut(BaseModel):
    """Fenêtre « Détail » d'une tuile (double-clic au Dispatch), visible par tout compte validé."""

    id: int
    first_name: str
    last_name: str
    display_name: str | None
    phone: str | None
    birth_date: date | None
    age: int | None
    grade_name: str | None
    grade_color: str | None
    competencies: list[str]
    # Image de profil du compte lié à la tuile ; absente : les initiales.
    avatar_url: str | None
    # Description du compte lié à la tuile.
    profile_message: str | None
    trainings: list[ProfileTrainingOut]
    astreinte_validated: bool = False
    can_validate_astreinte: bool = False


PROFILE_MESSAGE_MAX_LENGTH = 255
# Comme pour le nom de tuile, sauf le retour à la ligne, permis dans le message.
_PROFILE_MESSAGE_FORBIDDEN = re.compile(
    "[\u0000-\u0009\u000b-\u001f\u007f-\u009f‪-‮⁦-⁩]"
)


class ProfileMessageUpdateRequest(BaseModel):
    """Description du compte connecté ; vide ou absente : pas de description."""

    model_config = ConfigDict(extra="forbid")

    message: str | None = Field(default=None, max_length=1024)

    @field_validator("message")
    @classmethod
    def clean_message(cls, value: str | None) -> str | None:
        if value is None:
            return None
        value = value.replace("\r\n", "\n").replace("\r", "\n").replace("\t", " ")
        if _PROFILE_MESSAGE_FORBIDDEN.search(value):
            raise ValueError("La description contient un caractère non autorisé.")
        lines = [line.rstrip() for line in value.split("\n")]
        value = re.sub(r"\n{3,}", "\n\n", "\n".join(lines)).strip()
        if len(value) > PROFILE_MESSAGE_MAX_LENGTH:
            raise ValueError(
                f"{PROFILE_MESSAGE_MAX_LENGTH} caractères au plus (un emoji en compte parfois plusieurs)."
            )
        return value or None


class ProfileMessageOut(BaseModel):
    profile_message: str | None


class AvatarOut(BaseModel):
    """Image de profil du compte connecté, après envoi ou retrait."""

    avatar_url: str | None


TILE_NAME_MAX_LENGTH = 24
# Caractères de contrôle et d'inversion du sens du texte : ils casseraient
# l'affichage de la tuile. Le liant des emojis composés (U+200D) reste permis.
_TILE_NAME_FORBIDDEN = re.compile(
    "[\u0000-\u001f\u007f-\u009f‪-‮⁦-⁩]"
)


class MyTileUpdateRequest(BaseModel):
    """Nom affiché sur la tuile du compte connecté ; vide ou absent : le prénom."""

    model_config = ConfigDict(extra="forbid")

    display_name: str | None = Field(default=None, max_length=64)

    @field_validator("display_name")
    @classmethod
    def clean_display_name(cls, value: str | None) -> str | None:
        if value is None:
            return None
        if _TILE_NAME_FORBIDDEN.search(value):
            raise ValueError("Le nom contient un caractère non autorisé.")
        value = " ".join(value.split())
        if len(value) > TILE_NAME_MAX_LENGTH:
            raise ValueError(
                f"{TILE_NAME_MAX_LENGTH} caractères au plus (un emoji en compte parfois plusieurs)."
            )
        return value or None


class AdminUserOut(BaseModel):
    id: int
    discord_username: str
    first_name: str | None
    last_name: str | None
    status: str
    role_ids: list[int]
    role_names: list[str]
    is_super_admin: bool
    super_admin_enabled: bool = True
    # Direction (grade « Fait partie de la Direction ») : super-admin par son grade.
    is_service_chief: bool = False
    # Rôles Discord spéciaux : super-admin automatique via le .env.
    is_dev: bool = False
    is_staff_21: bool = False
    created_at: datetime


class AdminUserRolesUpdateRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    role_ids: list[int] = Field(default_factory=list)


class AdminUserStatusUpdateRequest(BaseModel):
    is_active: bool


class ApplicationSettingsOut(BaseModel):
    registration_open: bool
    astreinte_alert_delay_minutes: int
    astreinte_fin_alert_delay_minutes: int
    astreinte_to_fin_alert_delay_minutes: int
    astreinte_fin_alert_enabled: bool = True
    astreinte_to_fin_alert_enabled: bool = True
    astreinte_alert_enabled: bool = True


class ApplicationSettingsUpdateRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    registration_open: bool
    astreinte_alert_delay_minutes: int = Field(ge=0)
    astreinte_fin_alert_delay_minutes: int = Field(ge=0)
    astreinte_to_fin_alert_delay_minutes: int = Field(default=15, ge=0)
    astreinte_fin_alert_enabled: bool = True
    astreinte_to_fin_alert_enabled: bool = True
    astreinte_alert_enabled: bool = True


class StormSettingsOut(BaseModel):
    """Tempête automatique du Dispatch : `time` (HH:MM) dans le fuseau `timezone`."""

    enabled: bool
    time: str
    timezone: str
    next_storm_at: datetime | None


class StormSettingsUpdateRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    enabled: bool
    time: str = Field(pattern=r"^([01]\d|2[0-3]):[0-5]\d$")


# --- Google Sheets configuration ---


class GoogleSheetsConfigOut(BaseModel):
    """Configuration Google Sheets retournée au frontend (sans données sensibles)."""

    configured: bool
    enabled: bool = False
    spreadsheet_id: str
    sheet_name: str
    timeout_seconds: int = 15
    service_account_configured: bool
    connection_status: str  # "connecté", "erreur", "non_configuré"
    connection_error: str | None = None

    # Configuration de lecture (disponibilités LSES/BCES/SAFD), stockée séparément.
    read_enabled: bool = False
    read_spreadsheet_id: str = ""
    read_sheet_name: str = ""
    read_lses_cell: str = "B3"
    read_safd_cell: str = "D3"

    # Configuration d'écriture (statut Dispatch), stockée séparément.
    write_name_cell: str = "A1"
    write_phone_cell: str = "B1"
    write_hospital_cell: str = "C1"
    write_info_cell: str = "D1"
    write_info_text: str = ""
    write_info_auto_text: str = "En service : {grade}."


class GoogleSheetsConfigUpdateRequest(BaseModel):
    spreadsheet_id: str = ""
    sheet_name: str = ""
    enabled: bool = False
    timeout_seconds: int = 15

    # Configuration de lecture (disponibilités LSES/BCES/SAFD), stockée séparément.
    read_spreadsheet_id: str = ""
    read_sheet_name: str = ""
    read_lses_cell: str = "B3"
    read_safd_cell: str = "D3"
    read_enabled: bool = False

    # Configuration d'écriture (statut Dispatch), stockée séparément.
    write_name_cell: str = "A1"
    write_phone_cell: str = "B1"
    write_hospital_cell: str = "C1"
    write_info_cell: str = "D1"
    write_info_text: str = ""
    write_info_auto_text: str = Field(
        default="En service : {grade}.", max_length=500
    )


class BloodSheetConfigUpdateRequest(BaseModel):
    """Poches de sang → Google Sheets (même compte de service que le reste)."""

    enabled: bool = False
    spreadsheet_id: str = Field(default="", max_length=200)
    sheet_name: str = Field(default="", max_length=100)
    updated_cell: str = Field(default="D2", max_length=12)
    usable_cell: str = Field(default="D4", max_length=12)
    list_range: str = Field(default="D7:E45", max_length=25)
    # Titres écrits automatiquement ; vide : rien n'est écrit.
    updated_label_cell: str = Field(default="D1", max_length=12)
    usable_label_cell: str = Field(default="D3", max_length=12)
    title_cell: str = Field(default="D5", max_length=12)
    # Deux cellules côte à côte : « Date » puis « Quantité ».
    header_range: str = Field(default="D6:E6", max_length=25)


class BloodSheetConfigOut(BloodSheetConfigUpdateRequest):
    last_synced_at: datetime | None = None
    last_error: str | None = None
    # Lots non périmés qui ne tenaient pas dans la plage de la liste.
    truncated: int = 0


class GoogleSheetsServiceAccountUploadRequest(BaseModel):
    """Corps de la requête d'upload du JSON du compte de service (multipart, pas de JSON)."""


class GoogleSheetsTestResponse(BaseModel):
    connected: bool
    error: str | None = None
    spreadsheet_title: str | None = None
    sheet_names: list[str] = []
    target_sheet_found: bool = False


# « radio » : fréquence BCES ; « shared » : fréquence commune, partagée avec les autres services.
FrequencyKind = Literal["radio", "shared"]


class FrequencyBounds(BaseModel):
    """Bornes incluses ; `None` tant qu'elles n'ont pas été réglées dans Paramètres."""

    min: int | None = None
    max: int | None = None


class FrequencySettingOut(FrequencyBounds):
    kind: FrequencyKind
    # `None` tant qu'aucune fréquence n'a été réglée ou tirée.
    current: str | None = None


class FrequencySettingUpdateRequest(BaseModel):
    # Facultatives : si absentes, les bornes existantes sont conservées.
    min: int | None = Field(default=None, ge=0, le=99999)
    # Facultative : vide, la fréquence reste « Aucune » jusqu'au premier tirage.
    current: int | None = Field(default=None, ge=0, le=99999)
    max: int | None = Field(default=None, ge=0, le=99999)

    @model_validator(mode="after")
    def _ordered(self) -> "FrequencySettingUpdateRequest":
        if self.min is not None and self.max is not None and self.min > self.max:
            raise ValueError(
                "La borne basse doit être inférieure ou égale à la borne haute."
            )
        if (
            self.current is not None
            and self.min is not None
            and self.max is not None
            and not self.min <= self.current <= self.max
        ):
            raise ValueError("La fréquence doit être comprise entre les deux bornes.")
        return self


class PendingUserItem(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: int
    discord_id: str
    discord_username: str
    discord_avatar: str | None
    prenom_rp: str | None
    nom_rp: str | None
    phone: str | None
    created_at: datetime

    @field_validator("created_at", mode="before")
    @classmethod
    def _ensure_utc(cls, value):
        if isinstance(value, datetime) and value.tzinfo is None:
            return value.replace(tzinfo=UTC)
        return value


class PendingListResponse(BaseModel):
    users: list[PendingUserItem]
    count: int


# --- Dispatch schemas ---


class AssignmentOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: int
    slot_id: int
    employee_id: int
    order: int
    created_at: datetime
    astreinte_fin_from_astreinte: bool = False

    @field_validator("created_at", mode="before")
    @classmethod
    def _ensure_utc(cls, value):
        if isinstance(value, datetime) and value.tzinfo is None:
            return value.replace(tzinfo=UTC)
        return value


class SlotOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: int
    kind: str
    title: str | None
    status: str | None
    zip_code: str | None
    # Salle d'une consultation (« room:<id> » ou « bed:<id> »).
    consultation_room: str | None = None
    location: str | None
    type_label: str | None
    order: int
    assignments: list[AssignmentOut] = []
    created_at: datetime
    updated_at: datetime

    @field_validator("created_at", "updated_at", mode="before")
    @classmethod
    def _ensure_utc(cls, value):
        if isinstance(value, datetime) and value.tzinfo is None:
            return value.replace(tzinfo=UTC)
        return value


class SlotCreateRequest(BaseModel):
    kind: str = Field(pattern=r"^(intervention|consultation)$")


class SlotUpdateRequest(BaseModel):
    title: str | None = Field(default=None, max_length=64)
    status: str | None = Field(default=None, max_length=32)
    zip_code: str | None = Field(default=None, max_length=16)
    consultation_room: str | None = Field(default=None, max_length=32)
    location: str | None = Field(default=None, max_length=64)
    type_label: str | None = Field(default=None, max_length=32)


class AssignRequest(BaseModel):
    employee_id: int


class RadioOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: int
    serial: str
    employee_id: int | None
    is_on: bool
    is_loading: bool
    is_direction: bool
    order: int
    updated_at: datetime

    @field_validator("updated_at", mode="before")
    @classmethod
    def _ensure_utc(cls, value):
        if isinstance(value, datetime) and value.tzinfo is None:
            return value.replace(tzinfo=UTC)
        return value


@overload
def _clean_serial(value: str) -> str: ...


@overload
def _clean_serial(value: None) -> None: ...


@overload
def _clean_serial(value: str | None) -> str | None: ...


def _clean_serial(value: str | None) -> str | None:
    if value is None:
        return None
    value = value.strip()
    if not value:
        raise ValueError("Le numéro de série est obligatoire.")
    return value


def mask_serial(serial: str) -> str:
    """Numéro affiché sur le Dispatch : les 2 premiers caractères, le reste en X."""
    return serial[:2] + "X" * max(len(serial) - 2, 0)


class RadioUpdateRequest(BaseModel):
    """Modifications possibles depuis le Dispatch : porteur et état.

    États : ON (`is_on`), Indisponible (`is_loading` : en service mais
    indisponible à la radio) ou OFF (ni l'un ni l'autre).
    """

    employee_id: int | None = None
    is_on: bool | None = None
    is_loading: bool | None = None


class DirectionRadioOut(BaseModel):
    id: int
    serial: str
    employee_id: int | None
    employee_name: str | None
    is_on: bool
    is_loading: bool
    # Porteur membre de la Direction (selon son grade) : radio Direction.
    is_direction: bool


class DirectionRadioCreateRequest(BaseModel):
    serial: str = Field(min_length=1, max_length=16)

    @field_validator("serial")
    @classmethod
    def _serial(cls, value: str) -> str:
        return _clean_serial(value)


class DirectionRadioUpdateRequest(BaseModel):
    serial: str | None = Field(default=None, max_length=16)

    @field_validator("serial")
    @classmethod
    def _serial(cls, value: str | None) -> str | None:
        return _clean_serial(value)


class StateOut(BaseModel):
    hospital_status: str
    lses_status: str
    safd_status: str
    # `None` tant qu'aucune fréquence n'a été réglée ou tirée (« Aucune » sur le Dispatch).
    freq_bces: str | None = None
    freq_shared: str | None = None
    radio_codes: str
    updated_at: datetime

    model_config = ConfigDict(from_attributes=True)

    @field_validator("updated_at", mode="before")
    @classmethod
    def _ensure_utc(cls, value):
        if isinstance(value, datetime) and value.tzinfo is None:
            return value.replace(tzinfo=UTC)
        return value


class StateUpdateRequest(BaseModel):
    hospital_status: str | None = Field(default=None, pattern=r"^(ouvert|ferme|nuit)$")
    # lses_status / safd_status : pilotés par le Google Sheet (status_sync.py)
    radio_codes: str | None = Field(default=None, max_length=2000)


class DispatchNoteUpdateRequest(BaseModel):
    content: str = Field(max_length=10000)


# --- Flotte de véhicules ---


@overload
def _clean_required(value: str, label: str) -> str: ...


@overload
def _clean_required(value: None, label: str) -> None: ...


@overload
def _clean_required(value: str | None, label: str) -> str | None: ...


def _clean_required(value: str | None, label: str) -> str | None:
    if value is None:
        return None
    value = value.strip()
    if not value:
        raise ValueError(f"{label} est obligatoire.")
    return value


def _clean_plate(value: str | None) -> str | None:
    if value is None:
        return None
    value = value.strip().upper()
    return value or None


def _clean_optional(value: str | None) -> str | None:
    if value is None:
        return None
    return value.strip() or None


class VehicleOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: int
    name: str
    plate: str | None
    model: str | None = None


class VehicleCreateRequest(BaseModel):
    name: str = Field(min_length=1, max_length=64)
    plate: str | None = Field(default=None, max_length=16)
    model: str | None = Field(default=None, max_length=64)

    @field_validator("name")
    @classmethod
    def _name(cls, value: str) -> str:
        return _clean_required(value, "Le nom du véhicule")

    @field_validator("plate")
    @classmethod
    def _plate(cls, value: str | None) -> str | None:
        return _clean_plate(value)

    @field_validator("model")
    @classmethod
    def _model(cls, value: str | None) -> str | None:
        return _clean_optional(value)


class VehicleUpdateRequest(BaseModel):
    name: str | None = Field(default=None, min_length=1, max_length=64)
    plate: str | None = Field(default=None, max_length=16)
    model: str | None = Field(default=None, max_length=64)

    @field_validator("name")
    @classmethod
    def _name(cls, value: str | None) -> str | None:
        return _clean_required(value, "Le nom du véhicule")

    @field_validator("plate")
    @classmethod
    def _plate(cls, value: str | None) -> str | None:
        return _clean_plate(value)

    @field_validator("model")
    @classmethod
    def _model(cls, value: str | None) -> str | None:
        return _clean_optional(value)


class VehicleImportRequest(BaseModel):
    """Liste complète du garage : le catalogue devient exactement cette liste."""

    vehicles: list[VehicleCreateRequest] = Field(max_length=500)


class VehicleImportResult(BaseModel):
    created: int
    updated: int
    deleted: int
    vehicles: list[VehicleOut]


class ParkingSpotOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: int
    name: str


class ParkingSpotRequest(BaseModel):
    name: str = Field(min_length=1, max_length=64)

    @field_validator("name")
    @classmethod
    def _name(cls, value: str) -> str:
        return _clean_required(value, "Le nom de l’emplacement")


class FleetEntryOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: int
    vehicle_id: int | None
    location: str
    note: str
    order: int


class FleetEntryUpdateRequest(BaseModel):
    vehicle_id: int | None = None
    location: str | None = Field(default=None, max_length=64)
    note: str | None = Field(default=None, max_length=500)

    @field_validator("location", "note")
    @classmethod
    def _strip(cls, value: str | None) -> str | None:
        return value.strip() if value is not None else None


class DispatchSnapshot(BaseModel):
    slots: list[SlotOut]
    radios: list[RadioOut]
    state: StateOut
    note: str = ""
    fleet: list[FleetEntryOut] = Field(default_factory=list)
    vehicles: list[VehicleOut] = Field(default_factory=list)
    parking_spots: list[ParkingSpotOut] = Field(default_factory=list)
    # Statuts d'intervention proposés, gérés dans Administration.
    statuses: list["InterventionStatusOut"] = Field(default_factory=list)
    # Ordre des cartes d'intervention par type de statut, réglé dans Administration.
    card_order: list[str] = Field(
        default_factory=lambda: ["status", "consultation", "appointment", "training"]
    )
    # Salles proposées aux consultations : chambres et lits cochés « Lieu de consultation ».
    consultation_rooms: list["ConsultationRoomOut"] = Field(default_factory=list)
    # Bornes des fréquences, pour le message de confirmation du tirage aléatoire.
    frequency_bounds: dict[FrequencyKind, FrequencyBounds] = Field(default_factory=dict)
    astreinte_alert_delay_minutes: int = 15
    astreinte_fin_alert_delay_minutes: int = 45
    astreinte_to_fin_alert_delay_minutes: int = 15
    astreinte_fin_alert_enabled: bool = True
    astreinte_to_fin_alert_enabled: bool = True
    astreinte_alert_enabled: bool = True


class DispatchResetRequest(BaseModel):
    delete_interventions: bool = False


class MessageResponse(BaseModel):
    message: str


class AgendaCalendarCreate(BaseModel):
    name: str = Field(min_length=1, max_length=60)
    color: str = Field(default="#58ad7b", pattern=r"^#[0-9A-Fa-f]{6}$")

    @field_validator("name")
    @classmethod
    def _trim_calendar_name(cls, value: str) -> str:
        value = value.strip()
        if not value:
            raise ValueError("Donnez un nom à l’agenda.")
        return value


class AgendaCalendarUpdate(BaseModel):
    name: str | None = Field(default=None, min_length=1, max_length=60)
    color: str | None = Field(default=None, pattern=r"^#[0-9A-Fa-f]{6}$")

    @field_validator("name")
    @classmethod
    def _trim_calendar_name(cls, value: str | None) -> str | None:
        if value is None:
            return None
        value = value.strip()
        if not value:
            raise ValueError("Donnez un nom à l’agenda.")
        return value


class AgendaCalendarOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)
    id: int
    name: str
    color: str
    position: int
    event_count: int = 0


class AgendaCalendarList(BaseModel):
    calendars: list[AgendaCalendarOut]
    can_manage: bool


class AgendaEventCreate(BaseModel):
    title: str = Field(min_length=1, max_length=120)
    calendar_id: int | None = None
    starts_at: datetime
    ends_at: datetime | None = None
    all_day: bool = False
    location: str | None = Field(default=None, max_length=255)
    description: str | None = Field(default=None, max_length=2000)
    color: str = Field(default="#46996d", pattern=r"^#[0-9A-Fa-f]{6}$")


class AgendaEventUpdate(BaseModel):
    title: str | None = Field(default=None, min_length=1, max_length=120)
    calendar_id: int | None = None
    starts_at: datetime | None = None
    ends_at: datetime | None = None
    all_day: bool | None = None
    location: str | None = Field(default=None, max_length=255)
    description: str | None = Field(default=None, max_length=2000)
    color: str | None = Field(default=None, pattern=r"^#[0-9A-Fa-f]{6}$")


class AgendaEventOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)
    id: int
    calendar_id: int | None = None
    title: str
    starts_at: datetime
    ends_at: datetime | None
    all_day: bool = False
    location: str | None = None
    description: str | None
    color: str
    created_at: datetime
    updated_at: datetime
    is_automatic: bool = False


class MorgueEntryCreate(BaseModel):
    model_config = ConfigDict(extra="forbid")

    death_date: date
    identity: str = Field(default="", max_length=120)
    affiliation: str = Field(default="", max_length=64)
    info_shareable: bool = False
    emergency_contacts: str = Field(default="", max_length=500)

    @field_validator("identity", "affiliation", "emergency_contacts")
    @classmethod
    def _trim_morgue_text(cls, value: str) -> str:
        return value.strip()


class MorgueEntryUpdate(BaseModel):
    """La récupération se renseigne après l'ajout, depuis la case. L'autopsie et le
    légiste passent par `MorgueAutopsyRequest`, réservé aux légistes et à la Direction.
    """

    model_config = ConfigDict(extra="forbid")

    death_date: date | None = None
    identity: str | None = Field(default=None, max_length=120)
    affiliation: str | None = Field(default=None, max_length=64)
    info_shareable: bool | None = None
    emergency_contacts: str | None = Field(default=None, max_length=500)
    recoverable: bool | None = None

    @field_validator("identity", "affiliation", "emergency_contacts")
    @classmethod
    def _trim_morgue_text(cls, value: str | None) -> str | None:
        return value.strip() if value is not None else None

    @field_validator("death_date", "info_shareable", "recoverable")
    @classmethod
    def _required_when_sent(cls, value, info: ValidationInfo):
        if value is None:
            raise ValueError(f"Le champ {info.field_name} ne peut pas être vide.")
        return value


class MorgueAutopsyRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    done: bool


class MorgueExaminerRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    examiner_id: int | None = None


class MorgueExaminerOut(BaseModel):
    id: int
    name: str


class MorgueEntryOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: int
    death_date: date
    identity: str
    affiliation: str
    info_shareable: bool
    autopsy_done: bool
    examiner_id: int | None
    examiner_name: str | None = None
    emergency_contacts: str
    recoverable: bool
    incinerated_at: datetime | None
    coffined_at: datetime | None
    created_at: datetime
    updated_at: datetime


class MorgueOut(BaseModel):
    entries: list[MorgueEntryOut]
    examiners: list[MorgueExaminerOut]
    can_manage_autopsy: bool
    # Médecin légiste : incinération et mise en cercueil.
    is_forensic: bool
    # Groupes proposés pour l'appartenance (liste non exhaustive), avec leur couleur.
    groups: list["AffiliationGroupOut"]


class HospitalRoomRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    name: str = Field(min_length=1, max_length=64)
    # Absents : inchangés (et faux pour une nouvelle chambre).
    is_place: bool | None = None
    is_consultation: bool | None = None
    color: str | None = None

    @field_validator("name")
    @classmethod
    def _room_name(cls, value: str) -> str:
        return _clean_required(value, "Le nom de la chambre")

    @field_validator("color")
    @classmethod
    def _room_color(cls, value: str | None) -> str | None:
        return _optional_color(value)


class HospitalBedRenameRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    label: str = Field(min_length=1, max_length=32)
    # Absents : inchangés.
    is_place: bool | None = None
    is_consultation: bool | None = None
    color: str | None = None

    @field_validator("label")
    @classmethod
    def _bed_label(cls, value: str) -> str:
        return _clean_required(value, "Le nom du lit")

    @field_validator("color")
    @classmethod
    def _bed_color(cls, value: str | None) -> str | None:
        return _optional_color(value)


class HospitalBedReasonRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    name: str = Field(min_length=1, max_length=64)

    @field_validator("name")
    @classmethod
    def _reason_name(cls, value: str) -> str:
        return _clean_required(value, "La raison")


class HospitalBedReasonColorRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    color: str | None = None

    @field_validator("color")
    @classmethod
    def _reason_color(cls, value: str | None) -> str | None:
        return _optional_color(value)


PoliceStatus = Literal["none", "to_notify", "notified"]


class HospitalPatientRequest(BaseModel):
    """Affectation d'un patient à un lit, ou mise à jour de sa fiche."""

    model_config = ConfigDict(extra="forbid")

    patient_name: str = Field(min_length=1, max_length=120)
    assigned_by: str | None = Field(default=None, max_length=120)
    accident: str = Field(default="", max_length=200)
    arrival_date: date
    police_status: PoliceStatus = "none"
    reason: str = Field(default="", max_length=64)

    @field_validator("patient_name")
    @classmethod
    def _patient_name(cls, value: str) -> str:
        return _clean_required(value, "Le nom du patient")

    @field_validator("accident", "reason")
    @classmethod
    def _trim_patient_text(cls, value: str) -> str:
        return value.strip()


class HospitalBedFlagsRequest(BaseModel):
    """Soins et forces de l'ordre, changés d'un clic sur la case du lit."""

    model_config = ConfigDict(extra="forbid")

    care_done: bool | None = None
    police_status: PoliceStatus | None = None

    @field_validator("care_done", "police_status")
    @classmethod
    def _flag_required_when_sent(cls, value, info: ValidationInfo):
        if value is None:
            raise ValueError(f"Le champ {info.field_name} ne peut pas être vide.")
        return value


class HospitalBedOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: int
    room_id: int
    label: str
    is_place: bool = False
    is_consultation: bool = False
    color: str | None = None
    patient_name: str | None
    assigned_by: str | None
    accident: str
    arrival_date: date | None
    care_done: bool
    police_status: PoliceStatus
    reason: str


class HospitalRoomOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: int
    name: str
    is_place: bool = False
    is_consultation: bool = False
    color: str | None = None
    beds: list[HospitalBedOut]


class HospitalBedReasonOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: int
    name: str
    color: str | None = None


class HospitalRoomsOut(BaseModel):
    rooms: list[HospitalRoomOut]
    reasons: list[HospitalBedReasonOut]
    can_manage: bool


# --- Statuts d'intervention ---


_HEX_COLOR = re.compile(r"^#[0-9a-fA-F]{6}$")


def _optional_color(value: str | None) -> str | None:
    """Couleur facultative « #rrggbb » (statut, groupe) : vide = aucune couleur."""
    if value is None or not value.strip():
        return None
    if not _HEX_COLOR.match(value.strip()):
        raise ValueError("La couleur doit être au format #rrggbb.")
    return value.strip().lower()


# Statut (Patrouille, Inter…) ou lieu (BCES, Zombie…) : les statuts passent en premier.
InterventionStatusKind = Literal[
    "status", "appointment", "training", "place", "consultation"
]


class InterventionStatusOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: int
    key: str
    label: str
    emoji: str
    color: str | None
    is_primo: bool
    kind: InterventionStatusKind


InterventionCardCategory = Literal["status", "consultation", "appointment", "training"]


class InterventionCardOrder(BaseModel):
    """Ordre des cartes du Dispatch : « status » regroupe les Inter (statut ou lieu)."""

    model_config = ConfigDict(extra="forbid")

    order: list[InterventionCardCategory] = Field(min_length=1, max_length=4)


class ConsultationRoomOut(BaseModel):
    """Salle proposée à une intervention en consultation."""

    key: str
    label: str


class InterventionStatusRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    label: str = Field(min_length=1, max_length=64)
    emoji: str = Field(default="", max_length=16)
    color: str | None = None
    is_primo: bool = False
    kind: InterventionStatusKind = "status"

    @field_validator("label")
    @classmethod
    def _status_label(cls, value: str) -> str:
        return _clean_required(value, "Le libellé du statut")

    @field_validator("emoji")
    @classmethod
    def _status_emoji(cls, value: str) -> str:
        return value.strip()

    @field_validator("color")
    @classmethod
    def _status_color(cls, value: str | None) -> str | None:
        return _optional_color(value)


# --- Groupes (appartenance) ---


class AffiliationGroupOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: int
    name: str
    color: str | None


MorgueOut.model_rebuild()


class AffiliationGroupRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    name: str = Field(min_length=1, max_length=64)
    color: str | None = None

    @field_validator("name")
    @classmethod
    def _name(cls, value: str) -> str:
        return _clean_required(value, "Le nom du groupe")

    @field_validator("color")
    @classmethod
    def _group_color(cls, value: str | None) -> str | None:
        return _optional_color(value)


# --- Gestion de crise ---


class CrisisTeamRequest(BaseModel):
    """Remplace l'équipe : le Primo Intervenant (ou aucun) et les agents qui l'assistent."""

    model_config = ConfigDict(extra="forbid")

    primo_id: int | None = None
    helper_ids: list[int] = Field(default_factory=list)


class CrisisZipRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    zip_code: str | None = Field(default=None, max_length=16)

    @field_validator("zip_code")
    @classmethod
    def _zip(cls, value: str | None) -> str | None:
        return (value or "").strip() or None


_CRISIS_TEXT_FIELDS = (
    "full_name",
    "affiliation",
    "injuries",
    "repatriating_doctor",
    "treating_doctor",
)


class CrisisVictimCreate(BaseModel):
    model_config = ConfigDict(extra="forbid")

    full_name: str = Field(default="", max_length=120)
    affiliation: str = Field(default="", max_length=64)
    coma: bool = False
    severe: bool = False
    unconscious: bool = False
    injuries: str = Field(default="", max_length=500)

    @field_validator("full_name", "affiliation", "injuries")
    @classmethod
    def _trim_crisis_text(cls, value: str) -> str:
        return value.strip()


class CrisisVictimUpdate(BaseModel):
    """Champs facultatifs : seuls ceux envoyés sont modifiés. `arrived` coche ou
    décoche l'arrivée à l'hôpital, dont l'heure est prise par le serveur."""

    model_config = ConfigDict(extra="forbid")

    full_name: str | None = Field(default=None, max_length=120)
    affiliation: str | None = Field(default=None, max_length=64)
    coma: bool | None = None
    severe: bool | None = None
    unconscious: bool | None = None
    injuries: str | None = Field(default=None, max_length=500)
    repatriating_doctor: str | None = Field(default=None, max_length=120)
    treating_doctor: str | None = Field(default=None, max_length=120)
    arrived: bool | None = None
    care_done: bool | None = None
    channel_added: bool | None = None
    bed_id: int | None = None

    @field_validator(*_CRISIS_TEXT_FIELDS)
    @classmethod
    def _trim_crisis_text(cls, value: str | None) -> str | None:
        if value is None:
            raise ValueError(
                "Ce champ ne peut pas être vide ; envoyez une chaîne vide."
            )
        return value.strip()

    @field_validator(
        "coma", "severe", "unconscious", "arrived", "care_done", "channel_added"
    )
    @classmethod
    def _crisis_flag_required(cls, value: bool | None, info: ValidationInfo):
        if value is None:
            raise ValueError(f"Le champ {info.field_name} ne peut pas être vide.")
        return value


class CrisisVictimOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: int
    full_name: str
    affiliation: str
    coma: bool
    severe: bool
    unconscious: bool
    injuries: str
    repatriating_doctor: str
    treating_doctor: str
    arrived_at: datetime | None
    care_done: bool
    channel_added: bool
    bed_id: int | None
    created_at: datetime

    @field_validator("arrived_at", "created_at")
    @classmethod
    def _as_utc(cls, value: datetime | None) -> datetime | None:
        """SQLite rend les dates sans fuseau : elles sont en UTC."""
        if value is not None and value.tzinfo is None:
            return value.replace(tzinfo=UTC)
        return value


class CrisisEmployeeOut(BaseModel):
    id: int
    name: str


class CrisisBedOut(BaseModel):
    id: int
    label: str
    patient_name: str | None


class CrisisOut(BaseModel):
    # Code postal de la crise : celui de l'intervention « Primo » du Dispatch quand elle existe.
    zip_code: str | None
    primo: CrisisEmployeeOut | None
    helpers: list[CrisisEmployeeOut]
    victims: list[CrisisVictimOut]
    # Choix proposés : employés actifs (Primo, assistants, médecins), lits de
    # l'hôpital et groupes d'appartenance (avec leur couleur).
    employees: list[CrisisEmployeeOut]
    beds: list[CrisisBedOut]
    groups: list[AffiliationGroupOut]


# --- Formations ---

# « general » : formation de Pôles & Spé (ex. Pilote Medicopter). Les périodes
# d'essai et de formation ont leurs modules (InternModule).
TrainingKind = Literal["general"]
# Formation générale de Pôles & Spé : pôle (ex. Pilote Medicopter, Stock,
# Formateur) ou spécialité (ex. Médecin légiste).
TrainingCategory = Literal["pole", "specialty"]


class TrainingOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: int
    name: str
    emoji: str | None
    kind: TrainingKind
    category: TrainingCategory
    # Droits donnés à ceux qui l'ont validée (formation générale).
    permissions: list[str]


class TrainingPermissionOption(BaseModel):
    key: str
    label: str


class _TrainingFields(BaseModel):
    model_config = ConfigDict(extra="forbid")

    name: str = Field(min_length=1, max_length=64)
    # Facultatif : sans emoji, la validation ne se voit que dans l'équipe.
    emoji: str | None = Field(default=None, max_length=16)

    @field_validator("name")
    @classmethod
    def _training_name(cls, value: str) -> str:
        return _clean_required(value, "Le nom de la formation")

    @field_validator("emoji")
    @classmethod
    def _training_emoji(cls, value: str | None) -> str | None:
        value = (value or "").strip()
        if "," in value:
            raise ValueError("L’emoji ne peut pas contenir de virgule.")
        return value or None


class TrainingRequest(_TrainingFields):
    """Formation générale (Pôles & Spé)."""

    category: TrainingCategory = "pole"
    # Clés de training_rights.TRAINING_PERMISSION_CATALOG.
    permissions: list[str] = Field(default_factory=list, max_length=8)


# Rôle dans une formation générale : Responsable, Second, Validé ou En cours.
TrainingMemberStatus = Literal["lead", "second", "validated", "in_progress"]


class TrainingMemberRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    status: TrainingMemberStatus = "validated"


class TrainingMemberOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    training_id: int
    employee_id: int
    status: TrainingMemberStatus


class TrainingEmployeeOut(BaseModel):
    id: int
    name: str
    phone: str | None
    grade_id: int | None
    grade_name: str | None
    grade_level: int | None
    grade_color: str | None
    # Ancienneté : tri des équipes à grade égal.
    arrival_date: date | None = None
    # Grade « Période d'essai » ou « En formation » : ne rejoint ni pôle ni spécialité.
    in_formation: bool = False
    competencies: list[str]


class TrainingGradeOut(BaseModel):
    id: int
    name: str
    level: int


# --- Fiches de formation (page Formation) ---

# Période d'essai : Validations basiques, Gestion des outils, Type
# d'intervention, Blessures. En formation : formations obligatoires et
# facultatives.
InternModuleCategory = Literal[
    "basics", "tools", "interventions", "injuries", "mandatory", "optional"
]
# « trial » : grade « Période d'essai » ; « training » : grade « En formation ».
InternStage = Literal["trial", "training"]


class InternModuleOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: int
    category: InternModuleCategory
    name: str
    emoji: str | None
    is_required: bool


class InternModuleRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    category: InternModuleCategory
    name: str = Field(min_length=1, max_length=64)
    # Facultatif : rejoint les compétences de l'employé au niveau le plus haut.
    emoji: str | None = Field(default=None, max_length=16)
    # Obligatoire : à valider au plus haut pour le passage, même forcé.
    is_required: bool = False

    @field_validator("name")
    @classmethod
    def _module_name(cls, value: str) -> str:
        return _clean_required(value, "Le nom du module")

    @field_validator("emoji")
    @classmethod
    def _module_emoji(cls, value: str | None) -> str | None:
        value = (value or "").strip()
        if "," in value:
            raise ValueError("L’emoji ne peut pas contenir de virgule.")
        return value or None


class InternQuestionOut(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: int
    question: str
    answer: str


class InternQuestionRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    question: str = Field(min_length=1, max_length=500)
    answer: str = Field(default="", max_length=1000)

    @field_validator("question")
    @classmethod
    def _question_text(cls, value: str) -> str:
        return _clean_required(value, "La question")

    @field_validator("answer")
    @classmethod
    def _answer_text(cls, value: str) -> str:
        return value.strip()


class InternPersonOut(BaseModel):
    id: int
    name: str


class SimulationCriterionOut(BaseModel):
    """Ligne d'une simulation validante ; les notes des fiches sont sous `key`."""

    model_config = ConfigDict(from_attributes=True)

    id: int
    key: str
    label: str


class SimulationCriterionCreate(BaseModel):
    model_config = ConfigDict(extra="forbid")

    stage: InternStage
    label: str = Field(min_length=1, max_length=64)

    @field_validator("label")
    @classmethod
    def _criterion_label(cls, value: str) -> str:
        return _clean_required(value, "Le nom de la ligne")


class SimulationCriterionUpdate(BaseModel):
    model_config = ConfigDict(extra="forbid")

    label: str = Field(min_length=1, max_length=64)

    @field_validator("label")
    @classmethod
    def _criterion_label(cls, value: str) -> str:
        return _clean_required(value, "Le nom de la ligne")


class InternProgressOut(BaseModel):
    """Progression de 0 à 1 : points obtenus sur les points possibles (3 par
    module de période d'essai, 2 par module de période de formation)."""

    basics: float
    tools: float
    interventions: float
    injuries: float
    # Période d'essai : tous ses modules.
    overall: float
    mandatory: float
    optional: float


class InternThresholdsOut(BaseModel):
    """Seuils du passage sans forçage, communs à toutes les fiches : barres de
    progression en % et note de l'étape sur 20 (moyenne en période d'essai,
    simulation en période de formation), qui doit alors être donnée. 0 : pas de
    seuil (ni note exigée). `warning_days` : jours depuis l'arrivée à partir
    desquels le statut d'une fiche de période d'essai peut passer en alerte."""

    basics: int
    tools: int
    interventions: int
    injuries: int
    overall: int
    average: float
    mandatory: int
    optional: int
    resident_simulation: float
    warning_days: int


class InternThresholdsUpdate(BaseModel):
    """Seuils à changer ; un seuil absent ne change pas."""

    model_config = ConfigDict(extra="forbid")

    basics: int | None = Field(default=None, ge=0, le=100)
    tools: int | None = Field(default=None, ge=0, le=100)
    interventions: int | None = Field(default=None, ge=0, le=100)
    injuries: int | None = Field(default=None, ge=0, le=100)
    overall: int | None = Field(default=None, ge=0, le=100)
    average: float | None = Field(default=None, ge=0, le=20)
    mandatory: int | None = Field(default=None, ge=0, le=100)
    optional: int | None = Field(default=None, ge=0, le=100)
    resident_simulation: float | None = Field(default=None, ge=0, le=20)
    warning_days: int | None = Field(default=None, ge=0, le=365)


class InternStatusOut(BaseModel):
    label: str
    # done : formation terminée ; ready : à valider ; normal ; warning ; urgent.
    tone: Literal["done", "ready", "normal", "warning", "urgent"]


class InternRecordOut(BaseModel):
    employee_id: int
    name: str
    stage: InternStage
    grade_name: str | None
    grade_color: str | None
    arrival_date: date | None
    # Jours depuis l'arrivée au BCES.
    days: int | None
    mentors: list[InternPersonOut]
    # Niveau par module (identifiant du module → 1 à 3) ; absent : Non observé.
    levels: dict[int, int]
    # Questions du questionnaire de passage bien répondues.
    answers: list[int]
    # Note de 1 à 5 par ligne des simulations validantes, sous la clé de la ligne.
    simulation: dict[str, int]
    resident_simulation: dict[str, int]
    notes: str
    progress: InternProgressOut
    # Notes sur 20 : questionnaire (bonnes réponses ramenées sur 20),
    # simulations (lignes de 0 à 4 points, ramenées sur 20) et moyenne des
    # deux notes de la période d'essai.
    questionnaire_score: float | None
    simulation_score: float | None
    average: float | None
    resident_simulation_score: float | None
    # Statut de progression de la période d'essai.
    status: InternStatusOut | None
    # Ce qui manque pour le passage de l'étape sans le forcer : modules
    # obligatoires, seuils des barres et de la note (InternThresholdsOut),
    # grade au-dessus. Vide : le passage est possible.
    blockers: list[str]
    # Modules obligatoires de l'étape pas encore au plus haut : exigés même
    # pour un passage forcé.
    missing_required: list[str]
    # Passage au grade « En formation » (période d'essai), puis fin de
    # formation (période de formation) : rien ne manque.
    can_pass_resident: bool
    resident_at: datetime | None
    can_complete: bool
    # Grade donné en fin de formation (celui juste au-dessus).
    next_grade_name: str | None
    completed_at: datetime | None


class InternsPageOut(BaseModel):
    modules: list[InternModuleOut]
    questions: list[InternQuestionOut]
    criteria: list[SimulationCriterionOut]
    resident_criteria: list[SimulationCriterionOut]
    # Employés actifs des grades « Période d'essai ».
    interns: list[InternRecordOut]
    # Employés actifs des grades « En formation ».
    residents: list[InternRecordOut]
    # Formation terminée depuis la fiche (la fin de formation s'annule).
    completed: list[InternRecordOut]
    # Formateurs : les seuls mentors possibles.
    trainers: list[InternPersonOut]
    # Grades cochés « Période d'essai » et « En formation » dans Direction :
    # leurs noms remplacent « Interne » et « Résident » dans la page.
    trial_grades: list[TrainingGradeOut]
    training_grades: list[TrainingGradeOut]
    thresholds: InternThresholdsOut
    # Modules, questionnaire, lignes des simulations et seuils : Direction,
    # « Gérer l'hôpital » et Responsable du pôle qui donne le droit Formateur.
    can_manage: bool
    # Forcer un passage de grade : Direction et Responsable du pôle qui donne
    # le droit Formateur.
    can_force: bool


class InternRecordUpdate(BaseModel):
    model_config = ConfigDict(extra="forbid")

    arrival_date: date | None = None
    notes: str | None = Field(default=None, max_length=4000)
    mentor_ids: list[int] | None = Field(default=None, max_length=10)
    simulation: dict[str, int] | None = None
    resident_simulation: dict[str, int] | None = None


class InternLevelRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    level: int = Field(ge=0, le=3)


class InternAnswerRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    correct: bool


class InternPassageRequest(BaseModel):
    """Passage de grade. `force` passe outre les seuils des barres et de la
    note ; les modules obligatoires de l'étape restent exigés."""

    model_config = ConfigDict(extra="forbid")

    force: bool = False


class TrainingPageOut(BaseModel):
    """Page Pôles & Spé : formations générales."""

    trainings: list[TrainingOut]
    # Employés actifs, du plus haut grade au plus bas.
    employees: list[TrainingEmployeeOut]
    # Responsables, Seconds et En cours des formations générales (un « Validé »
    # n'a pas de ligne : il a seulement l'emoji).
    members: list[TrainingMemberOut]
    # Droits qu'une formation générale peut donner.
    permission_options: list[TrainingPermissionOption]
    # Le compte connecté peut ajouter, modifier et supprimer les formations (il
    # gère l'hôpital).
    can_manage: bool
    # Direction : gère l'équipe de toute formation générale et nomme ou retire
    # son Responsable.
    can_assign_lead: bool
    # Tuile liée au compte connecté : son Responsable gère l'équipe d'une formation.
    employee_id: int | None
