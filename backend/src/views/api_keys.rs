//! DTO des clés API.

use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::Value;
use utoipa::ToSchema;

use crate::models::api_key::ApiKey;
use crate::services::access::api_keys::Scope;
use crate::utils::time;

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct ApiKeyOut {
    pub id: i32,
    pub name: String,
    /// Début de la clé, pour la reconnaître.
    pub prefix: String,
    /// `stock` (catégorie), `stock.commandes` (partie), ou `["*"]` pour tout.
    pub scopes: Vec<String>,
    pub created_by: String,
    #[serde(serialize_with = "time::utc")]
    pub created_at: DateTime<Utc>,
    #[serde(serialize_with = "time::opt_utc")]
    pub last_used_at: Option<DateTime<Utc>>,
}

impl From<&ApiKey> for ApiKeyOut {
    fn from(k: &ApiKey) -> Self {
        Self {
            id: k.id,
            name: k.name.clone(),
            prefix: k.prefix.clone(),
            scopes: k.scopes.0.clone(),
            created_by: k.created_by.clone(),
            created_at: k.created_at,
            last_used_at: k.last_used_at,
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct ApiKeyCreatedOut {
    #[serde(flatten)]
    pub key: ApiKeyOut,
    /// Clé complète, montrée cette seule fois.
    pub token: String,
}

/// Sous-catégorie : accès `catégorie.partie`.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct ApiScopePartOut {
    pub key: String,
    pub label: String,
    pub help: String,
    /// Adresses ouvertes (`GET`).
    pub routes: Vec<String>,
}

/// Catégorie d'accès d'une clé.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct ApiScopeOut {
    pub key: String,
    pub label: String,
    pub help: String,
    pub parts: Vec<ApiScopePartOut>,
}

impl From<&Scope> for ApiScopeOut {
    fn from(s: &Scope) -> Self {
        Self {
            key: s.key.into(),
            label: s.label.into(),
            help: s.help.into(),
            parts: s
                .parts
                .iter()
                .map(|part| ApiScopePartOut {
                    key: format!("{}.{}", s.key, part.key),
                    label: part.label.into(),
                    help: part.help.into(),
                    routes: part.reads.iter().map(|read| read.route.into()).collect(),
                })
                .collect(),
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct ApiKeysOut {
    pub keys: Vec<ApiKeyOut>,
    pub scopes: Vec<ApiScopeOut>,
}

/// Documentation des clés API.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct ApiDocsOut {
    pub scopes: Vec<ApiDocsScopeOut>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct ApiDocsScopeOut {
    pub key: String,
    pub label: String,
    pub help: String,
    pub parts: Vec<ApiDocsPartOut>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct ApiDocsPartOut {
    pub label: String,
    pub help: String,
    pub reads: Vec<ApiDocsReadOut>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct ApiDocsReadOut {
    pub route: String,
    pub params: Vec<ApiDocsParamOut>,
    /// Réponse inventée, de la bonne forme ; `null` : la réponse est un fichier.
    #[schema(value_type = Option<Object>)]
    pub example: Option<Value>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct ApiDocsParamOut {
    pub name: String,
    /// Dans l'adresse (`{id}`), sinon après `?`.
    pub in_path: bool,
    pub kind: String,
    pub description: String,
}
