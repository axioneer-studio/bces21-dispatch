//! Champ d'une mise à jour partielle : absent, `null` ou valeur.
//!
//! L'ancienne API distinguait un champ absent (non modifié) d'un champ à
//! `null` (effacé) ; `Option<T>` seul ne le permet pas. Le champ se déclare
//! avec `#[serde(default)]`.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use utoipa::openapi::{RefOr, Schema};
use utoipa::{PartialSchema, ToSchema};

/// Champ obligatoire qui peut valoir `null` (`x: T | None` sans valeur par
/// défaut côté pydantic) : `#[serde(deserialize_with = "nullable")]`, sans
/// `default`. Absent, il donne l'erreur « Field required » ; `Option<T>` seul
/// l'accepterait comme `None`.
pub fn nullable<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer)
}

/// Champ facultatif qui ne peut pas valoir `null` (`x: str = "..."` côté
/// pydantic) : `#[serde(default, deserialize_with = "non_null")]`. Absent,
/// `None` ; `null`, l'erreur de type de `T`.
pub fn non_null<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Patch<T> {
    /// Champ absent de la requête : rien ne change.
    #[default]
    Missing,
    /// Champ à `null`.
    Null,
    Value(T),
}

impl<T> Patch<T> {
    /// Le champ est présent (même à `null`).
    pub fn is_set(&self) -> bool {
        !matches!(self, Self::Missing)
    }

    pub fn is_missing(&self) -> bool {
        matches!(self, Self::Missing)
    }

    /// Valeur si présente et non nulle.
    pub fn value(&self) -> Option<&T> {
        match self {
            Self::Value(value) => Some(value),
            _ => None,
        }
    }

    pub fn into_value(self) -> Option<T> {
        match self {
            Self::Value(value) => Some(value),
            _ => None,
        }
    }

    /// `None` si absent ; `Some(None)` si `null` ; `Some(Some(v))` sinon.
    pub fn into_option(self) -> Option<Option<T>> {
        match self {
            Self::Missing => None,
            Self::Null => Some(None),
            Self::Value(value) => Some(Some(value)),
        }
    }

    pub fn as_ref(&self) -> Patch<&T> {
        match self {
            Self::Missing => Patch::Missing,
            Self::Null => Patch::Null,
            Self::Value(value) => Patch::Value(value),
        }
    }

    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Patch<U> {
        match self {
            Self::Missing => Patch::Missing,
            Self::Null => Patch::Null,
            Self::Value(value) => Patch::Value(f(value)),
        }
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Patch<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(match Option::<T>::deserialize(deserializer)? {
            None => Self::Null,
            Some(value) => Self::Value(value),
        })
    }
}

impl<T: Serialize> Serialize for Patch<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Value(value) => value.serialize(serializer),
            _ => serializer.serialize_none(),
        }
    }
}

impl<T: ToSchema> PartialSchema for Patch<T> {
    fn schema() -> RefOr<Schema> {
        T::schema()
    }
}

impl<T: ToSchema> ToSchema for Patch<T> {}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    struct Body {
        #[serde(default)]
        name: Patch<String>,
    }

    #[test]
    fn distinguishes_missing_null_and_value() {
        let missing: Body = serde_json::from_str("{}").unwrap();
        assert_eq!(missing.name, Patch::Missing);
        let null: Body = serde_json::from_str(r#"{"name":null}"#).unwrap();
        assert_eq!(null.name, Patch::Null);
        let value: Body = serde_json::from_str(r#"{"name":"x"}"#).unwrap();
        assert_eq!(value.name, Patch::Value("x".into()));
        assert_eq!(value.name.into_option(), Some(Some("x".to_owned())));
    }
}
