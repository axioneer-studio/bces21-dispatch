//! Extracteurs Axum qui renvoient les erreurs au format de l'ancienne API
//! (422 avec `detail` en liste), au lieu des réponses texte d'Axum.

use axum::body::Bytes;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{FromRequest, FromRequestParts, Request};
use axum::http::request::Parts;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::errors::{AppError, ValidationIssue};
use crate::utils::checks::{Checks, Input};

pub mod upload;
pub use upload::{Form, UploadedFile};

/// Taille maximale d'un corps JSON.
pub const JSON_LIMIT: usize = 4 * 1024 * 1024;

/// Corps JSON désérialisé puis validé ([`Input::prepare`]).
///
/// Placé en dernier argument d'un handler, il est lu après les contrôles
/// d'accès : un compte sans droit reçoit 403 avant toute erreur de saisie,
/// comme avant.
pub struct ValidJson<T>(pub T);

impl<S, T> FromRequest<S> for ValidJson<T>
where
    S: Send + Sync,
    T: Input,
{
    type Rejection = AppError;

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        let bytes = Bytes::from_request(request, state).await.map_err(|_| {
            AppError::payload_too_large("Corps de requête trop volumineux.")
        })?;
        parse_json(&bytes).map(ValidJson)
    }
}

/// Corps JSON facultatif : absent ou vide, `None`.
pub struct OptionalJson<T>(pub Option<T>);

impl<S, T> FromRequest<S> for OptionalJson<T>
where
    S: Send + Sync,
    T: Input,
{
    type Rejection = AppError;

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        let bytes = Bytes::from_request(request, state).await.map_err(|_| {
            AppError::payload_too_large("Corps de requête trop volumineux.")
        })?;
        if bytes.iter().all(u8::is_ascii_whitespace) {
            return Ok(Self(None));
        }
        let raw: Value =
            serde_json::from_slice(&bytes).map_err(|error| json_error(&bytes, &error))?;
        if raw.is_null() {
            return Ok(Self(None));
        }
        parse_value(raw).map(|value| Self(Some(value)))
    }
}

/// Désérialise et valide un corps JSON.
pub fn parse_json<T: Input>(bytes: &[u8]) -> Result<T, AppError> {
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return Err(AppError::Validation(vec![ValidationIssue::new(
            "missing",
            vec![Value::from("body")],
            "Field required",
            Value::Null,
        )]));
    }
    let raw: Value =
        serde_json::from_slice(bytes).map_err(|error| json_error(bytes, &error))?;
    parse_value(raw)
}

fn json_error(bytes: &[u8], error: &serde_json::Error) -> AppError {
    // Position du caractère fautif, comme FastAPI.
    let mut offset = 0usize;
    let mut line = 1usize;
    for (index, byte) in bytes.iter().enumerate() {
        if line == error.line() {
            offset = index + error.column().saturating_sub(1);
            break;
        }
        if *byte == b'\n' {
            line += 1;
        }
    }
    AppError::Validation(vec![ValidationIssue::new(
        "json_invalid",
        vec![Value::from("body"), Value::from(offset)],
        "JSON decode error",
        serde_json::json!({}),
    )])
}

/// Désérialise une valeur JSON puis applique [`Input::prepare`].
pub fn parse_value<T: Input>(raw: Value) -> Result<T, AppError> {
    let mut value: T = match serde_path_to_error::deserialize(&raw) {
        Ok(value) => value,
        Err(error) => {
            return Err(AppError::Validation(deserialize_issues::<T>(&raw, &error)));
        }
    };
    let mut checks = Checks::new();
    value.prepare(&mut checks);
    checks.finish().map_err(AppError::Validation)?;
    Ok(value)
}

/// Valeurs essayées à la place d'un champ manquant pour découvrir les suivants.
const PLACEHOLDERS: [fn() -> Value; 9] = [
    || Value::Null,
    || Value::from(0),
    || Value::from(false),
    || Value::from(""),
    || Value::from("1970-01-01T00:00:00Z"),
    || Value::from("1970-01-01"),
    || Value::from("00:00:00"),
    || Value::Array(vec![]),
    || Value::Object(Default::default()),
];

