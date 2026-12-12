//! Validation des données reçues, avec les messages de l'ancienne API.
//!
//! Chaque corps de requête implémente [`Input`] : `prepare` normalise les
//! valeurs (espaces, casse…) puis vérifie les règles, en accumulant les
//! erreurs dans [`Checks`]. Les contraintes simples se déclarent avec
//! `validator` (`#[derive(Validate)]`) et passent par [`Checks::validate`].

use std::borrow::Cow;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::errors::ValidationIssue;

/// Corps de requête JSON validé.
pub trait Input: DeserializeOwned {
    /// Normalise les champs et relève les erreurs.
    fn prepare(&mut self, _checks: &mut Checks) {}
}

/// Erreurs de validation relevées sur un corps de requête.
#[derive(Debug, Default)]
pub struct Checks {
    issues: Vec<ValidationIssue>,
    prefix: Vec<Value>,
}

fn to_value(input: impl Serialize) -> Value {
    serde_json::to_value(input).unwrap_or(Value::Null)
}

impl Checks {
    pub fn new() -> Self {
        Self {
            issues: Vec::new(),
            prefix: vec![Value::from("body")],
        }
    }

    fn loc(&self, path: &[&str]) -> Vec<Value> {
        self.prefix
            .iter()
            .cloned()
            .chain(path.iter().map(|item| match item.parse::<u64>() {
                // Index d'une liste : nombre, comme pydantic.
                Ok(index) if !item.is_empty() => Value::from(index),
                _ => Value::from(*item),
            }))
            .collect()
    }

    pub fn is_ok(&self) -> bool {
        self.issues.is_empty()
    }

    pub fn issues(&self) -> &[ValidationIssue] {
        &self.issues
    }

    /// Règle métier non respectée : `Value error, <message>`.
    pub fn error(&mut self, path: &[&str], message: &str, input: impl Serialize) {
        let loc = self.loc(path);
        self.issues.push(ValidationIssue::value_error(loc, message, to_value(input)));
    }

    /// Erreur au niveau du corps entier (validateur de modèle).
    pub fn model_error(&mut self, message: &str, input: impl Serialize) {
        self.error(&[], message, input);
    }

    /// Erreur d'un type pydantic donné, avec son message exact.
    pub fn raw(
        &mut self,
        path: &[&str],
        kind: &str,
        message: impl Into<String>,
        input: impl Serialize,
    ) {
        let loc = self.loc(path);
        self.issues.push(ValidationIssue::new(kind, loc, message, to_value(input)));
    }

    /// Vérifie une condition ; ajoute l'erreur si elle est fausse.
    pub fn ensure(
        &mut self,
        ok: bool,
        path: &[&str],
        message: &str,
        input: impl Serialize,
    ) -> bool {
        if !ok {
            self.error(path, message, input);
        }
        ok
    }

    pub fn min_len(&mut self, path: &[&str], value: &str, min: usize) -> bool {
        let count = value.chars().count();
        if count < min {
            let unit = if min == 1 {
                "character"
            } else {
                "characters"
            };
            self.raw(
                path,
                "string_too_short",
                format!("String should have at least {min} {unit}"),
                value,
            );
            return false;
        }
        true
    }

    pub fn max_len(&mut self, path: &[&str], value: &str, max: usize) -> bool {
        let count = value.chars().count();
        if count > max {
            let unit = if max == 1 {
                "character"
            } else {
                "characters"
            };
            self.raw(
                path,
                "string_too_long",
                format!("String should have at most {max} {unit}"),
                value,
            );
            return false;
        }
        true
    }

    /// Longueur comprise entre `min` et `max` caractères.
    pub fn length(&mut self, path: &[&str], value: &str, min: usize, max: usize) -> bool {
        self.min_len(path, value, min) && self.max_len(path, value, max)
    }

    pub fn max_items<T: Serialize>(
        &mut self,
        path: &[&str],
        items: &[T],
        max: usize,
    ) -> bool {
        if items.len() > max {
            let unit = if max == 1 {
                "item"
            } else {
                "items"
            };
            self.raw(
                path,
                "too_long",
                format!(
                    "List should have at most {max} {unit} after validation, not {}",
                    items.len()
                ),
                items,
            );
            return false;
        }
        true
    }

    pub fn ge<N: PartialOrd + std::fmt::Display + Serialize + Copy>(
        &mut self,
        path: &[&str],
        value: N,
        min: N,
    ) -> bool {
        if value < min {
            self.raw(
                path,
                "greater_than_equal",
                format!("Input should be greater than or equal to {min}"),
                value,
            );
            return false;
        }
        true
    }

