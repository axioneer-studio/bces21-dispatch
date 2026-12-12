//! Rapport d'autopsie d'un défunt de la morgue : brouillon du formulaire
//! (`data`, JSON), capture de la carte (objet privé du S3) et dernier PDF
//! généré dans les Documents.

use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use sqlx::{FromRow, PgExecutor};
use utoipa::ToSchema;

use crate::utils::checks::{Checks, Input};

/// Textes courts (noms, rôles, examen externe, prélèvement sanguin).
pub const SHORT_TEXT: usize = 120;
/// Textes longs (récits, contrôles, descriptions des blessures).
pub const LONG_TEXT: usize = 4000;
pub const MAX_CID: usize = 32;
pub const MAX_BEACON: usize = 32;
pub const MAX_STAFF: usize = 10;
pub const MAX_WOUNDS: usize = 30;
/// Points d'une même blessure (plaie traversante, lésions multiples…).
pub const MAX_WOUND_POINTS: usize = 10;

pub const BODIES: [&str; 2] = ["male", "female"];
pub const MANNERS: [&str; 3] = ["", "accidental", "criminal"];
pub const MEDICAL_ERRORS: [&str; 3] = ["", "excluded", "revealed"];

/// Texte par défaut des actes post-autopsie.
pub const DEFAULT_POST_AUTOPSY: &str =
    "sutures (trachée, poumons, cœur et crâne + musculaires et cutanées)";

/// Membre du personnel intervenant.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct AutopsyStaffMember {
    pub name: String,
    pub role: String,
}

/// Point du schéma : `x`, `y` dans l'image entière (0 à 1, origine en haut à
/// gauche).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct AutopsyPoint {
    pub x: f64,
    pub y: f64,
}

/// Blessure placée sur le schéma, en un ou plusieurs points (10 au plus) qui
/// portent tous son numéro : sa position dans la liste + 1.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(from = "WoundInput")]
pub struct AutopsyWound {
    pub points: Vec<AutopsyPoint>,
    pub description: String,
}

/// Forme lue : `points`, ou l'ancien point unique `x`, `y` des rapports
/// enregistrés avant les blessures en plusieurs points.
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct WoundInput {
    points: Vec<AutopsyPoint>,
    x: Option<f64>,
    y: Option<f64>,
    description: String,
}

impl Default for WoundInput {
    fn default() -> Self {
        Self {
            points: Vec::new(),
            x: None,
            y: None,
            description: String::new(),
        }
    }
}

impl From<WoundInput> for AutopsyWound {
    fn from(input: WoundInput) -> Self {
        let mut points = input.points;
        if input.x.is_some() || input.y.is_some() {
            points.insert(
                0,
                AutopsyPoint {
                    x: input.x.unwrap_or_default(),
                    y: input.y.unwrap_or_default(),
                },
            );
        }
        Self {
            points,
            description: input.description,
        }
    }
}

/// Examen externe.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct AutopsyExternal {
    pub eyes: String,
    pub nose_ears: String,
    pub neck_mobility: String,
    pub struggle_marks: String,
    pub under_nails: String,
    pub skin: String,
}

/// Prélèvement sanguin.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct AutopsyBlood {
    pub group: String,
    pub toxicology: String,
    pub medication: String,
    pub alcohol: String,
}

/// Contrôles des systèmes (incisions).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct AutopsySystems {
    pub brain: String,
    pub respiratory: String,
    pub cardiovascular: String,
    pub digestive: String,
}

