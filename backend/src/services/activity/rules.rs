//! Ce qui va dans les Logs, route par route. Un test vérifie que chaque
//! écriture de l'API est ici, ou dans `NOT_LOGGED` avec sa raison.

use super::entities::{self as e, Entity};

/// Types de logs de cette table : (clé, libellé).
pub const KINDS: [(&str, &str); 13] = [
    ("radios", "Radios et fréquences"),
    ("note", "Prise de note"),
    ("flotte", "Flotte"),
    ("patients", "Chambres et morgue"),
    ("crise", "Crise"),
    ("documents", "Documents"),
    ("stock", "Stock"),
    ("poles", "Pôles et spécialités"),
    ("formation", "Formation"),
    ("rh", "Ressources humaines"),
    ("direction", "Direction"),
    ("administration", "Administration"),
    ("agenda", "Agenda"),
];

pub fn kind_label(kind: &str) -> Option<&'static str> {
    KINDS.iter().find(|(key, _)| *key == kind).map(|(_, label)| *label)
}

/// Quelles lignes comparer avant et après l'action.
pub enum Rows {
    /// Une ligne : son identifiant, avec les paramètres de la route (`{id}`).
    One(&'static Entity, &'static str),
    /// Ligne(s) créée(s) : l'`id` donné par la réponse.
    New(&'static Entity),
    /// Toute la table (actions groupées).
    All(&'static Entity),
}

pub enum What {
    Rows(&'static [Rows]),
    /// Action sans comparaison : début de phrase et nom (avec `{paramètre}`).
    Event(&'static str, &'static str),
    /// Pareil, avec le nom d'une ligne existante.
    EventOn(&'static str, &'static Entity, &'static str),
}

pub struct Rule {
    pub method: &'static str,
    pub path: &'static str,
    pub kind: &'static str,
    pub what: What,
}

macro_rules! rules {
    ($($kind:literal { $($method:ident $path:literal => $what:expr;)* })*) => {
        pub static RULES: &[Rule] = &[$($(Rule {
            method: stringify!($method),
            path: $path,
            kind: $kind,
            what: $what,
        },)*)*];
    };
}

use Rows::{All, New, One};
use What::{Event, EventOn, Rows as On};

rules! {
    "radios" {
        PATCH "/api/dispatch/radios/{radio_id}" => On(&[One(&e::RADIO, "{radio_id}")]);
        POST "/api/direction/radios" => On(&[New(&e::RADIO)]);
        PATCH "/api/direction/radios/{radio_id}" => On(&[One(&e::RADIO, "{radio_id}")]);
        DELETE "/api/direction/radios/{radio_id}" => On(&[One(&e::RADIO, "{radio_id}")]);
        PUT "/api/direction/frequencies/{kind}" => On(&[One(&e::FREQUENCY, "{kind}")]);
        POST "/api/dispatch/frequencies/{kind}/random" => On(&[One(&e::FREQUENCY, "{kind}")]);
        PATCH "/api/dispatch/state" => On(&[All(&e::RADIO_CODES)]);
    }
    "note" {
        PUT "/api/dispatch/note" => On(&[All(&e::NOTE)]);
    }
    "flotte" {
        POST "/api/dispatch/fleet" => On(&[New(&e::FLEET_ENTRY)]);
        PATCH "/api/dispatch/fleet/{entry_id}" => On(&[One(&e::FLEET_ENTRY, "{entry_id}")]);
        DELETE "/api/dispatch/fleet/{entry_id}" => On(&[One(&e::FLEET_ENTRY, "{entry_id}")]);
        POST "/api/dispatch/fleet/repair" => On(&[New(&e::FLEET_REPAIR)]);
        POST "/api/stock/fleet-repairs" => On(&[New(&e::FLEET_REPAIR)]);
        DELETE "/api/stock/fleet-repairs/{repair_id}" => On(&[One(&e::FLEET_REPAIR, "{repair_id}")]);
        POST "/api/admin/vehicles" => On(&[New(&e::VEHICLE)]);
        PUT "/api/admin/vehicles/import" => On(&[All(&e::VEHICLE)]);
        PATCH "/api/admin/vehicles/{vehicle_id}" => On(&[One(&e::VEHICLE, "{vehicle_id}")]);
        DELETE "/api/admin/vehicles/{vehicle_id}" => On(&[One(&e::VEHICLE, "{vehicle_id}")]);
        POST "/api/admin/parking-spots" => On(&[New(&e::PARKING_SPOT)]);
        PATCH "/api/admin/parking-spots/{spot_id}" => On(&[One(&e::PARKING_SPOT, "{spot_id}")]);
        DELETE "/api/admin/parking-spots/{spot_id}" => On(&[One(&e::PARKING_SPOT, "{spot_id}")]);
    }
    "patients" {
        PUT "/api/hospital/beds/{bed_id}/patient" => On(&[One(&e::BED_PATIENT, "{bed_id}")]);
        DELETE "/api/hospital/beds/{bed_id}/patient" => On(&[One(&e::BED_PATIENT, "{bed_id}")]);
        PATCH "/api/hospital/beds/{bed_id}/flags" => On(&[One(&e::BED_PATIENT, "{bed_id}")]);
        POST "/api/hospital/rooms/{room_id}/beds" => On(&[New(&e::BED)]);
        PATCH "/api/hospital/beds/{bed_id}" => On(&[One(&e::BED, "{bed_id}")]);
        DELETE "/api/hospital/beds/{bed_id}" => On(&[One(&e::BED, "{bed_id}")]);
        POST "/api/hospital/rooms" => On(&[New(&e::ROOM)]);
        PATCH "/api/hospital/rooms/{room_id}" => On(&[One(&e::ROOM, "{room_id}")]);
        DELETE "/api/hospital/rooms/{room_id}" => On(&[One(&e::ROOM, "{room_id}")]);
        POST "/api/hospital/bed-reasons" => On(&[New(&e::BED_REASON)]);
        PATCH "/api/hospital/bed-reasons/{reason_id}" => On(&[One(&e::BED_REASON, "{reason_id}")]);
        DELETE "/api/hospital/bed-reasons/{reason_id}" => On(&[One(&e::BED_REASON, "{reason_id}")]);
        POST "/api/hospital/morgue" => On(&[New(&e::MORGUE)]);
        PATCH "/api/hospital/morgue/{entry_id}" => On(&[One(&e::MORGUE, "{entry_id}")]);
        DELETE "/api/hospital/morgue/{entry_id}" => On(&[One(&e::MORGUE, "{entry_id}")]);
        PUT "/api/hospital/morgue/{entry_id}/autopsy" => On(&[One(&e::MORGUE, "{entry_id}")]);
        PUT "/api/hospital/morgue/{entry_id}/examiner" => On(&[One(&e::MORGUE, "{entry_id}")]);
        POST "/api/hospital/morgue/{entry_id}/incinerate" => On(&[One(&e::MORGUE, "{entry_id}")]);
        POST "/api/hospital/morgue/{entry_id}/coffin" => On(&[One(&e::MORGUE, "{entry_id}")]);
        PUT "/api/hospital/morgue/{entry_id}/autopsy-report" => EventOn("a modifié le rapport d’autopsie de", &e::MORGUE, "{entry_id}");
        PUT "/api/hospital/morgue/{entry_id}/autopsy-report/map" => EventOn("a modifié le rapport d’autopsie de", &e::MORGUE, "{entry_id}");
        DELETE "/api/hospital/morgue/{entry_id}/autopsy-report/map" => EventOn("a modifié le rapport d’autopsie de", &e::MORGUE, "{entry_id}");
        POST "/api/hospital/morgue/{entry_id}/autopsy-report/generate" => EventOn("a généré le rapport d’autopsie de", &e::MORGUE, "{entry_id}");
    }
    "crise" {
        POST "/api/crisis/victims" => On(&[New(&e::VICTIM)]);
        PATCH "/api/crisis/victims/{victim_id}" => On(&[One(&e::VICTIM, "{victim_id}")]);
        DELETE "/api/crisis/victims/{victim_id}" => On(&[One(&e::VICTIM, "{victim_id}")]);
        PUT "/api/crisis/team" => On(&[All(&e::CRISIS_MEMBER)]);
        PUT "/api/crisis/zip" => On(&[All(&e::CRISIS_ZIP)]);
        POST "/api/crisis/reset" => Event("a remis à zéro", "la crise");
    }
    "documents" {
        POST "/api/documents/files" => On(&[New(&e::DOCUMENT)]);
        PATCH "/api/documents/files/{document_id}" => On(&[One(&e::DOCUMENT, "{document_id}")]);
        DELETE "/api/documents/files/{document_id}" => On(&[One(&e::DOCUMENT, "{document_id}")]);
        PUT "/api/documents/files/{document_id}/content" => EventOn("a modifié le contenu de", &e::DOCUMENT, "{document_id}");
        POST "/api/documents/folders" => On(&[New(&e::FOLDER)]);
        PATCH "/api/documents/folders/{folder_id}" => On(&[One(&e::FOLDER, "{folder_id}")]);
        DELETE "/api/documents/folders/{folder_id}" => On(&[One(&e::FOLDER, "{folder_id}")]);
        POST "/api/documents/bulk/move" => On(&[All(&e::FOLDER), All(&e::DOCUMENT)]);
        POST "/api/documents/bulk/delete" => On(&[All(&e::FOLDER), All(&e::DOCUMENT)]);
    }
    "stock" {
        POST "/api/stock/items" => On(&[New(&e::STOCK_ITEM)]);
        PUT "/api/stock/items/{item_id}" => On(&[One(&e::STOCK_ITEM, "{item_id}")]);
        PATCH "/api/stock/items/{item_id}/current" => On(&[One(&e::STOCK_ITEM, "{item_id}")]);
        DELETE "/api/stock/items/{item_id}" => On(&[One(&e::STOCK_ITEM, "{item_id}")]);
        PUT "/api/stock/items/order" => Event("a réorganisé", "les produits du stock");
        POST "/api/stock/items/sort" => Event("a réorganisé", "les produits du stock");
        PUT "/api/stock/locations/{key}" => On(&[One(&e::STOCK_LOCATION, "{key}")]);
        POST "/api/stock/locations/{key}/updated" => EventOn("a noté à jour le rangement", &e::STOCK_LOCATION, "{key}");
        POST "/api/stock/companies" => On(&[New(&e::STOCK_COMPANY)]);
        PUT "/api/stock/companies/{company_id}" => On(&[One(&e::STOCK_COMPANY, "{company_id}")]);
        DELETE "/api/stock/companies/{company_id}" => On(&[One(&e::STOCK_COMPANY, "{company_id}")]);
        POST "/api/stock/price-groups" => On(&[New(&e::PRICE_GROUP)]);
        PUT "/api/stock/price-groups/{group_id}" => On(&[One(&e::PRICE_GROUP, "{group_id}")]);
        DELETE "/api/stock/price-groups/{group_id}" => On(&[One(&e::PRICE_GROUP, "{group_id}")]);
        POST "/api/stock/orders" => On(&[New(&e::STOCK_ORDER)]);
        PUT "/api/stock/orders/{order_id}/status" => On(&[One(&e::STOCK_ORDER, "{order_id}")]);
        POST "/api/stock/orders/{order_id}/apply" => On(&[One(&e::STOCK_ORDER, "{order_id}")]);
        DELETE "/api/stock/orders/{order_id}" => On(&[One(&e::STOCK_ORDER, "{order_id}")]);
        POST "/api/stock/blood-batches" => On(&[All(&e::BLOOD_BATCH)]);
        PUT "/api/stock/blood-batches/{batch_id}" => On(&[One(&e::BLOOD_BATCH, "{batch_id}")]);
        DELETE "/api/stock/blood-batches/{batch_id}" => On(&[One(&e::BLOOD_BATCH, "{batch_id}")]);
        PUT "/api/stock/blood/window" => On(&[All(&e::BLOOD_SETTINGS)]);
        PUT "/api/stock/blood/destroyer" => On(&[All(&e::BLOOD_SETTINGS)]);
        PUT "/api/stock/blood/donation" => On(&[All(&e::BLOOD_SETTINGS)]);
        POST "/api/stock/blood/destructions" => On(&[New(&e::BLOOD_DESTRUCTION)]);
        PUT "/api/stock/blood/destructions/{entry_id}/status" => On(&[One(&e::BLOOD_DESTRUCTION, "{entry_id}")]);
        DELETE "/api/stock/blood/destructions/{entry_id}" => On(&[One(&e::BLOOD_DESTRUCTION, "{entry_id}")]);
    }
    "poles" {
        POST "/api/trainings" => On(&[New(&e::TRAINING)]);
        PATCH "/api/trainings/{training_id}" => On(&[One(&e::TRAINING, "{training_id}")]);
        DELETE "/api/trainings/{training_id}" => On(&[One(&e::TRAINING, "{training_id}")]);
        PUT "/api/trainings/{training_id}/employees/{employee_id}" => On(&[One(&e::TRAINING_MEMBER, "{training_id}/{employee_id}")]);
        DELETE "/api/trainings/{training_id}/employees/{employee_id}" => On(&[One(&e::TRAINING_MEMBER, "{training_id}/{employee_id}")]);
    }
    "formation" {
        POST "/api/formation/modules" => On(&[New(&e::INTERN_MODULE)]);
        PATCH "/api/formation/modules/{module_id}" => On(&[One(&e::INTERN_MODULE, "{module_id}")]);
        DELETE "/api/formation/modules/{module_id}" => On(&[One(&e::INTERN_MODULE, "{module_id}")]);
        POST "/api/formation/questions" => On(&[New(&e::INTERN_QUESTION)]);
        PATCH "/api/formation/questions/{question_id}" => On(&[One(&e::INTERN_QUESTION, "{question_id}")]);
        DELETE "/api/formation/questions/{question_id}" => On(&[One(&e::INTERN_QUESTION, "{question_id}")]);
        POST "/api/formation/criteria" => On(&[New(&e::INTERN_CRITERION)]);
        PATCH "/api/formation/criteria/{criterion_id}" => On(&[One(&e::INTERN_CRITERION, "{criterion_id}")]);
        DELETE "/api/formation/criteria/{criterion_id}" => On(&[One(&e::INTERN_CRITERION, "{criterion_id}")]);
        PUT "/api/formation/thresholds" => Event("a modifié", "les seuils de la formation");
        PATCH "/api/formation/{employee_id}" => On(&[One(&e::INTERN_RECORD, "{employee_id}")]);
        POST "/api/formation/{employee_id}/resident" => On(&[One(&e::INTERN_RECORD, "{employee_id}")]);
        DELETE "/api/formation/{employee_id}/resident" => On(&[One(&e::INTERN_RECORD, "{employee_id}")]);
        POST "/api/formation/{employee_id}/complete" => On(&[One(&e::INTERN_RECORD, "{employee_id}")]);
        DELETE "/api/formation/{employee_id}/complete" => On(&[One(&e::INTERN_RECORD, "{employee_id}")]);
        PUT "/api/formation/{employee_id}/modules/{module_id}" => On(&[One(&e::INTERN_LEVEL, "{employee_id}/{module_id}")]);
        PUT "/api/formation/{employee_id}/questions/{question_id}" => On(&[One(&e::INTERN_ANSWER, "{employee_id}/{question_id}")]);
    }
    "rh" {
        POST "/api/employees" => On(&[New(&e::EMPLOYEE)]);
        PATCH "/api/employees/{employee_id}" => On(&[One(&e::EMPLOYEE, "{employee_id}")]);
        DELETE "/api/employees/{employee_id}" => On(&[One(&e::EMPLOYEE, "{employee_id}")]);
        PATCH "/api/employees/{employee_id}/account" => On(&[One(&e::EMPLOYEE, "{employee_id}")]);
        PATCH "/api/employees/{employee_id}/astreinte-validate" => On(&[One(&e::EMPLOYEE, "{employee_id}")]);
        DELETE "/api/employees/{employee_id}/display-name" => On(&[One(&e::EMPLOYEE, "{employee_id}")]);
        DELETE "/api/employees/{employee_id}/avatar" => EventOn("a retiré la photo de", &e::EMPLOYEE, "{employee_id}");
        DELETE "/api/employees/{employee_id}/profile-message" => EventOn("a retiré le message de profil de", &e::EMPLOYEE, "{employee_id}");
        POST "/api/dispatch/temporary-tiles" => On(&[New(&e::TEMPORARY_TILE)]);
        PUT "/api/dispatch/temporary-tiles/{employee_id}" => On(&[One(&e::TEMPORARY_TILE, "{employee_id}")]);
        DELETE "/api/dispatch/temporary-tiles/{employee_id}" => On(&[One(&e::TEMPORARY_TILE, "{employee_id}")]);
        PUT "/api/dispatch/temporary-tiles/emojis" => Event("a modifié", "les emojis des tuiles temporaires");
    }
    "direction" {
        POST "/api/direction/grades" => On(&[New(&e::GRADE)]);
        PATCH "/api/direction/grades/{grade_id}" => On(&[One(&e::GRADE, "{grade_id}")]);
        DELETE "/api/direction/grades/{grade_id}" => On(&[One(&e::GRADE, "{grade_id}")]);
        PUT "/api/direction/super-admins/{user_id}" => On(&[One(&e::ACCOUNT, "{user_id}")]);
    }
    "administration" {
        PUT "/api/admin/users/{user_id}/roles" => On(&[One(&e::ACCOUNT, "{user_id}")]);
        PATCH "/api/admin/users/{user_id}/super-admin" => On(&[One(&e::ACCOUNT, "{user_id}")]);
        PATCH "/api/admin/users/{user_id}/activation" => On(&[One(&e::ACCOUNT, "{user_id}")]);
        DELETE "/api/admin/users/{user_id}" => On(&[One(&e::ACCOUNT, "{user_id}")]);
        POST "/api/admin/registrations/{user_id}/approve" => On(&[One(&e::ACCOUNT, "{user_id}")]);
        POST "/api/admin/registrations/{user_id}/reject" => On(&[One(&e::ACCOUNT, "{user_id}")]);
        POST "/api/admin/roles" => On(&[New(&e::ROLE)]);
        PATCH "/api/admin/roles/{role_id}" => On(&[One(&e::ROLE, "{role_id}")]);
        DELETE "/api/admin/roles/{role_id}" => On(&[One(&e::ROLE, "{role_id}")]);
        POST "/api/admin/groups" => On(&[New(&e::GROUP)]);
        PATCH "/api/admin/groups/{group_id}" => On(&[One(&e::GROUP, "{group_id}")]);
        DELETE "/api/admin/groups/{group_id}" => On(&[One(&e::GROUP, "{group_id}")]);
        POST "/api/admin/intervention-statuses" => On(&[New(&e::INTERVENTION_STATUS)]);
        PATCH "/api/admin/intervention-statuses/{status_id}" => On(&[One(&e::INTERVENTION_STATUS, "{status_id}")]);
        DELETE "/api/admin/intervention-statuses/{status_id}" => On(&[One(&e::INTERVENTION_STATUS, "{status_id}")]);
        POST "/api/admin/intervention-statuses/{status_id}/move" => Event("a réorganisé", "les statuts d’intervention");
        PUT "/api/admin/intervention-statuses/card-order" => Event("a réorganisé", "les statuts d’intervention");
        POST "/api/admin/dispatch-links" => On(&[New(&e::LINK)]);
        PATCH "/api/admin/dispatch-links/{link_id}" => On(&[One(&e::LINK, "{link_id}")]);
        DELETE "/api/admin/dispatch-links/{link_id}" => On(&[One(&e::LINK, "{link_id}")]);
        POST "/api/admin/dispatch-links/{link_id}/move" => Event("a réorganisé", "les liens du Dispatch");
        POST "/api/admin/dispatch-links/{link_id}/logo" => EventOn("a actualisé le logo du lien", &e::LINK, "{link_id}");
        POST "/api/admin/api-keys" => On(&[New(&e::API_KEY)]);
        PATCH "/api/admin/api-keys/{key_id}" => On(&[One(&e::API_KEY, "{key_id}")]);
        DELETE "/api/admin/api-keys/{key_id}" => On(&[One(&e::API_KEY, "{key_id}")]);
        PUT "/api/admin/settings" => On(&[All(&e::SETTING)]);
        PUT "/api/admin/settings/storm" => On(&[All(&e::SETTING)]);
        PUT "/api/admin/settings/google-sheets" => Event("a modifié", "les réglages Google Sheets");
        POST "/api/admin/settings/google-sheets/service-account" => Event("a remplacé", "le compte Google Sheets");
        DELETE "/api/admin/settings/google-sheets/service-account" => Event("a supprimé", "le compte Google Sheets");
        PUT "/api/admin/settings/blood-sheet" => Event("a modifié", "les réglages de la feuille du sang");
        PUT "/api/admin/settings/branding/name" => Event("a modifié", "le nom du site");
        POST "/api/admin/settings/branding/{kind}" => Event("a modifié", "les images du site");
        DELETE "/api/admin/settings/branding/{kind}" => Event("a modifié", "les images du site");
        DELETE "/api/logs/tile-moves" => Event("a effacé les logs", "Tuiles du Dispatch");
        DELETE "/api/logs/storms" => Event("a effacé les logs", "Tempêtes");
        DELETE "/api/logs/interventions" => Event("a effacé les logs", "Interventions et Centrale");
        DELETE "/api/logs/hospital" => Event("a effacé les logs", "Statut de l’hôpital");
        DELETE "/api/logs/agenda" => Event("a effacé les logs", "Agenda");
        DELETE "/api/logs/activity/{kind}" => Event("a effacé les logs", "{kind}");
    }
    "agenda" {
        POST "/api/agenda/calendars" => On(&[New(&e::CALENDAR)]);
        PATCH "/api/agenda/calendars/{calendar_id}" => On(&[One(&e::CALENDAR, "{calendar_id}")]);
        DELETE "/api/agenda/calendars/{calendar_id}" => On(&[One(&e::CALENDAR, "{calendar_id}")]);
    }
}

/// Écritures absentes des Logs (route, raison).
#[cfg(test)]
pub const NOT_LOGGED: &[(&str, &str)] = &[
    ("/api/agenda/events", "logs de l'Agenda"),
    ("/api/agenda/events/{event_id}", "logs de l'Agenda"),
    ("/api/dispatch/slots", "logs des interventions"),
    ("/api/dispatch/slots/{slot_id}", "logs des interventions"),
    ("/api/dispatch/slots/{slot_id}/assign", "logs des tuiles"),
    ("/api/dispatch/slots/{slot_id}/assign/{employee_id}", "logs des tuiles"),
    ("/api/dispatch/assignments/reset", "logs des Tempêtes"),
    ("/api/hospital/morgue/{entry_id}/autopsy-report/preview", "ne modifie rien"),
    ("/api/admin/settings/google-sheets/test", "ne modifie rien"),
    ("/api/admin/settings/blood-sheet/sync", "ne modifie rien"),
    ("/api/auth/discord/exchange", "connexion"),
    ("/api/auth/logout", "connexion"),
    ("/api/auth/profile", "son propre compte"),
    ("/api/me/avatar", "son propre compte"),
    ("/api/me/profile-message", "son propre compte"),
    ("/api/me/super-admin", "son propre compte"),
    ("/api/me/tile", "son propre compte"),
    ("/api/games/{game}/scores", "jeux"),
];