    pub fn le<N: PartialOrd + std::fmt::Display + Serialize + Copy>(
        &mut self,
        path: &[&str],
        value: N,
        max: N,
    ) -> bool {
        if value > max {
            self.raw(
                path,
                "less_than_equal",
                format!("Input should be less than or equal to {max}"),
                value,
            );
            return false;
        }
        true
    }

    pub fn gt<N: PartialOrd + std::fmt::Display + Serialize + Copy>(
        &mut self,
        path: &[&str],
        value: N,
        min: N,
    ) -> bool {
        if value <= min {
            self.raw(
                path,
                "greater_than",
                format!("Input should be greater than {min}"),
                value,
            );
            return false;
        }
        true
    }

    pub fn range<N: PartialOrd + std::fmt::Display + Serialize + Copy>(
        &mut self,
        path: &[&str],
        value: N,
        min: N,
        max: N,
    ) -> bool {
        self.ge(path, value, min) && self.le(path, value, max)
    }

    /// Valeur parmi une liste (`Literal[...]`).
    pub fn one_of(&mut self, path: &[&str], value: &str, allowed: &[&str]) -> bool {
        if allowed.contains(&value) {
            return true;
        }
        let expected = match allowed {
            [] => String::new(),
            [only] => format!("'{only}'"),
            [head @ .., last] => format!(
                "{} or '{last}'",
                head.iter()
                    .map(|item| format!("'{item}'"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        };
        self.raw(
            path,
            "literal_error",
            format!("Input should be {expected}"),
            crate::utils::fields::literal_input(value),
        );
        false
    }

    /// Motif `Field(pattern=...)` : `pattern` est le texte affiché, `matches` le test.
    pub fn pattern(
        &mut self,
        path: &[&str],
        value: &str,
        pattern: &str,
        matches: bool,
    ) -> bool {
        if !matches {
            self.raw(
                path,
                "string_pattern_mismatch",
                format!("String should match pattern '{pattern}'"),
                value,
            );
        }
        matches
    }

    /// Valide les contraintes déclarées avec `validator`.
    pub fn validate<T: validator::Validate + Serialize>(&mut self, value: &T) {
        if let Err(errors) = value.validate() {
            let input = to_value(value);
            self.push_validator_errors(&[], &errors, &input);
        }
    }

    fn push_validator_errors(
        &mut self,
        path: &[String],
        errors: &validator::ValidationErrors,
        input: &Value,
    ) {
        use validator::ValidationErrorsKind;
        let mut fields: Vec<_> = errors.errors().iter().collect();
        fields.sort_by(|a, b| a.0.cmp(b.0));
        for (field, kind) in fields {
            let mut field_path = path.to_vec();
            field_path.push(field.to_string());
            let field_input = input.get(field.as_ref()).cloned().unwrap_or(Value::Null);
            match kind {
                ValidationErrorsKind::Field(list) => {
                    for error in list {
                        self.push_validator_error(&field_path, error, &field_input);
                    }
                }
                ValidationErrorsKind::Struct(inner) => {
                    self.push_validator_errors(&field_path, inner, &field_input);
                }
                ValidationErrorsKind::List(items) => {
                    for (index, inner) in items {
                        let mut item_path = field_path.clone();
                        item_path.push(index.to_string());
                        let item_input =
                            field_input.get(*index).cloned().unwrap_or(Value::Null);
                        self.push_validator_errors(&item_path, inner, &item_input);
                    }
                }
            }
        }
    }

    fn push_validator_error(
        &mut self,
        path: &[String],
        error: &validator::ValidationError,
        input: &Value,
    ) {
        let refs: Vec<&str> = path.iter().map(String::as_str).collect();
        let param = |name: &str| error.params.get(name).cloned();
        if let Some(message) = &error.message {
            self.error(&refs, message, input);
            return;
        }
        match error.code.as_ref() {
            "length" => {
                let is_list = input.is_array();
                if let Some(min) = param("min").and_then(|v| v.as_u64()) {
                    let count = if is_list {
                        input.as_array().map_or(0, Vec::len)
                    } else {
                        input.as_str().map_or(0, |s| s.chars().count())
                    };
                    if (count as u64) < min {
                        let (kind, message) = if is_list {
                            (
                                "too_short",
                                format!(
                                    "List should have at least {min} item{} after validation, not {count}",
                                    if min == 1 {
                                        ""
                                    } else {
                                        "s"
                                    }
                                ),
                            )
                        } else {
                            (
                                "string_too_short",
                                format!(
                                    "String should have at least {min} character{}",
                                    if min == 1 {
                                        ""
                                    } else {
                                        "s"
                                    }
                                ),
                            )
                        };
                        self.raw(&refs, kind, message, input);
                        return;
                    }
                }
                if let Some(max) = param("max").and_then(|v| v.as_u64()) {
                    let (kind, message) = if is_list {
                        let count = input.as_array().map_or(0, Vec::len);
                        (
                            "too_long",
                            format!(
                                "List should have at most {max} item{} after validation, not {count}",
                                if max == 1 {
                                    ""
                                } else {
                                    "s"
                                }
                            ),
                        )
                    } else {
                        (
                            "string_too_long",
                            format!(
                                "String should have at most {max} character{}",
                                if max == 1 {
                                    ""
                                } else {
                                    "s"
                                }
                            ),
                        )
                    };
                    self.raw(&refs, kind, message, input);
                    return;
                }
                self.raw(&refs, "value_error", "Invalid length", input);
            }
            "range" => {
                let value = input.as_f64();
                if let (Some(min), Some(v)) =
                    (param("min").and_then(|m| m.as_f64()), value)
                    && v < min
                {
                    self.raw(
                        &refs,
                        "greater_than_equal",
                        format!(
                            "Input should be greater than or equal to {}",
                            number(&param("min"))
                        ),
                        input,
                    );
                    return;
                }
                if let Some(max) = param("max") {
                    self.raw(
                        &refs,
                        "less_than_equal",
                        format!(
                            "Input should be less than or equal to {}",
                            number(&Some(max))
                        ),
                        input,
                    );
                    return;
                }
                self.raw(&refs, "value_error", "Value out of range", input);
            }
            "regex" => {
                let pattern: Cow<'_, str> = param("pattern")
                    .and_then(|p| p.as_str().map(|s| Cow::Owned(s.to_owned())))
                    .unwrap_or(Cow::Borrowed(""));
                self.raw(
                    &refs,
                    "string_pattern_mismatch",
                    format!("String should match pattern '{pattern}'"),
                    input,
                );
            }
            "email" => self.error(&refs, "value is not a valid email address", input),
            code => self.raw(&refs, "value_error", format!("Value error, {code}"), input),
        }
    }

    pub fn finish(self) -> Result<(), Vec<ValidationIssue>> {
        if self.issues.is_empty() {
            Ok(())
        } else {
            Err(self.issues)
        }
    }
}

fn number(value: &Option<Value>) -> String {
    match value {
        Some(Value::Number(n)) => {
            if let Some(i) = n.as_i64() {
                i.to_string()
            } else if let Some(f) = n.as_f64() {
                if f.fract() == 0.0 {
                    format!("{f:.0}")
                } else {
                    f.to_string()
                }
            } else {
                n.to_string()
            }
        }
        Some(other) => other.to_string(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    use validator::Validate;

    #[derive(Deserialize, Serialize, Validate)]
    struct Sample {
        #[validate(length(min = 2, max = 4))]
        name: String,
        #[validate(range(min = 0, max = 10))]
        count: i32,
    }

    #[test]
    fn validator_errors_use_pydantic_messages() {
        let mut checks = Checks::new();
        checks.validate(&Sample {
            name: "abcdef".into(),
            count: 3,
        });
        let issues = checks.finish().unwrap_err();
        assert_eq!(issues[0].msg, "String should have at most 4 characters");
        assert_eq!(issues[0].loc, vec![Value::from("body"), Value::from("name")]);

        let mut checks = Checks::new();
        checks.validate(&Sample {
            name: "ab".into(),
            count: -1,
        });
        let issues = checks.finish().unwrap_err();
        assert_eq!(issues[0].msg, "Input should be greater than or equal to 0");
    }

    #[test]
    fn literal_message() {
        let mut checks = Checks::new();
        checks.one_of(&["kind"], "x", &["a", "b", "c"]);
        assert_eq!(checks.issues()[0].msg, "Input should be 'a', 'b' or 'c'");
    }

    #[test]
    fn custom_error_has_prefix() {
        let mut checks = Checks::new();
        checks.error(&["phone"], "Téléphone invalide.", "x");
        assert_eq!(checks.issues()[0].msg, "Value error, Téléphone invalide.");
    }
}
