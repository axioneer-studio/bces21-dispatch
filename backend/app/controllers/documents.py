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
import io
import json
import logging
import mimetypes
import re
import uuid
import zipfile
from urllib.parse import quote

from fastapi import HTTPException, UploadFile, status
from fastapi.responses import Response, StreamingResponse
from sqlalchemy import select, update
from sqlalchemy.exc import IntegrityError
from sqlalchemy.ext.asyncio import AsyncSession

from app.database import SessionLocal
from app.models import Document, DocumentFolder, Employee, Grade, User, utcnow
from app.schemas import MessageResponse
from app.schemas.documents import (
    DocumentBulkMove,
    DocumentBulkMoveOut,
    DocumentFolderCreate,
    DocumentFolderOut,
    DocumentFolderUpdate,
    DocumentGradeOut,
    DocumentOut,
    DocumentsPageOut,
    DocumentSearchOut,
    DocumentSearchResult,
    DocumentSelection,
    DocumentUpdate,
)
from app.services import document_search as search
from app.services import realtime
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


def _grade_ids(folder: DocumentFolder) -> list[int]:
    try:
        value = json.loads(folder.grade_ids or "[]")
    except ValueError:
        return []
    return [int(item) for item in value if isinstance(item, int)] if isinstance(value, list) else []


async def _hidden_folder_ids(
    db: AsyncSession, user: User, folders: list[DocumentFolder] | None = None
) -> set[int]:
    """Dossiers que ce compte ne voit pas : réservés à d'autres grades, eux ou un
    de leurs parents. Les gestionnaires (et super-admins) voient tout."""
    if await can_manage(db, user):
        return set()
    if folders is None:
        folders = list((await db.execute(select(DocumentFolder))).scalars().all())
    grade_id = await db.scalar(
        select(Employee.grade_id).where(Employee.account_user_id == user.id).limit(1)
    )
    by_id = {folder.id: folder for folder in folders}
    hidden: dict[int, bool] = {}

    def is_hidden(folder_id: int, seen: frozenset[int] = frozenset()) -> bool:
        if folder_id in hidden:
            return hidden[folder_id]
        folder = by_id[folder_id]
        allowed = _grade_ids(folder)
        result = bool(allowed) and grade_id not in allowed
        if not result and folder.parent_id in by_id and folder.parent_id not in seen:
            result = is_hidden(folder.parent_id, seen | {folder_id})
        hidden[folder_id] = result
        return result

    return {folder_id for folder_id in by_id if is_hidden(folder_id)}


def _not_found_if_hidden(hidden: set[int], folder_id: int | None, what: str) -> None:
    if folder_id is not None and folder_id in hidden:
        raise HTTPException(status_code=404, detail=f"{what} introuvable.")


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
        grade_ids=_grade_ids(folder),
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
        ocr_pending=document.ocr_pending,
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
    ext = search.extension_of(name)
    stem = name[: -len(ext) - 1] if ext else name
    if not stem:  # « .env » : pas d'extension, c'est le nom.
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


async def _delete_tree(
    db: AsyncSession, folders: list[DocumentFolder], ids: set[int], documents: list[Document]
) -> list[str]:
    """Supprime ces fichiers puis ces dossiers (sans valider). Renvoie les clés
    S3 à effacer après validation."""
    keys = [document.object_key for document in documents]
    for document in documents:
        await db.delete(document)
    await db.flush()
    # Les plus profonds d'abord : aucune contrainte de clé étrangère ne bloque.
    by_id = {item.id: item for item in folders}
    depth: dict[int, int] = {}
    for folder_id in ids:
        level, current = 0, by_id[folder_id].parent_id
        while current is not None and current in by_id and level < 1000:
            level, current = level + 1, by_id[current].parent_id
        depth[folder_id] = level
    for folder_id in sorted(ids, key=lambda item: -depth[item]):
        await db.delete(by_id[folder_id])
        await db.flush()
    return keys


def _read_text(name: str, data: bytes) -> tuple[str, str, bool, bool]:
    """Texte lu tout de suite (sans OCR, trop lent pour la requête), et s'il
    reste une lecture OCR à faire en arrière-plan."""
    original, text, indexed = search.extract_text(name, data, ocr=False)
    return original, text, indexed, search.needs_ocr(name, data, original)


async def _commit(db: AsyncSession) -> None:
    """Valide ; un nom déjà pris entre le contrôle et l'écriture (deux
    personnes en même temps) est refusé par la base : 409, pas 500."""
    try:
        await db.commit()
    except IntegrityError as exc:
        await db.rollback()
        raise HTTPException(
            status_code=409,
            detail="Un élément du même nom vient d'être ajouté ici : rechargez la page.",
        ) from exc


