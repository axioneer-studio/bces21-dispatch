//! Logs d'activité : chaque action réussie de l'API devient une ou plusieurs
//! phrases (« a modifié le produit Bandage », avec l'avant et l'après).
//!
//! Le middleware `activity_layer` lit les lignes concernées avant l'action,
//! laisse l'action se faire, les relit, puis enregistre les différences.
//! `rules` dit quoi comparer pour chaque route, `entities` comment le lire.

pub mod entities;
pub mod rules;

use std::collections::HashMap;

use serde_json::Value;
use sqlx::PgPool;

use crate::errors::AppResult;
use crate::models::logs::{ActivityLog, NewActivityLog, SlotChange};
use crate::services::access::CurrentUser;
use crate::services::stock::user_name;
use crate::state::AppState;
use entities::Entity;
use rules::{RULES, Rows, Rule, What, kind_label};

/// Valeur affichée : au-delà, le texte est coupé.
const MAX_VALUE_CHARS: usize = 300;
/// Valeur d'un champ dont seul le changement est signalé.
const HIDDEN: &str = "•••";

/// Ligne lue dans la base.
#[derive(Clone, Debug, PartialEq)]
struct Row {
    id: String,
    label: String,
    fields: Value,
}

pub fn rule_for(method: &str, path: &str) -> Option<&'static Rule> {
    RULES.iter().find(|rule| rule.path == path && rule.method == method)
}

/// `/a/{x}/b` et `/a/5/b` → `x = 5`.
pub fn path_params<'a>(template: &'a str, path: &'a str) -> HashMap<&'a str, &'a str> {
    template
        .split('/')
        .zip(path.split('/'))
        .filter_map(|(name, value)| {
            Some((name.strip_prefix('{')?.strip_suffix('}')?, value))
        })
        .collect()
}

fn fill(template: &str, params: &HashMap<&str, &str>) -> String {
    params.iter().fold(template.to_owned(), |text, (name, value)| {
        text.replace(&format!("{{{name}}}"), value)
    })
}

/// Lignes de `ids`, ou toutes.
async fn read(
    db: &PgPool,
    entity: &Entity,
    ids: Option<&[String]>,
) -> sqlx::Result<Vec<Row>> {
    let rows: Vec<(String, String, Value)> =
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT id, label, fields FROM ({}) AS t (id, label, fields) \
             WHERE $1::text[] IS NULL OR id = ANY($1)",
            entity.select
        )))
        .bind(ids)
        .fetch_all(db)
        .await?;
    Ok(rows
        .into_iter()
        .map(|(id, label, fields)| Row {
            id,
            label,
            fields,
        })
        .collect())
}

/// Texte affiché d'une valeur ; `None` = vide.
fn shown(value: &Value) -> Option<String> {
    let text = match value {
        Value::Null => return None,
        Value::Bool(true) => "Oui".into(),
        Value::Bool(false) => "Non".into(),
        Value::String(text) => text.trim().to_owned(),
        Value::Array(values) => {
            values.iter().filter_map(shown).collect::<Vec<_>>().join(" ")
        }
        other => other.to_string(),
    };
    if text.is_empty() {
        return None;
    }
    if text.chars().count() > MAX_VALUE_CHARS {
        return Some(text.chars().take(MAX_VALUE_CHARS).collect::<String>() + "…");
    }
    Some(text)
}

fn changes(before: Option<&Value>, after: &Value) -> Vec<SlotChange> {
    let Value::Object(after) = after else {
        return Vec::new();
    };
    after
        .iter()
        .filter_map(|(field, value)| {
            let old = before.and_then(|b| b.get(field)).unwrap_or(&Value::Null);
            if old == value {
                return None;
            }
            if let Some(field) = field.strip_prefix('~') {
                // À l'ajout, rien à signaler.
                return before.map(|_| SlotChange {
                    field: field.into(),
                    from: Some(HIDDEN.into()),
                    to: Some(HIDDEN.into()),
                });
            }
            let (from, to) = (shown(old), shown(value));
            // Vide avant et après (`null` et ""), ou « Non » à l'ajout : sans intérêt.
            let dull = from == to || (before.is_none() && *value == Value::Bool(false));
            (!dull).then(|| SlotChange {
                field: field.clone(),
                from,
                to,
            })
        })
        .collect()
}

