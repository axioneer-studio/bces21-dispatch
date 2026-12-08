"""Schémas de la page Documents."""

from datetime import datetime
from typing import Literal

from pydantic import BaseModel, Field


class DocumentFolderOut(BaseModel):
    id: int
    name: str
    parent_id: int | None
    # Grades autorisés ; vide : ouvert à tous (sous-dossiers et fichiers compris).
    grade_ids: list[int] = Field(default_factory=list)
    created_by: str | None
    created_at: datetime
    updated_at: datetime


class DocumentOut(BaseModel):
    id: int
    folder_id: int | None
    name: str
    extension: str
    content_type: str
    size: int
    # Contenu lu pour la recherche (PDF, Word…) ; sinon, nom seul.
    content_indexed: bool
    # Image ou PDF scanné en attente de lecture par OCR.
    ocr_pending: bool
    # Ouvrable dans le navigateur (PDF, image, texte…) ; sinon, téléchargé.
    previewable: bool
    created_by: str | None
    updated_by: str | None
    created_at: datetime
    updated_at: datetime


class DocumentGradeOut(BaseModel):
    id: int
    name: str
    color: str


class DocumentsPageOut(BaseModel):
    folders: list[DocumentFolderOut]
    documents: list[DocumentOut]
    # Super-admins et « Gérer l'hôpital » (Direction comprise) : ajouter,
    # renommer, déplacer, remplacer, supprimer.
    can_manage: bool
    max_upload_bytes: int
    # Grades proposés pour l'accès aux dossiers (gestionnaires seulement).
    grades: list[DocumentGradeOut] = Field(default_factory=list)


class DocumentFolderCreate(BaseModel):
    name: str = Field(min_length=1, max_length=120)
    parent_id: int | None = None


class DocumentFolderUpdate(BaseModel):
    """Champs absents : inchangés. `parent_id` à null : à la racine."""

    name: str | None = Field(default=None, min_length=1, max_length=120)
    parent_id: int | None = None
    # Grades autorisés ; liste vide : ouvert à tous.
    grade_ids: list[int] | None = Field(default=None, max_length=100)


class DocumentUpdate(BaseModel):
    """Champs absents : inchangés. `folder_id` à null : à la racine."""

    name: str | None = Field(default=None, min_length=1, max_length=200)
    folder_id: int | None = None


class DocumentSearchResult(BaseModel):
    kind: Literal["document", "folder"]
    id: int
    name: str
    # Dossiers parents, de la racine au dossier qui le contient.
    path: list[str]
    folder_id: int | None
    snippet: str | None
    score: float
    # Mots trouvés (normalisés), fautes de frappe corrigées : à surligner.
    matched: list[str] = Field(default_factory=list)
    document: DocumentOut | None = None


class DocumentSearchOut(BaseModel):
    query: str
    results: list[DocumentSearchResult]
    total: int


class DocumentSelection(BaseModel):
    """Plusieurs fichiers et dossiers (sélection multiple)."""

    folder_ids: list[int] = Field(default_factory=list, max_length=500)
    document_ids: list[int] = Field(default_factory=list, max_length=500)


class DocumentBulkMove(DocumentSelection):
    # null : à la racine.
    destination_id: int | None = None


class DocumentBulkMoveOut(BaseModel):
    folders: list[DocumentFolderOut]
    documents: list[DocumentOut]
