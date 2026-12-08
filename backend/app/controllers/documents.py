"""Page Documents : dossiers et fichiers de tout format, stockés sur le S3.

- Lecture (lister, ouvrir, télécharger, rechercher) : tout compte validé.
- Modification (ajouter, renommer, déplacer, remplacer, supprimer) : les
  super-admins et les rôles « Gérer l'hôpital », Direction comprise (voir
  services/hospital_access).

Les fichiers sont dans le dossier privé `documents/` du bucket, sous un nom
unique : le serveur les relit pour les servir, jamais d'adresse S3 publique.
Les dossiers ne sont qu'en base ; supprimer un dossier supprime tout ce qu'il
contient, sous-dossiers compris (base puis S3).
"""

from __future__ import annotations

import asyncio
import logging
import mimetypes
import re
import uuid
from urllib.parse import quote

from fastapi import HTTPException, UploadFile, status
from fastapi.responses import Response
from sqlalchemy import func, or_, select
from sqlalchemy.ext.asyncio import AsyncSession

from app.database import SessionLocal
from app.models import Document, DocumentFolder, User, utcnow
from app.schemas import MessageResponse
from app.schemas.documents import (
    DocumentFolderCreate,
    DocumentFolderOut,
    DocumentFolderUpdate,
    DocumentOut,
    DocumentsPageOut,
    DocumentSearchOut,
    DocumentSearchResult,
    DocumentUpdate,
)
from app.services import document_search as search
from app.services.hospital_access import user_can_manage_hospital
from app.services.s3_service import S3ServiceError, s3_service

logger = logging.getLogger("bces.documents")

MAX_UPLOAD_BYTES = 50 * 1024 * 1024
MAX_FILES_PER_UPLOAD = 20
MAX_SEARCH_RESULTS = 60
OBJECT_PREFIX = "documents/"
_CHUNK = 1024 * 1024

# Ouverts dans le navigateur (onglet) : formats sans script. Le reste (HTML,
# SVG…) est toujours téléchargé.
_PREVIEWABLE = {
    "application/pdf",
    "image/png",
    "image/jpeg",
    "image/gif",
    "image/webp",
    "text/plain",
    "text/csv",
    "audio/mpeg",
    "audio/ogg",
    "audio/wav",
    "video/mp4",
    "video/webm",
}
_INVALID_NAME = re.compile(r"[\x00-\x1f/\\]")


# --- Outils ---


async def can_manage(db: AsyncSession, user: User) -> bool:
    return await user_can_manage_hospital(db, user)


async def _require_manage(db: AsyncSession, user: User) -> None:
    if not await can_manage(db, user):
        raise HTTPException(
            status_code=status.HTTP_403_FORBIDDEN,
            detail="Seuls les super-admins et les rôles « Gérer l’hôpital » peuvent modifier les documents.",
        )


def _ensure_storage() -> None:
    if not s3_service.configured:
        raise HTTPException(
            status_code=503,
            detail="Stockage des documents (S3) non configuré.",
        )


def _clean_name(raw: str, max_length: int) -> str:
    name = " ".join((raw or "").split())
    if not name or name in {".", ".."}:
        raise HTTPException(status_code=422, detail="Le nom est vide.")
    if _INVALID_NAME.search(name):
        raise HTTPException(status_code=422, detail="Le nom ne peut pas contenir / ni \\.")
    if len(name) > max_length:
        raise HTTPException(status_code=422, detail=f"Nom trop long : {max_length} caractères au plus.")
    return name


def _content_type(name: str, declared: str | None, data: bytes = b"") -> str:
    guessed, _ = mimetypes.guess_type(name)
    # Image : son vrai format (une photo JPEG nommée « .png » ou sans extension).
    sniffed = search.image_type(data)
    if sniffed and (guessed is None or guessed.startswith("image/")):
        guessed = sniffed
    value = guessed or (declared or "").split(";")[0].strip() or "application/octet-stream"
    return value[:120]


