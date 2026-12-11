//! Réglages du Dispatch stockés dans `application_settings` : délais des
//! alertes d'astreinte, bornes des fréquences radio, ordre des cartes.

use std::collections::{BTreeMap, HashMap};

use sqlx::PgExecutor;

use crate::models::setting::ApplicationSetting;
use crate::services::google_sheets::truthy;
use crate::utils::json::py_dumps;
use crate::views::dispatch::FrequencyBounds;

// --- Alertes d'astreinte ---

pub const ASTREINTE_ALERT_DELAY_KEY: &str = "astreinte_alert_delay_minutes";
pub const ASTREINTE_FIN_ALERT_DELAY_KEY: &str = "astreinte_fin_alert_delay_minutes";
pub const ASTREINTE_TO_FIN_ALERT_DELAY_KEY: &str = "astreinte_to_fin_alert_delay_minutes";
pub const ASTREINTE_FIN_ENABLED_KEY: &str = "astreinte_fin_alert_enabled";
pub const ASTREINTE_TO_FIN_ENABLED_KEY: &str = "astreinte_to_fin_alert_enabled";
pub const ASTREINTE_ENABLED_KEY: &str = "astreinte_alert_enabled";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AstreinteAlerts {
    pub astreinte_minutes: i64,
    pub astreinte_fin_minutes: i64,
    pub astreinte_to_fin_minutes: i64,
    pub astreinte_fin_enabled: bool,
    pub astreinte_to_fin_enabled: bool,
    pub astreinte_enabled: bool,
}

fn int_setting(values: &HashMap<String, String>, key: &str, default: i64) -> i64 {
    values
        .get(key)
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(default)
}

fn enabled(values: &HashMap<String, String>, key: &str) -> bool {
    values.get(key).is_none_or(|value| truthy(value))
}

pub async fn read_astreinte_alerts(db: impl PgExecutor<'_>) -> sqlx::Result<AstreinteAlerts> {
    let values: HashMap<String, String> = ApplicationSetting::get_many(
        db,
        &[
            ASTREINTE_ALERT_DELAY_KEY,
            ASTREINTE_FIN_ALERT_DELAY_KEY,
            ASTREINTE_TO_FIN_ALERT_DELAY_KEY,
            ASTREINTE_FIN_ENABLED_KEY,
            ASTREINTE_TO_FIN_ENABLED_KEY,
            ASTREINTE_ENABLED_KEY,
        ],
    )
    .await?
    .into_iter()
    .collect();
    Ok(AstreinteAlerts {
        astreinte_minutes: int_setting(&values, ASTREINTE_ALERT_DELAY_KEY, 15),
        astreinte_fin_minutes: int_setting(&values, ASTREINTE_FIN_ALERT_DELAY_KEY, 45),
        astreinte_to_fin_minutes: int_setting(&values, ASTREINTE_TO_FIN_ALERT_DELAY_KEY, 15).max(0),
        astreinte_fin_enabled: enabled(&values, ASTREINTE_FIN_ENABLED_KEY),
        astreinte_to_fin_enabled: enabled(&values, ASTREINTE_TO_FIN_ENABLED_KEY),
        astreinte_enabled: enabled(&values, ASTREINTE_ENABLED_KEY),
    })
}

fn flag(value: bool) -> &'static str {
    if value { "true" } else { "false" }
}

pub async fn write_astreinte_alerts(
    db: &mut sqlx::PgConnection,
    alerts: &AstreinteAlerts,
) -> sqlx::Result<()> {
    let values = [
        (
            ASTREINTE_ALERT_DELAY_KEY,
            alerts.astreinte_minutes.to_string(),
        ),
        (
            ASTREINTE_FIN_ALERT_DELAY_KEY,
            alerts.astreinte_fin_minutes.to_string(),
        ),
        (
            ASTREINTE_TO_FIN_ALERT_DELAY_KEY,
            alerts.astreinte_to_fin_minutes.max(0).to_string(),
        ),
        (
            ASTREINTE_FIN_ENABLED_KEY,
            flag(alerts.astreinte_fin_enabled).to_owned(),
        ),
        (
            ASTREINTE_TO_FIN_ENABLED_KEY,
            flag(alerts.astreinte_to_fin_enabled).to_owned(),
        ),
        (
            ASTREINTE_ENABLED_KEY,
            flag(alerts.astreinte_enabled).to_owned(),
        ),
    ];
    for (key, value) in values {
        ApplicationSetting::set(&mut *db, key, &value).await?;
    }
    Ok(())
}