/// Contenu du formulaire. Dates `YYYY-MM-DD`, dates-heures `YYYY-MM-DDTHH:MM`
/// (heure saisie telle quelle, sans fuseau) ; chaîne vide : non renseigné.
/// Champs absents : valeur par défaut ; champs inconnus : refusés.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct AutopsyReportData {
    /// Date d'édition du rapport.
    pub report_date: String,
    /// Émetteur : médecin qui pratique l'autopsie.
    pub examiner_name: String,
    pub patient_name: String,
    pub patient_cid: String,
    /// Date et heure de l'autopsie.
    pub autopsy_at: String,
    /// Personnel intervenant (10 au plus).
    pub staff: Vec<AutopsyStaffMember>,
    /// Numéro de balise.
    pub beacon: String,
    pub beacon_at: String,
    pub intervention_report: String,
    /// Schéma utilisé : `male` ou `female`.
    pub body: String,
    /// Blessures placées sur le schéma (30 au plus).
    pub wounds: Vec<AutopsyWound>,
    pub external: AutopsyExternal,
    pub blood: AutopsyBlood,
    pub systems: AutopsySystems,
    pub post_autopsy: String,
    pub death_cause: String,
    /// `""`, `accidental` ou `criminal`.
    pub manner: String,
    /// `""`, `excluded` ou `revealed`.
    pub medical_error: String,
    pub events_history: String,
    /// Date et heure du décès déclaré.
    pub death_at: String,
    /// Nom écrit à la main (police Kristi) au bas du rapport.
    pub signature: String,
}

impl Default for AutopsyReportData {
    fn default() -> Self {
        Self {
            report_date: String::new(),
            examiner_name: String::new(),
            patient_name: String::new(),
            patient_cid: String::new(),
            autopsy_at: String::new(),
            staff: Vec::new(),
            beacon: String::new(),
            beacon_at: String::new(),
            intervention_report: String::new(),
            body: "male".to_owned(),
            wounds: Vec::new(),
            external: AutopsyExternal::default(),
            blood: AutopsyBlood::default(),
            systems: AutopsySystems::default(),
            post_autopsy: String::new(),
            death_cause: String::new(),
            manner: String::new(),
            medical_error: String::new(),
            events_history: String::new(),
            death_at: String::new(),
            signature: String::new(),
        }
    }
}

/// Date `YYYY-MM-DD` (vide accepté).
pub fn parse_date(text: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()
}

