//! Indexation et recherche de la page Documents.
//!
//! Indexation : à l'envoi, le texte du fichier est extrait (PDF, Word, Excel,
//! PowerPoint, OpenDocument, texte, CSV, JSON, HTML…) puis normalisé :
//! minuscules, sans accents, espaces réduits (`extract`). Les images et les PDF
//! scannés sont lus par OCR (Tesseract, français et anglais) quand il est
//! installé (`ocr`). Les autres formats ne sont trouvés que par leur nom.
//!
//! Recherche : chaque mot doit se retrouver dans le nom, le chemin (dossiers)
//! ou le contenu, sans tenir compte des accents ni des majuscules. Elle tolère
//! le début d'un mot, une faute de frappe (mots de 4 lettres et plus), une
//! expression exacte entre guillemets et un filtre `type:pdf` / `ext:docx`.
//! Classement : nom > chemin > contenu, mot entier > début > faute de frappe.

mod difflib;
pub mod extract;
pub mod ocr;

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::canonical_combining_class;

pub use extract::{Extracted, extract_text, needs_ocr};

pub const MAX_INDEXED_CHARS: usize = 300_000;
const SNIPPET_RADIUS: usize = 70;

static WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("[a-z0-9]+").expect("motif valide"));
static SPACES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s+").expect("motif valide"));
static PHRASE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#""([^"]+)""#).expect("motif valide"));
static QUOTED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#""[^"]*""#).expect("motif valide"));

/// Espaces réduits : texte d'origine gardé pour les extraits.
pub fn collapse(text: &str) -> String {
    SPACES.replace_all(text, " ").trim().to_owned()
}

/// Un caractère : minuscules, sans accent, ligatures dépliées (« ﬁ », « œ »).
fn normalize_char(c: char, out: &mut String) {
    match c {
        'œ' | 'Œ' => out.push_str("oe"),
        'æ' | 'Æ' => out.push_str("ae"),
        'ß' => out.push_str("ss"),
        _ => {
            for part in std::iter::once(c).nfkd() {
                if canonical_combining_class(part) == 0 {
                    out.extend(part.to_lowercase());
                }
            }
        }
    }
}

fn normalized_len(c: char) -> usize {
    let mut buffer = String::new();
    normalize_char(c, &mut buffer);
    buffer.chars().count()
}

/// Minuscules, sans accents ni ligatures, espaces réduits.
pub fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in collapse(text).chars() {
        normalize_char(c, &mut out);
    }
    out
}

/// Position (en caractères) dans `original` (déjà réduit) du caractère qui
/// donne la position `position` de `normalize(original)`.
fn original_index(original: &[char], position: usize) -> usize {
    let mut length = 0;
    for (index, c) in original.iter().enumerate() {
        length += normalized_len(*c);
        if length > position {
            return index;
        }
    }
    original.len()
}

/// Extension : courte, sans espace, avec au moins une lettre (« rapport.pdf »,
/// « a.7z ») ; « M. Dupont » ou « Version 1.2 » n'en ont pas.
pub fn extension_of(name: &str) -> String {
    let Some((_, ext)) = name.rsplit_once('.') else {
        return String::new();
    };
    let ext = ext.to_lowercase();
    let valid = (1..=10).contains(&ext.chars().count())
        && ext.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && ext.chars().any(|c| c.is_ascii_lowercase());
    if valid {
        ext
    } else {
        String::new()
    }
}

const IMAGE_SIGNATURES: [(&[u8], &str); 7] = [
    (b"\xff\xd8\xff", "image/jpeg"),
    (b"\x89PNG\r\n\x1a\n", "image/png"),
    (b"GIF87a", "image/gif"),
    (b"GIF89a", "image/gif"),
    (b"BM", "image/bmp"),
    (b"II*\x00", "image/tiff"),
    (b"MM\x00*", "image/tiff"),
];

/// Type d'image lu dans les premiers octets, quel que soit le nom du fichier.
pub fn image_type(data: &[u8]) -> Option<&'static str> {
    if data.len() >= 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    IMAGE_SIGNATURES
        .iter()
        .find(|(signature, _)| data.starts_with(signature))
        .map(|(_, kind)| *kind)
}

// --- Requête ---

#[derive(Debug, Default, PartialEq)]
pub struct Query {
    pub words: Vec<String>,
    pub phrases: Vec<String>,
    pub extensions: HashSet<String>,
}

impl Query {
    pub fn is_empty(&self) -> bool {
        self.words.is_empty() && self.phrases.is_empty() && self.extensions.is_empty()
    }
}

pub fn parse_query(raw: &str) -> Query {
    let mut query = Query::default();
    for capture in PHRASE.captures_iter(raw) {
        let normalized = normalize(&capture[1]);
        if !normalized.is_empty() {
            query.phrases.push(normalized);
        }
    }
    let rest = QUOTED.replace_all(raw, " ");
    for token in rest.split_whitespace() {
        let lowered = token.to_lowercase();
        if let Some((filter, values)) = lowered.split_once(':')
            && matches!(filter, "type" | "ext" | "format")
        {
            for ext in values.split(',') {
                let ext = ext.trim_matches(|c| c == '.' || c == ' ');
                if !ext.is_empty() {
                    query.extensions.insert(ext.to_owned());
                }
            }
            continue;
        }
        query
            .words
            .extend(WORD.find_iter(&normalize(token)).map(|m| m.as_str().to_owned()));
    }
    query
}

