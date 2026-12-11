//! Règles de champs partagées par plusieurs corps de requête.

use std::sync::LazyLock;

use regex::Regex;
use unicode_normalization::UnicodeNormalization;

use crate::utils::checks::Checks;

static HEX_COLOR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^#[0-9a-fA-F]{6}$").unwrap());
static NOT_SLUG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^a-z0-9]+").unwrap());

/// Texte obligatoire : espaces retirés, `{label} est obligatoire.` s'il est vide.
pub fn clean_required(checks: &mut Checks, path: &[&str], value: &mut String, label: &str) {
    let trimmed = value.trim().to_owned();
    if trimmed.is_empty() {
        checks.error(path, &format!("{label} est obligatoire."), value.as_str());
    }
    *value = trimmed;
}

/// Couleur facultative `#rrggbb` (en minuscules) ; vide = aucune.
pub fn optional_color(checks: &mut Checks, path: &[&str], value: &mut Option<String>) {
    let Some(raw) = value.as_ref() else { return };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        *value = None;
    } else if !HEX_COLOR.is_match(trimmed) {
        checks.error(
            path,
            "La couleur doit être au format #rrggbb.",
            raw.as_str(),
        );
    } else {
        *value = Some(trimmed.to_lowercase());
    }
}

/// Équivalent de `str.casefold()` pour les tris sans casse.
pub fn casefold(value: &str) -> String {
    value.to_lowercase().replace('ß', "ss")
}

/// Clé dérivée d'un libellé : ASCII, minuscules, `_` entre les mots,
/// 28 caractères au plus (`fallback` si rien ne reste).
pub fn slug(label: &str, max: usize, fallback: &str) -> String {
    let ascii: String = label.nfkd().filter(char::is_ascii).collect();
    let lowered = ascii.to_lowercase();
    let replaced = NOT_SLUG.replace_all(&lowered, "_");
    let trimmed: String = replaced.trim_matches('_').chars().take(max).collect();
    if trimmed.is_empty() {
        fallback.to_owned()
    } else {
        trimmed
    }
}

/// Marque une valeur non textuelle reçue pour un champ `Literal[...]`.
pub const NON_TEXT: char = '\u{0}';

/// Champ `Literal[...]` lu en texte : une autre valeur JSON (`null`, nombre…)
/// est gardée sous forme marquée pour que [`Checks::one_of`] la refuse avec
/// l'erreur `literal_error` de pydantic et la valeur reçue, et non une erreur
/// de type.
///
/// [`Checks::one_of`]: crate::utils::checks::Checks::one_of
pub fn literal<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::Deserialize;
    Ok(match serde_json::Value::deserialize(deserializer)? {
        serde_json::Value::String(text) => text,
        other => format!("{NON_TEXT}{other}"),
    })
}

/// Valeur reçue d'un champ lu par [`literal`].
pub fn literal_input(value: &str) -> serde_json::Value {
    match value.strip_prefix(NON_TEXT) {
        Some(raw) => serde_json::from_str(raw).unwrap_or(serde_json::Value::Null),
        None => serde_json::Value::from(value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_matches_python() {
        assert_eq!(
            slug("Évacuation sanitaire", 28, "statut"),
            "evacuation_sanitaire"
        );
        assert_eq!(slug("🚑", 28, "statut"), "statut");
        assert_eq!(slug("  A--B  ", 28, "x"), "a_b");
        assert_eq!(slug(&"a".repeat(40), 28, "x").len(), 28);
    }

    #[test]
    fn color_is_lowercased() {
        let mut checks = Checks::new();
        let mut value = Some(" #AABBCC ".to_owned());
        optional_color(&mut checks, &["color"], &mut value);
        assert_eq!(value.as_deref(), Some("#aabbcc"));
        let mut value = Some("  ".to_owned());
        optional_color(&mut checks, &["color"], &mut value);
        assert_eq!(value, None);
        let mut value = Some("red".to_owned());
        optional_color(&mut checks, &["color"], &mut value);
        assert!(!checks.is_ok());
    }
}
