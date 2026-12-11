//! Données par défaut injectées au démarrage (statuts d'intervention, modules
//! et questionnaire de la page Formation). Les fichiers JSON reprennent à
//! l'octet près les valeurs de l'ancienne API, emojis compris.

use std::sync::LazyLock;

use serde::{Deserialize, Deserializer};

#[derive(Deserialize)]
pub struct InterventionDefaults {
    pub status_kind: String,
    pub place_kind: String,
    /// (clé, libellé, emoji)
    pub places: Vec<(String, String, String)>,
    /// (clé, libellé, emoji, Primo Inter, type), dans l'ordre de chaque type.
    pub statuses: Vec<(String, String, String, bool, String)>,
}

/// Étape → critères (clé, libellé), dans l'ordre du fichier.
pub type StageCriteria = Vec<(String, Vec<(String, String)>)>;

#[derive(Deserialize)]
pub struct FormationDefaults {
    pub required_categories: Vec<String>,
    /// (type, nom)
    pub intern_modules: Vec<(String, String)>,
    pub resident_modules: Vec<(String, String)>,
    /// (question, réponse)
    pub questions: Vec<(String, String)>,
    /// étape → (clé, libellé), dans l'ordre du fichier (celui de l'ancienne
    /// API : `trial` puis `training`), qui fixe les identifiants créés.
    #[serde(deserialize_with = "ordered_map")]
    pub criteria: StageCriteria,
}

/// Objet JSON lu en liste de paires, sans le trier.
fn ordered_map<'de, D>(deserializer: D) -> Result<StageCriteria, D::Error>
where
    D: Deserializer<'de>,
{
    let map = serde_json::Map::deserialize(deserializer)?;
    map.into_iter()
        .map(|(stage, value)| {
            serde_json::from_value(value)
                .map(|criteria| (stage, criteria))
                .map_err(serde::de::Error::custom)
        })
        .collect()
}

pub static INTERVENTION: LazyLock<InterventionDefaults> = LazyLock::new(|| {
    serde_json::from_str(include_str!("defaults/intervention_statuses.json"))
        .expect("defaults/intervention_statuses.json valide")
});

pub static FORMATION: LazyLock<FormationDefaults> = LazyLock::new(|| {
    serde_json::from_str(include_str!("defaults/formation.json"))
        .expect("defaults/formation.json valide")
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse() {
        assert!(INTERVENTION.statuses.iter().any(|s| s.0 == "primo" && s.3));
        assert_eq!(INTERVENTION.place_kind, "place");
        assert!(!INTERVENTION.places.is_empty());
        assert!(!FORMATION.intern_modules.is_empty());
        let stages: Vec<&str> = FORMATION
            .criteria
            .iter()
            .map(|(stage, _)| stage.as_str())
            .collect();
        assert_eq!(stages, ["trial", "training"], "ordre de l'ancienne API");
    }
}
