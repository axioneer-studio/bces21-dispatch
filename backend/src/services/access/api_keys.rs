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
use serde_json::Value;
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

/// Lecture ouverte par une partie. `fields` : ce qui est gardé d'une réponse
/// partagée entre plusieurs parties ; vide : toute la réponse. `state.freq_bces`
/// est un champ dans un objet ou dans chaque ligne d'une liste ; `groups.kind=pause`
/// garde les lignes entières de ce type.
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
    /// Explication simple, montrée dans une infobulle et dans la documentation.
    pub help: &'static str,
    pub reads: &'static [Read],
}

pub struct Scope {
    pub key: &'static str,
    pub label: &'static str,
    /// Explication simple, montrée dans une infobulle et dans la documentation.
    pub help: &'static str,
    pub parts: &'static [Part],
}

macro_rules! scopes {
    ($($key:literal $label:literal $about:literal { $($part:literal $name:literal $help:literal => [$($read:expr),* $(,)?];)* })*) => {
        pub static SCOPES: &[Scope] = &[$(Scope {
            key: $key,
            label: $label,
            help: $about,
            parts: &[$(Part { key: $part, label: $name, help: $help, reads: &[$($read),*] }),*],
        }),*];
    };
}

scopes! {
    "dispatch" "Dispatch" "Tout ce que montre la page Dispatch." {
        "centrale" "Centrale" "Nom et grade de qui tient la Centrale du BCES, et son statut." => [
            read("/api/on-duty/central", &[]),
        ];
        "tuiles" "Tuiles" "Chaque case du Dispatch : son statut, son code postal et les employés dedans (par identifiant). Pour les noms, voir « En service »." => [
            read("/api/dispatch/snapshot", &["slots"]),
        ];
        "ordre" "Ordre des tuiles" "L’ordre d’affichage des types de tuiles : interventions, consultations, rendez-vous, formations." => [
            read("/api/dispatch/snapshot", &["card_order"]),
        ];
        "inter" "Statuts d’inter" "La liste des statuts qu’on peut donner à une intervention, avec émoji et couleur." => [
            read("/api/dispatch/snapshot", &["statuses"]),
        ];
        "salles" "Salles de consultation" "Les salles qu’on peut choisir pour une consultation." => [
            read("/api/dispatch/snapshot", &["consultation_rooms"]),
        ];
        "emojis" "Émojis des tuiles" "Les émojis proposés pour les tuiles temporaires." => [
            read("/api/dispatch/temporary-tiles/emojis", &[]),
        ];
        "alertes" "Alertes d’astreinte" "Les délais avant les alertes d’astreinte, et si elles sont activées." => [
            read("/api/dispatch/snapshot", &["astreinte_alert_delay_minutes", "astreinte_fin_alert_delay_minutes", "astreinte_to_fin_alert_delay_minutes", "astreinte_fin_alert_enabled", "astreinte_to_fin_alert_enabled", "astreinte_alert_enabled"]),
        ];
        "radios" "Radios" "Chaque radio : allumée, en charge ou réservée à la Direction. Sans dire qui la porte." => [
            read("/api/dispatch/snapshot", &["radios.is_on", "radios.is_loading", "radios.is_direction", "radios.order", "radios.updated_at"]),
        ];
        "porteurs" "Porteurs des radios" "Quel employé (par identifiant) porte quelle radio." => [
            read("/api/dispatch/snapshot", &["radios.employee_id"]),
        ];
        "hopital" "Statut de l’hôpital" "Hôpital ouvert, fermé ou en mode nuit." => [
            read("/api/dispatch/snapshot", &["state.hospital_status"]),
        ];
        "lses" "Statut du LSES" "LSES ouvert, fermé ou en mode nuit, lu dans le Google Sheet." => [
            read("/api/dispatch/snapshot", &["state.lses_status"]),
        ];
        "lses-centrale" "Centrale du LSES" "Qui tient la centrale du LSES, lu dans le Google Sheet." => [
            read("/api/dispatch/snapshot", &["state.lses_central"]),
        ];
        "safd" "Statut du SAFD" "SAFD disponible ou indisponible, lu dans le Google Sheet." => [
            read("/api/dispatch/snapshot", &["state.safd_status"]),
        ];
        "freq-bces" "Fréquence BCES" "La fréquence radio actuelle du BCES." => [
            read("/api/dispatch/snapshot", &["state.freq_bces"]),
        ];
        "freq-commune" "Fréquence commune" "La fréquence radio actuelle partagée avec les autres services." => [
            read("/api/dispatch/snapshot", &["state.freq_shared"]),
        ];
        "codes" "Codes radio" "Le texte des codes radio." => [
            read("/api/dispatch/snapshot", &["state.radio_codes"]),
        ];
        "limites" "Limites des fréquences" "Le plus petit et le plus grand numéro possibles pour chaque fréquence." => [
            read("/api/dispatch/snapshot", &["frequency_bounds"]),
        ];
        "note" "Prise de note" "Le texte de la prise de note de la Centrale." => [
            read("/api/dispatch/snapshot", &["note"]),
        ];
        "flotte" "Flotte" "Les véhicules notés dans la flotte, avec leur place et leur note." => [
            read("/api/dispatch/snapshot", &["fleet"]),
        ];
        "vehicules" "Véhicules" "La liste des véhicules : nom, plaque et modèle." => [
            read("/api/dispatch/snapshot", &["vehicles"]),
        ];
        "places" "Places de stationnement" "La liste des places où garer un véhicule." => [
            read("/api/dispatch/snapshot", &["parking_spots"]),
        ];
        "repa" "Dernière répa flotte" "Date de la dernière répa flotte et entreprise qui l’a faite." => [
            read("/api/dispatch/snapshot", &["state.fleet_repaired_at", "state.fleet_repaired_company"]),
        ];
        "reparateurs" "Entreprises de réparation" "Les entreprises qu’on peut choisir pour une répa flotte." => [
            read("/api/dispatch/fleet/repair-companies", &[]),
        ];
        "liens" "Liens importants" "Titre et adresse des liens importants du Dispatch." => [
            read("/api/dispatch/snapshot", &["links"]),
        ];
        "logos" "Logos des liens" "L’image du logo de chaque lien important." => [
            read("/api/dispatch/links/{link_id}/logo", &[]),
        ];
    }
    "service" "En service" "Qui est là en ce moment, et les comptes du site." {
        "nombre" "Nombre en service" "Combien de personnes sont placées sur le Dispatch. Un seul chiffre, sans les noms." => [
            read("/api/on-duty/details", &["count"]),
        ];
        "centrale" "À la centrale" "Nom et grade de qui est à la Centrale." => [
            read("/api/on-duty/details", &["groups.kind=centrale"]),
        ];
        "interventions" "En intervention" "Nom et grade des personnes en intervention, consultation, rendez-vous ou formation." => [
            read("/api/on-duty/details", &["groups.kind=intervention"]),
        ];
        "hopital" "À l’hôpital" "Nom et grade des personnes placées à l’hôpital." => [
            read("/api/on-duty/details", &["groups.kind=hopital"]),
        ];
        "astreinte" "En astreinte" "Nom et grade des personnes en astreinte." => [
            read("/api/on-duty/details", &["groups.kind=astreinte"]),
        ];
        "astreinte-fin" "En astreinte fin de service" "Nom et grade des personnes en astreinte fin de service." => [
            read("/api/on-duty/details", &["groups.kind=astreinte-fin"]),
        ];
        "conges" "En congés" "Nom et grade des personnes placées en congés." => [
            read("/api/on-duty/details", &["groups.kind=conges"]),
        ];
        "ipt" "En IPT" "Nom et grade des personnes indisponibles (IPT)." => [
            read("/api/on-duty/details", &["groups.kind=ipt"]),
        ];
        "pause" "En pause" "Nom et grade des personnes en pause." => [
            read("/api/on-duty/details", &["groups.kind=pause"]),
        ];
        "actifs" "Comptes actifs" "Nom de chaque compte actif du site, et leur nombre." => [
            read("/api/users", &["agents.status", "count", "generated_at"]),
        ];
        "discord" "Comptes Discord" "Pseudo, identifiant et avatar Discord de chaque compte actif." => [
            read("/api/users", &["agents.discord_id", "agents.discord_username", "agents.discord_avatar"]),
        ];
        "telephones" "Téléphones des comptes" "Numéro de téléphone de chaque compte actif, avec son nom." => [
            read("/api/users", &["agents.phone"]),
        ];
        "competences" "Compétences des comptes" "Compétences de chaque compte actif, avec son nom." => [
            read("/api/users", &["agents.competencies"]),
        ];
        "photos" "Photos" "La photo d’un compte, en image." => [
            read("/api/users/{user_id}/avatar", &[]),
        ];
    }
    "hopital" "Hôpital" "Chambres, patients, morgue et autopsies." {
        "chambres" "Chambres et lits" "Les chambres et leurs lits, avec leur couleur. Sans les patients." => [
            read("/api/hospital/rooms", &["rooms.is_place", "rooms.is_consultation", "rooms.color", "rooms.beds.room_id", "rooms.beds.is_place", "rooms.beds.is_consultation", "rooms.beds.color"]),
        ];
        "patients" "Patients" "Le nom du patient dans chaque lit." => [
            read("/api/hospital/rooms", &["rooms.beds.patient_name"]),
        ];
        "placeurs" "Qui a placé le patient" "Qui a mis le patient dans ce lit." => [
            read("/api/hospital/rooms", &["rooms.beds.assigned_by"]),
        ];
        "accidents" "Accidents" "Ce qui est arrivé au patient de chaque lit." => [
            read("/api/hospital/rooms", &["rooms.beds.accident"]),
        ];
        "motifs" "Motifs" "Le motif noté pour chaque lit, et la liste des motifs possibles." => [
            read("/api/hospital/rooms", &["rooms.beds.reason", "reasons"]),
        ];
        "arrivees" "Dates d’arrivée" "Depuis quand chaque lit est occupé." => [
            read("/api/hospital/rooms", &["rooms.beds.arrival_date"]),
        ];
        "soins" "Soins faits" "Si les soins du patient de chaque lit sont faits." => [
            read("/api/hospital/rooms", &["rooms.beds.care_done"]),
        ];
        "police" "Statut police" "Si la police doit être prévenue pour ce patient, ou l’a déjà été." => [
            read("/api/hospital/rooms", &["rooms.beds.police_status"]),
        ];
        "morgue" "Défunts" "Nom et appartenance de chaque défunt." => [
            read("/api/hospital/morgue", &["entries.affiliation", "entries.created_at", "entries.updated_at"]),
        ];
        "morgue-groupes" "Groupes de la morgue" "Les groupes proposés pour l’appartenance d’un défunt, avec leur couleur." => [
            read("/api/hospital/morgue", &["groups"]),
        ];
        "deces" "Dates de décès" "Date de décès de chaque défunt, avec son nom." => [
            read("/api/hospital/morgue", &["entries.death_date"]),
        ];
        "cid" "CID des défunts" "Numéro d’identité (CID) de chaque défunt, avec son nom." => [
            read("/api/hospital/morgue", &["entries.cid"]),
        ];
        "contacts" "Contacts d’urgence" "Les proches à appeler pour chaque défunt, avec leur numéro." => [
            read("/api/hospital/morgue", &["entries.emergency_contacts"]),
        ];
        "corps" "Suivi des corps" "Si le corps est récupérable, incinéré ou mis en cercueil." => [
            read("/api/hospital/morgue", &["entries.recoverable", "entries.incinerated_at", "entries.coffined_at"]),
        ];
        "partage" "Infos partageables" "Si les infos du défunt peuvent être données aux proches." => [
            read("/api/hospital/morgue", &["entries.info_shareable"]),
        ];
        "autopsies" "Autopsies faites" "Si l’autopsie est faite et si son rapport existe. Sans le contenu du rapport." => [
            read("/api/hospital/morgue", &["entries.autopsy_done", "entries.report_document_id", "entries.report_generated_at"]),
        ];
        "legistes" "Légistes" "Le légiste de chaque défunt, et la liste des légistes." => [
            read("/api/hospital/morgue", &["entries.examiner_id", "entries.examiner_name", "examiners"]),
        ];
        "rapport" "Rapport : intervention" "Début du rapport d’autopsie : date, légiste, équipe, balise et rapport d’intervention." => [
            read("/api/hospital/morgue/{entry_id}/autopsy-report", &["data.report_date", "data.examiner_name", "data.patient_cid", "data.autopsy_at", "data.staff", "data.beacon", "data.beacon_at", "data.intervention_report", "data.signature", "saved", "document_id", "document_name", "generated_at", "generated_by", "updated_at", "updated_by"]),
        ];
        "rapport-corps" "Rapport : corps" "Rapport d’autopsie : état du corps et examen externe." => [
            read("/api/hospital/morgue/{entry_id}/autopsy-report", &["data.body", "data.external"]),
        ];
        "rapport-plaies" "Rapport : plaies" "Rapport d’autopsie : les plaies, avec le schéma du corps en image." => [
            read("/api/hospital/morgue/{entry_id}/autopsy-report", &["data.wounds", "has_map"]),
            read("/api/hospital/morgue/{entry_id}/autopsy-report/map", &[]),
        ];
        "rapport-sang" "Rapport : sang" "Rapport d’autopsie : groupe sanguin, toxicologie, médicaments et alcool." => [
            read("/api/hospital/morgue/{entry_id}/autopsy-report", &["data.blood"]),
        ];
        "rapport-organes" "Rapport : organes" "Rapport d’autopsie : cerveau, poumons, cœur et digestion." => [
            read("/api/hospital/morgue/{entry_id}/autopsy-report", &["data.systems"]),
        ];
        "rapport-conclusion" "Rapport : conclusion" "Rapport d’autopsie : heure, cause et circonstances de la mort." => [
            read("/api/hospital/morgue/{entry_id}/autopsy-report", &["data.post_autopsy", "data.death_cause", "data.manner", "data.medical_error", "data.events_history", "data.death_at"]),
        ];
    }
    "crise" "Crise" "La page Crise : équipe et blessés." {
        "encours" "Crise en cours" "Oui ou non : y a-t-il au moins un blessé pas encore soigné ?" => [
            read("/api/crisis/live", &[]),
        ];
        "zip" "Code postal" "Le code postal de la crise." => [
            read("/api/crisis", &["zip_code"]),
        ];
        "primo" "Primo" "Qui est Primo sur la crise." => [
            read("/api/crisis", &["primo"]),
        ];
        "renforts" "Renforts" "Qui aide le Primo sur la crise." => [
            read("/api/crisis", &["helpers"]),
        ];
        "employes" "Employés" "La liste des employés qu’on peut choisir pour la crise." => [
            read("/api/crisis", &["employees"]),
        ];
        "blesses" "Blessés" "Nom, appartenance et heure d’arrivée de chaque blessé." => [
            read("/api/crisis", &["victims.affiliation", "victims.arrived_at", "victims.created_at", "victims.channel_added"]),
        ];
        "etat" "État des blessés" "Si chaque blessé est dans le coma, grave ou inconscient." => [
            read("/api/crisis", &["victims.coma", "victims.severe", "victims.unconscious"]),
        ];
        "blessures" "Blessures" "Les blessures notées pour chaque blessé." => [
            read("/api/crisis", &["victims.injuries"]),
        ];
        "rapatriement" "Médecins rapatrieurs" "Quel médecin a ramené chaque blessé." => [
            read("/api/crisis", &["victims.repatriating_doctor"]),
        ];
        "medecins" "Médecins traitants" "Quel médecin soigne chaque blessé." => [
            read("/api/crisis", &["victims.treating_doctor"]),
        ];
        "soins" "Soins faits" "Si chaque blessé est soigné, et à quelle heure." => [
            read("/api/crisis", &["victims.care_done", "victims.cared_at"]),
        ];
        "lits" "Lits" "Les lits, et celui de chaque blessé." => [
            read("/api/crisis", &["beds", "victims.bed_id"]),
        ];
        "groupes" "Groupes" "Les groupes proposés pour l’appartenance d’un blessé, avec leur couleur." => [
            read("/api/crisis", &["groups"]),
        ];
    }
    "agenda" "Agenda" "Les événements et les calendriers." {
        "evenements" "Événements" "Tous les événements, congés compris : titre, dates, lieu et description. Sans les anniversaires." => [
            read("/api/agenda/events", &["is_automatic=false"]),
        ];
        "anniversaires" "Anniversaires" "Les anniversaires des employés, ajoutés automatiquement à l’agenda." => [
            read("/api/agenda/events", &["is_automatic=true"]),
        ];
        "employes" "Employés" "La liste des employés qu’on peut choisir pour un congé." => [
            read("/api/agenda/employees", &[]),
        ];
        "calendriers" "Calendriers" "Nom et couleur de chaque calendrier, et son nombre d’événements." => [
            read("/api/agenda/calendars", &[]),
        ];
    }
    "documents" "Documents" "Les dossiers et les fichiers, y compris ceux des dossiers restreints." {
        "dossiers" "Dossiers" "Nom des dossiers, et qui les a créés." => [
            read("/api/documents", &["folders.parent_id", "folders.created_by", "folders.created_at", "folders.updated_at"]),
        ];
        "droits" "Droits des dossiers" "Quels grades, rôles et pôles peuvent ouvrir chaque dossier." => [
            read("/api/documents", &["folders.grade_ids", "folders.role_ids", "folders.pole_ids", "folders.members_can_edit", "grades", "roles", "poles"]),
        ];
        "fichiers" "Liste des fichiers" "Nom, taille et date de chaque fichier. Sans pouvoir l’ouvrir." => [
            read("/api/documents", &["documents"]),
        ];
        "contenu" "Téléchargement" "Télécharger un fichier : donne tout son contenu." => [
            read("/api/documents/files/{document_id}/download", &[]),
        ];
        "zip" "Téléchargement en ZIP" "Télécharger plusieurs fichiers d’un coup, dans un ZIP." => [
            read("/api/documents/archive", &[]),
        ];
        "recherche" "Recherche" "Chercher dans les noms et le contenu des fichiers. Montre des extraits de texte." => [
            read("/api/documents/search", &[]),
        ];
    }
    "stock" "Stock" "Produits, commandes, sang et répas flotte." {
        "produits" "Produits" "Nom, image, poids et emplacement de chaque produit. Sans les quantités ni les prix." => [
            read("/api/stock", &["items.position", "items.emoji", "items.image_url", "items.unit_weight", "items.is_blood", "items.updated_at"]),
        ];
        "quantites" "Quantités" "Combien il reste de chaque produit, et combien il en faut." => [
            read("/api/stock", &["items.base_stock", "items.current_stock", "items.out_of_stock"]),
        ];
        "prix" "Prix" "Prix de chaque produit, prix de gros et prix du jour." => [
            read("/api/stock", &["items.unit_price", "items.price_group_id", "items.bulk_price", "items.day_price", "items.day_price_days", "price_groups"]),
        ];
        "entreprises" "Entreprises" "Les entreprises, et les produits que chacune vend." => [
            read("/api/stock", &["companies", "items.company_ids"]),
        ];
        "emplacements" "Emplacements" "Frigo, placard et sang : poids maximum et dernière mise à jour." => [
            read("/api/stock", &["locations"]),
        ];
        "retard" "Emplacements pas à jour" "Les emplacements pas mis à jour depuis plus de 24 h." => [
            read("/api/stock/stale", &[]),
        ];
        "commandes" "Commandes" "Les commandes : entreprise, produits, prix, état et qui les a faites." => [
            read("/api/stock", &["orders"]),
        ];
        "sang" "Poches de sang" "Les lots de poches de sang : quantité et date de péremption." => [
            read("/api/stock", &["blood_batches"]),
        ];
        "sang-reglages" "Réglages du sang" "Les réglages des dons et de la destruction du sang, dont le prix par poche." => [
            read("/api/stock", &["blood_settings"]),
        ];
        "sang-destructions" "Destructions de sang" "Les destructions de poches : entreprise, quantité, prix et date." => [
            read("/api/stock", &["blood_destructions"]),
        ];
        "repas" "Répas flotte" "Les dernières répas flotte : entreprise, date et qui l’a faite." => [
            read("/api/stock", &["fleet_repairs"]),
        ];
        "vehicules" "Véhicules à réparer" "Les véhicules notés dans la flotte, avec leur place et leur note." => [
            read("/api/stock", &["fleet_entries"]),
        ];
    }
    "formation" "Pôles & Formation" "Pôles, spécialités et suivi des nouveaux." {
        "poles" "Pôles" "Les pôles : nom, émoji et droits donnés." => [
            read("/api/trainings", &["trainings.category=pole"]),
        ];
        "specialites" "Spécialités" "Les spécialités : nom, émoji et droits donnés." => [
            read("/api/trainings", &["trainings.category=specialty"]),
        ];
        "membres" "Membres" "Qui est dans quel pôle ou spécialité, avec son grade et son rang." => [
            read("/api/trainings", &["members", "employees.grade_id", "employees.grade_name", "employees.grade_level", "employees.grade_color", "employees.arrival_date", "employees.in_formation"]),
        ];
        "telephones" "Téléphones des membres" "Numéro de téléphone de chaque employé, avec son nom." => [
            read("/api/trainings", &["employees.phone"]),
        ];
        "competences" "Compétences des membres" "Compétences de chaque employé, avec son nom." => [
            read("/api/trainings", &["employees.competencies"]),
        ];
        "droits" "Liste des droits" "La liste des droits qu’un pôle ou une spécialité peut donner." => [
            read("/api/trainings", &["permission_options"]),
        ];
        "internes" "Internes" "La fiche complète de chaque interne : progression, notes, mentors et remarques." => [
            read("/api/formation", &["interns"]),
        ];
        "residents" "Résidents" "La fiche complète de chaque résident : progression, notes, mentors et remarques." => [
            read("/api/formation", &["residents"]),
        ];
        "termines" "Formations terminées" "La fiche de ceux qui ont fini leur formation." => [
            read("/api/formation", &["completed"]),
        ];
        "formateurs" "Formateurs" "La liste des formateurs." => [
            read("/api/formation", &["trainers"]),
        ];
        "modules" "Modules" "Les modules à apprendre, obligatoires ou non." => [
            read("/api/formation", &["modules"]),
        ];
        "questions" "Questionnaire" "Les questions du questionnaire, avec les réponses." => [
            read("/api/formation", &["questions"]),
        ];
        "criteres" "Critères des internes" "Ce qui est noté pendant la simulation des internes." => [
            read("/api/formation", &["criteria"]),
        ];
        "criteres-residents" "Critères des résidents" "Ce qui est noté pendant la simulation des résidents." => [
            read("/api/formation", &["resident_criteria"]),
        ];
        "grades" "Grades de formation" "Les grades « Période d’essai » et « En formation »." => [
            read("/api/formation", &["trial_grades", "training_grades"]),
        ];
        "seuils" "Seuils de réussite" "Les notes et pourcentages à atteindre pour passer." => [
            read("/api/formation", &["thresholds"]),
        ];
    }
    "rh" "Ressources humaines" "Les fiches des employés. Chaque info vient avec le nom de l’employé." {
        "noms" "Noms" "Prénom et nom de chaque employé, et s’il est actif ou temporaire." => [
            read("/api/employees", &["is_active", "is_temporary", "created_at", "updated_at"]),
            read("/api/employees/{employee_id}/profile", &["id"]),
        ];
        "telephones" "Téléphones" "Numéro de téléphone de chaque employé." => [
            read("/api/employees", &["phone"]),
            read("/api/employees/{employee_id}/profile", &["phone"]),
        ];
        "emails" "E-mails" "Adresse e-mail de chaque employé." => [
            read("/api/employees", &["email"]),
        ];
        "naissances" "Dates de naissance" "Date de naissance et âge de chaque employé." => [
            read("/api/employees", &["birth_date"]),
            read("/api/employees/{employee_id}/profile", &["birth_date", "age"]),
        ];
        "genres" "Genres" "Genre de chaque employé." => [
            read("/api/employees", &["gender"]),
        ];
        "arrivees" "Dates d’arrivée" "Date d’arrivée de chaque employé." => [
            read("/api/employees", &["arrival_date"]),
        ];
        "grades-employes" "Grades des employés" "Grade de chaque employé, avec sa couleur." => [
            read("/api/employees", &["grade_id", "grade_name", "grade_level", "grade_color", "grade_is_direction"]),
            read("/api/employees/{employee_id}/profile", &["grade_name", "grade_color"]),
        ];
        "droits" "Droits des employés" "Ce que le grade de chaque employé lui permet de faire sur le site." => [
            read("/api/employees", &["grade_permissions"]),
        ];
        "competences" "Compétences" "Compétences de chaque employé." => [
            read("/api/employees", &["competencies"]),
            read("/api/employees/{employee_id}/profile", &["competencies"]),
        ];
        "diplomes" "Diplômes" "Diplôme de chaque employé." => [
            read("/api/employees", &["diploma"]),
        ];
        "bateau" "Permis bateau" "Qui a le permis bateau, et depuis quand." => [
            read("/api/employees", &["boat_license", "boat_license_date"]),
        ];
        "helico" "Permis hélico" "Qui a le permis hélico, et depuis quand." => [
            read("/api/employees", &["helicopter_license", "helicopter_license_date"]),
        ];
        "astreintes" "Astreintes validées" "Qui a son astreinte validée." => [
            read("/api/employees", &["astreinte_validated"]),
            read("/api/employees/{employee_id}/profile", &["astreinte_validated", "can_validate_astreinte"]),
        ];
        "comptes-employes" "Comptes des employés" "Le compte du site relié à chaque employé." => [
            read("/api/employees", &["account_user_id", "account_username"]),
        ];
        "formations" "Formations" "Les pôles et spécialités de chaque employé, sur son profil." => [
            read("/api/employees/{employee_id}/profile", &["trainings"]),
        ];
        "photos" "Photos" "L’adresse de la photo de chaque employé, sur son profil." => [
            read("/api/employees/{employee_id}/profile", &["avatar_url"]),
        ];
        "messages" "Messages de profil" "Le message que chaque employé a écrit sur son profil." => [
            read("/api/employees/{employee_id}/profile", &["profile_message"]),
        ];
        "comptes" "Comptes liés" "Les comptes qu’on peut relier à un employé, avec leur pseudo Discord." => [
            read("/api/employee-accounts", &[]),
        ];
        "grades" "Liste des grades" "Tous les grades : nom, niveau et couleur." => [
            read("/api/employee-grades", &[]),
        ];
    }
    "direction" "Direction" "Les réglages de la Direction." {
        "grades" "Grades" "Chaque grade et ses réglages : Direction, période d’essai, formation." => [
            read("/api/direction/grades", &["color", "color_deuteranopia", "color_tritanopia", "color_protanopia", "is_direction", "google_sheets_info_enabled", "is_trial", "is_training", "is_service_chief"]),
        ];
        "droits" "Droits des grades" "Ce que chaque grade permet de faire sur le site." => [
            read("/api/direction/grades", &["permissions"]),
            read("/api/direction/permissions", &[]),
        ];
        "effectifs" "Effectifs par grade" "Combien d’employés ont chaque grade." => [
            read("/api/direction/grades", &["employees_count"]),
        ];
        "radios" "Radios" "Chaque radio avec son numéro de série complet : allumée ou en charge." => [
            read("/api/direction/radios", &["is_on", "is_loading", "is_direction"]),
        ];
        "porteurs" "Porteurs des radios" "Le nom de qui porte chaque radio." => [
            read("/api/direction/radios", &["employee_id", "employee_name"]),
        ];
        "freq-bces" "Fréquence BCES" "La fréquence actuelle du BCES et ses limites." => [
            read("/api/direction/frequencies", &["kind=radio"]),
        ];
        "freq-commune" "Fréquence commune" "La fréquence commune actuelle et ses limites." => [
            read("/api/direction/frequencies", &["kind=shared"]),
        ];
        "superadmins" "Super-admins" "Les comptes de l’onglet Super-admins, avec leur pseudo Discord et leur grade." => [
            read("/api/direction/super-admins", &[]),
        ];
    }
    "administration" "Administration" "Les comptes, les rôles et les réglages du site." {
        "comptes" "Comptes" "Pseudo Discord, état et date de création de chaque compte." => [
            read("/api/admin/users", &["discord_username", "status", "created_at"]),
        ];
        "comptes-roles" "Rôles des comptes" "Les rôles donnés à chaque compte." => [
            read("/api/admin/users", &["role_ids", "role_names"]),
        ];
        "comptes-admins" "Comptes admins" "Quels comptes sont super-admin, Direction ou développeur." => [
            read("/api/admin/users", &["is_super_admin", "super_admin_enabled", "is_service_chief", "is_dev", "is_staff_21"]),
        ];
        "inscriptions" "Inscriptions en attente" "Les personnes qui attendent d’être acceptées, avec leur téléphone et leur Discord." => [
            read("/api/auth/pending", &[]),
        ];
        "roles" "Rôles" "Les rôles, et combien de comptes ont chacun." => [
            read("/api/admin/roles", &["read_only", "users_count"]),
        ];
        "droits" "Droits des rôles" "Les pages et les droits que donne chaque rôle." => [
            read("/api/admin/roles", &["pages", "permissions"]),
            read("/api/admin/permissions", &[]),
            read("/api/admin/role-locks", &[]),
        ];
        "statuts" "Statuts d’inter" "Les statuts d’intervention réglés dans Administration." => [
            read("/api/admin/intervention-statuses", &[]),
        ];
        "ordre" "Ordre des tuiles" "L’ordre des types de tuiles réglé dans Administration." => [
            read("/api/admin/intervention-statuses/card-order", &[]),
        ];
        "groupes" "Groupes" "Les groupes (appartenances) et leur couleur." => [
            read("/api/admin/groups", &[]),
        ];
        "vehicules" "Véhicules" "Les véhicules réglés dans Administration : nom, plaque et modèle." => [
            read("/api/admin/vehicles", &[]),
        ];
        "places" "Places de stationnement" "Les places de stationnement réglées dans Administration." => [
            read("/api/admin/parking-spots", &[]),
        ];
        "liens" "Liens" "Les liens importants réglés dans Administration." => [
            read("/api/admin/dispatch-links", &[]),
        ];
        "ouverture" "Inscriptions ouvertes" "Si de nouvelles personnes peuvent s’inscrire sur le site." => [
            read("/api/admin/settings", &["registration_open"]),
        ];
        "alertes" "Alertes d’astreinte" "Les délais des alertes d’astreinte, et si elles sont activées." => [
            read("/api/admin/settings", &["astreinte_alert_delay_minutes", "astreinte_fin_alert_delay_minutes", "astreinte_to_fin_alert_delay_minutes", "astreinte_fin_alert_enabled", "astreinte_to_fin_alert_enabled", "astreinte_alert_enabled"]),
        ];
        "tempete" "Tempête automatique" "Si la Tempête automatique est activée, son heure et la prochaine." => [
            read("/api/admin/settings/storm", &[]),
        ];
        "sheets" "Google Sheets" "Les réglages Google Sheets : feuille, cellules lues et écrites, état de la connexion." => [
            read("/api/admin/settings/google-sheets", &[]),
            read("/api/admin/settings/google-sheets/status", &[]),
        ];
        "sheet-sang" "Google Sheet du sang" "Les réglages de la feuille Google des poches de sang, et sa dernière mise à jour." => [
            read("/api/admin/settings/blood-sheet", &[]),
        ];
    }
    "logs" "Logs" "Qui a fait quoi, et quand." {
        "tuiles" "Tuiles" "Qui a déplacé quel employé sur le Dispatch, d’où et vers où." => [
            read("/api/logs/tile-moves", &[]),
        ];
        "interventions" "Interventions" "Qui a créé, modifié ou supprimé une intervention." => [
            read("/api/logs/interventions", &["target=intervention"]),
        ];
        "centrale" "Centrale" "Qui a changé le statut de la Centrale." => [
            read("/api/logs/interventions", &["target=centrale"]),
        ];
        "hopital" "Statut de l’hôpital" "Qui a ouvert, fermé ou mis l’hôpital en mode nuit." => [
            read("/api/logs/interventions", &["target=hopital"]),
        ];
        "tempetes" "Tempêtes" "Les Tempêtes : qui les a lancées et combien de personnes étaient placées." => [
            read("/api/logs/storms", &[]),
        ];
        "agenda" "Agenda" "Qui a créé, modifié ou supprimé un événement de l’agenda." => [
            read("/api/logs/agenda", &[]),
        ];
        "radios" "Radios et fréquences" "Les actions sur les radios et les fréquences." => [
            read("/api/logs/activity", &["kind=radios"]),
        ];
        "note" "Prise de note" "Les changements de la prise de note." => [
            read("/api/logs/activity", &["kind=note"]),
        ];
        "flotte" "Flotte" "Les actions sur la flotte et les répas." => [
            read("/api/logs/activity", &["kind=flotte"]),
        ];
        "patients" "Chambres et morgue" "Les actions sur les chambres, les patients et la morgue. Contient des noms de patients." => [
            read("/api/logs/activity", &["kind=patients"]),
        ];
        "crise" "Crise" "Les actions sur la crise et ses blessés." => [
            read("/api/logs/activity", &["kind=crise"]),
        ];
        "documents" "Documents" "Les actions sur les dossiers et les fichiers." => [
            read("/api/logs/activity", &["kind=documents"]),
        ];
        "stock" "Stock" "Les actions sur les produits, les commandes et le sang." => [
            read("/api/logs/activity", &["kind=stock"]),
        ];
        "poles" "Pôles et spécialités" "Les actions sur les pôles, les spécialités et leurs membres." => [
            read("/api/logs/activity", &["kind=poles"]),
        ];
        "formation" "Formation" "Les actions sur le suivi des internes et des résidents." => [
            read("/api/logs/activity", &["kind=formation"]),
        ];
        "rh" "Ressources humaines" "Les actions sur les fiches des employés." => [
            read("/api/logs/activity", &["kind=rh"]),
        ];
        "direction" "Direction" "Les actions sur les grades et les réglages de la Direction." => [
            read("/api/logs/activity", &["kind=direction"]),
        ];
        "administration" "Administration" "Les actions sur les comptes, les rôles, les réglages et les clés API." => [
            read("/api/logs/activity", &["kind=administration"]),
        ];
        "calendriers" "Calendriers" "Les calendriers créés, modifiés ou supprimés." => [
            read("/api/logs/activity", &["kind=agenda"]),
        ];
        "compteurs" "Compteurs" "Combien de lignes contient chaque type de log, et la date de la plus ancienne." => [
            read("/api/logs/summary", &[]),
        ];
    }
}