/// Date et heure `YYYY-MM-DDTHH:MM` (secondes tolérées).
pub fn parse_datetime(text: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M")
        .or_else(|_| NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S"))
        .ok()
}

fn trim(value: &mut String) {
    let trimmed = value.trim();
    if trimmed.len() != value.len() {
        *value = trimmed.to_owned();
    }
}

/// Texte nettoyé (espaces autour) puis limité à `max` caractères.
fn text(checks: &mut Checks, path: &[&str], value: &mut String, max: usize) {
    trim(value);
    checks.max_len(path, value, max);
}

fn date(checks: &mut Checks, field: &str, value: &mut String) {
    trim(value);
    if !value.is_empty() && parse_date(value).is_none() {
        checks.error(&["data", field], "Date invalide (AAAA-MM-JJ).", &*value);
    }
}

fn datetime(checks: &mut Checks, field: &str, value: &mut String) {
    trim(value);
    if !value.is_empty() && parse_datetime(value).is_none() {
        checks.error(
            &["data", field],
            "Date et heure invalides (AAAA-MM-JJTHH:MM).",
            &*value,
        );
    }
}

impl AutopsyReportData {
    /// Normalise et vérifie le contenu ; chemins d'erreur sous `data`.
    pub fn check(&mut self, checks: &mut Checks) {
        date(checks, "report_date", &mut self.report_date);
        datetime(checks, "autopsy_at", &mut self.autopsy_at);
        datetime(checks, "beacon_at", &mut self.beacon_at);
        datetime(checks, "death_at", &mut self.death_at);

        for (field, value, max) in [
            ("examiner_name", &mut self.examiner_name, SHORT_TEXT),
            ("patient_name", &mut self.patient_name, SHORT_TEXT),
            ("patient_cid", &mut self.patient_cid, MAX_CID),
            ("beacon", &mut self.beacon, MAX_BEACON),
            ("signature", &mut self.signature, SHORT_TEXT),
            (
                "intervention_report",
                &mut self.intervention_report,
                LONG_TEXT,
            ),
            ("post_autopsy", &mut self.post_autopsy, LONG_TEXT),
            ("death_cause", &mut self.death_cause, LONG_TEXT),
            ("events_history", &mut self.events_history, LONG_TEXT),
        ] {
            text(checks, &["data", field], value, max);
        }

        let external = &mut self.external;
        for (field, value) in [
            ("eyes", &mut external.eyes),
            ("nose_ears", &mut external.nose_ears),
            ("neck_mobility", &mut external.neck_mobility),
            ("struggle_marks", &mut external.struggle_marks),
            ("under_nails", &mut external.under_nails),
            ("skin", &mut external.skin),
        ] {
            text(checks, &["data", "external", field], value, SHORT_TEXT);
        }
        let blood = &mut self.blood;
        for (field, value) in [
            ("group", &mut blood.group),
            ("toxicology", &mut blood.toxicology),
            ("medication", &mut blood.medication),
            ("alcohol", &mut blood.alcohol),
        ] {
            text(checks, &["data", "blood", field], value, SHORT_TEXT);
        }
        let systems = &mut self.systems;
        for (field, value) in [
            ("brain", &mut systems.brain),
            ("respiratory", &mut systems.respiratory),
            ("cardiovascular", &mut systems.cardiovascular),
            ("digestive", &mut systems.digestive),
        ] {
            text(checks, &["data", "systems", field], value, LONG_TEXT);
        }

        trim(&mut self.body);
        checks.one_of(&["data", "body"], &self.body, &BODIES);
        trim(&mut self.manner);
        checks.one_of(&["data", "manner"], &self.manner, &MANNERS);
        trim(&mut self.medical_error);
        checks.one_of(
            &["data", "medical_error"],
            &self.medical_error,
            &MEDICAL_ERRORS,
        );

        if checks.max_items(&["data", "staff"], &self.staff, MAX_STAFF) {
            for (index, member) in self.staff.iter_mut().enumerate() {
                let index = index.to_string();
                text(
                    checks,
                    &["data", "staff", &index, "name"],
                    &mut member.name,
                    SHORT_TEXT,
                );
                text(
                    checks,
                    &["data", "staff", &index, "role"],
                    &mut member.role,
                    SHORT_TEXT,
                );
            }
            // Lignes laissées vides dans le formulaire : ignorées.
            self.staff
                .retain(|member| !member.name.is_empty() || !member.role.is_empty());
        }

        if checks.max_items(&["data", "wounds"], &self.wounds, MAX_WOUNDS) {
            for (index, wound) in self.wounds.iter_mut().enumerate() {
                let index = index.to_string();
                let points_path = ["data", "wounds", index.as_str(), "points"];
                if wound.points.is_empty() {
                    checks.error(
                        &points_path,
                        "Placez au moins un point sur le schéma.",
                        &wound.points,
                    );
                } else if checks.max_items(&points_path, &wound.points, MAX_WOUND_POINTS) {
                    for (point_index, point) in wound.points.iter().enumerate() {
                        let point_index = point_index.to_string();
                        for (field, value) in [("x", point.x), ("y", point.y)] {
                            let path = [
                                "data",
                                "wounds",
                                index.as_str(),
                                "points",
                                point_index.as_str(),
                                field,
                            ];
                            if value.is_finite() {
                                checks.range(&path, value, 0.0, 1.0);
                            } else {
                                checks.error(&path, "Position invalide.", value.to_string());
                            }
                        }
                    }
                }
                text(
                    checks,
                    &["data", "wounds", &index, "description"],
                    &mut wound.description,
                    LONG_TEXT,
                );
            }
        }
    }
}

/// Corps des routes d'enregistrement, d'aperçu et de génération.
#[derive(Clone, Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AutopsyReportRequest {
    #[serde(default)]
    pub data: AutopsyReportData,
}

impl Input for AutopsyReportRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        self.data.check(checks);
    }
}

/// Ligne de `autopsy_reports`.
#[derive(Clone, Debug, FromRow)]
pub struct AutopsyReport {
    pub id: i32,
    pub morgue_entry_id: i32,
    pub data: Json<serde_json::Value>,
    pub map_object_key: Option<String>,
    pub map_content_type: Option<String>,
    pub document_id: Option<i32>,
    pub generated_at: Option<DateTime<Utc>>,
    pub generated_by_user_id: Option<i32>,
    pub updated_by_user_id: Option<i32>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

const COLUMNS: &str = "id, morgue_entry_id, data, map_object_key, map_content_type, document_id, generated_at, \
    generated_by_user_id, updated_by_user_id, created_at, updated_at";

impl AutopsyReport {
    /// Contenu enregistré. Il a été validé à l'écriture ; s'il n'est plus
    /// lisible (champ renommé sans migration…), on le relit champ par champ
    /// en ignorant ce qui ne correspond plus.
    pub fn report_data(&self) -> AutopsyReportData {
        match serde_json::from_value(self.data.0.clone()) {
            Ok(data) => data,
            Err(error) => {
                tracing::warn!(report = self.id, %error, "rapport d'autopsie relu partiellement");
                lenient(&self.data.0)
            }
        }
    }