def _keep_extension(new_name: str, old_name: str) -> str:
    """Renommer « ticket.jpg » en « Ticket » garde l'extension : « Ticket.jpg »."""
    old_ext = search.extension_of(old_name)
    if old_ext and not search.extension_of(new_name):
        return f"{new_name}.{old_ext}"
    return new_name


def _previewable(content_type: str) -> bool:
    return content_type in _PREVIEWABLE


async def _user_names(db: AsyncSession, ids: set[int | None]) -> dict[int, str]:
    wanted = {user_id for user_id in ids if user_id is not None}
    if not wanted:
        return {}
    users = (await db.execute(select(User).where(User.id.in_(wanted)))).scalars().all()
    return {
        user.id: " ".join(filter(None, [user.prenom_rp, user.nom_rp])) or user.discord_username
        for user in users
    }


def _folder_out(folder: DocumentFolder, names: dict[int, str]) -> DocumentFolderOut:
    return DocumentFolderOut(
        id=folder.id,
        name=folder.name,
        parent_id=folder.parent_id,
        created_by=names.get(folder.created_by_user_id) if folder.created_by_user_id else None,
        created_at=folder.created_at,
        updated_at=folder.updated_at,
    )


def _document_out(document: Document, names: dict[int, str]) -> DocumentOut:
    return DocumentOut(
        id=document.id,
        folder_id=document.folder_id,
        name=document.name,
        extension=search.extension_of(document.name),
        content_type=document.content_type,
        size=document.size,
        content_indexed=document.content_indexed,
        previewable=_previewable(document.content_type),
        created_by=names.get(document.created_by_user_id) if document.created_by_user_id else None,
        updated_by=names.get(document.updated_by_user_id) if document.updated_by_user_id else None,
        created_at=document.created_at,
        updated_at=document.updated_at,
    )


async def _folder(db: AsyncSession, folder_id: int | None) -> DocumentFolder | None:
    if folder_id is None:
        return None
    folder = await db.get(DocumentFolder, folder_id)
    if folder is None:
        raise HTTPException(status_code=404, detail="Dossier introuvable.")
    return folder


async def _document(db: AsyncSession, document_id: int) -> Document:
    document = await db.get(Document, document_id)
    if document is None:
        raise HTTPException(status_code=404, detail="Document introuvable.")
    return document


def _same_name(a: str, b: str) -> bool:
    return a.casefold() == b.casefold()


async def _ensure_folder_name_free(
    db: AsyncSession, parent_id: int | None, name: str, exclude_id: int | None = None
) -> None:
    condition = (
        DocumentFolder.parent_id.is_(None)
        if parent_id is None
        else DocumentFolder.parent_id == parent_id
    )
    siblings = (await db.execute(select(DocumentFolder).where(condition))).scalars().all()
    if any(_same_name(sibling.name, name) and sibling.id != exclude_id for sibling in siblings):
        raise HTTPException(status_code=409, detail=f"Un dossier « {name} » existe déjà ici.")


async def _document_names(db: AsyncSession, folder_id: int | None, exclude_id: int | None = None) -> list[str]:
    condition = Document.folder_id.is_(None) if folder_id is None else Document.folder_id == folder_id
    rows = (await db.execute(select(Document.id, Document.name).where(condition))).all()
    return [name for document_id, name in rows if document_id != exclude_id]


def _free_name(name: str, taken: list[str]) -> str:
    """« rapport.pdf » déjà pris : « rapport (2).pdf », « rapport (3).pdf »…"""
    lowered = {existing.casefold() for existing in taken}
    if name.casefold() not in lowered:
        return name
    stem, dot, ext = name.rpartition(".")
    if not dot or not stem:
        stem, ext = name, ""
    suffix = f".{ext}" if ext else ""
    counter = 2
    while f"{stem} ({counter}){suffix}".casefold() in lowered:
        counter += 1
    return f"{stem} ({counter}){suffix}"


