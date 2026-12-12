//! Erreurs de l'API et leur traduction en réponses HTTP.
//!
//! Le format est celui de l'ancienne API (FastAPI), que le frontend lit :
//! - erreur métier : `{"detail": "message"}` ;
//! - validation (422) : `{"detail": [{"type", "loc", "msg", "input", "ctx"?}]}`,
//!   le message d'une règle métier étant préfixé par `Value error, ` et `ctx`
//!   présent pour les mêmes types d'erreur que pydantic.
//!
//! Une erreur interne (base, S3, réseau…) est journalisée en détail mais ne
//! renvoie qu'un message générique : rien d'interne ne sort de l'API.

use axum::Json;
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use serde_json::Value;
use utoipa::ToSchema;

pub type AppResult<T> = Result<T, AppError>;

/// Une erreur de validation, au format pydantic.
#[derive(Clone, Debug, Serialize, ToSchema, PartialEq)]
pub struct ValidationIssue {
    #[serde(rename = "type")]
    pub kind: String,
    #[schema(value_type = Vec<Object>)]
    pub loc: Vec<Value>,
    pub msg: String,
    #[schema(value_type = Object)]
    pub input: Value,
    /// Paramètres de la contrainte (bornes, valeurs attendues…), selon le type.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<Object>)]
    pub ctx: Option<Value>,
}

impl ValidationIssue {
    pub fn new(
        kind: &str,
        loc: Vec<Value>,
        msg: impl Into<String>,
        input: Value,
    ) -> Self {
        let msg = msg.into();
        let ctx = pydantic_ctx(kind, &msg);
        Self {
            kind: kind.to_owned(),
            loc,
            msg,
            input,
            ctx,
        }
    }

    /// Règle métier non respectée (`ValueError` d'un validateur pydantic).
    pub fn value_error(loc: Vec<Value>, message: &str, input: Value) -> Self {
        Self::new("value_error", loc, format!("Value error, {message}"), input)
    }

    /// Emplacement `["body", champ…]`.
    pub fn body_loc(path: &[&str]) -> Vec<Value> {
        std::iter::once(Value::from("body"))
            .chain(path.iter().map(|item| Value::from(*item)))
            .collect()
    }
}

/// Nombre écrit dans un message (`1`, `2.5`), en entier ou en flottant comme
/// la borne déclarée.
fn number_in(text: &str) -> Value {
    let token = text.trim().trim_end_matches(|c: char| !c.is_ascii_digit());
    token
        .parse::<i64>()
        .map(Value::from)
        .or_else(|_| token.parse::<f64>().map(Value::from))
        .unwrap_or(Value::Null)
}

/// Le champ `ctx` que pydantic ajoute à ces types d'erreur, déduit du message.
fn pydantic_ctx(kind: &str, msg: &str) -> Option<Value> {
    use serde_json::json;
    let after = |prefix: &str| msg.strip_prefix(prefix).map(str::to_owned);
    let words: Vec<&str> = msg.split_whitespace().collect();
    match kind {
        "value_error" => Some(json!({"error": {}})),
        "literal_error" | "enum" => {
            after("Input should be ").map(|expected| json!({"expected": expected}))
        }
        "string_too_short" => words.get(5).map(|n| json!({"min_length": number_in(n)})),
        "string_too_long" => words.get(5).map(|n| json!({"max_length": number_in(n)})),
        "too_short" | "too_long" => {
            let bound = if kind == "too_short" {
                "min_length"
            } else {
                "max_length"
            };
            let limit = words.get(5).map(|n| number_in(n))?;
            let actual = words.last().map(|n| number_in(n))?;
            Some(json!({"field_type": "List", bound: limit, "actual_length": actual}))
        }
        "greater_than_equal" => after("Input should be greater than or equal to ")
            .map(|n| json!({"ge": number_in(&n)})),
        "less_than_equal" => after("Input should be less than or equal to ")
            .map(|n| json!({"le": number_in(&n)})),
        "greater_than" => {
            after("Input should be greater than ").map(|n| json!({"gt": number_in(&n)}))
        }
        "less_than" => {
            after("Input should be less than ").map(|n| json!({"lt": number_in(&n)}))
        }
        "string_pattern_mismatch" => after("String should match pattern '").map(
            |pattern| json!({"pattern": pattern.strip_suffix('\'').unwrap_or(&pattern)}),
        ),
        _ => None,
    }
}