/// Champs joints à toute partie qui lit le même objet : de quoi savoir de qui ou
/// de quoi il s'agit (un téléphone avec le nom de l'employé).
const ALWAYS: &[(&str, &[&str])] = &[
    ("/api/dispatch/snapshot", &["radios.id", "radios.serial"]),
    ("/api/users", &["agents.id", "agents.prenom_rp", "agents.nom_rp"]),
    (
        "/api/hospital/rooms",
        &["rooms.id", "rooms.name", "rooms.beds.id", "rooms.beds.label"],
    ),
    ("/api/hospital/morgue", &["entries.id", "entries.identity"]),
    (
        "/api/hospital/morgue/{entry_id}/autopsy-report",
        &["entry_id", "data.patient_name"],
    ),
    ("/api/crisis", &["victims.id", "victims.full_name"]),
    ("/api/documents", &["folders.id", "folders.name"]),
    ("/api/stock", &["items.id", "items.name", "items.location"]),
    ("/api/trainings", &["employees.id", "employees.name"]),
    ("/api/employees", &["id", "first_name", "last_name", "display_name"]),
    (
        "/api/employees/{employee_id}/profile",
        &["id", "first_name", "last_name", "display_name"],
    ),
    ("/api/direction/grades", &["id", "name", "level"]),
    ("/api/direction/radios", &["id", "serial"]),
    ("/api/admin/users", &["id", "first_name", "last_name"]),
    ("/api/admin/roles", &["id", "name"]),
];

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