async def _read_upload(file: UploadFile) -> bytes:
    chunks: list[bytes] = []
    size = 0
    while chunk := await file.read(_CHUNK):
        size += len(chunk)
        if size > MAX_UPLOAD_BYTES:
            raise HTTPException(
                status_code=413,
                detail=f"« {file.filename} » est trop lourd : {MAX_UPLOAD_BYTES // (1024 * 1024)} Mo au plus.",
            )
        chunks.append(chunk)
    return b"".join(chunks)


async def _store(data: bytes, content_type: str) -> str:
    key = f"{OBJECT_PREFIX}{uuid.uuid4().hex}"
    try:
        await asyncio.to_thread(s3_service.put_bytes, key, data, content_type)
    except S3ServiceError as exc:
        raise HTTPException(status_code=502, detail=str(exc)) from exc
    return key


async def _drop_objects(keys: list[str]) -> None:
    """Suppression sur le S3 sans faire échouer l'action : un objet orphelin
    est sans effet, l'erreur est journalisée."""
    for key in keys:
        try:
            await asyncio.to_thread(s3_service.delete_key, key)
        except S3ServiceError:
            logger.warning("Document non supprimé du S3 (clé=%s).", key)


def _descendant_ids(folders: list[DocumentFolder], root_id: int) -> set[int]:
    children: dict[int | None, list[int]] = {}
    for folder in folders:
        children.setdefault(folder.parent_id, []).append(folder.id)
    found, stack = set(), [root_id]
    while stack:
        current = stack.pop()
        if current in found:
            continue
        found.add(current)
        stack.extend(children.get(current, []))
    return found


# --- Lecture ---


async def get_page(db: AsyncSession, user: User) -> DocumentsPageOut:
    folders = (await db.execute(select(DocumentFolder))).scalars().all()
    documents = (await db.execute(select(Document))).scalars().all()
    names = await _user_names(
        db,
        {folder.created_by_user_id for folder in folders}
        | {document.created_by_user_id for document in documents}
        | {document.updated_by_user_id for document in documents},
    )
    return DocumentsPageOut(
        folders=sorted(
            (_folder_out(folder, names) for folder in folders),
            key=lambda folder: folder.name.casefold(),
        ),
        documents=sorted(
            (_document_out(document, names) for document in documents),
            key=lambda document: document.name.casefold(),
        ),
        can_manage=await can_manage(db, user),
        max_upload_bytes=MAX_UPLOAD_BYTES,
    )


async def download(db: AsyncSession, document_id: int, inline: bool) -> Response:
    _ensure_storage()
    document = await _document(db, document_id)
    try:
        data = await asyncio.to_thread(s3_service.get_bytes, document.object_key)
    except S3ServiceError as exc:
        raise HTTPException(status_code=502, detail=str(exc)) from exc
    if data is None:
        raise HTTPException(status_code=404, detail="Fichier introuvable sur le stockage.")
    show = inline and _previewable(document.content_type)
    ascii_name = document.name.encode("ascii", "replace").decode().replace('"', "'")
    disposition = "inline" if show else "attachment"
    headers = {
        "Content-Disposition": f"{disposition}; filename=\"{ascii_name}\"; filename*=UTF-8''{quote(document.name)}",
        "X-Content-Type-Options": "nosniff",
        "Cache-Control": "private, no-store",
    }
    if show and document.content_type != "application/pdf":
        # Ouvert dans le navigateur : aucun script, même si le fichier en
        # contenait. Pas pour le PDF : Chrome refuse d'afficher un PDF « sandbox »
        # (son lecteur, lui, n'exécute pas le JavaScript des PDF).
        headers["Content-Security-Policy"] = "sandbox; default-src 'none'; img-src 'self' data:; media-src 'self'; style-src 'unsafe-inline'"
    if show:
        # Visionneuse de la page : affichage dans un cadre du même site seulement.
        headers["X-Frame-Options"] = "SAMEORIGIN"
    media_type = document.content_type if show else "application/octet-stream"
    return Response(content=data, media_type=media_type, headers=headers)