/// Différences entre deux lectures, dans l'ordre : modifiées ou ajoutées, puis supprimées.
fn compare(
    rule: &Rule,
    entity: &Entity,
    by: &str,
    before: &[Row],
    after: &[Row],
) -> Vec<NewActivityLog> {
    let log = |row: &Row, action: &'static str, verb: &str, changes| NewActivityLog {
        logged_by: by.to_owned(),
        kind: rule.kind,
        action,
        verb: verb.to_owned(),
        item_id: Some(row.id.clone()),
        label: shown(&Value::String(row.label.clone())).unwrap_or_default(),
        changes,
    };
    let old: HashMap<&str, &Row> = before.iter().map(|r| (r.id.as_str(), r)).collect();
    let mut logs = Vec::new();
    for row in after {
        match old.get(row.id.as_str()) {
            None => {
                let details = if entity.detailed {
                    changes(None, &row.fields)
                } else {
                    Vec::new()
                };
                logs.push(log(row, "created", entity.verbs[0], details));
            }
            Some(previous) => {
                let changes = changes(Some(&previous.fields), &row.fields);
                if !changes.is_empty() {
                    logs.push(log(row, "updated", entity.verbs[1], changes));
                }
            }
        }
    }
    let kept: Vec<&str> = after.iter().map(|r| r.id.as_str()).collect();
    for row in before.iter().filter(|r| !kept.contains(&r.id.as_str())) {
        logs.push(log(row, "deleted", entity.verbs[2], Vec::new()));
    }
    logs
}

/// Action en cours : ce qui a été lu avant.
pub struct Pending {
    rule: &'static Rule,
    /// Une lecture par `Rows` de la règle, ou le nom de la ligne d'un `EventOn`.
    before: Vec<Vec<Row>>,
    ids: Vec<Option<Vec<String>>>,
    label: String,
}

impl Pending {
    /// Lit l'état d'avant l'action.
    pub async fn start(
        db: &PgPool,
        rule: &'static Rule,
        params: &HashMap<&str, &str>,
    ) -> sqlx::Result<Self> {
        let mut pending = Self {
            rule,
            before: Vec::new(),
            ids: Vec::new(),
            label: String::new(),
        };
        match &rule.what {
            What::Event(_, label) => {
                let label = fill(label, params);
                pending.label = kind_label(&label).map(str::to_owned).unwrap_or(label);
            }
            What::EventOn(_, entity, id) => {
                let rows = read(db, entity, Some(&[fill(id, params)])).await?;
                pending.label =
                    rows.into_iter().next().map(|r| r.label).unwrap_or_default();
            }
            What::Rows(list) => {
                for rows in *list {
                    let (before, ids) = match rows {
                        Rows::One(entity, id) => {
                            let ids = vec![fill(id, params)];
                            (read(db, entity, Some(&ids)).await?, Some(ids))
                        }
                        Rows::All(entity) => (read(db, entity, None).await?, None),
                        Rows::New(_) => (Vec::new(), None),
                    };
                    pending.before.push(before);
                    pending.ids.push(ids);
                }
            }
        }
        Ok(pending)
    }

    /// L'`id` de la réponse est-il nécessaire ?
    pub fn needs_body(&self) -> bool {
        matches!(&self.rule.what, What::Rows(list)
            if list.iter().any(|rows| matches!(rows, Rows::New(_))))
    }

