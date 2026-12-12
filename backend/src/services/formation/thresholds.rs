//! Seuils du passage de grade de la page Formation (paramètres
//! `formation_threshold_*`). Tant qu'un seuil n'est pas réglé, il garde la
//! valeur de la feuille de suivi.

use sqlx::PgExecutor;

use crate::models::setting::ApplicationSetting;
use crate::views::formation::InternThresholdsOut;

const PREFIX: &str = "formation_threshold_";

pub const DEFAULT_THRESHOLDS: InternThresholdsOut = InternThresholdsOut {
    basics: 0,
    tools: 0,
    interventions: 0,
    injuries: 0,
    overall: 100,
    average: 14.0,
    mandatory: 100,
    optional: 0,
    resident_simulation: 14.0,
    warning_days: 15,
};

/// Seuil demandé : entier (barres, jours) ou note sur 20.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Threshold {
    Int(i64),
    Float(f64),
}

impl Threshold {
    /// Valeur enregistrée comme `str(value)` en Python.
    pub fn stored(self) -> String {
        match self {
            Self::Int(value) => value.to_string(),
            Self::Float(value) => format!("{value:?}"),
        }
    }
}

/// Applique une valeur enregistrée (`int(float(v))` pour les entiers).
fn apply(t: &mut InternThresholdsOut, key: &str, raw: &str) {
    let Ok(value) = raw.trim().parse::<f64>() else {
        return;
    };
    let int = || {
        if value.is_finite() {
            Some(value.trunc() as i64)
        } else {
            None
        }
    };
    match key {
        "average" => t.average = value,
        "resident_simulation" => t.resident_simulation = value,
        _ => {
            let Some(int) = int() else {
                return;
            };
            match key {
                "basics" => t.basics = int,
                "tools" => t.tools = int,
                "interventions" => t.interventions = int,
                "injuries" => t.injuries = int,
                "overall" => t.overall = int,
                "mandatory" => t.mandatory = int,
                "optional" => t.optional = int,
                "warning_days" => t.warning_days = int,
                _ => {}
            }
        }
    }
}

pub async fn read_thresholds(
    db: impl PgExecutor<'_>,
) -> sqlx::Result<InternThresholdsOut> {
    let mut thresholds = DEFAULT_THRESHOLDS;
    for (key, value) in ApplicationSetting::with_prefix(db, PREFIX).await? {
        apply(&mut thresholds, key.trim_start_matches(PREFIX), &value);
    }
    Ok(thresholds)
}

/// Enregistre les seuils donnés (les autres ne changent pas).
pub async fn write_thresholds(
    db: &mut sqlx::PgConnection,
    values: &[(&str, Threshold)],
) -> sqlx::Result<()> {
    for (key, value) in values {
        ApplicationSetting::set(&mut *db, &format!("{PREFIX}{key}"), &value.stored())
            .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_values_are_read_like_python() {
        let mut t = DEFAULT_THRESHOLDS;
        apply(&mut t, "overall", "85.9");
        apply(&mut t, "average", "12.5");
        apply(&mut t, "tools", "abc");
        apply(&mut t, "unknown", "3");
        assert_eq!(t.overall, 85);
        assert_eq!(t.average, 12.5);
        assert_eq!(t.tools, 0);
        assert_eq!(Threshold::Float(14.0).stored(), "14.0");
        assert_eq!(Threshold::Int(50).stored(), "50");
    }
}