async def search_documents(db: AsyncSession, raw_query: str) -> DocumentSearchOut:
    query = search.parse_query(raw_query)
    if query.empty:
        return DocumentSearchOut(query=raw_query, results=[], total=0)
    folders = (await db.execute(select(DocumentFolder))).scalars().all()
    by_id = {folder.id: folder for folder in folders}

    def path_of(folder_id: int | None) -> list[str]:
        path: list[str] = []
        seen: set[int] = set()
        while folder_id is not None and folder_id in by_id and folder_id not in seen:
            seen.add(folder_id)
            path.insert(0, by_id[folder_id].name)
            folder_id = by_id[folder_id].parent_id
        return path

    results: list[DocumentSearchResult] = []
    if not query.extensions:
        for folder in folders:
            parents = path_of(folder.parent_id)
            match = search.score(
                search.Candidate(name=folder.name, path=search.normalize(" ".join(parents))),
                query,
            )
            if match:
                results.append(
                    DocumentSearchResult(
                        kind="folder",
                        id=folder.id,
                        name=folder.name,
                        path=parents,
                        folder_id=folder.parent_id,
                        snippet=None,
                        score=match.score + 0.5,  # Un dossier au nom exact passe devant.
                        matched=match.matched,
                    )
                )
    documents = (await db.execute(select(Document))).scalars().all()
    matched_documents: list[tuple[Document, search.Match, list[str]]] = []
    for document in documents:
        parents = path_of(document.folder_id)
        match = search.score(
            search.Candidate(
                name=document.name,
                path=search.normalize(" ".join(parents)),
                content=document.search_text,
                extension=search.extension_of(document.name),
                original=document.content_text,
            ),
            query,
        )
        if match:
            matched_documents.append((document, match, parents))
    names = await _user_names(
        db,
        {document.created_by_user_id for document, _, _ in matched_documents}
        | {document.updated_by_user_id for document, _, _ in matched_documents},
    )
    for document, match, parents in matched_documents:
        results.append(
            DocumentSearchResult(
                kind="document",
                id=document.id,
                name=document.name,
                path=parents,
                folder_id=document.folder_id,
                snippet=match.snippet,
                score=round(match.score, 2),
                matched=match.matched,
                document=_document_out(document, names),
            )
        )
    results.sort(key=lambda result: (-result.score, result.name.casefold()))
    return DocumentSearchOut(query=raw_query, results=results[:MAX_SEARCH_RESULTS], total=len(results))


# --- Dossiers ---


async def create_folder(db: AsyncSession, user: User, payload: DocumentFolderCreate) -> DocumentFolderOut:
    await _require_manage(db, user)
    name = _clean_name(payload.name, 120)
    await _folder(db, payload.parent_id)
    await _ensure_folder_name_free(db, payload.parent_id, name)
    folder = DocumentFolder(name=name, parent_id=payload.parent_id, created_by_user_id=user.id)
    db.add(folder)
    await db.commit()
    await db.refresh(folder)
    return _folder_out(folder, await _user_names(db, {user.id}))


async def update_folder(
    db: AsyncSession, user: User, folder_id: int, payload: DocumentFolderUpdate
) -> DocumentFolderOut:
    await _require_manage(db, user)
    folder = await _folder(db, folder_id)
    assert folder is not None
    name = _clean_name(payload.name, 120) if payload.name is not None else folder.name
    parent_id = payload.parent_id if "parent_id" in payload.model_fields_set else folder.parent_id
    if parent_id != folder.parent_id:
        await _folder(db, parent_id)
        folders = (await db.execute(select(DocumentFolder))).scalars().all()
        if parent_id is not None and parent_id in _descendant_ids(folders, folder.id):
            raise HTTPException(status_code=422, detail="Un dossier ne peut pas aller dans lui-même ni dans un de ses sous-dossiers.")
    await _ensure_folder_name_free(db, parent_id, name, exclude_id=folder.id)
    folder.name = name
    folder.parent_id = parent_id
    folder.updated_at = utcnow()
    await db.commit()
    await db.refresh(folder)
    return _folder_out(folder, await _user_names(db, {folder.created_by_user_id}))