/// Toutes les erreurs du corps, comme pydantic qui les liste toutes : serde
/// s'arrête à la première. Le champ fautif (manquant ou mal typé) reçoit une
/// valeur provisoire et la désérialisation reprend, jusqu'à ce qu'elle passe
/// ou qu'un champ ne puisse pas être remplacé.
fn deserialize_issues<T: DeserializeOwned>(
    raw: &Value,
    first: &serde_path_to_error::Error<serde_json::Error>,
) -> Vec<ValidationIssue> {
    let mut issues = vec![deserialize_issue(raw, first)];
    let mut probe = raw.clone();
    // Champs remplacés : emplacement et rang de la valeur provisoire.
    let mut filled: Vec<(Vec<Value>, usize)> = Vec::new();
    let mut error_path = issues[0].loc[1..].to_vec();
    let mut unknown = issues[0].kind == "extra_forbidden";
    for _ in 0..64 {
        if unknown {
            // Champ non autorisé : retiré du corps sondé.
            let Some((Value::String(name), parent_path)) = error_path.split_last() else {
                break;
            };
            let Some(Value::Object(parent)) = lookup_mut(&mut probe, parent_path) else {
                break;
            };
            if parent.remove(name).is_none() {
                break;
            }
        } else if !fill(&mut probe, &mut filled, &error_path) {
            break;
        }
        let Err(error) = serde_path_to_error::deserialize::<_, T>(&probe) else {
            break;
        };
        let issue = deserialize_issue(&probe, &error);
        let path = issue.loc[1..].to_vec();
        if !filled.iter().any(|(filled_path, _)| *filled_path == path) {
            // Nouvelle erreur : rapportée avec la valeur reçue, pas la valeur provisoire.
            issues.push(if issue.kind == "missing" {
                let parent = lookup(raw, &path[..path.len().saturating_sub(1)])
                    .cloned()
                    .unwrap_or(Value::Null);
                ValidationIssue::new(
                    "missing",
                    issue.loc.clone(),
                    "Field required",
                    parent,
                )
            } else {
                deserialize_issue(raw, &error)
            });
        }
        unknown = issue.kind == "extra_forbidden";
        error_path = path;
    }
    issues
}

/// Remplace la valeur à `path` par la valeur provisoire suivante ; `false`
/// quand toutes ont été essayées.
fn fill(
    probe: &mut Value,
    filled: &mut Vec<(Vec<Value>, usize)>,
    path: &[Value],
) -> bool {
    let rank = match filled.iter_mut().find(|(filled_path, _)| filled_path == path) {
        Some((_, rank)) => {
            *rank += 1;
            *rank
        }
        None => {
            filled.push((path.to_vec(), 0));
            0
        }
    };
    let Some(placeholder) = PLACEHOLDERS.get(rank) else {
        return false;
    };
    let Some((field, parent_path)) = path.split_last() else {
        return false;
    };
    match (lookup_mut(probe, parent_path), field) {
        (Some(Value::Object(parent)), Value::String(name)) => {
            parent.insert(name.clone(), placeholder());
            true
        }
        (Some(Value::Array(items)), Value::Number(index)) => {
            match index.as_u64().and_then(|index| items.get_mut(index as usize)) {
                Some(slot) => {
                    *slot = placeholder();
                    true
                }
                None => false,
            }
        }
        _ => false,
    }
}

fn lookup_mut<'a>(raw: &'a mut Value, path: &[Value]) -> Option<&'a mut Value> {
    path.iter().try_fold(raw, |current, key| match key {
        Value::String(name) => current.get_mut(name.as_str()),
        Value::Number(index) => current.get_mut(index.as_u64()? as usize),
        _ => None,
    })
}