/// Corps d'une erreur métier.
#[derive(Serialize, ToSchema)]
pub struct ErrorBody {
    /// Message lisible, en français.
    pub detail: String,
}

/// Corps d'une erreur de validation (422).
#[derive(Serialize, ToSchema)]
pub struct ValidationErrorBody {
    pub detail: Vec<ValidationIssue>,
}

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// Erreur prévue, avec son code et son message (`HTTPException`).
    #[error("{status}: {detail}")]
    Http {
        status: StatusCode,
        detail: String,
        headers: Vec<(HeaderName, HeaderValue)>,
    },
    /// Données reçues invalides.
    #[error("validation: {0:?}")]
    Validation(Vec<ValidationIssue>),
    #[error("base de données: {0}")]
    Database(#[from] sqlx::Error),
    #[error("erreur interne: {0:#}")]
    Internal(#[from] anyhow::Error),
}

impl AppError {
    pub fn new(status: StatusCode, detail: impl Into<String>) -> Self {
        Self::Http {
            status,
            detail: detail.into(),
            headers: Vec::new(),
        }
    }

    pub fn with_header(mut self, name: HeaderName, value: HeaderValue) -> Self {
        if let Self::Http {
            headers,
            ..
        } = &mut self
        {
            headers.push((name, value));
        }
        self
    }

    pub fn bad_request(detail: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, detail)
    }
    pub fn unauthorized(detail: impl Into<String>) -> Self {
        Self::new(StatusCode::UNAUTHORIZED, detail)
    }
    pub fn forbidden(detail: impl Into<String>) -> Self {
        Self::new(StatusCode::FORBIDDEN, detail)
    }
    pub fn not_found(detail: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, detail)
    }
    pub fn conflict(detail: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, detail)
    }
    pub fn unprocessable(detail: impl Into<String>) -> Self {
        Self::new(StatusCode::UNPROCESSABLE_ENTITY, detail)
    }
    pub fn payload_too_large(detail: impl Into<String>) -> Self {
        Self::new(StatusCode::PAYLOAD_TOO_LARGE, detail)
    }
    pub fn unsupported_media_type(detail: impl Into<String>) -> Self {
        Self::new(StatusCode::UNSUPPORTED_MEDIA_TYPE, detail)
    }
    pub fn too_many_requests(detail: impl Into<String>) -> Self {
        Self::new(StatusCode::TOO_MANY_REQUESTS, detail)
    }
    pub fn bad_gateway(detail: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_GATEWAY, detail)
    }
    pub fn service_unavailable(detail: impl Into<String>) -> Self {
        Self::new(StatusCode::SERVICE_UNAVAILABLE, detail)
    }
    pub fn internal(error: impl Into<anyhow::Error>) -> Self {
        Self::Internal(error.into())
    }

    /// Une seule erreur de validation sur un champ du corps.
    pub fn field(path: &[&str], message: &str, input: Value) -> Self {
        Self::Validation(vec![ValidationIssue::value_error(
            ValidationIssue::body_loc(path),
            message,
            input,
        )])
    }

    pub fn status(&self) -> StatusCode {
        match self {
            Self::Http {
                status,
                ..
            } => *status,
            Self::Validation(_) => StatusCode::UNPROCESSABLE_ENTITY,
            Self::Database(_) | Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// Message d'une erreur métier (tests et journaux).
    pub fn detail(&self) -> Option<&str> {
        match self {
            Self::Http {
                detail,
                ..
            } => Some(detail),
            _ => None,
        }
    }

    /// Erreur SQL de contrainte d'unicité (code Postgres 23505).
    pub fn is_unique_violation(&self) -> bool {
        matches!(self, Self::Database(sqlx::Error::Database(db)) if db.code().as_deref() == Some("23505"))
    }
}

/// Vrai si l'erreur SQLx vient d'une contrainte d'unicité.
pub fn is_unique_violation(error: &sqlx::Error) -> bool {
    matches!(error, sqlx::Error::Database(db) if db.code().as_deref() == Some("23505"))
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self {
            Self::Http {
                status,
                detail,
                headers,
            } => {
                let mut response = (
                    status,
                    Json(ErrorBody {
                        detail,
                    }),
                )
                    .into_response();
                let map: &mut HeaderMap = response.headers_mut();
                for (name, value) in headers {
                    map.insert(name, value);
                }
                response
            }
            Self::Validation(issues) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(ValidationErrorBody {
                    detail: issues,
                }),
            )
                .into_response(),
            Self::Database(error) => {
                tracing::error!(error = %error, "erreur de base de données");
                internal_response()
            }
            Self::Internal(error) => {
                tracing::error!(error = format!("{error:#}"), "erreur interne");
                internal_response()
            }
        }
    }
}