async def delete_folder(db: AsyncSession, user: User, folder_id: int) -> MessageResponse:
    await _require_manage(db, user)
    folder = await _folder(db, folder_id)
    assert folder is not None
    folders = (await db.execute(select(DocumentFolder))).scalars().all()
    ids = _descendant_ids(folders, folder.id)
    documents = (await db.execute(select(Document).where(Document.folder_id.in_(ids)))).scalars().all()
    keys = [document.object_key for document in documents]
    for document in documents:
        await db.delete(document)
    # Les plus profonds d'abord : aucune contrainte de clé étrangère ne bloque.
    depth: dict[int, int] = {}
    by_id = {item.id: item for item in folders}
    for folder_id_ in ids:
        level, current = 0, by_id[folder_id_].parent_id
        while current is not None and current in by_id and level < 1000:
            level, current = level + 1, by_id[current].parent_id
        depth[folder_id_] = level
    for folder_id_ in sorted(ids, key=lambda item: -depth[item]):
        await db.delete(by_id[folder_id_])
        await db.flush()
    await db.commit()
    await _drop_objects(keys)
    count = len(documents)
    return MessageResponse(
        message=f"Dossier supprimé ({count} fichier{'s' if count > 1 else ''})."
    )


# --- Fichiers ---


async def upload(
    db: AsyncSession, user: User, folder_id: int | None, files: list[UploadFile]
) -> list[DocumentOut]:
    await _require_manage(db, user)
    _ensure_storage()
    if not files:
        raise HTTPException(status_code=422, detail="Aucun fichier envoyé.")
    if len(files) > MAX_FILES_PER_UPLOAD:
        raise HTTPException(status_code=422, detail=f"{MAX_FILES_PER_UPLOAD} fichiers au plus par envoi.")
    await _folder(db, folder_id)
    taken = await _document_names(db, folder_id)
    created: list[Document] = []
    stored_keys: list[str] = []
    try:
        for file in files:
            name = _free_name(_clean_name(file.filename or "document", 200), taken)
            taken.append(name)
            data = await _read_upload(file)
            content_type = _content_type(name, file.content_type, data)
            original, text, indexed = await asyncio.to_thread(search.extract_text, name, data)
            key = await _store(data, content_type)
            stored_keys.append(key)
            document = Document(
                folder_id=folder_id,
                name=name,
                object_key=key,
                content_type=content_type,
                size=len(data),
                search_text=text,
                content_text=original,
                content_indexed=indexed,
                created_by_user_id=user.id,
                updated_by_user_id=user.id,
            )
            db.add(document)
            created.append(document)
        await db.commit()
    except BaseException:
        await db.rollback()
        await _drop_objects(stored_keys)
        raise
    for document in created:
        await db.refresh(document)
    names = await _user_names(db, {user.id})
    return [_document_out(document, names) for document in created]


async def replace_content(db: AsyncSession, user: User, document_id: int, file: UploadFile) -> DocumentOut:
    """Nouvelle version du fichier : même nom et même dossier. L'extension du
    nom suit celle du nouveau fichier si elle change."""
    await _require_manage(db, user)
    _ensure_storage()
    document = await _document(db, document_id)
    data = await _read_upload(file)
    name = document.name
    new_ext = search.extension_of(file.filename or "")
    if new_ext and new_ext != search.extension_of(name):
        stem = name.rsplit(".", 1)[0] if "." in name else name
        name = _free_name(f"{stem}.{new_ext}", await _document_names(db, document.folder_id, exclude_id=document.id))
    content_type = _content_type(name, file.content_type, data)
    original, text, indexed = await asyncio.to_thread(search.extract_text, name, data)
    key = await _store(data, content_type)
    old_key = document.object_key
    document.name = name
    document.object_key = key
    document.content_type = content_type
    document.size = len(data)
    document.search_text = text
    document.content_text = original
    document.content_indexed = indexed
    document.updated_by_user_id = user.id
    document.updated_at = utcnow()
    try:
        await db.commit()
    except BaseException:
        await db.rollback()
        await _drop_objects([key])
        raise
    await db.refresh(document)
    await _drop_objects([old_key])
    names = await _user_names(db, {document.created_by_user_id, document.updated_by_user_id})
    return _document_out(document, names)