// --- Fréquences radio ---

/// « radio » : fréquence BCES ; « shared » : fréquence commune.
pub const FREQUENCY_KINDS: [&str; 2] = ["radio", "shared"];

pub fn frequency_label(kind: &str) -> &'static str {
    if kind == "radio" {
        "Fréquence Radio BCES"
    } else {
        "Fréquence Radio Commune"
    }
}

fn bound_key(kind: &str, bound: &str) -> String {
    format!("{kind}_frequency_{bound}")
}

pub async fn read_all_bounds(
    db: impl PgExecutor<'_>,
) -> sqlx::Result<BTreeMap<String, FrequencyBounds>> {
    let keys: Vec<String> = FREQUENCY_KINDS
        .iter()
        .flat_map(|kind| [bound_key(kind, "min"), bound_key(kind, "max")])
        .collect();
    let refs: Vec<&str> = keys.iter().map(String::as_str).collect();
    let values: HashMap<String, String> = ApplicationSetting::get_many(db, &refs)
        .await?
        .into_iter()
        .collect();
    let parse = |key: String| {
        values
            .get(&key)
            .and_then(|value| value.trim().parse::<i64>().ok())
    };
    Ok(FREQUENCY_KINDS
        .iter()
        .map(|kind| {
            (
                (*kind).to_owned(),
                FrequencyBounds {
                    min: parse(bound_key(kind, "min")),
                    max: parse(bound_key(kind, "max")),
                },
            )
        })
        .collect())
}

pub async fn write_bounds(
    db: &mut sqlx::PgConnection,
    kind: &str,
    low: i64,
    high: i64,
) -> sqlx::Result<()> {
    ApplicationSetting::set(&mut *db, &bound_key(kind, "min"), &low.to_string()).await?;
    ApplicationSetting::set(&mut *db, &bound_key(kind, "max"), &high.to_string()).await
}

// --- Ordre des cartes d'intervention ---

pub const CARD_ORDER_KEY: &str = "intervention_card_order";
pub const CARD_CATEGORIES: [&str; 4] = ["status", "consultation", "appointment", "training"];

/// Catégories connues, sans doublon, les manquantes ajoutées à la fin.
pub fn complete_card_order(order: &[String]) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for item in order {
        if CARD_CATEGORIES.contains(&item.as_str()) && !seen.contains(item) {
            seen.push(item.clone());
        }
    }
    for category in CARD_CATEGORIES {
        if !seen.iter().any(|item| item == category) {
            seen.push(category.to_owned());
        }
    }
    seen
}

pub async fn read_card_order(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<String>> {
    let Some(raw) = ApplicationSetting::get(db, CARD_ORDER_KEY).await? else {
        return Ok(CARD_CATEGORIES.iter().map(|c| (*c).to_owned()).collect());
    };
    let order: Vec<String> = match serde_json::from_str::<serde_json::Value>(&raw) {
        Ok(serde_json::Value::Array(items)) => items
            .into_iter()
            .map(|item| match item {
                serde_json::Value::String(text) => text,
                other => other.to_string(),
            })
            .collect(),
        Ok(_) => Vec::new(),
        Err(_) => return Ok(CARD_CATEGORIES.iter().map(|c| (*c).to_owned()).collect()),
    };
    Ok(complete_card_order(&order))
}

pub async fn write_card_order(
    db: impl PgExecutor<'_>,
    order: &[String],
) -> sqlx::Result<Vec<String>> {
    let order = complete_card_order(order);
    ApplicationSetting::set(db, CARD_ORDER_KEY, &py_dumps(&order)).await?;
    Ok(order)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_order_is_completed() {
        let order = complete_card_order(&["training".into(), "bogus".into(), "training".into()]);
        assert_eq!(
            order,
            vec!["training", "status", "consultation", "appointment"]
        );
    }
}
