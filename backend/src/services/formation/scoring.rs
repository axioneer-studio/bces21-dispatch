//! Calculs d'une fiche de formation : progression, notes, statut et ce qui
//! manque pour un passage de grade.

use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value};

use super::stages::{TRAINING, TRAINING_CATEGORIES, TRIAL, TRIAL_CATEGORIES, module_stage};
use crate::models::formation::InternModule;
use crate::utils::number::{py_general, py_round};
use crate::views::formation::{InternProgressOut, InternStatusOut, InternThresholdsOut};

/// Barres de progression de chaque étape, avec un seuil de passage.
pub const TRIAL_BARS: [(&str, &str); 5] = [
    ("basics", "Validations basiques"),
    ("tools", "Gestion des outils"),
    ("interventions", "Type d’intervention"),
    ("injuries", "Blessures"),
    ("overall", "Progression totale"),
];
pub const TRAINING_BARS: [(&str, &str); 2] = [
    ("mandatory", "Formations obligatoires"),
    ("optional", "Formations facultatives"),
];

/// Niveau le plus haut : Pratiqué en autonomie (période d'essai), Validé (formation).
pub fn max_level_of_stage(stage: &str) -> i32 {
    if stage == TRIAL { 3 } else { 2 }
}

pub fn max_level(module: &InternModule) -> i32 {
    max_level_of_stage(module_stage(module))
}

/// Progression d'un ensemble de modules ; complète s'il n'y a rien à valider.
pub fn ratio(levels: &HashMap<i32, i32>, modules: &[&InternModule]) -> f64 {
    let possible: i32 = modules.iter().map(|m| max_level(m)).sum();
    if possible == 0 {
        return 1.0;
    }
    let got: i32 = modules
        .iter()
        .map(|m| levels.get(&m.id).copied().unwrap_or(0).min(max_level(m)))
        .sum();
    f64::from(got) / f64::from(possible)
}

pub fn progress(levels: &HashMap<i32, i32>, modules: &[InternModule]) -> InternProgressOut {
    let of = |category: &str| -> f64 {
        let items: Vec<&InternModule> = modules.iter().filter(|m| m.category == category).collect();
        ratio(levels, &items)
    };
    let trial: Vec<&InternModule> = modules
        .iter()
        .filter(|m| module_stage(m) == TRIAL)
        .collect();
    debug_assert!(TRIAL_CATEGORIES.len() == 4 && TRAINING_CATEGORIES.len() == 2);
    InternProgressOut {
        basics: of("basics"),
        tools: of("tools"),
        interventions: of("interventions"),
        injuries: of("injuries"),
        overall: ratio(levels, &trial),
        mandatory: of("mandatory"),
        optional: of("optional"),
    }
}

/// Notes enregistrées (objet JSON), ou rien.
pub fn read_scores(value: &str) -> Map<String, Value> {
    match serde_json::from_str::<Value>(if value.is_empty() { "{}" } else { value }) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    }
}

/// Notes de 1 à 5 des lignes qui existent encore.
pub fn simulation(value: &str, keys: &HashSet<String>) -> Map<String, Value> {
    read_scores(value)
        .into_iter()
        .filter(|(key, score)| {
            keys.contains(key) && score.as_i64().is_some_and(|s| (1..=5).contains(&s))
        })
        .collect()
}

/// Chaque ligne vaut de 0 à 4 points, total ramené sur 20. Il faut toutes les
/// lignes notées ; une étape passée (`archived`) porte sur ses lignes notées.
pub fn simulation_score(
    scores: &Map<String, Value>,
    line_count: usize,
    archived: bool,
) -> Option<f64> {
    let count = if archived { scores.len() } else { line_count };
    if count == 0 || scores.len() != count {
        return None;
    }
    let points: i64 = scores
        .values()
        .filter_map(Value::as_i64)
        .map(|s| s - 1)
        .sum();
    Some(py_round(points as f64 / (4 * count) as f64 * 20.0, 1))
}

fn status_of(label: &str, tone: &str) -> InternStatusOut {
    InternStatusOut {
        label: label.into(),
        tone: tone.into(),
    }
}

/// Statut de la feuille de suivi : la première règle qui s'applique.
pub fn status(
    days: Option<i64>,
    progress: &InternProgressOut,
    grade_name: Option<&str>,
    warning_days: i64,
) -> InternStatusOut {
    let days = days.unwrap_or(0);
    let basics_done = progress.basics >= 1.0;
    let overall = progress.overall;
    const NORMAL: &str = "👍 Progression normale";
    if overall >= 1.0 {
        return status_of(
            &format!(
                "🎉 Formation {} terminée !",
                grade_name.unwrap_or("en période d’essai")
            ),
            "done",
        );
    }
    if basics_done && overall >= 0.85 {
        return status_of("✅ À valider : questionnaire et simulation", "ready");
    }
    if days < warning_days {
        return status_of(NORMAL, "normal");
    }
    if !basics_done {
        return status_of("⚠️ Il faut valider les basiques rapidement", "warning");
    }
    if days <= 30 {
        return status_of(NORMAL, "normal");
    }
    if days <= 45 && overall < 0.5 {
        return status_of("⚠️ Il faut accélérer la formation", "warning");
    }
    if days <= 45 {
        return status_of(NORMAL, "normal");
    }
    if days >= 60 {
        return status_of("⚠️ Urgence : formation à finir", "urgent");
    }
    if overall < 0.75 {
        return status_of("⚠️ Formation à accélérer nettement", "warning");
    }
    status_of(NORMAL, "normal")
}

/// Pourcentage entier arrondi vers le bas : 99,6 % reste sous 100 %.
pub fn percent(value: f64) -> i64 {
    (value * 100.0 + 1e-9).floor() as i64
}

