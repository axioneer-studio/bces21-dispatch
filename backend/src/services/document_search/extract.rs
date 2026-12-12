//! Extraction du texte d'un fichier pour la recherche. Fonctions bloquantes :
//! à appeler hors du runtime (`spawn_blocking`).

use std::io::{Cursor, Read};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::LazyLock;

use pdf_extract::{Document as PdfDocument, PlainTextOutput, output_doc_page};
use quick_xml::Reader;
use quick_xml::events::Event;
use regex::Regex;

use super::ocr;
use super::{MAX_INDEXED_CHARS, collapse, extension_of, image_type, normalize};

const TEXT_EXTENSIONS: [&str; 14] = [
    "txt", "md", "markdown", "csv", "tsv", "json", "xml", "log", "ini", "yaml", "yml",
    "rtf", "html", "htm",
];
const OPENDOCUMENT: [&str; 3] = ["odt", "ods", "odp"];
/// Plus gros fichier XML lu dans une archive (protection contre une archive piégée).
const MAX_ZIP_ENTRY: u64 = 50 * 1024 * 1024;

fn ooxml_prefixes(ext: &str) -> Option<&'static [&'static str]> {
    match ext {
        "docx" => Some(&[
            "word/document.xml",
            "word/header",
            "word/footer",
            "word/footnotes.xml",
        ]),
        "pptx" => Some(&["ppt/slides/slide", "ppt/notesSlides/"]),
        "xlsx" => Some(&["xl/sharedStrings.xml", "xl/worksheets/sheet"]),
        _ => None,
    }
}

/// Formats lus par leur extension : jamais pris pour une image, même si leurs
/// premiers octets en imitent une (un CSV qui commence par « BM… »).
fn readable_extension(ext: &str) -> bool {
    TEXT_EXTENSIONS.contains(&ext)
        || ooxml_prefixes(ext).is_some()
        || OPENDOCUMENT.contains(&ext)
        || ext == "pdf"
}

/// Texte d'origine réduit, sa version normalisée, et s'il a été lu.
#[derive(Debug, Default, PartialEq)]
pub struct Extracted {
    pub original: String,
    pub text: String,
    pub indexed: bool,
}

// --- Décodage ---

const CP1252: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
    '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ',
    '\u{9d}', 'ž', 'Ÿ',
];

fn decode_utf16(data: &[u8]) -> Option<String> {
    let little = data.starts_with(b"\xff\xfe");
    let body = &data[2..];
    if !body.len().is_multiple_of(2) {
        return None;
    }
    let units = body.as_chunks::<2>().0.iter().map(|pair| {
        if little {
            u16::from_le_bytes([pair[0], pair[1]])
        } else {
            u16::from_be_bytes([pair[0], pair[1]])
        }
    });
    char::decode_utf16(units).collect::<Result<String, _>>().ok()
}

/// UTF-16 (avec BOM), UTF-8 (BOM retiré), sinon Windows-1252.
pub(super) fn decode(data: &[u8]) -> String {
    if (data.starts_with(b"\xff\xfe") || data.starts_with(b"\xfe\xff"))
        && let Some(text) = decode_utf16(data)
    {
        return text;
    }
    let body = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data);
    if let Ok(text) = std::str::from_utf8(body) {
        return text.to_owned();
    }
    data.iter()
        .map(|&byte| match byte {
            0x80..=0x9f => CP1252[usize::from(byte - 0x80)],
            _ => char::from(byte),
        })
        .collect()
}

static SCRIPT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<script\b.*?</script>").expect("motif valide"));
static STYLE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<style\b.*?</style>").expect("motif valide"));
static TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<[^>]+>").expect("motif valide"));
static RTF_HEX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\\'[0-9a-f]{2}").expect("motif valide"));
static RTF_WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\\[a-z]+-?\d* ?").expect("motif valide"));

pub(super) fn strip_markup(text: &str) -> String {
    let text = SCRIPT.replace_all(text, " ");
    let text = STYLE.replace_all(&text, " ");
    let text = TAG.replace_all(&text, " ");
    html_escape::decode_html_entities(&text).into_owned()
}

pub(super) fn strip_rtf(text: &str) -> String {
    let text = RTF_HEX.replace_all(text, " ");
    RTF_WORD.replace_all(&text, " ").replace(['{', '}'], " ")
}

fn entity(name: &str) -> Option<char> {
    Some(match name {
        "lt" => '<',
        "gt" => '>',
        "amp" => '&',
        "apos" => '\'',
        "quot" => '"',
        _ => return None,
    })
}