# --- Lecture ---


async def get_page(db: AsyncSession, user: User) -> DocumentsPageOut:
    folders = list((await db.execute(select(DocumentFolder))).scalars().all())
    hidden = await _hidden_folder_ids(db, user, folders)
    folders = [folder for folder in folders if folder.id not in hidden]
    documents = [
        document
        for document in (await db.execute(select(Document))).scalars().all()
        if document.folder_id not in hidden
    ]
    manager = await can_manage(db, user)
    grades = (
        (await db.execute(select(Grade).order_by(Grade.level.desc(), Grade.name))).scalars().all()
        if manager
        else []
    )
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
        can_manage=manager,
        max_upload_bytes=MAX_UPLOAD_BYTES,
        grades=[DocumentGradeOut(id=grade.id, name=grade.name, color=grade.color) for grade in grades],
    )


async def download(db: AsyncSession, user: User, document_id: int, inline: bool) -> Response:
    _ensure_storage()
    document = await _document(db, document_id)
    _not_found_if_hidden(await _hidden_folder_ids(db, user), document.folder_id, "Document")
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


async def search_documents(db: AsyncSession, user: User, raw_query: str) -> DocumentSearchOut:
    query = search.parse_query(raw_query)
    if query.empty:
        return DocumentSearchOut(query=raw_query, results=[], total=0)
    all_folders = list((await db.execute(select(DocumentFolder))).scalars().all())
    hidden = await _hidden_folder_ids(db, user, all_folders)
    folders = [folder for folder in all_folders if folder.id not in hidden]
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
        if document.folder_id in hidden:
            continue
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
    await _commit(db)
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
    if payload.grade_ids is not None:
        known = set(
            (await db.execute(select(Grade.id).where(Grade.id.in_(set(payload.grade_ids))))).scalars()
        )
        folder.grade_ids = json.dumps(sorted(known))
    folder.name = name
    folder.parent_id = parent_id
    folder.updated_at = utcnow()
    await _commit(db)
    await db.refresh(folder)
    return _folder_out(folder, await _user_names(db, {folder.created_by_user_id}))


async def delete_folder(db: AsyncSession, user: User, folder_id: int) -> MessageResponse:
    await _require_manage(db, user)
    folder = await _folder(db, folder_id)
    assert folder is not None
    folders = (await db.execute(select(DocumentFolder))).scalars().all()
    ids = _descendant_ids(folders, folder.id)
    documents = (await db.execute(select(Document).where(Document.folder_id.in_(ids)))).scalars().all()
    keys = await _delete_tree(db, folders, ids, documents)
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
            original, text, indexed, pending = await asyncio.to_thread(_read_text, name, data)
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
                ocr_pending=pending,
                created_by_user_id=user.id,
                updated_by_user_id=user.id,
            )
            db.add(document)
            created.append(document)
        await _commit(db)
    except BaseException:
        await db.rollback()
        await _drop_objects(stored_keys)
        raise
    for document in created:
        await db.refresh(document)
    _schedule_ocr([document.id for document in created if document.ocr_pending])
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
    # Extension inhabituelle (« / », très longue…) : extension_of n'en voit
    # pas, le nom reste tel quel.
    if new_ext and new_ext != search.extension_of(name):
        stem = name.rsplit(".", 1)[0] if "." in name else name
        name = _free_name(
            _clean_name(f"{stem}.{new_ext}", 200),
            await _document_names(db, document.folder_id, exclude_id=document.id),
        )
    content_type = _content_type(name, file.content_type, data)
    original, text, indexed, pending = await asyncio.to_thread(_read_text, name, data)
    key = await _store(data, content_type)
    old_key = document.object_key
    document.name = name
    document.object_key = key
    document.content_type = content_type
    document.size = len(data)
    document.search_text = text
    document.content_text = original
    document.content_indexed = indexed
    document.ocr_pending = pending
    document.updated_by_user_id = user.id
    document.updated_at = utcnow()
    try:
        await _commit(db)
    except BaseException:
        await db.rollback()
        await _drop_objects([key])
        raise
    await db.refresh(document)
    await _drop_objects([old_key])
    if document.ocr_pending:
        _schedule_ocr([document.id])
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
    await _commit(db)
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


# --- Actions groupées (sélection multiple) ---