    pub async fn find_by_entry(
        db: impl PgExecutor<'_>,
        entry_id: i32,
    ) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM autopsy_reports WHERE morgue_entry_id = $1"
        )))
        .bind(entry_id)
        .fetch_optional(db)
        .await
    }

    /// Enregistre le brouillon (crée la ligne au besoin).
    pub async fn upsert_data(
        db: impl PgExecutor<'_>,
        entry_id: i32,
        data: &AutopsyReportData,
        user_id: i32,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "INSERT INTO autopsy_reports (morgue_entry_id, data, updated_by_user_id, created_at, updated_at) \
             VALUES ($1, $2, $3, now(), now()) \
             ON CONFLICT (morgue_entry_id) DO UPDATE SET data = EXCLUDED.data, \
             updated_by_user_id = EXCLUDED.updated_by_user_id, updated_at = now() RETURNING {COLUMNS}"
        )))
        .bind(entry_id)
        .bind(Json(data))
        .bind(user_id)
        .fetch_one(db)
        .await
    }

    /// Remplace (ou retire, `None`) la capture de la carte. La ligne doit
    /// exister (voir `upsert_data`).
    pub async fn set_map(
        db: impl PgExecutor<'_>,
        id: i32,
        map: Option<(&str, &str)>,
        user_id: i32,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE autopsy_reports SET map_object_key = $2, map_content_type = $3, updated_by_user_id = $4, \
             updated_at = now() WHERE id = $1 RETURNING {COLUMNS}"
        )))
        .bind(id)
        .bind(map.map(|(key, _)| key))
        .bind(map.map(|(_, kind)| kind))
        .bind(user_id)
        .fetch_one(db)
        .await
    }

    /// Mémorise le PDF généré.
    pub async fn set_document(
        db: impl PgExecutor<'_>,
        id: i32,
        document_id: i32,
        user_id: i32,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE autopsy_reports SET document_id = $2, generated_at = now(), generated_by_user_id = $3 \
             WHERE id = $1 RETURNING {COLUMNS}"
        )))
        .bind(id)
        .bind(document_id)
        .bind(user_id)
        .fetch_one(db)
        .await
    }
}