/// Un élément à classer : fichier ou dossier.
#[derive(Debug, Default)]
pub struct Candidate<'a> {
    pub name: &'a str,
    /// Chemin des dossiers parents, normalisé.
    pub path: &'a str,
    /// Contenu normalisé (fichiers).
    pub content: &'a str,
    pub extension: &'a str,
    /// Contenu tel qu'écrit, pour l'extrait.
    pub original: &'a str,
}

#[derive(Debug, PartialEq)]
pub struct Match {
    pub score: f64,
    pub snippet: Option<String>,
    pub matched: Vec<String>,
}

/// Mots d'un texte, sans doublon, dans leur ordre d'apparition.
fn words_of(text: &str) -> Vec<&str> {
    let mut seen = HashSet::new();
    WORD.find_iter(text).map(|m| m.as_str()).filter(|w| seen.insert(*w)).collect()
}

/// Mot proche (une faute de frappe), pour les mots d'au moins 4 lettres.
fn fuzzy(word: &str, candidates: &[&str]) -> Option<String> {
    let length = word.chars().count();
    if length < 4 {
        return None;
    }
    let first = word.chars().next();
    let (mut best, mut best_ratio) = (None, 0.0);
    for candidate in candidates {
        if candidate.chars().count().abs_diff(length) > 2
            || candidate.chars().next() != first
        {
            continue;
        }
        let ratio = difflib::ratio(word, candidate);
        if ratio > best_ratio {
            best = Some(*candidate);
            best_ratio = ratio;
        }
    }
    let threshold = if length < 7 {
        0.8
    } else {
        0.75
    };
    best.filter(|_| best_ratio >= threshold).map(str::to_owned)
}

fn word_score(
    word: &str,
    words: &[&str],
    text: &str,
    weight: f64,
) -> (f64, Option<String>) {
    if words.contains(&word) {
        return (3.0 * weight, Some(word.to_owned()));
    }
    if let Some(prefixed) = words.iter().find(|candidate| candidate.starts_with(word)) {
        return (2.0 * weight, Some((*prefixed).to_owned()));
    }
    if word.chars().count() >= 3 && text.contains(word) {
        return (1.2 * weight, Some(word.to_owned()));
    }
    match fuzzy(word, words) {
        Some(near) => (weight, Some(near)),
        None => (0.0, None),
    }
}

fn char_index(text: &str, byte: usize) -> usize {
    text[..byte].chars().count()
}

fn snippet(content: &str, needles: &[String], original: &str) -> Option<String> {
    if content.is_empty() {
        return None;
    }
    let position = needles
        .iter()
        .filter(|needle| !needle.is_empty())
        .filter_map(|needle| content.find(needle.as_str()))
        .min()
        .map(|byte| char_index(content, byte))?;
    // Extrait pris dans le texte d'origine (accents, majuscules) quand il est
    // là, sinon dans le texte normalisé.
    let source: Vec<char> = if original.is_empty() {
        content.chars().collect()
    } else {
        original.chars().collect()
    };
    let position = if original.is_empty() {
        position
    } else {
        original_index(&source, position)
    };
    let start = position.saturating_sub(SNIPPET_RADIUS);
    let end = source.len().min(position + SNIPPET_RADIUS * 2);
    let start = start.min(end);
    let text: String = source[start..end].iter().collect();
    Some(format!(
        "{}{}{}",
        if start > 0 {
            "…"
        } else {
            ""
        },
        text.trim(),
        if end < source.len() {
            "…"
        } else {
            ""
        }
    ))
}

/// Mots de la requête compilés une fois : mot entier, puis début de mot.
pub struct CompiledQuery<'q> {
    query: &'q Query,
    patterns: Vec<(Regex, Regex)>,
}

impl<'q> CompiledQuery<'q> {
    pub fn new(query: &'q Query) -> Self {
        let patterns = query
            .words
            .iter()
            .map(|word| {
                let escaped = regex::escape(word);
                (
                    Regex::new(&format!(r"\b{escaped}\b")).expect("motif échappé"),
                    Regex::new(&format!(r"\b{escaped}")).expect("motif échappé"),
                )
            })
            .collect();
        Self {
            query,
            patterns,
        }
    }