MAX_ARCHIVE_BYTES = 500 * 1024 * 1024
# Déjà compressés : rangés tels quels dans le ZIP (plus rapide, pas plus lourd).
_STORED_EXTENSIONS = {
    "jpg", "jpeg", "png", "gif", "webp", "zip", "7z", "rar", "gz", "mp3", "mp4",
    "webm", "ogg", "docx", "xlsx", "pptx", "odt", "ods", "odp", "pdf",
}


def _quoted_list(names: list[str], limit: int = 4) -> str:
    shown = ", ".join(f"« {name} »" for name in names[:limit])
    return shown + (f" et {len(names) - limit} autre(s)" if len(names) > limit else "")


async def _selection(
    db: AsyncSession, folder_ids: list[int], document_ids: list[int]
) -> tuple[list[DocumentFolder], list[DocumentFolder], list[Document]]:
    """(tous les dossiers, dossiers choisis, fichiers choisis) ; 404 si l'un
    d'eux n'existe plus."""
    if not folder_ids and not document_ids:
        raise HTTPException(status_code=422, detail="Aucun élément sélectionné.")
    folders = list((await db.execute(select(DocumentFolder))).scalars().all())
    by_id = {folder.id: folder for folder in folders}
    chosen_folders = [by_id[folder_id] for folder_id in dict.fromkeys(folder_ids) if folder_id in by_id]
    documents = (
        list((await db.execute(select(Document).where(Document.id.in_(set(document_ids))))).scalars().all())
        if document_ids
        else []
    )
    if len(chosen_folders) != len(set(folder_ids)) or len(documents) != len(set(document_ids)):
        raise HTTPException(
            status_code=404,
            detail="Un des éléments sélectionnés n'existe plus : rechargez la page.",
        )
    return folders, chosen_folders, documents


async def bulk_move(db: AsyncSession, user: User, payload: DocumentBulkMove) -> DocumentBulkMoveOut:
    """Déplace plusieurs fichiers et dossiers d'un coup : tout ou rien."""
    await _require_manage(db, user)
    destination = payload.destination_id
    await _folder(db, destination)
    folders, chosen_folders, documents = await _selection(db, payload.folder_ids, payload.document_ids)
    for folder in chosen_folders:
        if destination is not None and destination in _descendant_ids(folders, folder.id):
            raise HTTPException(
                status_code=422,
                detail=f"« {folder.name} » ne peut pas aller dans lui-même ni dans un de ses sous-dossiers.",
            )
    moving_folder_ids = {folder.id for folder in chosen_folders}
    moving_document_ids = {document.id for document in documents}

    # Noms déjà pris dans la destination (hors éléments déplacés), puis ceux
    # des éléments qui y arrivent.
    conflicts: list[str] = []
    taken = {
        folder.name.casefold()
        for folder in folders
        if folder.parent_id == destination and folder.id not in moving_folder_ids
    }
    for folder in chosen_folders:
        if folder.name.casefold() in taken:
            conflicts.append(folder.name)
        taken.add(folder.name.casefold())
    condition = Document.folder_id.is_(None) if destination is None else Document.folder_id == destination
    taken_files = {
        name.casefold()
        for document_id, name in (await db.execute(select(Document.id, Document.name).where(condition))).all()
        if document_id not in moving_document_ids
    }
    for document in documents:
        if document.name.casefold() in taken_files:
            conflicts.append(document.name)
        taken_files.add(document.name.casefold())
    if conflicts:
        raise HTTPException(
            status_code=409,
            detail=f"Même nom déjà présent dans la destination : {_quoted_list(conflicts)}. Renommez avant de déplacer.",
        )

    now = utcnow()
    for folder in chosen_folders:
        if folder.parent_id != destination:
            folder.parent_id = destination
            folder.updated_at = now
    for document in documents:
        if document.folder_id != destination:
            document.folder_id = destination
            document.updated_by_user_id = user.id
            document.updated_at = now
    await _commit(db)
    for item in [*chosen_folders, *documents]:
        await db.refresh(item)
    names = await _user_names(
        db,
        {folder.created_by_user_id for folder in chosen_folders}
        | {document.created_by_user_id for document in documents}
        | {document.updated_by_user_id for document in documents},
    )
    return DocumentBulkMoveOut(
        folders=[_folder_out(folder, names) for folder in chosen_folders],
        documents=[_document_out(document, names) for document in documents],
    )