fn segment_value(segment: &serde_path_to_error::Segment) -> Option<Value> {
    use serde_path_to_error::Segment;
    match segment {
        Segment::Seq {
            index,
        } => Some(Value::from(*index)),
        Segment::Map {
            key,
        } => Some(Value::from(key.as_str())),
        Segment::Enum {
            variant,
        } => Some(Value::from(variant.as_str())),
        Segment::Unknown => None,
    }
}

fn lookup<'a>(raw: &'a Value, path: &[Value]) -> Option<&'a Value> {
    path.iter().try_fold(raw, |current, key| match key {
        Value::String(name) => current.get(name.as_str()),
        Value::Number(index) => current.get(index.as_u64()? as usize),
        _ => None,
    })
}

fn backticked(message: &str) -> Option<&str> {
    let start = message.find('`')? + 1;
    let end = start + message[start..].find('`')?;
    Some(&message[start..end])
}

/// Traduit une erreur serde en erreur pydantic.
fn deserialize_issue(
    raw: &Value,
    error: &serde_path_to_error::Error<serde_json::Error>,
) -> ValidationIssue {
    let mut path: Vec<Value> = error.path().iter().filter_map(segment_value).collect();
    let message = error.inner().to_string();
    let message = message.split(" at line ").next().unwrap_or(&message).to_owned();
    let mut loc = vec![Value::from("body")];
    if message.starts_with("missing field") {
        let parent = lookup(raw, &path).cloned().unwrap_or(Value::Null);
        if let Some(field) = backticked(&message) {
            path.push(Value::from(field));
        }
        loc.extend(path);
        return ValidationIssue::new("missing", loc, "Field required", parent);
    }
    if message.starts_with("unknown field") {
        if let Some(field) = backticked(&message)
            && path.last().and_then(Value::as_str) != Some(field)
        {
            path.push(Value::from(field));
        }
        let input = lookup(raw, &path).cloned().unwrap_or(Value::Null);
        loc.extend(path);
        return ValidationIssue::new(
            "extra_forbidden",
            loc,
            "Extra inputs are not permitted",
            input,
        );
    }
    let input = lookup(raw, &path).cloned().unwrap_or(Value::Null);
    loc.extend(path);
    if message.starts_with("invalid type") || message.starts_with("invalid value") {
        let expected = message.rsplit("expected ").next().unwrap_or_default();
        let (kind, msg) = expected_type(expected, &input);
        return ValidationIssue::new(kind, loc, msg, input);
    }
    ValidationIssue::new("value_error", loc, format!("Value error, {message}"), input)
}

fn expected_type(expected: &str, input: &Value) -> (&'static str, String) {
    let e = expected.to_ascii_lowercase();
    if e.contains("i32")
        || e.contains("i64")
        || e.contains("u32")
        || e.contains("u64")
        || e.contains("integer")
        || e.contains("i16")
        || e.contains("u8")
    {
        if input.is_string() {
            return (
                "int_parsing",
                "Input should be a valid integer, unable to parse string as an integer"
                    .into(),
            );
        }
        if input.as_f64().is_some_and(|f| f.fract() != 0.0) {
            return (
                "int_from_float",
                "Input should be a valid integer, got a number with a fractional part"
                    .into(),
            );
        }
        return ("int_type", "Input should be a valid integer".into());
    }
    if e.contains("f64") || e.contains("f32") || e.contains("float") {
        return ("float_type", "Input should be a valid number".into());
    }
    if e.contains("bool") {
        return ("bool_type", "Input should be a valid boolean".into());
    }
    // Dates chrono : « a formatted date and time string », « a formatted date string ».
    if e.contains("date and time") || e.contains("datetime") {
        if !input.is_string() {
            return ("datetime_type", "Input should be a valid datetime".into());
        }
        return (
            "datetime_from_date_parsing",
            "Input should be a valid datetime or date, invalid character in year".into(),
        );
    }
    if e.contains("date") {
        if !input.is_string() {
            return ("date_type", "Input should be a valid date".into());
        }
        return (
            "date_from_datetime_parsing",
            "Input should be a valid date or datetime, invalid character in year".into(),
        );
    }
    if e.contains("time string") {
        if !input.is_string() {
            return ("time_type", "Input should be a valid time".into());
        }
        return (
            "time_parsing",
            "Input should be in a valid time format, invalid character in hour".into(),
        );
    }
    if e.contains("string") || e.contains("str") || e.contains("char") {
        return ("string_type", "Input should be a valid string".into());
    }
    if e.contains("sequence") || e.contains("array") || e.contains("vec") {
        return ("list_type", "Input should be a valid list".into());
    }
    if e.contains("map") || e.contains("struct") {
        return (
            "model_attributes_type",
            "Input should be a valid dictionary or object to extract fields from".into(),
        );
    }
    ("value_error", format!("Value error, expected {expected}"))
}