/// Textes d'un document XML (comme `itertext`), ou `None` s'il est mal formé.
fn xml_parts(data: &[u8]) -> Option<Vec<String>> {
    let mut reader = Reader::from_reader(data);
    let mut buffer = Vec::new();
    let mut parts = Vec::new();
    let mut current = String::new();
    let flush = |current: &mut String, parts: &mut Vec<String>| {
        let part = current.trim();
        if !part.is_empty() {
            parts.push(part.to_owned());
        }
        current.clear();
    };
    let mut depth = 0usize;
    loop {
        match reader.read_event_into(&mut buffer).ok()? {
            Event::Eof => break,
            Event::Start(_) => {
                flush(&mut current, &mut parts);
                depth += 1;
            }
            Event::End(_) => {
                flush(&mut current, &mut parts);
                depth = depth.checked_sub(1)?;
            }
            Event::Empty(_) => flush(&mut current, &mut parts),
            Event::Text(text) if depth > 0 => current.push_str(&text.xml10_content()),
            Event::CData(data) if depth > 0 => current.push_str(data.as_ref()),
            Event::GeneralRef(reference) if depth > 0 => {
                if reference.is_char_ref() {
                    current.push(reference.resolve_char_ref().ok()??);
                } else {
                    current.push(entity(reference.as_ref())?);
                }
            }
            _ => {}
        }
        buffer.clear();
    }
    flush(&mut current, &mut parts);
    (depth == 0).then_some(parts)
}

pub(super) fn xml_text(data: &[u8]) -> String {
    match xml_parts(data) {
        Some(parts) => parts.join(" "),
        None => strip_markup(&String::from_utf8_lossy(data).replace('\u{fffd}', "")),
    }
}

fn zip_text(data: &[u8], prefixes: &[&str]) -> anyhow::Result<String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(data))?;
    let mut names: Vec<String> = archive
        .file_names()
        .filter_map(Result::ok)
        .filter(|name| {
            name.ends_with(".xml")
                && prefixes.iter().any(|prefix| name.starts_with(prefix))
        })
        .map(|name| name.into_owned())
        .collect();
    names.sort();
    let mut parts: Vec<String> = Vec::new();
    let mut length = 0;
    for name in names {
        let mut entry = archive.by_name(&name)?;
        if entry.size() > MAX_ZIP_ENTRY {
            continue;
        }
        let mut content = Vec::new();
        entry.by_ref().take(MAX_ZIP_ENTRY).read_to_end(&mut content)?;
        let text = xml_text(&content);
        length += text.chars().count();
        parts.push(text);
        if length > MAX_INDEXED_CHARS {
            break;
        }
    }
    Ok(parts.join(" "))
}

// --- PDF ---

fn is_pdf(name: &str, data: &[u8]) -> bool {
    extension_of(name) == "pdf" || data.starts_with(b"%PDF-")
}

fn is_image(name: &str, data: &[u8]) -> bool {
    image_type(data).is_some() && !readable_extension(&extension_of(name))
}

/// Presque pas de texte pour ce nombre de pages : PDF scanné.
fn scanned(text: &str, pages: usize) -> bool {
    collapse(text).chars().count() < 20 * pages.max(1)
}

/// PDF ouvert (déchiffré s'il n'a pas de mot de passe).
fn open_pdf(data: &[u8]) -> anyhow::Result<PdfDocument> {
    let mut document = catch_unwind(AssertUnwindSafe(|| PdfDocument::load_mem(data)))
        .map_err(|_| anyhow::anyhow!("PDF illisible"))??;
    if document.is_encrypted() {
        document.decrypt("")?;
    }
    Ok(document)
}

fn pdf_text(data: &[u8], with_ocr: bool) -> anyhow::Result<String> {
    let document = open_pdf(data)?;
    let pages = document.get_pages();
    let mut parts: Vec<String> = Vec::new();
    let mut length = 0;
    for &number in pages.keys() {
        let page = catch_unwind(AssertUnwindSafe(|| {
            let mut text = String::new();
            output_doc_page(&document, &mut PlainTextOutput::new(&mut text), number)
                .map(|()| text)
        }));
        // Page illisible : on garde les autres.
        let Ok(Ok(text)) = page else {
            continue;
        };
        length += text.chars().count();
        parts.push(text);
        if length > MAX_INDEXED_CHARS {
            break;
        }
    }
    let mut text = parts.join(" ");
    // Presque pas de texte : PDF scanné, on lit ses images.
    if with_ocr && scanned(&text, pages.len()) && ocr::available() {
        let images = ocr::pdf_images_text(&document);
        if !images.is_empty() {
            text = format!("{text} {images}");
        }
    }
    Ok(text)
}

