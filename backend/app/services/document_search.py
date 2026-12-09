"""Indexation et recherche de la page Documents.

Indexation : à l'envoi, le texte du fichier est extrait (PDF, Word, Excel,
PowerPoint, OpenDocument, texte, CSV, JSON, HTML…) puis normalisé : minuscules,
sans accents, espaces réduits. Il est gardé en base (`documents.search_text`),
limité à MAX_INDEXED_CHARS. Les images (tickets, captures, photos de papiers)
et les PDF scannés sont lus par reconnaissance de caractères (OCR, Tesseract
en français et anglais) quand Tesseract est installé. Les autres formats
(archives, audio, vidéo…) ne sont trouvés que par leur nom et leur dossier.

Recherche : chaque mot doit se retrouver dans le nom, le chemin (dossiers) ou
le contenu, sans tenir compte des accents ni des majuscules. Elle tolère :
- le début d'un mot (« ordo » trouve « ordonnance ») ;
- une faute de frappe sur les mots d'au moins 4 lettres (« ordonance ») ;
- une expression exacte entre guillemets (« "plan blanc" ») ;
- un filtre par format : `type:pdf`, `ext:docx`.
Les résultats sont classés : nom > chemin > contenu, mot entier > début de mot
> faute de frappe, avec un extrait du contenu autour du premier mot trouvé.
"""

from __future__ import annotations

import html
import io
import logging
import re
import unicodedata
import os
import shutil
import zipfile
from dataclasses import dataclass, field
from difflib import SequenceMatcher
from functools import lru_cache
from xml.etree import ElementTree

logger = logging.getLogger("bces.documents")

MAX_INDEXED_CHARS = 300_000
SNIPPET_RADIUS = 70

_TEXT_EXTENSIONS = {
    "txt", "md", "markdown", "csv", "tsv", "json", "xml", "log", "ini", "yaml",
    "yml", "rtf", "html", "htm",
}
_OOXML = {
    "docx": ("word/document.xml", "word/header", "word/footer", "word/footnotes.xml"),
    "pptx": ("ppt/slides/slide", "ppt/notesSlides/"),
    "xlsx": ("xl/sharedStrings.xml", "xl/worksheets/sheet"),
}
_OPENDOCUMENT = {"odt", "ods", "odp"}
# Formats lus par leur extension : jamais pris pour une image, même si leurs
# premiers octets en imitent une (un CSV qui commence par « BM… »).
_READABLE_EXTENSIONS = _TEXT_EXTENSIONS | set(_OOXML) | _OPENDOCUMENT | {"pdf"}

_WORD = re.compile(r"[a-z0-9]+")
_SPACES = re.compile(r"\s+")


def collapse(text: str) -> str:
    """Espaces réduits : texte d'origine gardé pour les extraits."""
    return _SPACES.sub(" ", text).strip()


_LIGATURES = {"œ": "oe", "Œ": "oe", "æ": "ae", "Æ": "ae", "ß": "ss"}


def _normalize_char(char: str) -> str:
    """Un caractère : minuscules, sans accent, ligatures dépliées (« ﬁ », « œ »)."""
    if char in _LIGATURES:
        return _LIGATURES[char]
    decomposed = unicodedata.normalize("NFKD", char)
    return "".join(part for part in decomposed if not unicodedata.combining(part)).lower()


def normalize(text: str) -> str:
    """Minuscules, sans accents ni ligatures, espaces réduits."""
    return "".join(map(_normalize_char, collapse(text)))


def _original_index(original: str, normalized_position: int) -> int:
    """Position dans `original` (déjà `collapse`) du caractère qui donne la
    position `normalized_position` de `normalize(original)`."""
    length = 0
    for index, char in enumerate(original):
        length += len(_normalize_char(char))
        if length > normalized_position:
            return index
    return len(original)


# Extension : courte, sans espace, avec au moins une lettre. « M. Dupont »
# ou « Version 1.2 » n'en ont pas ; « rapport.pdf », « son.mp3 », « a.7z » oui.
_EXTENSION = re.compile(r"(?=[a-z0-9]*[a-z])[a-z0-9]{1,10}")


def extension_of(name: str) -> str:
    if "." not in name:
        return ""
    ext = name.rsplit(".", 1)[-1].lower()
    return ext if _EXTENSION.fullmatch(ext) else ""