/// Paramètres de chemin, avec erreur 422 au format pydantic.
pub struct Path<T>(pub T);

impl<S, T> FromRequestParts<S> for Path<T>
where
    S: Send + Sync,
    T: DeserializeOwned + Send,
{
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &S,
    ) -> Result<Self, Self::Rejection> {
        match axum::extract::Path::<T>::from_request_parts(parts, state).await {
            Ok(axum::extract::Path(value)) => Ok(Self(value)),
            Err(rejection) => Err(path_rejection(rejection)),
        }
    }
}

fn path_rejection(rejection: PathRejection) -> AppError {
    use axum::extract::path::ErrorKind;
    match rejection {
        PathRejection::FailedToDeserializePathParams(error) => {
            let (key, value) = match error.kind() {
                ErrorKind::ParseErrorAtKey {
                    key,
                    value,
                    ..
                } => (key.clone(), value.clone()),
                ErrorKind::ParseErrorAtIndex {
                    index,
                    value,
                    ..
                } => (index.to_string(), value.clone()),
                ErrorKind::ParseError {
                    value,
                    ..
                } => (String::new(), value.clone()),
                _ => (String::new(), String::new()),
            };
            AppError::Validation(vec![ValidationIssue::new(
                "int_parsing",
                vec![Value::from("path"), Value::from(key)],
                "Input should be a valid integer, unable to parse string as an integer",
                Value::from(value),
            )])
        }
        other => AppError::internal(anyhow::anyhow!("paramètres de chemin: {other}")),
    }
}

/// Paramètres de requête (`?a=b`), avec erreur 422 au format pydantic.
pub struct Query<T>(pub T);