/// Image, ou PDF presque sans texte : à lire par OCR (en arrière-plan).
pub fn needs_ocr(name: &str, data: &[u8], original: &str) -> bool {
    if is_pdf(name, data) {
        return match open_pdf(data) {
            Ok(document) => scanned(original, document.get_pages().len()),
            Err(_) => false, // PDF illisible : l'OCR n'y fera rien.
        };
    }
    is_image(name, data)
}

fn read_text(name: &str, data: &[u8], with_ocr: bool) -> anyhow::Result<Option<String>> {
    let ext = extension_of(name);
    Ok(Some(if is_pdf(name, data) {
        pdf_text(data, with_ocr)?
    } else if is_image(name, data) {
        if !with_ocr || !ocr::available() {
            return Ok(None);
        }
        ocr::image_text(data)?
    } else if let Some(prefixes) = ooxml_prefixes(&ext) {
        zip_text(data, prefixes)?
    } else if OPENDOCUMENT.contains(&ext.as_str()) {
        zip_text(data, &["content.xml"])?
    } else if matches!(ext.as_str(), "html" | "htm" | "xml") {
        strip_markup(&decode(data))
    } else if ext == "rtf" {
        strip_rtf(&decode(data))
    } else if TEXT_EXTENSIONS.contains(&ext.as_str()) {
        decode(data)
    } else {
        return Ok(None);
    }))
}

/// Texte du fichier. Jamais d'erreur : un fichier illisible reste trouvable
/// par son nom. `with_ocr` faux : images et PDF scannés ne sont pas lus (OCR
/// fait plus tard, voir `needs_ocr`).
pub fn extract_text(name: &str, data: &[u8], with_ocr: bool) -> Extracted {
    match read_text(name, data, with_ocr) {
        Ok(Some(text)) => {
            let original: String =
                collapse(&text).chars().take(MAX_INDEXED_CHARS).collect();
            Extracted {
                text: normalize(&original),
                original,
                indexed: true,
            }
        }
        Ok(None) => Extracted::default(),
        Err(error) => {
            // Fichier abîmé ou chiffré.
            tracing::info!(name, %error, "contenu non indexé");
            Extracted::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn decoding_follows_boms_and_falls_back_to_cp1252() {
        assert_eq!(decode(b"\xef\xbb\xbfCaf\xc3\xa9"), "Café");
        assert_eq!(decode(b"\xff\xfeh\x00i\x00"), "hi");
        assert_eq!(decode(b"Caf\xe9 \x80"), "Café €");
    }

    #[test]
    fn markup_is_stripped() {
        assert_eq!(
            collapse(&strip_markup(
                "<style>p{}</style><p>Plan&nbsp;blanc &amp; rouge</p><script>x()</script>"
            )),
            "Plan blanc & rouge"
        );
        assert_eq!(
            collapse(&strip_rtf(r"{\rtf1\ansi Bonjour \'e9 {\b gras}}")),
            "Bonjour gras"
        );
        assert_eq!(
            xml_text(b"<a>Un <b>deux</b> trois &amp; <c/>quatre</a>"),
            "Un deux trois & quatre"
        );
        assert_eq!(collapse(&xml_text(b"<a>cass\xc3\xa9<b>")), "cassé");
    }

    #[test]
    fn text_files_and_office_documents_are_read() {
        let extracted =
            extract_text("notes.txt", "Élève  à\nl'hôpital".as_bytes(), false);
        assert_eq!(extracted.original, "Élève à l'hôpital");
        assert_eq!(extracted.text, "eleve a l'hopital");
        assert!(extracted.indexed);
        assert_eq!(extract_text("son.mp3", b"ID3", true), Extracted::default());

        let mut buffer = Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut buffer);
            let options = zip::write::SimpleFileOptions::default();
            writer.start_file("word/document.xml", options).unwrap();
            writer
                .write_all(
                    b"<w:document><w:t>Protocole</w:t><w:t>plan blanc</w:t></w:document>",
                )
                .unwrap();
            writer.start_file("word/styles.xml", options).unwrap();
            writer.write_all(b"<s>ignore</s>").unwrap();
            writer.finish().unwrap();
        }
        let extracted = extract_text("protocole.docx", buffer.get_ref(), false);
        assert_eq!(extracted.original, "Protocole plan blanc");
    }

    #[test]
    fn images_wait_for_ocr() {
        let png = b"\x89PNG\r\n\x1a\n0000";
        assert!(needs_ocr("ticket", png, ""));
        assert!(!needs_ocr("table.csv", b"BM,1,2", ""));
        assert_eq!(extract_text("ticket", png, false), Extracted::default());
        assert!(!needs_ocr("faux.pdf", b"%PDF-casse", ""));
    }
}