_IMAGE_SIGNATURES = (
    (b"\xff\xd8\xff", "image/jpeg"),
    (b"\x89PNG\r\n\x1a\n", "image/png"),
    (b"GIF87a", "image/gif"),
    (b"GIF89a", "image/gif"),
    (b"BM", "image/bmp"),
    (b"II*\x00", "image/tiff"),
    (b"MM\x00*", "image/tiff"),
)


def image_type(data: bytes) -> str | None:
    """Type d'image lu dans les premiers octets, quel que soit le nom du
    fichier (une photo renommée « Ticket » reste un JPEG)."""
    if data[:4] == b"RIFF" and data[8:12] == b"WEBP":
        return "image/webp"
    for signature, content_type in _IMAGE_SIGNATURES:
        if data.startswith(signature):
            return content_type
    return None


# --- OCR (images, PDF scannés) ---

OCR_TIMEOUT_SECONDS = 60
OCR_MAX_PDF_IMAGES = 30
_OCR_MAX_SIDE = 4000
_OCR_MIN_SIDE = 1200
_WINDOWS_TESSERACT = r"C:\Program Files\Tesseract-OCR\tesseract.exe"


@lru_cache(maxsize=1)
def _ocr_languages() -> str | None:
    """Langues Tesseract à utiliser, ou None si Tesseract est absent."""
    try:
        import pytesseract
    except ImportError:
        return None
    if not shutil.which("tesseract") and os.path.exists(_WINDOWS_TESSERACT):
        pytesseract.pytesseract.tesseract_cmd = _WINDOWS_TESSERACT
    try:
        installed = set(pytesseract.get_languages(config=""))
    except Exception:  # Tesseract non installé.
        return None
    wanted = [language for language in ("fra", "eng") if language in installed]
    return "+".join(wanted) if wanted else None


def ocr_available() -> bool:
    return _ocr_languages() is not None


def _ocr_image(image) -> str:
    import pytesseract
    from PIL import ImageOps

    languages = _ocr_languages()
    if languages is None:
        raise RuntimeError("OCR indisponible")
    image = ImageOps.exif_transpose(image).convert("L")
    # Taille utile à Tesseract : petites captures agrandies, photos énormes réduites.
    longest = max(image.size)
    if longest > _OCR_MAX_SIDE:
        image.thumbnail((_OCR_MAX_SIDE, _OCR_MAX_SIDE))
    elif 0 < longest < _OCR_MIN_SIDE:
        factor = min(3.0, _OCR_MIN_SIDE / longest)
        image = image.resize((round(image.width * factor), round(image.height * factor)))
    return pytesseract.image_to_string(image, lang=languages, timeout=OCR_TIMEOUT_SECONDS)


def _image_text(data: bytes) -> str:
    from PIL import Image

    with Image.open(io.BytesIO(data)) as image:
        image.seek(0)  # GIF ou TIFF animé : première image.
        return _ocr_image(image)


# --- Extraction ---


def _decode(data: bytes) -> str:
    encodings = ["utf-8-sig"]
    if data[:2] in (b"\xff\xfe", b"\xfe\xff"):
        encodings.insert(0, "utf-16")
    for encoding in encodings:
        try:
            return data.decode(encoding)
        except UnicodeDecodeError:
            pass
    return data.decode("cp1252", errors="replace")


def _strip_markup(text: str) -> str:
    text = re.sub(r"(?is)<(script|style)\b.*?</\1>", " ", text)
    text = re.sub(r"<[^>]+>", " ", text)
    return html.unescape(text)


def _strip_rtf(text: str) -> str:
    text = re.sub(r"\\'[0-9a-f]{2}", " ", text)
    text = re.sub(r"\\[a-z]+-?\d* ?", " ", text)
    return text.replace("{", " ").replace("}", " ")


def _xml_text(data: bytes) -> str:
    try:
        root = ElementTree.fromstring(data)
    except ElementTree.ParseError:
        return _strip_markup(data.decode("utf-8", errors="ignore"))
    return " ".join(part.strip() for part in root.itertext() if part.strip())


def _zip_text(data: bytes, prefixes: tuple[str, ...]) -> str:
    parts: list[str] = []
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        names = sorted(
            name
            for name in archive.namelist()
            if name.endswith(".xml") and any(name.startswith(prefix) for prefix in prefixes)
        )
        for name in names:
            info = archive.getinfo(name)
            if info.file_size > 50 * 1024 * 1024:  # Protection contre une archive piégée.
                continue
            parts.append(_xml_text(archive.read(name)))
            if sum(map(len, parts)) > MAX_INDEXED_CHARS:
                break
    return " ".join(parts)


