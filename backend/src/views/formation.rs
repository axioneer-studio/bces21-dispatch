//! Vues de la page Formation.

use std::collections::BTreeMap;

use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;
use utoipa::ToSchema;

use crate::models::formation::{InternCriterion, InternModule, InternQuestion};
use crate::models::grade::Grade;
use crate::utils::time;

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct InternModuleOut {
    pub id: i32,
    /// `basics`, `tools`, `interventions`, `injuries`, `mandatory` ou `optional`.
    pub category: String,
    pub name: String,
    pub emoji: Option<String>,
    pub is_required: bool,
}

impl From<&InternModule> for InternModuleOut {
    fn from(m: &InternModule) -> Self {
        Self {
            id: m.id,
            category: m.category.clone(),
            name: m.name.clone(),
            emoji: m.emoji.clone(),
            is_required: m.is_required,
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct InternQuestionOut {
    pub id: i32,
    pub question: String,
    pub answer: String,
}

impl From<&InternQuestion> for InternQuestionOut {
    fn from(q: &InternQuestion) -> Self {
        Self {
            id: q.id,
            question: q.question.clone(),
            answer: q.answer.clone(),
        }
    }
}

/// Ligne d'une simulation validante ; les notes des fiches sont sous `key`.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct SimulationCriterionOut {
    pub id: i32,
    pub key: String,
    pub label: String,
}

impl From<&InternCriterion> for SimulationCriterionOut {
    fn from(c: &InternCriterion) -> Self {
        Self {
            id: c.id,
            key: c.key.clone(),
            label: c.label.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct InternPersonOut {
    pub id: i32,
    pub name: String,
}

/// Grade proposé dans la page (noms des étapes).
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct FormationGradeOut {
    pub id: i32,
    pub name: String,
    pub level: i32,
}

impl From<&Grade> for FormationGradeOut {
    fn from(g: &Grade) -> Self {
        Self {
            id: g.id,
            name: g.name.clone(),
            level: g.level,
        }
    }
}

/// Progression de 0 à 1 : points obtenus sur les points possibles.
#[derive(Clone, Copy, Debug, Default, Serialize, ToSchema)]
pub struct InternProgressOut {
    pub basics: f64,
    pub tools: f64,
    pub interventions: f64,
    pub injuries: f64,
    /// Période d'essai : tous ses modules.
    pub overall: f64,
    pub mandatory: f64,
    pub optional: f64,
}

impl InternProgressOut {
    pub fn get(&self, key: &str) -> f64 {
        match key {
            "basics" => self.basics,
            "tools" => self.tools,
            "interventions" => self.interventions,
            "injuries" => self.injuries,
            "overall" => self.overall,
            "mandatory" => self.mandatory,
            _ => self.optional,
        }
    }
}

/// Seuils du passage sans forçage (barres en %, notes sur 20). 0 : pas de
/// seuil. `warning_days` : jours avant l'alerte d'une fiche de période d'essai.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, ToSchema)]
pub struct InternThresholdsOut {
    pub basics: i64,
    pub tools: i64,
    pub interventions: i64,
    pub injuries: i64,
    pub overall: i64,
    pub average: f64,
    pub mandatory: i64,
    pub optional: i64,
    pub resident_simulation: f64,
    pub warning_days: i64,
}

impl InternThresholdsOut {
    /// Seuil d'une barre de progression.
    pub fn bar(&self, key: &str) -> i64 {
        match key {
            "basics" => self.basics,
            "tools" => self.tools,
            "interventions" => self.interventions,
            "injuries" => self.injuries,
            "overall" => self.overall,
            "mandatory" => self.mandatory,
            _ => self.optional,
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct InternStatusOut {
    pub label: String,
    /// `done`, `ready`, `normal`, `warning` ou `urgent`.
    pub tone: String,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct InternRecordOut {
    pub employee_id: i32,
    pub name: String,
    /// `trial` ou `training`.
    pub stage: String,
    pub grade_name: Option<String>,
    pub grade_color: Option<String>,
    pub arrival_date: Option<NaiveDate>,
    /// Jours depuis l'arrivée au BCES.
    pub days: Option<i64>,
    pub mentors: Vec<InternPersonOut>,
    /// Niveau par module (identifiant → 1 à 3) ; absent : Non observé.
    #[schema(value_type = Object)]
    pub levels: BTreeMap<i32, i32>,
    /// Questions bien répondues.
    pub answers: Vec<i32>,
    /// Note de 1 à 5 par ligne des simulations, sous la clé de la ligne.
    #[schema(value_type = Object)]
    pub simulation: serde_json::Map<String, serde_json::Value>,
    #[schema(value_type = Object)]
    pub resident_simulation: serde_json::Map<String, serde_json::Value>,
    pub notes: String,
    pub progress: InternProgressOut,
    pub questionnaire_score: Option<f64>,
    pub simulation_score: Option<f64>,
    pub average: Option<f64>,
    pub resident_simulation_score: Option<f64>,
    pub status: Option<InternStatusOut>,
    /// Ce qui manque pour passer sans forcer ; vide : passage possible.
    pub blockers: Vec<String>,
    /// Modules obligatoires pas encore au plus haut (exigés même forcé).
    pub missing_required: Vec<String>,
    pub can_pass_resident: bool,
    #[serde(serialize_with = "time::opt_utc")]
    pub resident_at: Option<DateTime<Utc>>,
    pub can_complete: bool,
    pub next_grade_name: Option<String>,
    #[serde(serialize_with = "time::opt_utc")]
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct InternsPageOut {
    pub modules: Vec<InternModuleOut>,
    pub questions: Vec<InternQuestionOut>,
    pub criteria: Vec<SimulationCriterionOut>,
    pub resident_criteria: Vec<SimulationCriterionOut>,
    /// Employés actifs des grades « Période d'essai ».
    pub interns: Vec<InternRecordOut>,
    /// Employés actifs des grades « En formation ».
    pub residents: Vec<InternRecordOut>,
    /// Formation terminée depuis la fiche.
    pub completed: Vec<InternRecordOut>,
    /// Formateurs : les seuls mentors possibles.
    pub trainers: Vec<InternPersonOut>,
    pub trial_grades: Vec<FormationGradeOut>,
    pub training_grades: Vec<FormationGradeOut>,
    pub thresholds: InternThresholdsOut,
    pub can_manage: bool,
    pub can_force: bool,
}
