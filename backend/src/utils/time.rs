//! Dates au format JSON de l'ancienne API (pydantic) : `2026-01-01T12:00:00Z`,
//! ou `…T12:00:00.500000Z` avec des microsecondes.

use chrono::{DateTime, FixedOffset, NaiveDate, SecondsFormat, Timelike, Utc};
use serde::Serializer;

/// Texte ISO 8601 d'une date UTC, comme pydantic.
pub fn iso_utc(value: &DateTime<Utc>) -> String {
    if value.nanosecond().is_multiple_of(1_000_000_000) {
        value.to_rfc3339_opts(SecondsFormat::Secs, true)
    } else {
        value.to_rfc3339_opts(SecondsFormat::Micros, true)
    }
}

/// Texte ISO 8601 d'une date avec décalage (`+02:00`).
pub fn iso_offset(value: &DateTime<FixedOffset>) -> String {
    if value.offset().local_minus_utc() == 0 {
        return iso_utc(&value.with_timezone(&Utc));
    }
    if value.nanosecond().is_multiple_of(1_000_000_000) {
        value.to_rfc3339_opts(SecondsFormat::Secs, false)
    } else {
        value.to_rfc3339_opts(SecondsFormat::Micros, false)
    }
}

pub fn utc<S: Serializer>(value: &DateTime<Utc>, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&iso_utc(value))
}

pub fn opt_utc<S: Serializer>(
    value: &Option<DateTime<Utc>>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match value {
        Some(value) => serializer.serialize_str(&iso_utc(value)),
        None => serializer.serialize_none(),
    }
}

pub fn offset<S: Serializer>(
    value: &DateTime<FixedOffset>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&iso_offset(value))
}

pub fn opt_offset<S: Serializer>(
    value: &Option<DateTime<FixedOffset>>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match value {
        Some(value) => serializer.serialize_str(&iso_offset(value)),
        None => serializer.serialize_none(),
    }
}

/// Date seule : `2026-01-31`.
pub fn iso_date(value: &NaiveDate) -> String {
    value.format("%Y-%m-%d").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn matches_pydantic() {
        let whole = Utc.with_ymd_and_hms(2020, 1, 1, 0, 0, 0).unwrap();
        assert_eq!(iso_utc(&whole), "2020-01-01T00:00:00Z");
        let half = whole + chrono::Duration::microseconds(500_000);
        assert_eq!(iso_utc(&half), "2020-01-01T00:00:00.500000Z");
        let paris = FixedOffset::east_opt(7200)
            .unwrap()
            .with_ymd_and_hms(2020, 1, 1, 0, 0, 0)
            .unwrap();
        assert_eq!(iso_offset(&paris), "2020-01-01T00:00:00+02:00");
    }
}

/// Date et heure reçues (corps ou paramètre), acceptées comme pydantic :
/// ISO 8601 avec ou sans fuseau (sans fuseau : UTC), date seule (minuit),
/// ou horodatage Unix en secondes.
pub fn parse_datetime(text: &str) -> Option<DateTime<FixedOffset>> {
    let text = text.trim();
    if let Ok(value) = DateTime::parse_from_rfc3339(text) {
        return Some(value);
    }
    let normalized = text.replacen(' ', "T", 1);
    if let Ok(value) = DateTime::parse_from_rfc3339(&normalized) {
        return Some(value);
    }
    for format in [
        "%Y-%m-%dT%H:%M:%S%.f%:z",
        "%Y-%m-%dT%H:%M%:z",
        "%Y-%m-%dT%H:%M:%S%.f%z",
        "%Y-%m-%dT%H:%M%z",
    ] {
        if let Ok(value) = DateTime::parse_from_str(&normalized, format) {
            return Some(value);
        }
    }
    let utc = FixedOffset::east_opt(0)?;
    for format in ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%dT%H:%M"] {
        if let Ok(value) = chrono::NaiveDateTime::parse_from_str(&normalized, format) {
            return Some(value.and_utc().with_timezone(&utc));
        }
    }
    if let Ok(day) = NaiveDate::parse_from_str(text, "%Y-%m-%d") {
        return Some(day.and_hms_opt(0, 0, 0)?.and_utc().with_timezone(&utc));
    }
    if let Ok(seconds) = text.parse::<f64>() {
        let millis = if seconds.abs() > 2e10 {
            seconds
        } else {
            seconds * 1000.0
        };
        return DateTime::from_timestamp_millis(millis as i64)
            .map(|value| value.with_timezone(&utc));
    }
    None
}

