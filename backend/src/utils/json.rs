//! JSON stocké en base (listes de pages, permissions, compétences…).
//!
//! L'ancienne API écrivait ces colonnes avec `json.dumps` de Python
//! (séparateurs `", "` et `": "`, caractères non ASCII échappés). Le même
//! format est gardé pour que les données restent identiques à l'octet.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// Équivalent de `json.dumps(value)` en Python.
pub fn py_dumps<T: Serialize + ?Sized>(value: &T) -> String {
    dumps_with(value, true)
}

/// Équivalent de `json.dumps(value, ensure_ascii=False)`.
pub fn py_dumps_unicode<T: Serialize + ?Sized>(value: &T) -> String {
    dumps_with(value, false)
}

fn dumps_with<T: Serialize + ?Sized>(value: &T, ascii: bool) -> String {
    let value = serde_json::to_value(value).unwrap_or(Value::Null);
    let mut out = String::new();
    write_value(&mut out, &value, ascii);
    out
}

fn write_value(out: &mut String, value: &Value, ascii: bool) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Number(number) => {
            if let Some(f) = number.as_f64().filter(|_| number.is_f64()) {
                if f.fract() == 0.0 && f.is_finite() && f.abs() < 1e16 {
                    out.push_str(&format!("{f:.1}"));
                } else {
                    out.push_str(&number.to_string());
                }
            } else {
                out.push_str(&number.to_string());
            }
        }
        Value::String(text) => write_string(out, text, ascii),
        Value::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                write_value(out, item, ascii);
            }
            out.push(']');
        }
        Value::Object(map) => {
            out.push('{');
            for (index, (key, item)) in map.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                write_string(out, key, ascii);
                out.push_str(": ");
                write_value(out, item, ascii);
            }
            out.push('}');
        }
    }
}

fn write_string(out: &mut String, text: &str, ascii: bool) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 || (ascii && (c as u32) > 0x7f) => {
                let mut buffer = [0u16; 2];
                for unit in c.encode_utf16(&mut buffer) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Lit une colonne JSON ; valeur par défaut si elle est vide ou illisible.
pub fn parse_or_default<T: DeserializeOwned + Default>(raw: Option<&str>) -> T {
    raw.and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_default()
}

/// Liste de chaînes d'une colonne JSON : les éléments qui ne sont pas des
/// chaînes sont ignorés, une valeur qui n'est pas une liste donne `[]`.
pub fn string_list(raw: Option<&str>) -> Vec<String> {
    match raw.and_then(|text| serde_json::from_str::<Value>(text).ok()) {
        Some(Value::Array(items)) => items
            .into_iter()
            .filter_map(|item| match item {
                Value::String(text) => Some(text),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// Liste d'entiers d'une colonne JSON (booléens exclus, comme en Python).
pub fn int_list(raw: Option<&str>) -> Vec<i64> {
    match raw.and_then(|text| serde_json::from_str::<Value>(text).ok()) {
        Some(Value::Array(items)) => items.iter().filter_map(Value::as_i64).collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_python_json_dumps() {
        assert_eq!(py_dumps(&["a", "b"]), r#"["a", "b"]"#);
        assert_eq!(py_dumps(&Vec::<String>::new()), "[]");
        assert_eq!(py_dumps(&["é", "🚑"]), r#"["\u00e9", "\ud83d\ude91"]"#);
        assert_eq!(py_dumps_unicode(&["é", "🚑"]), r#"["é", "🚑"]"#);
        assert_eq!(
            py_dumps(&serde_json::json!({"a": 1, "b": [true, null]})),
            r#"{"a": 1, "b": [true, null]}"#
        );
        assert_eq!(
            py_dumps(&serde_json::json!({"x": 2.0, "y": 1.5})),
            r#"{"x": 2.0, "y": 1.5}"#
        );
    }

    #[test]
    fn lists_are_lenient() {
        assert_eq!(string_list(Some(r#"["a", 1, "b"]"#)), vec!["a", "b"]);
        assert!(string_list(Some("{}")).is_empty());
        assert!(string_list(None).is_empty());
        assert_eq!(int_list(Some("[1, \"2\", 3]")), vec![1, 3]);
    }
}