def _is_pdf(name: str, data: bytes) -> bool:
    return extension_of(name) == "pdf" or data.startswith(b"%PDF-")


def _is_image(name: str, data: bytes) -> bool:
    return bool(image_type(data)) and extension_of(name) not in _READABLE_EXTENSIONS


def _scanned(text: str, pages: int) -> bool:
    """Presque pas de texte pour ce nombre de pages : PDF scanné."""
    return len(collapse(text)) < 20 * max(1, pages)


def needs_ocr(name: str, data: bytes, original: str) -> bool:
    """Image, ou PDF presque sans texte : à lire par OCR (en arrière-plan)."""
    if _is_pdf(name, data):
        from pypdf import PdfReader

        try:
            pages = len(PdfReader(io.BytesIO(data)).pages)
        except Exception:  # PDF illisible : l'OCR n'y fera rien.
            return False
        return _scanned(original, pages)
    return _is_image(name, data)


def _pdf_text(data: bytes, ocr: bool) -> str:
    from pypdf import PdfReader

    reader = PdfReader(io.BytesIO(data))
    parts: list[str] = []
    for page in reader.pages:
        try:
            parts.append(page.extract_text() or "")
        except Exception:  # Page illisible : on garde les autres.
            continue
        if sum(map(len, parts)) > MAX_INDEXED_CHARS:
            break
    text = " ".join(parts)
    # Presque pas de texte : PDF scanné, on lit ses images.
    if ocr and _scanned(text, len(reader.pages)) and ocr_available():
        scanned = _pdf_images_text(reader)
        if scanned:
            text = f"{text} {scanned}"
    return text


def _pdf_images_text(reader) -> str:
    parts: list[str] = []
    seen = 0
    for page in reader.pages:
        try:
            images = list(page.images)
        except Exception:
            continue
        for picture in images:
            seen += 1
            if seen > OCR_MAX_PDF_IMAGES:
                return " ".join(parts)
            try:
                parts.append(_ocr_image(picture.image))
            except Exception:
                continue
            if sum(map(len, parts)) > MAX_INDEXED_CHARS:
                return " ".join(parts)
    return " ".join(parts)


def extract_text(name: str, data: bytes, ocr: bool = True) -> tuple[str, str, bool]:
    """(texte d'origine, texte normalisé, contenu lu ?). Jamais d'exception :
    un fichier illisible reste trouvable par son nom. `ocr` faux : images et
    PDF scannés ne sont pas lus (OCR fait plus tard, cf. needs_ocr)."""
    ext = extension_of(name)
    try:
        if _is_pdf(name, data):
            text = _pdf_text(data, ocr)
        elif _is_image(name, data):
            if not ocr or not ocr_available():
                return "", "", False
            text = _image_text(data)
        elif ext in _OOXML:
            text = _zip_text(data, _OOXML[ext])
        elif ext in _OPENDOCUMENT:
            text = _zip_text(data, ("content.xml",))
        elif ext in {"html", "htm", "xml"}:
            text = _strip_markup(_decode(data))
        elif ext == "rtf":
            text = _strip_rtf(_decode(data))
        elif ext in _TEXT_EXTENSIONS:
            text = _decode(data)
        else:
            return "", "", False
    except Exception as exc:  # Fichier abîmé ou chiffré.
        logger.info("Contenu non indexé (%s) : %s", name, exc)
        return "", "", False
    original = collapse(text)[:MAX_INDEXED_CHARS]
    return original, normalize(original), True


# --- Recherche ---


@dataclass
class Query:
    words: list[str] = field(default_factory=list)
    phrases: list[str] = field(default_factory=list)
    extensions: set[str] = field(default_factory=set)

    @property
    def empty(self) -> bool:
        return not (self.words or self.phrases or self.extensions)


def parse_query(raw: str) -> Query:
    query = Query()
    for phrase in re.findall(r'"([^"]+)"', raw):
        normalized = normalize(phrase)
        if normalized:
            query.phrases.append(normalized)
    rest = re.sub(r'"[^"]*"', " ", raw)
    for token in rest.split():
        lowered = token.lower()
        if ":" in lowered and lowered.split(":", 1)[0] in {"type", "ext", "format"}:
            for ext in lowered.split(":", 1)[1].split(","):
                if ext.strip(". "):
                    query.extensions.add(ext.strip(". "))
            continue
        query.words.extend(_WORD.findall(normalize(token)))
    return query


