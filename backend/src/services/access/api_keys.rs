//! Clés API : lecture seule, limitée aux parties du site cochées.
//!
//! Une clé s'envoie dans `Authorization: Bearer bces_…`. Elle agit comme un
//! super-admin fictif, mais seulement sur les routes `GET` de ses accès, et une
//! réponse partagée entre plusieurs parties est réduite aux siennes
//! (`middleware::api_key`). Chaque route de lecture est dans [`SCOPES`] ou dans
//! `NOT_FOR_KEYS` (testé).

use axum::http::{HeaderMap, Method, header};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sqlx::PgPool;

use super::CurrentUser;
use crate::errors::{AppError, AppResult};
use crate::models::api_key::ApiKey;
use crate::models::user::User;
use crate::services::session::token_digest;

pub const TOKEN_PREFIX: &str = "bces_";
/// Toutes les parties, y compris celles ajoutées plus tard.
pub const ALL: &str = "*";
/// Caractères gardés en clair pour reconnaître une clé.
const SHOWN_CHARS: usize = 10;

/// Lecture ouverte par une partie. `fields` : champs gardés dans une réponse
/// partagée entre plusieurs parties ; vide : toute la réponse.
pub struct Read {
    pub route: &'static str,
    pub fields: &'static [&'static str],
}