    /// Score de pertinence, ou `None` si un mot (ou une expression) manque.
    pub fn score(&self, candidate: &Candidate<'_>) -> Option<Match> {
        let query = self.query;
        if !query.extensions.is_empty() && !query.extensions.contains(candidate.extension)
        {
            return None;
        }
        let name = normalize(candidate.name);
        let name_words = words_of(&name);
        let path_words = words_of(candidate.path);
        let fields: [(&str, Option<&[&str]>, f64); 3] = [
            (&name, Some(&name_words), 10.0),
            (candidate.path, Some(&path_words), 3.0),
            (candidate.content, None, 1.0),
        ];
        let mut total = 0.0;
        let mut matched: Vec<String> = Vec::new();
        for phrase in &query.phrases {
            let best = fields
                .iter()
                .filter(|(text, _, _)| !text.is_empty() && text.contains(phrase.as_str()))
                .map(|(_, _, weight)| weight * 4.0)
                .fold(0.0, f64::max);
            if best == 0.0 {
                return None;
            }
            total += best;
            matched.push(phrase.clone());
        }
        let mut content_words: Option<Vec<&str>> = None;
        for (word, (whole, start)) in query.words.iter().zip(&self.patterns) {
            let (mut best, mut hit) = (0.0, None);
            for (text, words, weight) in &fields {
                if text.is_empty() {
                    continue;
                }
                let (value, found) = match words {
                    Some(words) => word_score(word, words, text, *weight),
                    None => {
                        // Contenu : mot entier ou début de mot sans tout découper,
                        // puis faute de frappe seulement si rien d'autre.
                        if whole.is_match(text) {
                            (3.0 * weight, Some(word.clone()))
                        } else if start.is_match(text) {
                            (2.0 * weight, Some(word.clone()))
                        } else if word.chars().count() >= 3
                            && text.contains(word.as_str())
                        {
                            (1.2 * weight, Some(word.clone()))
                        } else {
                            if best > 0.0 {
                                continue;
                            }
                            let words =
                                content_words.get_or_insert_with(|| words_of(text));
                            match fuzzy(word, words) {
                                Some(near) => (*weight, Some(near)),
                                None => (0.0, None),
                            }
                        }
                    }
                };
                if value > best {
                    best = value;
                    hit = found;
                }
            }
            if best == 0.0 {
                return None;
            }
            total += best;
            if let Some(hit) = hit {
                matched.push(hit);
            }
        }
        if !query.extensions.is_empty()
            && query.words.is_empty()
            && query.phrases.is_empty()
        {
            total = 1.0;
        }
        // Plus le contenu cite les mots, mieux c'est (plafonné).
        if !candidate.content.is_empty() {
            let mentions: usize = matched
                .iter()
                .map(|word| candidate.content.matches(word.as_str()).count())
                .sum();
            total += (mentions as f64 * 0.1).min(3.0);
        }
        Some(Match {
            score: total,
            snippet: snippet(candidate.content, &matched, candidate.original),
            matched,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalization_drops_accents_and_ligatures() {
        assert_eq!(normalize("  Œuvre   Élève\tﬁn ß "), "oeuvre eleve fin ss");
        assert_eq!(collapse(" a \n b "), "a b");
    }

    #[test]
    fn extensions_and_images() {
        assert_eq!(extension_of("rapport.PDF"), "pdf");
        assert_eq!(extension_of("Version 1.2"), "");
        assert_eq!(extension_of("M. Dupont"), "");
        assert_eq!(extension_of("a.7z"), "7z");
        assert_eq!(image_type(b"\x89PNG\r\n\x1a\nxxxx"), Some("image/png"));
        assert_eq!(image_type(b"RIFF1234WEBPVP8 "), Some("image/webp"));
        assert_eq!(image_type(b"hello"), None);
    }

    #[test]
    fn queries_are_parsed() {
        let query = parse_query(r#"Ordonnance "Plan  Blanc" type:pdf,.docx l'hôpital"#);
        assert_eq!(query.words, vec!["ordonnance", "l", "hopital"]);
        assert_eq!(query.phrases, vec!["plan blanc"]);
        assert_eq!(
            query.extensions,
            HashSet::from(["pdf".to_owned(), "docx".to_owned()])
        );
        assert!(parse_query("   ").is_empty());
    }

    #[test]
    fn scoring_prefers_names_and_tolerates_typos() {
        let query = parse_query("ordonance");
        let compiled = CompiledQuery::new(&query);
        let by_name = compiled
            .score(&Candidate {
                name: "Ordonnance.pdf",
                ..Default::default()
            })
            .unwrap();
        assert_eq!(by_name.score, 10.0);
        assert_eq!(by_name.matched, vec!["ordonnance"]);
        let content = normalize("Une ordonnance signée");
        let by_content = compiled
            .score(&Candidate {
                name: "scan.pdf",
                content: &content,
                original: "Une ordonnance signée",
                ..Default::default()
            })
            .unwrap();
        assert!((by_content.score - 1.1).abs() < 1e-9);
        assert_eq!(by_content.snippet.as_deref(), Some("Une ordonnance signée"));
        assert!(
            compiled
                .score(&Candidate {
                    name: "autre.txt",
                    ..Default::default()
                })
                .is_none()
        );
    }

    #[test]
    fn snippets_keep_original_text() {
        let original = format!("{} Hôpital central {}", "x".repeat(100), "y".repeat(200));
        let content = normalize(&original);
        let text = snippet(&content, &["hopital".to_owned()], &original).unwrap();
        assert!(text.starts_with('…') && text.ends_with('…'));
        assert!(text.contains("Hôpital central"));
    }
}