fn string_schema(
    format: utoipa::openapi::KnownFormat,
) -> utoipa::openapi::RefOr<utoipa::openapi::schema::Schema> {
    utoipa::openapi::schema::ObjectBuilder::new()
        .schema_type(utoipa::openapi::schema::Type::String)
        .format(Some(utoipa::openapi::SchemaFormat::KnownFormat(format)))
        .into()
}

/// Date et heure d'un corps JSON (texte ISO 8601 ou nombre).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputDateTime(pub DateTime<Utc>);

impl<'de> serde::Deserialize<'de> for InputDateTime {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let value = serde_json::Value::deserialize(deserializer)?;
        let parsed = match &value {
            serde_json::Value::String(text) => parse_datetime(text),
            serde_json::Value::Number(number) => {
                number.as_f64().and_then(|n| parse_datetime(&n.to_string()))
            }
            // Type JSON refusé : erreur `datetime_type` de pydantic.
            _ => {
                return Err(D::Error::custom(
                    "invalid type: expected a formatted date and time string",
                ));
            }
        };
        parsed
            .map(|value| Self(value.with_timezone(&Utc)))
            .ok_or_else(|| D::Error::custom("invalid value: expected a valid datetime"))
    }
}

impl utoipa::PartialSchema for InputDateTime {
    fn schema() -> utoipa::openapi::RefOr<utoipa::openapi::schema::Schema> {
        string_schema(utoipa::openapi::KnownFormat::DateTime)
    }
}

impl utoipa::ToSchema for InputDateTime {}

/// Date seule d'un corps JSON (`2026-01-31`, ou date et heure : la date).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputDate(pub NaiveDate);

impl<'de> serde::Deserialize<'de> for InputDate {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let text = match serde_json::Value::deserialize(deserializer)? {
            serde_json::Value::String(text) => text,
            // Type JSON refusé : erreur `date_type` de pydantic.
            _ => {
                return Err(D::Error::custom(
                    "invalid type: expected a formatted date string",
                ));
            }
        };
        NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d")
            .ok()
            .or_else(|| {
                parse_datetime(&text)
                    .filter(|dt| dt.time() == chrono::NaiveTime::MIN)
                    .map(|dt| dt.date_naive())
            })
            .map(Self)
            .ok_or_else(|| D::Error::custom("invalid value: expected a valid date"))
    }
}

impl utoipa::PartialSchema for InputDate {
    fn schema() -> utoipa::openapi::RefOr<utoipa::openapi::schema::Schema> {
        string_schema(utoipa::openapi::KnownFormat::Date)
    }
}

impl utoipa::ToSchema for InputDate {}

#[cfg(test)]
mod parse_tests {
    use super::*;

    #[test]
    fn accepts_pydantic_inputs() {
        assert_eq!(
            parse_datetime("2026-01-01T10:00:00Z").unwrap().timestamp(),
            1_767_261_600
        );
        assert_eq!(
            parse_datetime("2026-01-01T10:00:00").unwrap().timestamp(),
            1_767_261_600
        );
        assert_eq!(
            parse_datetime("2026-01-01T11:00:00+01:00")
                .unwrap()
                .timestamp(),
            1_767_261_600
        );
        assert_eq!(
            parse_datetime("2026-01-01").unwrap().timestamp(),
            1_767_225_600
        );
        assert!(parse_datetime("demain").is_none());
    }
}

/// `datetime.isoformat()` de Python pour une date UTC : `+00:00`, et les
/// microsecondes seulement si elles ne sont pas nulles.
pub fn py_isoformat(value: &DateTime<Utc>) -> String {
    let micros = value.nanosecond() / 1_000 % 1_000_000;
    let base = value.format("%Y-%m-%dT%H:%M:%S");
    if micros == 0 {
        format!("{base}+00:00")
    } else {
        format!("{base}.{micros:06}+00:00")
    }
}

#[cfg(test)]
mod isoformat_tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn matches_python() {
        let value = Utc.with_ymd_and_hms(2026, 1, 2, 3, 4, 5).unwrap();
        assert_eq!(py_isoformat(&value), "2026-01-02T03:04:05+00:00");
        let value = value + chrono::Duration::microseconds(42);
        assert_eq!(py_isoformat(&value), "2026-01-02T03:04:05.000042+00:00");
    }
}