    /// Relit après l'action et enregistre ce qui a changé. `body` : la réponse.
    pub async fn finish(
        self,
        state: &AppState,
        user: &CurrentUser,
        body: Option<&Value>,
    ) -> AppResult<()> {
        let by = user_name(state, user).await?;
        let rule = self.rule;
        let logs = match &rule.what {
            What::Event(verb, _) | What::EventOn(verb, ..) => vec![NewActivityLog {
                logged_by: by,
                kind: rule.kind,
                action: "event",
                verb: (*verb).into(),
                item_id: None,
                label: self.label,
                changes: Vec::new(),
            }],
            What::Rows(list) => {
                let mut logs = Vec::new();
                for ((rows, before), ids) in list.iter().zip(&self.before).zip(self.ids) {
                    let (entity, ids) = match rows {
                        Rows::New(entity) => (entity, Some(body_ids(body))),
                        Rows::One(entity, _) | Rows::All(entity) => (entity, ids),
                    };
                    let after = read(&state.db, entity, ids.as_deref()).await?;
                    logs.extend(compare(rule, entity, &by, before, &after));
                }
                logs
            }
        };
        ActivityLog::record(&state.db, &logs).await?;
        Ok(())
    }
}

/// `{"id": 5}` ou `[{"id": 5}, …]`.
fn body_ids(body: Option<&Value>) -> Vec<String> {
    let id =
        |value: &Value| value.get("id").and_then(Value::as_i64).map(|id| id.to_string());
    match body {
        Some(Value::Array(values)) => values.iter().filter_map(id).collect(),
        Some(value) => id(value).into_iter().collect(),
        None => Vec::new(),
    }
}

/// Toutes les requêtes de lecture, pour le test qui les essaie sur une vraie base.
pub async fn check_queries(db: &PgPool) -> sqlx::Result<()> {
    for rule in RULES {
        Pending::start(db, rule, &HashMap::new()).await?;
        if let What::Rows(list) = &rule.what {
            for rows in *list {
                let (Rows::New(entity) | Rows::One(entity, _) | Rows::All(entity)) = rows;
                read(db, entity, None).await?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_write_is_logged_or_excused() {
        let (_, api) = crate::routes::router().split_for_parts();
        let api = serde_json::to_value(&api).expect("openapi");
        let mut missing = Vec::new();
        for (path, item) in api["paths"].as_object().expect("routes") {
            for method in ["post", "put", "patch", "delete"] {
                let excused = rules::NOT_LOGGED.iter().any(|(p, _)| p == path);
                if item.get(method).is_some()
                    && !excused
                    && rule_for(&method.to_uppercase(), path).is_none()
                {
                    missing.push(format!("{method} {path}"));
                }
            }
        }
        assert!(missing.is_empty(), "écritures hors des Logs : {missing:#?}");
        for rule in RULES {
            assert!(
                api["paths"][rule.path].get(rule.method.to_lowercase()).is_some(),
                "route inconnue : {} {}",
                rule.method,
                rule.path
            );
            assert!(kind_label(rule.kind).is_some(), "type inconnu : {}", rule.kind);
        }
    }

    #[test]
    fn params_come_from_the_path() {
        let params = path_params("/api/t/{a}/e/{b}", "/api/t/3/e/7");
        assert_eq!(fill("{a}/{b}", &params), "3/7");
    }

    #[test]
    fn changes_are_readable_and_hide_private_values() {
        let before =
            json!({"Actif": false, "~Téléphone": "1", "Note": null, "Prix": 2.5});
        let after = json!({"Actif": true, "~Téléphone": "2", "Note": "", "Prix": 2.5});
        let change = |field: &str, from: &str, to: &str| SlotChange {
            field: field.into(),
            from: Some(from.into()),
            to: Some(to.into()),
        };
        assert_eq!(
            changes(Some(&before), &after),
            vec![change("Actif", "Non", "Oui"), change("Téléphone", HIDDEN, HIDDEN)]
        );
        assert_eq!(changes(None, &before).len(), 1, "le prix seulement");
        let long = shown(&json!("é".repeat(400))).unwrap();
        assert_eq!(long.chars().count(), MAX_VALUE_CHARS + 1);
    }
}