/// Ces champs et ceux d'[`ALWAYS`] qui vont avec.
pub fn with_always(route: &str, fields: &[&'static str]) -> Vec<&'static str> {
    let mut all = fields.to_vec();
    for field in ALWAYS.iter().filter(|(r, _)| *r == route).flat_map(|(_, f)| *f) {
        let parent = field.rfind('.').map_or("", |dot| &field[..=dot]);
        if !all.contains(field) && fields.iter().any(|f| f.starts_with(parent)) {
            all.push(field);
        }
    }
    all
}

/// Ne garde que ces champs (voir [`Read::fields`]).
pub fn keep_fields(json: &mut Value, fields: &[&str]) {
    match json {
        Value::Array(rows) => {
            let kinds: Vec<(&str, &str)> = fields
                .iter()
                .filter_map(|field| field.split_once('='))
                .filter(|(key, _)| !key.contains('.'))
                .collect();
            if kinds.is_empty() {
                rows.iter_mut().for_each(|row| keep_fields(row, fields));
                return;
            }
            rows.retain(|row| {
                kinds.iter().any(|(key, wanted)| match &row[*key] {
                    Value::String(text) => text == wanted,
                    Value::Bool(value) => wanted.parse() == Ok(*value),
                    _ => false,
                })
            });
        }
        Value::Object(object) => object.retain(|key, value| {
            if fields.contains(&key.as_str()) {
                return true;
            }
            let inside: Vec<&str> = fields
                .iter()
                .filter_map(|field| field.strip_prefix(key.as_str())?.strip_prefix('.'))
                .collect();
            if inside.is_empty() {
                return false;
            }
            keep_fields(value, &inside);
            true
        }),
        // Ni objet ni liste : rien à découper, donc rien à montrer.
        other => *other = Value::Null,
    }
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
    Ok(View::Only(with_always(route, &only)))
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
        ("/api/grade-colors", "affichage du site ; couleurs déjà dans Direction"),
        ("/api/me", "son propre compte"),
        ("/api/me/tile", "son propre compte"),
        ("/api/games/{game}/scores", "jeux cachés, sans intérêt"),
        ("/api/admin/api-keys", "une clé ne voit pas les autres"),
    ];

    /// Champs d'une réponse partagée réservés à la catégorie entière.
    const CATEGORY_ONLY: &[(&str, &[&str])] = &[
        ("/api/stock", &["can_manage"]),
        ("/api/dispatch/snapshot", &["state.updated_at"]),
        // Les mêmes statuts que dans Dispatch.
        ("/api/on-duty/details", &["services"]),
        ("/api/hospital/rooms", &["can_manage"]),
        ("/api/hospital/morgue", &["can_manage_autopsy", "is_forensic"]),
        ("/api/documents", &["can_manage", "editable_folder_ids", "max_upload_bytes"]),
        ("/api/trainings", &["can_manage", "can_assign_lead", "employee_id"]),
        ("/api/formation", &["can_manage", "can_force"]),
    ];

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
            let mut listed: Vec<&str> =
                same.iter().flat_map(|(_, r)| r.fields.iter().copied()).collect();
            listed.extend(
                CATEGORY_ONLY.iter().filter(|(r, _)| *r == route).flat_map(|(_, f)| *f),
            );
            let mut unique = listed.clone();
            unique.sort_unstable();
            unique.dedup();
            assert_eq!(unique.len(), listed.len(), "{route} : champ en double");
            let always = ALWAYS
                .iter()
                .filter(|(r, _)| *r == route)
                .flat_map(|(_, fields)| *fields);
            listed.extend(always.filter(|field| !unique.contains(field)));
            let reply =
                &paths[route]["get"]["responses"]["200"]["content"]["application/json"];
            let mut seen = Vec::new();
            covered(&api, &reply["schema"], "", &listed, &mut seen);
            let unknown: Vec<_> =
                listed.iter().filter(|f| !seen.iter().any(|s| s == *f)).collect();
            assert!(unknown.is_empty(), "{route} : champs inconnus {unknown:?}");
        }
    }

    /// Parcourt la réponse : chaque champ est listé, ou découpé à son tour.
    fn covered(
        api: &Value,
        schema: &Value,
        path: &str,
        listed: &[&str],
        seen: &mut Vec<String>,
    ) {
        if let Some(name) = schema["$ref"].as_str().and_then(|r| r.rsplit('/').next()) {
            covered(api, &api["components"]["schemas"][name], path, listed, seen);
            return;
        }
        if schema["items"].is_object() {
            let is_kind = |field: &str| {
                field
                    .strip_prefix(path)
                    .and_then(|field| field.split_once('='))
                    .is_some_and(|(key, _)| !key.contains('.'))
            };
            let kinds: Vec<String> =
                listed.iter().filter(|f| is_kind(f)).map(|f| (*f).to_owned()).collect();
            if kinds.is_empty() {
                covered(api, &schema["items"], path, listed, seen);
            }
            seen.extend(kinds);
            return;
        }
        let fields = schema["properties"].as_object();
        for (name, field) in fields.unwrap_or_else(|| panic!("objet attendu : {path}")) {
            let full = format!("{path}{name}");
            let inside = format!("{full}.");
            if listed.contains(&full.as_str()) {
                seen.push(full);
            } else {
                assert!(
                    listed.iter().any(|l| l.starts_with(&inside)),
                    "{full} : dans aucune partie"
                );
                covered(api, field, &inside, listed, seen);
            }
        }
    }

    #[test]
    fn labels_are_unique_and_old_parts_are_kept() {
        for scope in SCOPES {
            for (i, part) in scope.parts.iter().enumerate() {
                let same = |p: &Part| p.key == part.key || p.label == part.label;
                assert!(!scope.parts[..i].iter().any(same), "{} en double", part.label);
            }
        }
        // Les clés déjà créées : leurs parties d'avant mènent à des parties connues.
        let sql =
            include_str!("../../../migrations/20261218110000_api_key_split_parts.sql");
        let new: Vec<String> = sql
            .lines()
            .filter_map(|line| line.split_once("ARRAY['"))
            .flat_map(|(_, new)| new.split('\'').step_by(2))
            .filter(|key| key.contains('.'))
            .map(str::to_owned)
            .collect();
        assert!(new.len() > 100);
        assert!(normalize_scopes(&new).is_some());
    }

    /// Chaque type de log et de fréquence a sa partie.
    #[test]
    fn every_kind_has_a_part() {
        let has = |route: &str, field: String| {
            reads().any(|(_, r)| r.route == route && r.fields.contains(&field.as_str()))
        };
        for (kind, _) in crate::services::activity::rules::KINDS {
            assert!(has("/api/logs/activity", format!("kind={kind}")), "{kind}");
        }
        for kind in crate::services::dispatch_settings::FREQUENCY_KINDS {
            assert!(has("/api/direction/frequencies", format!("kind={kind}")), "{kind}");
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
        let parts = SCOPES.iter().find(|s| s.key == "agenda").expect("agenda").parts;
        let parts: Vec<String> =
            parts.iter().map(|p| format!("agenda.{}", p.key)).collect();
        let agenda = normalize_scopes(&parts);
        assert_eq!(agenda, Some(keys(&["agenda"])));
        assert_eq!(clean(&[]), None);
        assert_eq!(clean(&["stock", "x"]), None);
        assert_eq!(clean(&["stock.x"]), None);
    }

    #[test]
    fn fields_are_kept_inside_objects() {
        let mut json = serde_json::json!({
            "state": {"a": 1, "b": 2}, "state2": {"a": 1}, "note": "x", "radios": [],
            "rows": [{"id": 1, "phone": "5", "email": "x"}, {"id": 2, "phone": null}],
            "groups": [{"kind": "pause", "n": 1}, {"kind": "ipt", "n": 2}, {"n": 3}],
        });
        let fields = ["state.b", "radios", "rows.id", "rows.phone", "groups.kind=pause"];
        keep_fields(&mut json, &fields);
        assert_eq!(
            json,
            serde_json::json!({
                "state": {"b": 2}, "radios": [],
                "rows": [{"id": 1, "phone": "5"}, {"id": 2, "phone": null}],
                "groups": [{"kind": "pause", "n": 1}],
            })
        );
        let mut events = serde_json::json!([{"auto": true}, {"auto": false}]);
        keep_fields(&mut events, &["auto=false"]);
        assert_eq!(events, serde_json::json!([{"auto": false}]));

        let phones = with_always("/api/employees", &["phone"]);
        assert_eq!(phones, ["phone", "id", "first_name", "last_name", "display_name"]);
        assert_eq!(with_always("/api/crisis", &["zip_code"]), ["zip_code"]);
    }

    #[test]
    fn a_key_only_reads_its_parts() {
        let get =
            |scopes: &[&str], route: &str| check(&keys(scopes), &Method::GET, route);
        assert_eq!(get(&["stock"], "/api/stock").unwrap(), View::Full);
        let orders = get(&["stock.commandes"], "/api/stock").unwrap();
        assert_eq!(orders, View::Only(vec!["orders"]));
        assert!(get(&["stock.commandes"], "/api/stock/stale").is_err());
        assert_eq!(get(&["stock.retard"], "/api/stock/stale").unwrap(), View::Full);
        assert!(get(&["stock"], "/api/employees").is_err());
        assert_eq!(get(&["*"], "/api/employees").unwrap(), View::Full);
        assert!(check(&keys(&["*"]), &Method::DELETE, "/api/employees").is_err());
        assert!(get(&["*"], "/api/auth/ws-ticket").is_err());
        assert!(get(&["*"], "/api/admin/api-keys").is_err());
    }
}