const fn read(route: &'static str, fields: &'static [&'static str]) -> Read {
    Read {
        route,
        fields,
    }
}

/// Sous-catégorie à cocher ; sa clé complète est `catégorie.partie`.
pub struct Part {
    pub key: &'static str,
    pub label: &'static str,
    pub reads: &'static [Read],
}

pub struct Scope {
    pub key: &'static str,
    pub label: &'static str,
    pub parts: &'static [Part],
}

macro_rules! scopes {
    ($($key:literal $label:literal { $($part:literal $name:literal => [$($read:expr),* $(,)?];)* })*) => {
        pub static SCOPES: &[Scope] = &[$(Scope {
            key: $key,
            label: $label,
            parts: &[$(Part { key: $part, label: $name, reads: &[$($read),*] }),*],
        }),*];
    };
}

scopes! {
    "dispatch" "Dispatch" {
        "tuiles" "Tuiles & interventions" => [
            read("/api/dispatch/snapshot", &["slots", "statuses", "card_order", "consultation_rooms"]),
            read("/api/dispatch/temporary-tiles/emojis", &[]),
        ];
        "radios" "Radios" => [
            read("/api/dispatch/snapshot", &["radios"]),
        ];
        "etat" "Statuts & fréquences" => [
            read("/api/dispatch/snapshot", &["state", "frequency_bounds", "astreinte_alert_delay_minutes", "astreinte_fin_alert_delay_minutes", "astreinte_to_fin_alert_delay_minutes", "astreinte_fin_alert_enabled", "astreinte_to_fin_alert_enabled", "astreinte_alert_enabled"]),
        ];
        "note" "Prise de note" => [
            read("/api/dispatch/snapshot", &["note"]),
        ];
        "flotte" "Flotte" => [
            read("/api/dispatch/snapshot", &["fleet", "vehicles", "parking_spots"]),
            read("/api/dispatch/fleet/repair-companies", &[]),
        ];
        "liens" "Liens importants" => [
            read("/api/dispatch/snapshot", &["links"]),
            read("/api/dispatch/links/{link_id}/logo", &[]),
        ];
    }
    "service" "En service" {
        "presence" "Qui est en service" => [
            read("/api/on-duty/details", &[]),
        ];
        "comptes" "Comptes actifs & photos" => [
            read("/api/users", &[]),
            read("/api/users/{user_id}/avatar", &[]),
        ];
        "jeux" "Scores des jeux" => [
            read("/api/games/{game}/scores", &[]),
        ];
    }
    "hopital" "Hôpital" {
        "chambres" "Chambres & patients" => [
            read("/api/hospital/rooms", &[]),
        ];
        "morgue" "Morgue" => [
            read("/api/hospital/morgue", &[]),
        ];
        "autopsies" "Rapports d’autopsie" => [
            read("/api/hospital/morgue/{entry_id}/autopsy-report", &[]),
            read("/api/hospital/morgue/{entry_id}/autopsy-report/map", &[]),
        ];
    }
    "crise" "Crise" {
        "blesses" "Blessés" => [
            read("/api/crisis", &["victims", "beds", "groups"]),
        ];
        "equipe" "Équipe" => [
            read("/api/crisis", &["primo", "helpers", "employees"]),
        ];
        "zip" "Crise en cours & code postal" => [
            read("/api/crisis/live", &[]),
            read("/api/crisis", &["zip_code"]),
        ];
    }
    "agenda" "Agenda" {
        "evenements" "Événements" => [
            read("/api/agenda/events", &[]),
            read("/api/agenda/employees", &[]),
        ];
        "calendriers" "Calendriers" => [
            read("/api/agenda/calendars", &[]),
        ];
    }
    "documents" "Documents" {
        "liste" "Liste des dossiers & fichiers" => [
            read("/api/documents", &[]),
        ];
        "contenu" "Contenu & recherche" => [
            read("/api/documents/files/{document_id}/download", &[]),
            read("/api/documents/archive", &[]),
            read("/api/documents/search", &[]),
        ];
    }
    "stock" "Stock" {
        "produits" "Produits" => [
            read("/api/stock", &["items", "price_groups", "companies", "locations"]),
            read("/api/stock/stale", &[]),
        ];
        "commandes" "Commandes" => [
            read("/api/stock", &["orders"]),
        ];
        "sang" "Poches de sang" => [
            read("/api/stock", &["blood_batches", "blood_settings", "blood_destructions"]),
        ];
        "flotte" "Répas flotte" => [
            read("/api/stock", &["fleet_repairs", "fleet_entries"]),
        ];
    }
    "formation" "Pôles & Formation" {
        "poles" "Pôles & spécialités" => [
            read("/api/trainings", &[]),
        ];
        "internes" "Suivi des internes" => [
            read("/api/formation", &[]),
        ];
    }
    "rh" "Ressources humaines" {
        "employes" "Employés" => [
            read("/api/employees", &[]),
        ];
        "profils" "Profils" => [
            read("/api/employees/{employee_id}/profile", &[]),
        ];
        "comptes" "Comptes liés" => [
            read("/api/employee-accounts", &[]),
        ];
        "grades" "Grades" => [
            read("/api/employee-grades", &[]),
        ];
    }
    "direction" "Direction" {
        "grades" "Grades & droits" => [
            read("/api/direction/grades", &[]),
            read("/api/direction/permissions", &[]),
        ];
        "radios" "Radios" => [
            read("/api/direction/radios", &[]),
        ];
        "frequences" "Fréquences" => [
            read("/api/direction/frequencies", &[]),
        ];
        "superadmins" "Super-admins" => [
            read("/api/direction/super-admins", &[]),
        ];
    }
    "administration" "Administration" {
        "comptes" "Comptes & inscriptions" => [
            read("/api/admin/users", &[]),
            read("/api/auth/pending", &[]),
        ];
        "roles" "Rôles" => [
            read("/api/admin/roles", &[]),
            read("/api/admin/permissions", &[]),
            read("/api/admin/role-locks", &[]),
        ];
        "statuts" "Statuts d’inter" => [
            read("/api/admin/intervention-statuses", &[]),
            read("/api/admin/intervention-statuses/card-order", &[]),
        ];
        "groupes" "Groupes" => [
            read("/api/admin/groups", &[]),
        ];
        "vehicules" "Véhicules & stationnement" => [
            read("/api/admin/vehicles", &[]),
            read("/api/admin/parking-spots", &[]),
        ];
        "liens" "Liens" => [
            read("/api/admin/dispatch-links", &[]),
        ];
        "reglages" "Paramètres" => [
            read("/api/admin/settings", &[]),
            read("/api/admin/settings/storm", &[]),
        ];
        "sheets" "Google Sheets" => [
            read("/api/admin/settings/google-sheets", &[]),
            read("/api/admin/settings/google-sheets/status", &[]),
            read("/api/admin/settings/blood-sheet", &[]),
        ];
    }
    "logs" "Logs" {
        "tuiles" "Tuiles" => [
            read("/api/logs/tile-moves", &[]),
        ];
        "interventions" "Interventions, centrale & hôpital" => [
            read("/api/logs/interventions", &[]),
        ];
        "tempetes" "Tempêtes" => [
            read("/api/logs/storms", &[]),
        ];
        "agenda" "Agenda" => [
            read("/api/logs/agenda", &[]),
        ];
        "activite" "Reste du site" => [
            read("/api/logs/activity", &[]),
        ];
        "compteurs" "Compteurs" => [
            read("/api/logs/summary", &[]),
        ];
    }
}

impl Scope {
    fn part_key(&self, part: &Part) -> String {
        format!("{}.{}", self.key, part.key)
    }
}

impl Part {
    /// Champs lus sur cette route ; `None` si elle n'est pas dans la partie.
    fn fields(&self, route: &str) -> Option<&'static [&'static str]> {
        self.reads.iter().find(|read| read.route == route).map(|read| read.fields)
    }
}

