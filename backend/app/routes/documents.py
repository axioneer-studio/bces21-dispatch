"""Routes de la page Documents (couche transport mince)."""

from fastapi import APIRouter, Depends, File, Form, Query, UploadFile, status
from fastapi.responses import Response
from sqlalchemy.ext.asyncio import AsyncSession

from app.controllers import documents as cdoc
from app.deps import get_current_user, get_db, require_page_access
from app.models import User
from app.schemas import MessageResponse
from app.schemas.documents import (
    DocumentBulkMove,
    DocumentBulkMoveOut,
    DocumentFolderCreate,
    DocumentFolderOut,
    DocumentFolderUpdate,
    DocumentOut,
    DocumentsPageOut,
    DocumentSearchOut,
    DocumentSelection,
    DocumentUpdate,
)

router = APIRouter(
    prefix="/api/documents",
    tags=["documents"],
    dependencies=[Depends(require_page_access("documents"))],
)


@router.get("", response_model=DocumentsPageOut)
async def get_documents(
    user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> DocumentsPageOut:
    return await cdoc.get_page(db, user)


@router.get("/search", response_model=DocumentSearchOut)
async def search_documents(
    q: str = Query(default="", max_length=200),
    user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> DocumentSearchOut:
    return await cdoc.search_documents(db, user, q)


@router.get("/files/{document_id}/download")
async def download_document(
    document_id: int,
    inline: bool = False,
    user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> Response:
    return await cdoc.download(db, user, document_id, inline)


@router.get("/archive")
async def download_archive(
    folders: list[int] = Query(default=[], max_length=500),
    files: list[int] = Query(default=[], max_length=500),
    check: bool = False,
    user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> Response:
    """Sélection multiple : fichiers et dossiers dans un ZIP. `check=true` :
    vérifie seulement la sélection (204), avant de lancer le téléchargement."""
    return await cdoc.archive(db, user, folders, files, check)


@router.post("/bulk/move", response_model=DocumentBulkMoveOut)
async def bulk_move(
    payload: DocumentBulkMove,
    user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> DocumentBulkMoveOut:
    return await cdoc.bulk_move(db, user, payload)


@router.post("/bulk/delete", response_model=MessageResponse)
async def bulk_delete(
    payload: DocumentSelection,
    user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> MessageResponse:
    return await cdoc.bulk_delete(db, user, payload)


@router.post("/folders", response_model=DocumentFolderOut, status_code=status.HTTP_201_CREATED)
async def create_folder(
    payload: DocumentFolderCreate,
    user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> DocumentFolderOut:
    return await cdoc.create_folder(db, user, payload)


@router.patch("/folders/{folder_id}", response_model=DocumentFolderOut)
async def update_folder(
    folder_id: int,
    payload: DocumentFolderUpdate,
    user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> DocumentFolderOut:
    return await cdoc.update_folder(db, user, folder_id, payload)


@router.delete("/folders/{folder_id}", response_model=MessageResponse)
async def delete_folder(
    folder_id: int,
    user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> MessageResponse:
    return await cdoc.delete_folder(db, user, folder_id)


@router.post("/files", response_model=list[DocumentOut], status_code=status.HTTP_201_CREATED)
async def upload_documents(
    files: list[UploadFile] = File(...),
    folder_id: int | None = Form(default=None),
    user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> list[DocumentOut]:
    return await cdoc.upload(db, user, folder_id, files)


@router.put("/files/{document_id}/content", response_model=DocumentOut)
async def replace_document_content(
    document_id: int,
    file: UploadFile = File(...),
    user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> DocumentOut:
    return await cdoc.replace_content(db, user, document_id, file)


@router.patch("/files/{document_id}", response_model=DocumentOut)
async def update_document(
    document_id: int,
    payload: DocumentUpdate,
    user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> DocumentOut:
    return await cdoc.update_document(db, user, document_id, payload)


@router.delete("/files/{document_id}", response_model=MessageResponse)
async def delete_document(
    document_id: int,
    user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> MessageResponse:
    return await cdoc.delete_document(db, user, document_id)