async def bulk_delete(db: AsyncSession, user: User, payload: DocumentSelection) -> MessageResponse:
    """Supprime plusieurs fichiers et dossiers (contenu compris) : tout ou rien."""
    await _require_manage(db, user)
    folders, chosen_folders, documents = await _selection(db, payload.folder_ids, payload.document_ids)
    ids: set[int] = set()
    for folder in chosen_folders:
        ids |= _descendant_ids(folders, folder.id)
    inside = (
        list((await db.execute(select(Document).where(Document.folder_id.in_(ids)))).scalars().all())
        if ids
        else []
    )
    all_documents = {document.id: document for document in [*inside, *documents]}
    keys = await _delete_tree(db, folders, ids, list(all_documents.values()))
    await db.commit()
    await _drop_objects(keys)
    count = len(chosen_folders) + len(documents)
    files = len(all_documents)
    detail = f" ({files} fichier{'s' if files > 1 else ''} au total)" if chosen_folders else ""
    return MessageResponse(message=f"{count} élément{'s' if count > 1 else ''} supprimé{'s' if count > 1 else ''}{detail}.")


async def archive(
    db: AsyncSession, user: User, folder_ids: list[int], document_ids: list[int], check: bool = False
) -> Response:
    """Fichiers et dossiers choisis dans un ZIP (arborescence gardée). Ouvert à
    tous les comptes qui lisent les documents. `check` : vérifie seulement la
    sélection (existe, pas trop lourde), sans construire le ZIP : la page
    affiche l'erreur au lieu d'ouvrir une page d'erreur."""
    _ensure_storage()
    folders, chosen_folders, documents = await _selection(db, folder_ids, document_ids)
    hidden = await _hidden_folder_ids(db, user, folders)
    if any(folder.id in hidden for folder in chosen_folders) or any(
        document.folder_id in hidden for document in documents
    ):
        raise HTTPException(
            status_code=404,
            detail="Un des éléments sélectionnés n'existe plus : rechargez la page.",
        )
    # Les sous-dossiers réservés à d'autres grades restent hors du ZIP.
    folders = [folder for folder in folders if folder.id not in hidden]
    by_id = {folder.id: folder for folder in folders}
    chosen_ids = {folder.id for folder in chosen_folders}

    def has_chosen_ancestor(folder_id: int | None) -> bool:
        seen: set[int] = set()
        while folder_id is not None and folder_id in by_id and folder_id not in seen:
            if folder_id in chosen_ids:
                return True
            seen.add(folder_id)
            folder_id = by_id[folder_id].parent_id
        return False

    used: set[str] = set()

    def unique(path: str) -> str:
        directory, _, name = path.rpartition("/")
        siblings = [existing.rpartition("/")[2] for existing in used if existing.rpartition("/")[0] == directory]
        name = _free_name(name, siblings)
        final = f"{directory}/{name}" if directory else name
        used.add(final)
        return final

    entries: list[tuple[str, str, int]] = []  # (chemin dans le ZIP, clé S3, taille)
    directories: list[str] = []
    tops = [folder for folder in chosen_folders if not has_chosen_ancestor(folder.parent_id)]
    for top in tops:
        top_path = unique(top.name)
        paths = {top.id: top_path}
        tree = _descendant_ids(folders, top.id)
        # Parents avant enfants : chemins construits de proche en proche.
        pending = [folder_id for folder_id in tree if folder_id != top.id]
        while pending:
            progressed = False
            for folder_id in list(pending):
                parent_id = by_id[folder_id].parent_id
                if parent_id in paths:
                    paths[folder_id] = unique(f"{paths[parent_id]}/{by_id[folder_id].name}")
                    pending.remove(folder_id)
                    progressed = True
            if not progressed:
                break
        inside = (await db.execute(select(Document).where(Document.folder_id.in_(tree)))).scalars().all()
        filled = set()
        for document in inside:
            entries.append((unique(f"{paths[document.folder_id]}/{document.name}"), document.object_key, document.size))
            filled.add(document.folder_id)
        directories.extend(path for folder_id, path in paths.items() if folder_id not in filled)
    for document in documents:
        if has_chosen_ancestor(document.folder_id):
            continue  # Déjà dans un dossier choisi.
        entries.append((unique(document.name), document.object_key, document.size))
    total = sum(size for _, _, size in entries)
    if total > MAX_ARCHIVE_BYTES:
        raise HTTPException(
            status_code=413,
            detail=f"Sélection trop lourde pour un ZIP : {MAX_ARCHIVE_BYTES // (1024 * 1024)} Mo au plus.",
        )
    if check:
        return Response(status_code=204)

    def chunks():
        """ZIP produit au fil de l'eau : chaque fichier part dès qu'il est
        lu sur le S3 (rien à attendre, rien sur le disque). Itérateur
        synchrone : Starlette le fait tourner hors de la boucle."""
        sink = _ZipSink()
        try:
            with zipfile.ZipFile(sink, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as archive_file:
                for path, key, _ in entries:
                    data = s3_service.get_bytes(key)
                    if data is None:
                        continue
                    stored = search.extension_of(path) in _STORED_EXTENSIONS
                    archive_file.writestr(
                        path, data, compress_type=zipfile.ZIP_STORED if stored else zipfile.ZIP_DEFLATED
                    )
                    del data
                    yield sink.take()
                for directory in directories:
                    archive_file.writestr(f"{directory}/", b"")
            yield sink.take()
        except S3ServiceError:
            # En-têtes déjà partis : le téléchargement s'arrête (fichier
            # incomplet, signalé par le navigateur).
            logger.exception("ZIP interrompu : fichier illisible sur le S3.")
            raise

    name = f"{tops[0].name}.zip" if len(tops) == 1 and not documents else "Documents.zip"
    ascii_name = name.encode("ascii", "replace").decode().replace('"', "'")
    return StreamingResponse(
        chunks(),
        media_type="application/zip",
        headers={
            "Content-Disposition": f"attachment; filename=\"{ascii_name}\"; filename*=UTF-8''{quote(name)}",
            "Cache-Control": "private, no-store",
            "X-Content-Type-Options": "nosniff",
        },
    )


class _ZipSink(io.RawIOBase):
    """Flux d'écriture sans retour en arrière : zipfile y écrit, on reprend
    les octets au fur et à mesure pour les envoyer."""

    def __init__(self) -> None:
        super().__init__()
        self._parts: list[bytes] = []

    def writable(self) -> bool:
        return True

    def write(self, data) -> int:
        self._parts.append(bytes(data))
        return len(data)

    def take(self) -> bytes:
        data = b"".join(self._parts)
        self._parts.clear()
        return data


# --- OCR en arrière-plan ---

_ocr_lock: asyncio.Lock | None = None


def _schedule_ocr(document_ids: list[int]) -> None:
    """Après l'envoi : OCR des images et PDF scannés, sans faire attendre."""
    if document_ids:
        realtime.run_in_background(index_pending_documents(document_ids))


async def index_pending_documents(document_ids: list[int] | None = None) -> int:
    """Tâche de fond : une erreur est journalisée, jamais remontée."""
    global _ocr_lock
    if _ocr_lock is None:
        _ocr_lock = asyncio.Lock()
    try:
        # Un OCR à la fois : Tesseract occupe déjà un cœur.
        async with _ocr_lock:
            return await _index_pending_documents(document_ids)
    except Exception:
        logger.exception("OCR des documents interrompu.")
        return 0


async def _index_pending_documents(document_ids: list[int] | None) -> int:
    """Lit par OCR les fichiers en attente (`ocr_pending`) : ceux qu'on vient
    d'envoyer (document_ids) ou, au démarrage, tous. Chaque fichier n'est lu
    qu'une fois. Sans Tesseract ni S3, rien n'est fait : ils restent en
    attente pour le prochain démarrage. Renvoie le nombre de fichiers lus."""
    if not s3_service.configured or not await asyncio.to_thread(search.ocr_available):
        return 0
    statement = select(
        Document.id, Document.name, Document.object_key, Document.content_type
    ).where(Document.ocr_pending.is_(True))
    if document_ids is not None:
        statement = statement.where(Document.id.in_(document_ids))
    async with SessionLocal() as db:
        rows = (await db.execute(statement)).all()
    indexed_count = 0
    for document_id, name, key, content_type in rows:
        try:
            data = await asyncio.to_thread(s3_service.get_bytes, key)
        except S3ServiceError:
            logger.warning("Document %s illisible sur le S3 : OCR au prochain démarrage.", document_id)
            continue
        values: dict = {"ocr_pending": False}
        if data and search.needs_ocr(name, data, ""):
            original, text, indexed = await asyncio.to_thread(search.extract_text, name, data)
            values["content_type"] = _content_type(name, content_type, data)
            if indexed:
                values.update(search_text=text, content_text=original, content_indexed=True)
                indexed_count += 1
        async with SessionLocal() as db:
            # Même clé : ni supprimé ni remplacé entre-temps. La date de
            # modification reste celle du fichier : l'OCR n'est pas une
            # modification (sinon `onupdate` la mettrait à maintenant).
            await db.execute(
                update(Document)
                .where(Document.id == document_id, Document.object_key == key)
                .values(**values, updated_at=Document.updated_at)
            )
            await db.commit()
    if rows:
        await realtime.notify_data_changed("/api/documents")
    if indexed_count:
        logger.info("OCR : %s document(s) indexé(s).", indexed_count)
    return indexed_count