/// Accès enregistrés : sans doublon, dans l'ordre du catalogue. Une catégorie
/// entière devient `stock`, tout devient `*` : ce qui leur sera ajouté plus tard
/// est compris. `None` si un accès est inconnu ou si rien n'est coché.
pub fn normalize_scopes(chosen: &[String]) -> Option<Vec<String>> {
    let has = |key: &str| chosen.iter().any(|c| c == key);
    let known = |key: &String| {
        key == ALL
            || SCOPES.iter().any(|scope| {
                key == scope.key || scope.parts.iter().any(|p| *key == scope.part_key(p))
            })
    };
    if chosen.is_empty() || !chosen.iter().all(known) {
        return None;
    }
    let mut kept = Vec::new();
    let mut whole = 0;
    for scope in SCOPES {
        let parts: Vec<String> = scope
            .parts
            .iter()
            .map(|part| scope.part_key(part))
            .filter(|key| has(key))
            .collect();
        if has(scope.key) || parts.len() == scope.parts.len() {
            kept.push(scope.key.to_owned());
            whole += 1;
        } else {
            kept.extend(parts);
        }
    }
    if whole == SCOPES.len() || has(ALL) {
        return Some(vec![ALL.to_owned()]);
    }
    Some(kept)
}

/// Nouvelle clé (256 bits aléatoires) et son début affiché.
pub fn generate() -> (String, String) {
    let token =
        format!("{TOKEN_PREFIX}{}", URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>()));
    let shown = token[..SHOWN_CHARS].to_owned();
    (token, shown)
}

/// Clé API de la requête, s'il y en a une.
pub fn bearer(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    let token = token.trim();
    (scheme.eq_ignore_ascii_case("bearer") && token.starts_with(TOKEN_PREFIX))
        .then_some(token)
}