impl<S, T> FromRequestParts<S> for Query<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &S,
    ) -> Result<Self, Self::Rejection> {
        match axum::extract::Query::<T>::from_request_parts(parts, state).await {
            Ok(axum::extract::Query(value)) => Ok(Self(value)),
            Err(QueryRejection::FailedToDeserializeQueryString(error)) => {
                let message = error.body_text();
                let field = backticked(&message).unwrap_or_default().to_owned();
                let (kind, msg) = if message.contains("missing field") {
                    ("missing", "Field required".to_owned())
                } else {
                    ("value_error", format!("Value error, {message}"))
                };
                Err(AppError::Validation(vec![ValidationIssue::new(
                    kind,
                    vec![Value::from("query"), Value::from(field)],
                    msg,
                    Value::Null,
                )]))
            }
            Err(other) => Err(AppError::bad_request(other.body_text())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Deserialize, Debug)]
    #[serde(deny_unknown_fields)]
    #[allow(dead_code)]
    struct Body {
        name: String,
        #[serde(default)]
        count: i32,
    }
    impl Input for Body {}

    fn issue(json: &str) -> ValidationIssue {
        match parse_json::<Body>(json.as_bytes()) {
            Err(AppError::Validation(mut issues)) => issues.remove(0),
            other => panic!("attendu une erreur de validation: {:?}", other.map(|_| ())),
        }
    }

    #[derive(Deserialize, Debug)]
    #[allow(dead_code)]
    struct Many {
        title: String,
        starts_at: chrono::DateTime<chrono::Utc>,
        level: i32,
        tags: Vec<String>,
        #[serde(default)]
        note: Option<String>,
    }
    impl Input for Many {}

    fn issues<T: Input>(json: &str) -> Vec<ValidationIssue> {
        match parse_json::<T>(json.as_bytes()) {
            Err(AppError::Validation(issues)) => issues,
            other => panic!("attendu une erreur de validation: {:?}", other.map(|_| ())),
        }
    }

    #[test]
    fn every_missing_field_is_reported_in_declaration_order() {
        let found = issues::<Many>("{}");
        let fields: Vec<&Value> = found.iter().map(|issue| &issue.loc[1]).collect();
        assert_eq!(fields, ["title", "starts_at", "level", "tags"]);
        assert!(
            found
                .iter()
                .all(|issue| issue.kind == "missing"
                    && issue.input == serde_json::json!({}))
        );
        let found = issues::<Many>(r#"{"title": "x", "level": "abc"}"#);
        let kinds: Vec<(&str, &Value)> =
            found.iter().map(|issue| (issue.kind.as_str(), &issue.loc[1])).collect();
        assert!(kinds.contains(&("missing", &Value::from("starts_at"))));
        assert!(kinds.contains(&("missing", &Value::from("tags"))));
        assert!(kinds.contains(&("int_parsing", &Value::from("level"))));
        let found = issues::<Body>(r#"{"extra": 1, "other": 2}"#);
        let kinds: Vec<(&str, &Value)> =
            found.iter().map(|issue| (issue.kind.as_str(), &issue.loc[1])).collect();
        assert_eq!(kinds.len(), 3, "{kinds:?}");
    }

    #[derive(Deserialize, Debug)]
    #[allow(dead_code)]
    struct Dated {
        day: chrono::NaiveDate,
        at: chrono::DateTime<chrono::FixedOffset>,
        #[serde(deserialize_with = "crate::utils::fields::literal")]
        kind: String,
    }
    impl Input for Dated {
        fn prepare(&mut self, checks: &mut Checks) {
            checks.one_of(&["kind"], &self.kind, &["a", "b"]);
        }
    }

    #[test]
    fn null_dates_and_literals_use_the_pydantic_types() {
        let kinds = |json: &str| -> Vec<(String, Value)> {
            issues::<Dated>(json)
                .into_iter()
                .map(|issue| (issue.kind, issue.input))
                .collect()
        };
        let found = kinds(r#"{"day": null, "at": null, "kind": "a"}"#);
        assert_eq!(
            found,
            [
                ("date_type".to_owned(), Value::Null),
                ("datetime_type".to_owned(), Value::Null)
            ]
        );
        let found =
            kinds(r#"{"day": "2026-01-01", "at": "2026-01-01T00:00:00Z", "kind": null}"#);
        assert_eq!(found, [("literal_error".to_owned(), Value::Null)]);
        let found =
            kinds(r#"{"day": "2026-01-01", "at": "2026-01-01T00:00:00Z", "kind": 3}"#);
        assert_eq!(found, [("literal_error".to_owned(), Value::from(3))]);
    }

    #[test]
    fn missing_field() {
        let issue = issue("{}");
        assert_eq!(issue.kind, "missing");
        assert_eq!(issue.loc, vec![Value::from("body"), Value::from("name")]);
        assert_eq!(issue.msg, "Field required");
    }

    #[test]
    fn extra_field_forbidden() {
        let issue = issue(r#"{"name":"a","x":1}"#);
        assert_eq!(issue.kind, "extra_forbidden");
        assert_eq!(issue.loc, vec![Value::from("body"), Value::from("x")]);
    }

    #[test]
    fn wrong_type() {
        let issue = issue(r#"{"name":"a","count":"x"}"#);
        assert_eq!(issue.kind, "int_parsing");
        assert_eq!(issue.loc, vec![Value::from("body"), Value::from("count")]);
    }

    #[test]
    fn invalid_json_and_empty_body() {
        assert_eq!(issue("{").kind, "json_invalid");
        assert_eq!(issue("").kind, "missing");
    }
}
