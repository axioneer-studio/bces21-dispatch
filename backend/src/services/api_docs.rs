//! Documentation partageable des clés API : les adresses de
//! `access::api_keys::SCOPES`, décrites à partir de l'OpenAPI des routes. Elle
//! ne contient que des exemples inventés, jamais une donnée du site.

use std::sync::LazyLock;

use serde_json::{Map, Value, json};

use crate::services::access::api_keys::{Read, SCOPES, keep_fields, with_always};
use crate::views::api_keys::{
    ApiDocsOut, ApiDocsParamOut, ApiDocsPartOut, ApiDocsReadOut, ApiDocsScopeOut,
};

pub static DOCS: LazyLock<ApiDocsOut> = LazyLock::new(|| {
    let (_, api) = crate::routes::router().split_for_parts();
    let api = serde_json::to_value(&api).unwrap_or_default();
    let scopes = SCOPES.iter().map(|scope| ApiDocsScopeOut {
        key: scope.key.into(),
        label: scope.label.into(),
        help: scope.help.into(),
        parts: scope
            .parts
            .iter()
            .map(|part| ApiDocsPartOut {
                label: part.label.into(),
                help: part.help.into(),
                reads: part.reads.iter().map(|read| describe(&api, read)).collect(),
            })
            .collect(),
    });
    ApiDocsOut {
        scopes: scopes.collect(),
    }
});

fn describe(api: &Value, read: &Read) -> ApiDocsReadOut {
    let get = &api["paths"][read.route]["get"];
    let params = get["parameters"].as_array().map(Vec::as_slice).unwrap_or_default();
    let content = get["responses"]["200"]["content"].as_object();
    let example = content.and_then(|c| c.get("application/json")).map(|json| {
        let mut example = sample(api, &json["schema"], &mut Vec::new());
        if !read.fields.is_empty() {
            for (path, kind) in read.fields.iter().filter_map(|f| f.split_once('=')) {
                set_kind(&mut example, path, kind);
            }
            keep_fields(&mut example, &with_always(read.route, read.fields));
        }
        example
    });
    ApiDocsReadOut {
        route: read.route.into(),
        params: params
            .iter()
            .map(|param| ApiDocsParamOut {
                name: text(&param["name"]),
                in_path: param["in"] == "path",
                kind: kind(&param["schema"]).into(),
                description: text(&param["description"]),
            })
            .collect(),
        example,
    }
}

/// Donne à la ligne d'exemple le type que la partie garde.
fn set_kind(example: &mut Value, path: &str, kind: &str) {
    match example {
        Value::Array(rows) => rows.iter_mut().for_each(|row| set_kind(row, path, kind)),
        Value::Object(object) => {
            if let Some((key, rest)) = path.split_once('.') {
                if let Some(value) = object.get_mut(key) {
                    set_kind(value, rest, kind);
                }
            } else {
                let value =
                    kind.parse::<bool>().map_or_else(|_| json!(kind), Value::Bool);
                object.insert(path.into(), value);
            }
        }
        _ => {}
    }
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

/// Type d'un schéma, sans `null`.
fn type_of(schema: &Value) -> &str {
    match &schema["type"] {
        Value::Array(types) => {
            types.iter().filter_map(Value::as_str).find(|t| *t != "null").unwrap_or("")
        }
        other => other.as_str().unwrap_or(""),
    }
}

fn kind(schema: &Value) -> &'static str {
    match type_of(schema) {
        "integer" | "number" => "nombre",
        "boolean" => "true ou false",
        "array" => "liste",
        _ => "texte",
    }
}

/// Exemple inventé qui a la forme du schéma. `open` : objets en cours, pour
/// s'arrêter si un objet se contient lui-même.
fn sample<'a>(api: &'a Value, schema: &'a Value, open: &mut Vec<&'a str>) -> Value {
    if let Some(name) = schema["$ref"].as_str().and_then(|r| r.rsplit('/').next()) {
        if open.contains(&name) {
            return Value::Null;
        }
        open.push(name);
        let value = sample(api, &api["components"]["schemas"][name], open);
        open.pop();
        return value;
    }
    if let Some(first) = schema["enum"].as_array().and_then(|values| values.first()) {
        return first.clone();
    }
    if let Some(all) = schema["allOf"].as_array() {
        let mut merged = Map::new();
        for part in all {
            if let Value::Object(fields) = sample(api, part, open) {
                merged.extend(fields);
            }
        }
        return Value::Object(merged);
    }
    if let Some(one) = schema["oneOf"].as_array().or(schema["anyOf"].as_array()) {
        let chosen = one.iter().find(|s| s["type"] != "null");
        return chosen.map_or(Value::Null, |s| sample(api, s, open));
    }
    match type_of(schema) {
        "string" => match schema["format"].as_str() {
            Some("date-time") => json!("2026-01-31T20:00:00Z"),
            Some("date") => json!("2026-01-31"),
            _ => json!("texte"),
        },
        "integer" => json!(1),
        "number" => json!(1.5),
        "boolean" => json!(true),
        "array" => json!([sample(api, &schema["items"], open)]),
        "object" => {
            let mut fields = Map::new();
            for (name, field) in schema["properties"].as_object().into_iter().flatten() {
                fields.insert(name.clone(), sample(api, field, open));
            }
            Value::Object(fields)
        }
        _ => Value::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_address_is_described() {
        let reads = || {
            DOCS.scopes.iter().flat_map(|s| &s.parts).flat_map(|p| {
                assert!(!p.reads.is_empty(), "{} : aucune adresse", p.label);
                &p.reads
            })
        };
        // Sans exemple : images, fichiers et ZIP seulement.
        let files: Vec<&str> =
            reads().filter(|r| r.example.is_none()).map(|r| r.route.as_str()).collect();
        assert_eq!(
            files,
            [
                "/api/dispatch/links/{link_id}/logo",
                "/api/users/{user_id}/avatar",
                "/api/hospital/morgue/{entry_id}/autopsy-report/map",
                "/api/documents/files/{document_id}/download",
                "/api/documents/archive",
            ]
        );
        for read in reads() {
            let in_path = read.params.iter().filter(|p| p.in_path).count();
            assert_eq!(in_path, read.route.matches('{').count(), "{}", read.route);
            let empty = [json!(null), json!([]), json!({})];
            let shown = read.example.as_ref().is_none_or(|e| !empty.contains(e));
            assert!(shown, "{}", read.route);
        }
        // Une réponse partagée ne montre que la part de la sous-catégorie.
        let orders = DOCS
            .scopes
            .iter()
            .flat_map(|s| &s.parts)
            .find(|p| p.label == "Commandes")
            .and_then(|p| p.reads[0].example.as_ref())
            .and_then(Value::as_object)
            .expect("exemple");
        assert_eq!(orders.keys().collect::<Vec<_>>(), ["orders"]);
        assert!(orders["orders"][0]["id"].is_number());
    }
}