async def update_document(
    db: AsyncSession, user: User, document_id: int, payload: DocumentUpdate
) -> DocumentOut:
    await _require_manage(db, user)
    document = await _document(db, document_id)
    folder_id = payload.folder_id if "folder_id" in payload.model_fields_set else document.folder_id
    await _folder(db, folder_id)
    name = (
        _clean_name(_keep_extension(_clean_name(payload.name, 200), document.name), 200)
        if payload.name is not None
        else document.name
    )
    if any(_same_name(existing, name) for existing in await _document_names(db, folder_id, exclude_id=document.id)):
        raise HTTPException(status_code=409, detail=f"Un fichier « {name} » existe déjà ici.")
    if name != document.name:
        # Le nom compte dans la recherche : le contenu indexé reste, le nom est
        # relu à chaque recherche.
        document.name = name
    document.folder_id = folder_id
    document.updated_by_user_id = user.id
    document.updated_at = utcnow()
    await db.commit()
    await db.refresh(document)
    names = await _user_names(db, {document.created_by_user_id, document.updated_by_user_id})
    return _document_out(document, names)


async def delete_document(db: AsyncSession, user: User, document_id: int) -> MessageResponse:
    await _require_manage(db, user)
    document = await _document(db, document_id)
    key = document.object_key
    await db.delete(document)
    await db.commit()
    await _drop_objects([key])
    return MessageResponse(message="Document supprimé.")


# --- Indexation des fichiers déjà envoyés ---


async def index_pending_documents() -> int:
    """Tâche de démarrage : une erreur est journalisée, jamais remontée."""
    try:
        return await _index_pending_documents()
    except Exception:
        logger.exception("OCR des documents existants interrompu.")
        return 0


async def _index_pending_documents() -> int:
    """Au démarrage : lit par OCR les images et PDF scannés envoyés avant
    l'arrivée de l'OCR (ou quand Tesseract manquait). Sans Tesseract ni S3,
    rien n'est fait. Renvoie le nombre de fichiers indexés."""
    if not s3_service.configured or not await asyncio.to_thread(search.ocr_available):
        return 0
    async with SessionLocal() as db:
        rows = (
            await db.execute(
                select(Document.id, Document.name, Document.object_key).where(
                    or_(
                        Document.content_indexed.is_(False),
                        # PDF scanné : lu, mais presque sans texte.
                        (Document.content_type == "application/pdf")
                        & (func.length(func.coalesce(Document.search_text, "")) < 20),
                    )
                )
            )
        ).all()
    indexed_count = 0
    for document_id, name, key in rows:
        try:
            data = await asyncio.to_thread(s3_service.get_bytes, key)
        except S3ServiceError:
            logger.warning("Document %s illisible sur le S3 : non indexé.", document_id)
            continue
        if not data or not (search.image_type(data) or data.startswith(b"%PDF-")):
            continue
        original, text, indexed = await asyncio.to_thread(search.extract_text, name, data)
        if not indexed:
            continue
        async with SessionLocal() as db:
            document = await db.get(Document, document_id)
            if document is None or document.object_key != key:
                continue  # Supprimé ou remplacé entre-temps.
            document.search_text = text
            document.content_text = original
            document.content_indexed = True
            document.content_type = _content_type(document.name, document.content_type, data)
            await db.commit()
        indexed_count += 1
    if indexed_count:
        logger.info("OCR : %s document(s) indexé(s).", indexed_count)
    return indexed_count