@dataclass
class Candidate:
    """Un élément à classer : fichier ou dossier."""

    name: str
    path: str  # Chemin des dossiers parents, normalisé.
    content: str = ""  # Contenu normalisé (fichiers).
    extension: str = ""
    original: str = ""  # Contenu tel qu'écrit, pour l'extrait.


@dataclass
class Match:
    score: float
    snippet: str | None
    matched: list[str]


def _fuzzy(word: str, candidates: set[str]) -> str | None:
    """Mot proche (une faute de frappe), pour les mots d'au moins 4 lettres."""
    if len(word) < 4:
        return None
    best, best_ratio = None, 0.0
    for candidate in candidates:
        if abs(len(candidate) - len(word)) > 2 or candidate[0] != word[0]:
            continue
        ratio = SequenceMatcher(None, word, candidate).ratio()
        if ratio > best_ratio:
            best, best_ratio = candidate, ratio
    threshold = 0.8 if len(word) < 7 else 0.75
    return best if best_ratio >= threshold else None


def _word_score(word: str, words: set[str], text: str, weight: float) -> tuple[float, str | None]:
    if word in words:
        return 3 * weight, word
    prefixed = next((candidate for candidate in words if candidate.startswith(word)), None)
    if prefixed:
        return 2 * weight, prefixed
    if len(word) >= 3 and word in text:  # Milieu d'un mot ou mot collé.
        return 1.2 * weight, word
    near = _fuzzy(word, words)
    if near:
        return 1 * weight, near
    return 0.0, None


def _snippet(content: str, needles: list[str], original: str = "") -> str | None:
    if not content:
        return None
    positions = [content.find(needle) for needle in needles if needle]
    positions = [position for position in positions if position >= 0]
    if not positions:
        return None
    # Extrait pris dans le texte d'origine (accents, majuscules) quand il est
    # là, sinon dans le texte normalisé.
    source = original or content
    position = _original_index(original, min(positions)) if original else min(positions)
    start = max(0, position - SNIPPET_RADIUS)
    end = min(len(source), position + SNIPPET_RADIUS * 2)
    snippet = source[start:end].strip()
    return ("…" if start > 0 else "") + snippet + ("…" if end < len(source) else "")


def score(candidate: Candidate, query: Query) -> Match | None:
    """Score de pertinence, ou None si un mot (ou une expression) manque."""
    if query.extensions and candidate.extension not in query.extensions:
        return None
    name = normalize(candidate.name)
    fields = (
        (name, set(_WORD.findall(name)), 10.0),
        (candidate.path, set(_WORD.findall(candidate.path)), 3.0),
        (candidate.content, None, 1.0),
    )
    total = 0.0
    matched: list[str] = []
    for phrase in query.phrases:
        best = max(
            (weight * 4 for text, _, weight in fields if text and phrase in text),
            default=0.0,
        )
        if not best:
            return None
        total += best
        matched.append(phrase)
    content_words: set[str] | None = None
    for word in query.words:
        best, hit = 0.0, None
        for text, words, weight in fields:
            if not text:
                continue
            if words is None:
                # Contenu : mot entier ou début de mot sans tout découper, puis
                # faute de frappe seulement si rien d'autre.
                if re.search(rf"\b{re.escape(word)}\b", text):
                    value, found = 3 * weight, word
                elif re.search(rf"\b{re.escape(word)}", text):
                    value, found = 2 * weight, word
                elif len(word) >= 3 and word in text:
                    value, found = 1.2 * weight, word
                else:
                    if best:
                        continue
                    if content_words is None:
                        content_words = set(_WORD.findall(text))
                    near = _fuzzy(word, content_words)
                    value, found = (weight, near) if near else (0.0, None)
            else:
                value, found = _word_score(word, words, text, weight)
            if value > best:
                best, hit = value, found
        if not best:
            return None
        total += best
        if hit:
            matched.append(hit)
    if query.extensions and not (query.words or query.phrases):
        total = 1.0
    # Plus le contenu cite les mots, mieux c'est (plafonné).
    if candidate.content:
        total += min(3.0, sum(candidate.content.count(word) for word in matched) * 0.1)
    return Match(
        score=total,
        snippet=_snippet(candidate.content, matched, candidate.original),
        matched=matched,
    )