pub fn note(value: f64) -> String {
    format!("{} / 20", py_general(value))
}

/// Modules obligatoires de l'étape pas encore au plus haut.
pub fn missing_required(
    levels: &HashMap<i32, i32>,
    modules: &[InternModule],
    stage: &str,
) -> Vec<String> {
    modules
        .iter()
        .filter(|m| {
            m.is_required
                && module_stage(m) == stage
                && levels.get(&m.id).copied().unwrap_or(0) < max_level(m)
        })
        .map(|m| m.name.clone())
        .collect()
}

/// Ce qui manque pour passer sans forcer, dans l'ordre de la fiche. `note` :
/// moyenne (période d'essai) ou simulation (période de formation).
pub fn blockers(
    stage: &str,
    progress: &InternProgressOut,
    note_value: Option<f64>,
    thresholds: &InternThresholdsOut,
    missing: &[String],
    has_next_grade: bool,
) -> Vec<String> {
    let mut out = Vec::new();
    if !missing.is_empty() {
        out.push(format!(
            "Modules obligatoires à valider : {}",
            missing.join(", ")
        ));
    }
    let bars: &[(&str, &str)] = if stage == TRIAL {
        &TRIAL_BARS
    } else {
        &TRAINING_BARS
    };
    for (key, label) in bars {
        let required = thresholds.bar(key);
        let value = percent(progress.get(key));
        if value < required {
            out.push(format!("{label} : {value} % ({required} % requis)"));
        }
    }
    let (required, label, unscored) = if stage == TRIAL {
        (
            thresholds.average,
            "Moyenne",
            "Questionnaire et simulation à noter",
        )
    } else {
        (
            thresholds.resident_simulation,
            "Simulation",
            "Simulation à noter",
        )
    };
    if required > 0.0 {
        match note_value {
            None => out.push(unscored.to_owned()),
            Some(value) if value < required => out.push(format!(
                "{label} {} ({} requis)",
                note(value),
                note(required)
            )),
            Some(_) => {}
        }
    }
    if !has_next_grade {
        out.push("Aucun grade au-dessus dans Direction".to_owned());
    }
    debug_assert!(stage == TRIAL || stage == TRAINING);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn module(id: i32, category: &str, required: bool) -> InternModule {
        InternModule {
            id,
            category: category.into(),
            name: format!("M{id}"),
            emoji: None,
            is_required: required,
            created_at: Utc::now(),
        }
    }

    fn thresholds() -> InternThresholdsOut {
        InternThresholdsOut {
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
        }
    }

    #[test]
    fn progress_counts_points_and_empty_sets_are_complete() {
        let modules = vec![
            module(1, "basics", true),
            module(2, "tools", false),
            module(3, "mandatory", false),
        ];
        let levels = HashMap::from([(1, 3), (2, 1), (3, 5)]);
        let p = progress(&levels, &modules);
        assert_eq!(p.basics, 1.0);
        assert!((p.tools - 1.0 / 3.0).abs() < 1e-12);
        assert!((p.overall - 4.0 / 6.0).abs() < 1e-12);
        assert_eq!(p.mandatory, 1.0, "le niveau est plafonné au maximum");
        assert_eq!(p.injuries, 1.0);
    }

    #[test]
    fn simulation_scores_follow_the_sheet() {
        let keys: HashSet<String> = ["a", "b"].iter().map(|k| (*k).to_owned()).collect();
        let scores = simulation(r#"{"a": 5, "b": 3, "gone": 4, "c": 9}"#, &keys);
        assert_eq!(scores.len(), 2);
        assert_eq!(simulation_score(&scores, 2, false), Some(15.0));
        assert_eq!(simulation_score(&scores, 3, false), None);
        assert_eq!(simulation_score(&scores, 3, true), Some(15.0));
        assert!(simulation("not json", &keys).is_empty());
    }

    #[test]
    fn status_rules_apply_in_order() {
        let mut p = InternProgressOut::default();
        assert_eq!(status(Some(3), &p, None, 15).tone, "normal");
        assert_eq!(status(Some(20), &p, None, 15).tone, "warning");
        p.basics = 1.0;
        p.overall = 0.4;
        assert_eq!(
            status(Some(40), &p, None, 15).label,
            "⚠️ Il faut accélérer la formation"
        );
        assert_eq!(status(Some(61), &p, None, 15).tone, "urgent");
        assert_eq!(
            status(Some(50), &p, None, 15).label,
            "⚠️ Formation à accélérer nettement"
        );
        p.overall = 0.9;
        assert_eq!(status(Some(50), &p, None, 15).tone, "ready");
        p.overall = 1.0;
        assert_eq!(
            status(None, &p, Some("Interne"), 15).label,
            "🎉 Formation Interne terminée !"
        );
    }

    #[test]
    fn blockers_list_what_is_missing() {
        let p = InternProgressOut {
            overall: 0.996,
            ..Default::default()
        };
        let b = blockers(
            TRIAL,
            &p,
            Some(12.5),
            &thresholds(),
            &["Gaze".into()],
            false,
        );
        assert_eq!(
            b,
            vec![
                "Modules obligatoires à valider : Gaze",
                "Progression totale : 99 % (100 % requis)",
                "Moyenne 12.5 / 20 (14 / 20 requis)",
                "Aucun grade au-dessus dans Direction",
            ]
        );
        let ok = InternProgressOut {
            mandatory: 1.0,
            optional: 1.0,
            ..Default::default()
        };
        assert_eq!(
            blockers(TRAINING, &ok, None, &thresholds(), &[], true),
            vec!["Simulation à noter"]
        );
    }
}