/// Ce que la clé voit d'une réponse.
#[derive(Debug, PartialEq)]
pub enum View {
    Full,
    /// Ces champs seulement.
    Only(Vec<&'static str>),
}

/// `route` : modèle de la route (`/api/users/{user_id}/avatar`).
fn check(scopes: &[String], method: &Method, route: &str) -> AppResult<View> {
    if !matches!(*method, Method::GET | Method::HEAD) {
        return Err(AppError::forbidden("Clé API : lecture seule."));
    }
    let scope = SCOPES
        .iter()
        .find(|scope| scope.parts.iter().any(|part| part.fields(route).is_some()))
        .ok_or_else(|| {
            AppError::forbidden("Cette adresse n’est pas ouverte aux clés API.")
        })?;
    let has = |key: &str| scopes.iter().any(|s| s == key);
    if has(ALL) || has(scope.key) {
        return Ok(View::Full);
    }
    let mut only = Vec::new();
    for part in scope.parts.iter().filter(|part| has(&scope.part_key(part))) {
        match part.fields(route) {
            Some([]) => return Ok(View::Full),
            Some(fields) => only.extend(fields),
            None => {}
        }
    }
    if only.is_empty() {
        return Err(AppError::forbidden(format!(
            "Cette clé API n’a pas cet accès (« {} »).",
            scope.label
        )));
    }
    Ok(View::Only(only))
}

/// Compte fictif de la clé et ce qu'elle voit, si elle ouvre cette route.
pub async fn authenticate(
    db: &PgPool,
    token: &str,
    method: &Method,
    route: &str,
) -> AppResult<(CurrentUser, View)> {
    let key = ApiKey::find_by_digest(db, &token_digest(token))
        .await?
        .ok_or_else(|| AppError::unauthorized("Clé API invalide ou supprimée."))?;
    let view = check(&key.scopes, method, route)?;
    ApiKey::touch(db, key.id).await?;
    let user = User {
        // Aucun compte n'a l'id 0 : rien de personnel n'est trouvé.
        id: 0,
        discord_id: String::new(),
        discord_username: key.name,
        discord_avatar: None,
        prenom_rp: None,
        nom_rp: None,
        phone: None,
        profile_message: None,
        status: Some("active".into()),
        competencies: None,
        is_super_admin: true,
        super_admin_enabled: true,
        rp_name_deadline: None,
        created_at: key.created_at,
        updated_at: key.created_at,
        last_login_at: None,
    };
    let current = CurrentUser {
        user,
        roles: Vec::new(),
        is_service_chief: false,
    };
    Ok((current, view))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lectures fermées aux clés, avec la raison.
    const NOT_FOR_KEYS: &[(&str, &str)] = &[
        ("/", "publique"),
        ("/health", "publique"),
        ("/api/api-docs", "publique"),
        ("/api/branding", "publique"),
        ("/api/branding/icon/{size}.png", "publique"),
        ("/api/auth/account-status", "connexion"),
        ("/api/auth/discord/callback", "connexion"),
        ("/api/auth/discord/start", "connexion"),
        ("/api/auth/discord/url", "connexion"),
        ("/api/auth/ws-ticket", "connexion"),
        ("/ws/dispatch", "connexion"),
        ("/api/me", "son propre compte"),
        ("/api/me/tile", "son propre compte"),
        ("/api/admin/api-keys", "une clé ne voit pas les autres"),
    ];

    /// Champs d'une réponse partagée réservés à la catégorie entière.
    const CATEGORY_ONLY: &[(&str, &str)] = &[("/api/stock", "can_manage")];

    #[test]
    fn every_read_has_a_scope_or_a_reason() {
        let (_, api) = crate::routes::router().split_for_parts();
        let api = serde_json::to_value(&api).expect("openapi");
        let paths = api["paths"].as_object().expect("routes");
        let scoped: Vec<&str> = reads().map(|(_, read)| read.route).collect();
        let missing: Vec<&String> = paths
            .iter()
            .filter(|(path, item)| {
                item.get("get").is_some()
                    && !scoped.contains(&path.as_str())
                    && !NOT_FOR_KEYS.iter().any(|(p, _)| p == path)
            })
            .map(|(path, _)| path)
            .collect();
        assert!(missing.is_empty(), "lectures sans partie : {missing:#?}");
        for (scope, read) in reads() {
            let route = read.route;
            assert!(paths[route].get("get").is_some(), "route inconnue : {route}");
            let same: Vec<_> = reads().filter(|(_, r)| r.route == route).collect();
            assert!(
                same.iter().all(|(s, _)| s.key == scope.key),
                "{route} : 2 catégories"
            );
            if read.fields.is_empty() {
                assert_eq!(same.len(), 1, "{route} : déjà ouverte en entier");
                continue;
            }
            // Réponse partagée : chaque champ est dans une partie, une seule.
            let schema = &paths[route]["get"]["responses"]["200"]["content"]["application/json"]
                ["schema"]["$ref"];
            let name = schema.as_str().and_then(|s| s.rsplit('/').next()).expect("objet");
            let fields = api["components"]["schemas"][name]["properties"]
                .as_object()
                .expect("champs");
            let mut listed: Vec<&str> =
                same.iter().flat_map(|(_, r)| r.fields.iter().copied()).collect();
            listed.extend(
                CATEGORY_ONLY.iter().filter(|(r, _)| *r == route).map(|(_, field)| field),
            );
            listed.sort_unstable();
            let mut expected: Vec<&str> = fields.keys().map(String::as_str).collect();
            expected.sort_unstable();
            assert_eq!(listed, expected, "{route}");
        }
    }

    fn reads() -> impl Iterator<Item = (&'static Scope, &'static Read)> {
        SCOPES.iter().flat_map(|scope| {
            scope
                .parts
                .iter()
                .flat_map(move |part| part.reads.iter().map(move |r| (scope, r)))
        })
    }

    fn keys(keys: &[&str]) -> Vec<String> {
        keys.iter().map(|key| (*key).to_owned()).collect()
    }

    #[test]
    fn scopes_are_normalized() {
        let clean = |chosen: &[&str]| normalize_scopes(&keys(chosen));
        let all: Vec<&str> = SCOPES.iter().map(|s| s.key).collect();
        assert_eq!(clean(&all), Some(keys(&["*"])));
        assert_eq!(clean(&["stock", "*"]), Some(keys(&["*"])));
        assert_eq!(
            clean(&["stock.sang", "stock", "dispatch.note", "dispatch.note"]),
            Some(keys(&["dispatch.note", "stock"]))
        );
        let agenda = clean(&["agenda.calendriers", "agenda.evenements"]);
        assert_eq!(agenda, Some(keys(&["agenda"])));
        assert_eq!(clean(&[]), None);
        assert_eq!(clean(&["stock", "x"]), None);
        assert_eq!(clean(&["stock.x"]), None);
    }

    #[test]
    fn a_key_only_reads_its_parts() {
        let get =
            |scopes: &[&str], route: &str| check(&keys(scopes), &Method::GET, route);
        assert_eq!(get(&["stock"], "/api/stock").unwrap(), View::Full);
        let orders = get(&["stock.commandes"], "/api/stock").unwrap();
        assert_eq!(orders, View::Only(vec!["orders"]));
        assert!(get(&["stock.commandes"], "/api/stock/stale").is_err());
        assert_eq!(get(&["stock.produits"], "/api/stock/stale").unwrap(), View::Full);
        assert!(get(&["stock"], "/api/employees").is_err());
        assert_eq!(get(&["*"], "/api/employees").unwrap(), View::Full);
        assert!(check(&keys(&["*"]), &Method::DELETE, "/api/employees").is_err());
        assert!(get(&["*"], "/api/auth/ws-ticket").is_err());
        assert!(get(&["*"], "/api/admin/api-keys").is_err());
    }
}