/// Relecture tolérante : chaque champ connu et lisible est gardé, le reste
/// prend sa valeur par défaut.
fn lenient(raw: &serde_json::Value) -> AutopsyReportData {
    use serde_json::{Map, Value};

    fn pick<T: Serialize + for<'de> Deserialize<'de> + Default>(raw: &Value) -> T {
        let Some(given) = raw.as_object() else {
            return T::default();
        };
        let base = serde_json::to_value(T::default()).unwrap_or(Value::Null);
        let Some(fields) = base.as_object() else {
            return T::default();
        };
        let mut kept = Map::new();
        for (key, default) in fields {
            if let Some(value) = given.get(key) {
                let mut probe = fields.clone();
                probe.insert(key.clone(), value.clone());
                if serde_json::from_value::<T>(Value::Object(probe)).is_ok() {
                    kept.insert(key.clone(), value.clone());
                    continue;
                }
            }
            kept.insert(key.clone(), default.clone());
        }
        serde_json::from_value(Value::Object(kept)).unwrap_or_default()
    }

    pick::<AutopsyReportData>(raw)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::extractors::parse_value;

    fn parse(raw: serde_json::Value) -> Result<AutopsyReportRequest, crate::errors::AppError> {
        parse_value(raw)
    }

    #[test]
    fn empty_body_gives_defaults() {
        let request = parse(json!({})).unwrap();
        assert_eq!(request.data, AutopsyReportData::default());
        assert_eq!(request.data.body, "male");
        let partial = parse(json!({"data": {"patient_name": "  Wilson Aaron "}})).unwrap();
        assert_eq!(partial.data.patient_name, "Wilson Aaron");
        assert_eq!(partial.data.external, AutopsyExternal::default());
    }

    #[test]
    fn unknown_fields_are_refused() {
        assert!(parse(json!({"data": {"nope": 1}})).is_err());
        assert!(parse(json!({"data": {"external": {"nope": ""}}})).is_err());
        assert!(parse(json!({"other": {}})).is_err());
    }

    #[test]
    fn limits_and_enums_are_checked() {
        let long = "a".repeat(LONG_TEXT + 1);
        let short = "a".repeat(SHORT_TEXT + 1);
        let wounds: Vec<_> = (0..=MAX_WOUNDS)
            .map(|_| json!({"points": [{"x": 0.5, "y": 0.5}]}))
            .collect();
        let points: Vec<_> = (0..=MAX_WOUND_POINTS)
            .map(|_| json!({"x": 0.5, "y": 0.5}))
            .collect();
        for data in [
            json!({"patient_name": short}),
            json!({"patient_cid": "1".repeat(MAX_CID + 1)}),
            json!({"beacon": "1".repeat(MAX_BEACON + 1)}),
            json!({"death_cause": long}),
            json!({"systems": {"brain": long}}),
            json!({"blood": {"group": short}}),
            json!({"staff": [{"name": short}]}),
            json!({"staff": (0..=MAX_STAFF).map(|_| json!({"name": "a"})).collect::<Vec<_>>()}),
            json!({"wounds": wounds}),
            json!({"wounds": [{"points": [{"x": 1.2, "y": 0.5}]}]}),
            json!({"wounds": [{"points": [{"x": 0.2, "y": 0.1}, {"x": 0.2, "y": -0.1}]}]}),
            json!({"wounds": [{"points": [{"x": 0.2, "y": 0.1}], "description": long}]}),
            json!({"wounds": [{"points": [], "description": "Plaie"}]}),
            json!({"wounds": [{"points": points}]}),
            json!({"wounds": [{"points": [{"x": 0.2, "y": 0.1, "z": 0}]}]}),
            json!({"body": "other"}),
            json!({"manner": "suicide"}),
            json!({"medical_error": "maybe"}),
            json!({"report_date": "30/08/2026"}),
            json!({"autopsy_at": "2026-08-30"}),
            json!({"death_at": "2026-02-30T10:00"}),
        ] {
            assert!(parse(json!({ "data": data })).is_err(), "{data} accepté");
        }
        let ok = parse(json!({"data": {
            "report_date": "2026-08-30",
            "autopsy_at": "2026-08-30T15:00",
            "body": "female",
            "manner": "criminal",
            "medical_error": "excluded",
            "staff": [{"name": "Dr. Snow", "role": "Autopsie"}, {"name": " ", "role": ""}],
            "wounds": [{"points": [{"x": 0, "y": 1}, {"x": 0.7, "y": 0.4}], "description": "Plaie"}],
        }}))
        .unwrap();
        assert_eq!(ok.data.staff.len(), 1, "ligne vide retirée");
        assert_eq!(ok.data.wounds[0].points[0].y, 1.0);
        assert_eq!(ok.data.wounds[0].points.len(), 2);
    }

    #[test]
    fn legacy_single_point_wounds_are_read_as_points() {
        let request = parse(json!({"data": {
            "wounds": [{"x": 0.25, "y": 0.3, "description": "Ancienne"}],
        }}))
        .unwrap();
        assert_eq!(
            request.data.wounds[0].points,
            vec![AutopsyPoint { x: 0.25, y: 0.3 }]
        );
        let saved = serde_json::to_value(&request.data.wounds[0]).unwrap();
        assert_eq!(
            saved,
            json!({"points": [{"x": 0.25, "y": 0.3}], "description": "Ancienne"})
        );
    }

    #[test]
    fn unreadable_saved_data_is_read_field_by_field() {
        let raw =
            json!({"patient_name": "Wilson", "body": 3, "removed": true, "blood": {"group": "O+"}});
        let data = lenient(&raw);
        assert_eq!(data.patient_name, "Wilson");
        assert_eq!(data.body, "male");
        assert_eq!(data.blood.group, "O+");
    }
}