fn internal_response() -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(ErrorBody {
            detail: "Internal Server Error".into(),
        }),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validation_issues_carry_the_pydantic_ctx() {
        let ctx = |kind: &str, msg: &str| {
            ValidationIssue::new(kind, vec![], msg, Value::Null).ctx
        };
        assert_eq!(
            ctx("value_error", "Value error, x"),
            Some(serde_json::json!({"error": {}}))
        );
        assert_eq!(
            ctx("literal_error", "Input should be 'radio' or 'shared'"),
            Some(serde_json::json!({"expected": "'radio' or 'shared'"}))
        );
        assert_eq!(
            ctx("string_too_long", "String should have at most 32 characters"),
            Some(serde_json::json!({"max_length": 32}))
        );
        assert_eq!(
            ctx("string_too_short", "String should have at least 1 character"),
            Some(serde_json::json!({"min_length": 1}))
        );
        assert_eq!(
            ctx("too_long", "List should have at most 5 items after validation, not 6"),
            Some(
                serde_json::json!({"field_type": "List", "max_length": 5, "actual_length": 6})
            )
        );
        assert_eq!(
            ctx("greater_than_equal", "Input should be greater than or equal to 0.5"),
            Some(serde_json::json!({"ge": 0.5}))
        );
        assert_eq!(
            ctx("less_than_equal", "Input should be less than or equal to 100"),
            Some(serde_json::json!({"le": 100}))
        );
        assert_eq!(
            ctx(
                "string_pattern_mismatch",
                "String should match pattern '^#[0-9a-f]{6}$'"
            ),
            Some(serde_json::json!({"pattern": "^#[0-9a-f]{6}$"}))
        );
        assert_eq!(ctx("missing", "Field required"), None);
    }
    use http_body_util::BodyExt;

    async fn body(response: Response) -> Value {
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        serde_json::from_slice(&bytes).unwrap()
    }

    #[tokio::test]
    async fn http_error_has_detail_string() {
        let response = AppError::not_found("Module introuvable.").into_response();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert_eq!(
            body(response).await,
            serde_json::json!({"detail": "Module introuvable."})
        );
    }

    #[tokio::test]
    async fn validation_error_matches_pydantic() {
        let response =
            AppError::field(&["name"], "Nom requis.", Value::from("")).into_response();
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            body(response).await,
            serde_json::json!({"detail": [{
                "type": "value_error",
                "loc": ["body", "name"],
                "msg": "Value error, Nom requis.",
                "input": "",
                "ctx": {"error": {}}
            }]})
        );
    }

    #[tokio::test]
    async fn internal_error_hides_details() {
        let response =
            AppError::internal(anyhow::anyhow!("mot de passe=secret")).into_response();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let text = body(response).await.to_string();
        assert!(!text.contains("secret"));
    }
}
