//! Corps de requête de la page Formation.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use serde::Deserialize;
use utoipa::ToSchema;

use crate::controllers::trainings::check_name_and_emoji;
use crate::services::formation::catalog::ModuleData;
use crate::services::formation::records::RecordChanges;
use crate::services::formation::thresholds::Threshold;
use crate::utils::checks::{Checks, Input};
use crate::utils::fields::clean_required;
use crate::utils::patch::Patch;

pub const MODULE_CATEGORIES: [&str; 6] =
    ["basics", "tools", "interventions", "injuries", "mandatory", "optional"];
pub const STAGES: [&str; 2] = ["trial", "training"];

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct InternModuleRequest {
    /// `basics`, `tools`, `interventions`, `injuries`, `mandatory` ou `optional`.
    #[serde(deserialize_with = "crate::utils::fields::literal")]
    pub category: String,
    pub name: String,
    /// Facultatif : rejoint les compétences au niveau le plus haut.
    #[serde(default)]
    pub emoji: Option<String>,
    /// Obligatoire : à valider au plus haut pour le passage, même forcé.
    #[serde(default)]
    pub is_required: bool,
}

impl Input for InternModuleRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        checks.one_of(&["category"], &self.category, &MODULE_CATEGORIES);
        check_name_and_emoji(checks, &mut self.name, &mut self.emoji, "Le nom du module");
    }
}

impl From<InternModuleRequest> for ModuleData {
    fn from(p: InternModuleRequest) -> Self {
        Self {
            category: p.category,
            name: p.name,
            emoji: p.emoji,
            is_required: p.is_required,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct InternQuestionRequest {
    pub question: String,
    #[serde(default)]
    pub answer: String,
}

impl Input for InternQuestionRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        if checks.length(&["question"], &self.question, 1, 500) {
            clean_required(checks, &["question"], &mut self.question, "La question");
        }
        if checks.max_len(&["answer"], &self.answer, 1000) {
            self.answer = self.answer.trim().to_owned();
        }
    }
}

fn check_label(checks: &mut Checks, label: &mut String) {
    if checks.length(&["label"], label, 1, 64) {
        clean_required(checks, &["label"], label, "Le nom de la ligne");
    }
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SimulationCriterionCreate {
    /// `trial` ou `training`.
    #[serde(deserialize_with = "crate::utils::fields::literal")]
    pub stage: String,
    pub label: String,
}

impl Input for SimulationCriterionCreate {
    fn prepare(&mut self, checks: &mut Checks) {
        checks.one_of(&["stage"], &self.stage, &STAGES);
        check_label(checks, &mut self.label);
    }
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SimulationCriterionUpdate {
    pub label: String,
}

impl Input for SimulationCriterionUpdate {
    fn prepare(&mut self, checks: &mut Checks) {
        check_label(checks, &mut self.label);
    }
}

/// Seuils à changer ; un seuil absent ne change pas.
#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct InternThresholdsUpdate {
    #[serde(default)]
    pub basics: Option<i64>,
    #[serde(default)]
    pub tools: Option<i64>,
    #[serde(default)]
    pub interventions: Option<i64>,
    #[serde(default)]
    pub injuries: Option<i64>,
    #[serde(default)]
    pub overall: Option<i64>,
    #[serde(default)]
    pub average: Option<f64>,
    #[serde(default)]
    pub mandatory: Option<i64>,
    #[serde(default)]
    pub optional: Option<i64>,
    #[serde(default)]
    pub resident_simulation: Option<f64>,
    #[serde(default)]
    pub warning_days: Option<i64>,
}

impl Input for InternThresholdsUpdate {
    fn prepare(&mut self, checks: &mut Checks) {
        for (key, value) in self.ints() {
            let max = if key == "warning_days" {
                365
            } else {
                100
            };
            checks.range(&[key], value, 0, max);
        }
        for (key, value) in
            [("average", self.average), ("resident_simulation", self.resident_simulation)]
        {
            if let Some(value) = value {
                checks.range(&[key], value, 0.0, 20.0);
            }
        }
    }
}

impl InternThresholdsUpdate {
    fn ints(&self) -> Vec<(&'static str, i64)> {
        [
            ("basics", self.basics),
            ("tools", self.tools),
            ("interventions", self.interventions),
            ("injuries", self.injuries),
            ("overall", self.overall),
            ("mandatory", self.mandatory),
            ("optional", self.optional),
            ("warning_days", self.warning_days),
        ]
        .into_iter()
        .filter_map(|(k, v)| v.map(|v| (k, v)))
        .collect()
    }

    /// Seuils donnés, dans l'ordre du formulaire.
    pub fn values(&self) -> Vec<(&'static str, Threshold)> {
        let order = [
            "basics",
            "tools",
            "interventions",
            "injuries",
            "overall",
            "average",
            "mandatory",
            "optional",
            "resident_simulation",
            "warning_days",
        ];
        let ints = self.ints();
        order
            .into_iter()
            .filter_map(|key| match key {
                "average" => self.average.map(|v| (key, Threshold::Float(v))),
                "resident_simulation" => {
                    self.resident_simulation.map(|v| (key, Threshold::Float(v)))
                }
                _ => ints
                    .iter()
                    .find(|(k, _)| *k == key)
                    .map(|(k, v)| (*k, Threshold::Int(*v))),
            })
            .collect()
    }
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct InternRecordUpdate {
    #[serde(default)]
    #[schema(value_type = Option<NaiveDate>)]
    pub arrival_date: Patch<NaiveDate>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub mentor_ids: Option<Vec<i32>>,
    #[serde(default)]
    #[schema(value_type = Option<Object>)]
    pub simulation: Option<BTreeMap<String, i64>>,
    #[serde(default)]
    #[schema(value_type = Option<Object>)]
    pub resident_simulation: Option<BTreeMap<String, i64>>,
}

impl Input for InternRecordUpdate {
    fn prepare(&mut self, checks: &mut Checks) {
        if let Some(notes) = &self.notes {
            checks.max_len(&["notes"], notes, 4000);
        }
        if let Some(ids) = &self.mentor_ids {
            checks.max_items(&["mentor_ids"], ids, 10);
        }
    }
}

impl From<InternRecordUpdate> for RecordChanges {
    fn from(p: InternRecordUpdate) -> Self {
        Self {
            arrival_date: p.arrival_date,
            notes: p.notes,
            mentor_ids: p.mentor_ids,
            simulation: p.simulation.map(|s| s.into_iter().collect()),
            resident_simulation: p.resident_simulation.map(|s| s.into_iter().collect()),
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct InternLevelRequest {
    pub level: i32,
}

impl Input for InternLevelRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        checks.range(&["level"], self.level, 0, 3);
    }
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct InternAnswerRequest {
    pub correct: bool,
}

impl Input for InternAnswerRequest {}

/// Passage de grade : `force` passe outre les seuils (les modules obligatoires
/// restent exigés).
#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct InternPassageRequest {
    #[serde(default)]
    pub force: bool,
}

impl Input for InternPassageRequest {}
