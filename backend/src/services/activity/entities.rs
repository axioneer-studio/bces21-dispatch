//! Ce que les Logs savent lire dans la base, avant et après une action.
//!
//! Chaque requête renvoie `(id, nom affiché, champs)` : seuls les champs écrits
//! ici vont dans les Logs, avec leur libellé. Un libellé qui commence par `~`
//! signale le changement sans montrer la valeur.

pub struct Entity {
    /// Début de phrase : à l'ajout, à la modification, à la suppression.
    pub verbs: [&'static str; 3],
    pub select: &'static str,
    /// Affiche aussi les champs d'une ligne ajoutée.
    pub detailed: bool,
}

const fn entity(verbs: [&'static str; 3], select: &'static str) -> Entity {
    Entity {
        verbs,
        select,
        detailed: false,
    }
}

const fn detailed(verbs: [&'static str; 3], select: &'static str) -> Entity {
    Entity {
        verbs,
        select,
        detailed: true,
    }
}

// --- Dispatch ---

/// Numéro de série masqué, comme au Dispatch.
pub static RADIO: Entity = entity(
    ["a ajouté la radio", "a modifié la radio", "a supprimé la radio"],
    "SELECT r.id::text, left(r.serial, 2) || repeat('X', greatest(length(r.serial) - 2, 0)), \
     json_build_object('Porteur', trim(e.first_name || ' ' || e.last_name), \
       'Statut', CASE WHEN r.is_on THEN 'ON' WHEN r.is_loading THEN 'Indisponible' ELSE 'OFF' END, \
       'Radio de la Direction', r.is_direction, '~Numéro de série', r.serial) \
     FROM dispatch_radios r LEFT JOIN employees e ON e.id = r.employee_id",
);
pub static FREQUENCY: Entity = entity(
    ["a changé la fréquence"; 3],
    "SELECT k.key, k.label, json_build_object('Fréquence', \
       (SELECT CASE k.key WHEN 'radio' THEN freq_bces ELSE freq_shared END FROM dispatch_state WHERE id = 1), \
       'Minimum', (SELECT value FROM application_settings WHERE key = k.key || '_frequency_min'), \
       'Maximum', (SELECT value FROM application_settings WHERE key = k.key || '_frequency_max')) \
     FROM (VALUES ('radio', 'Radio'), ('shared', 'Radio commune')) AS k (key, label)",
);
pub static RADIO_CODES: Entity = entity(
    ["a modifié les"; 3],
    "SELECT id::text, 'codes radio', json_build_object('Codes', radio_codes) FROM dispatch_state",
);
pub static NOTE: Entity = detailed(
    ["a modifié la"; 3],
    "SELECT id::text, 'prise de note centrale', json_build_object('Note', content) FROM dispatch_notes",
);
pub static TEMPORARY_TILE: Entity = entity(
    [
        "a ajouté la tuile temporaire",
        "a modifié la tuile temporaire",
        "a supprimé la tuile temporaire",
    ],
    "SELECT id::text, trim(first_name || ' ' || last_name), \
     json_build_object('Nom', trim(first_name || ' ' || last_name), '~Téléphone', phone, \
       'Emojis', competencies::json) \
     FROM employees WHERE is_temporary",
);

// --- Flotte ---

pub static FLEET_ENTRY: Entity = detailed(
    ["a ajouté dans la flotte", "a modifié dans la flotte", "a retiré de la flotte"],
    "SELECT f.id::text, coalesce(concat_ws(' · ', v.name, nullif(v.plate, '')), 'Véhicule'), \
     json_build_object('Place', f.location, 'Note', f.note) \
     FROM dispatch_fleet_entries f LEFT JOIN vehicles v ON v.id = f.vehicle_id",
);
pub static FLEET_REPAIR: Entity = entity(
    [
        "a noté une répa flotte chez",
        "a modifié la répa flotte chez",
        "a supprimé la répa flotte chez",
    ],
    "SELECT id::text, company_name, json_build_object('Entreprise', company_name) FROM fleet_repairs",
);
pub static VEHICLE: Entity = entity(
    ["a ajouté le véhicule", "a modifié le véhicule", "a supprimé le véhicule"],
    "SELECT id::text, concat_ws(' · ', name, nullif(plate, '')), \
     json_build_object('Nom', name, 'Plaque', plate, 'Modèle', model) FROM vehicles",
);
pub static PARKING_SPOT: Entity = entity(
    [
        "a ajouté la place de parking",
        "a modifié la place de parking",
        "a supprimé la place de parking",
    ],
    "SELECT id::text, name, json_build_object('Nom', name) FROM parking_spots",
);

// --- Hôpital ---

/// Un lit occupé : le patient entre, change ou sort.
pub static BED_PATIENT: Entity = detailed(
    ["a mis en chambre", "a modifié le patient", "a sorti de chambre"],
    "SELECT b.id::text, b.patient_name, \
     json_build_object('Lit', r.name || ' · ' || b.label, 'Patient', b.patient_name, \
       'Accident', b.accident, 'Raison', b.reason, 'Soins faits', b.care_done, \
       'Arrivée', to_char(b.arrival_date, 'DD/MM/YYYY'), \
       'Forces de l’ordre', CASE b.police_status WHEN 'to_notify' THEN 'À prévenir' \
         WHEN 'notified' THEN 'Prévenues' ELSE 'Non' END) \
     FROM hospital_beds b JOIN hospital_rooms r ON r.id = b.room_id \
     WHERE coalesce(b.patient_name, '') <> ''",
);
pub static BED: Entity = entity(
    ["a ajouté le lit", "a modifié le lit", "a supprimé le lit"],
    "SELECT b.id::text, r.name || ' · ' || b.label, \
     json_build_object('Nom', b.label, 'Lieu', b.is_place, 'Consultation', b.is_consultation, \
       'Couleur', b.color) \
     FROM hospital_beds b JOIN hospital_rooms r ON r.id = b.room_id",
);
pub static ROOM: Entity = entity(
    ["a ajouté la salle", "a modifié la salle", "a supprimé la salle"],
    "SELECT id::text, name, json_build_object('Nom', name, 'Lieu', is_place, \
       'Consultation', is_consultation, 'Couleur', color) FROM hospital_rooms",
);
pub static BED_REASON: Entity = entity(
    [
        "a ajouté la raison d’hospitalisation",
        "a modifié la raison d’hospitalisation",
        "a supprimé la raison d’hospitalisation",
    ],
    "SELECT id::text, name, json_build_object('Nom', name, 'Couleur', color) FROM hospital_bed_reasons",
);
pub static MORGUE: Entity = entity(
    ["a ajouté le défunt", "a modifié le défunt", "a supprimé le défunt"],
    "SELECT m.id::text, coalesce(nullif(m.identity, ''), 'Inconnu'), \
     json_build_object('Identité', m.identity, 'CID', m.cid, \
       'Décès', to_char(m.death_date, 'DD/MM/YYYY'), 'Affiliation', m.affiliation, \
       'Infos partageables', m.info_shareable, 'Autopsie faite', m.autopsy_done, \
       'Examinateur', trim(e.first_name || ' ' || e.last_name), \
       '~Contacts d’urgence', m.emergency_contacts, 'Récupérable', m.recoverable, \
       'Incinéré', m.incinerated_at IS NOT NULL, 'Mis en cercueil', m.coffined_at IS NOT NULL) \
     FROM morgue_entries m LEFT JOIN employees e ON e.id = m.examiner_id",
);

// --- Crise ---

pub static VICTIM: Entity = entity(
    ["a ajouté le blessé", "a modifié le blessé", "a supprimé le blessé"],
    "SELECT v.id::text, coalesce(nullif(v.full_name, ''), 'Inconnu'), \
     json_build_object('Nom', v.full_name, 'Affiliation', v.affiliation, 'Coma', v.coma, \
       'Grave', v.severe, 'Inconscient', v.unconscious, 'Blessures', v.injuries, \
       'Rapatrié par', v.repatriating_doctor, 'Soigné par', v.treating_doctor, \
       'Arrivé', v.arrived_at IS NOT NULL, 'Soins faits', v.care_done, \
       'Ajouté au canal', v.channel_added, 'Lit', r.name || ' · ' || b.label) \
     FROM crisis_victims v LEFT JOIN hospital_beds b ON b.id = v.bed_id \
     LEFT JOIN hospital_rooms r ON r.id = b.room_id",
);
pub static CRISIS_MEMBER: Entity = detailed(
    [
        "a ajouté à l’équipe de crise",
        "a changé dans l’équipe de crise",
        "a retiré de l’équipe de crise",
    ],
    "SELECT e.id::text, trim(e.first_name || ' ' || e.last_name), \
     json_build_object('Rôle', CASE WHEN m.is_primo THEN 'Primo' ELSE 'Renfort' END) \
     FROM crisis_members m JOIN employees e ON e.id = m.employee_id",
);
pub static CRISIS_ZIP: Entity = detailed(
    ["a changé le"; 3],
    "SELECT id::text, 'code postal de la crise', json_build_object('ZIP', zip_code) FROM crisis_state",
);

// --- Documents ---

pub static FOLDER: Entity = entity(
    ["a créé le dossier", "a modifié le dossier", "a supprimé le dossier"],
    "SELECT f.id::text, f.name, json_build_object('Nom', f.name, 'Dans', coalesce(p.name, 'Documents'), \
       'Modifiable par ses membres', f.members_can_edit, \
       '~Accès', concat(f.grade_ids, f.role_ids, f.pole_ids)) \
     FROM document_folders f LEFT JOIN document_folders p ON p.id = f.parent_id",
);
pub static DOCUMENT: Entity = entity(
    ["a ajouté le fichier", "a modifié le fichier", "a supprimé le fichier"],
    "SELECT d.id::text, d.name, json_build_object('Nom', d.name, 'Dans', coalesce(f.name, 'Documents')) \
     FROM documents d LEFT JOIN document_folders f ON f.id = d.folder_id",
);

// --- Stock ---

pub static STOCK_ITEM: Entity = entity(
    ["a ajouté le produit", "a modifié le produit", "a supprimé le produit"],
    "SELECT i.id::text, i.name, json_build_object('Nom', i.name, \
       'Rangement', CASE i.location WHEN 'frigo' THEN 'Frigo' WHEN 'placard' THEN 'Placards' \
         WHEN 'sang' THEN 'Poches de sang' ELSE i.location END, \
       'Stock', i.current_stock, 'Stock de base', i.base_stock, 'Rupture', i.out_of_stock, \
       'Prix', i.unit_price, 'Prix de gros', i.bulk_price, 'Prix du jour', i.day_price, \
       'Jours du prix', i.day_price_days, 'Poids', i.unit_weight, 'Groupe de prix', g.name, \
       'Emoji', i.emoji, 'Image', i.image_url, \
       'Entreprises', (SELECT string_agg(c.name, ', ' ORDER BY c.name) FROM stock_item_companies ic \
         JOIN stock_companies c ON c.id = ic.company_id WHERE ic.item_id = i.id)) \
     FROM stock_items i LEFT JOIN stock_price_groups g ON g.id = i.price_group_id",
);
pub static STOCK_LOCATION: Entity = entity(
    ["a modifié le rangement"; 3],
    "SELECT key, CASE key WHEN 'frigo' THEN 'Frigo' WHEN 'placard' THEN 'Placards' \
       WHEN 'sang' THEN 'Poches de sang' ELSE key END, \
     json_build_object('Capacité (kg)', capacity_kg) FROM stock_locations",
);
pub static STOCK_COMPANY: Entity = entity(
    ["a ajouté l’entreprise", "a modifié l’entreprise", "a supprimé l’entreprise"],
    "SELECT id::text, name, json_build_object('Nom', name, 'Logo', logo_url, \
       'Commandes possibles', orderable, 'Répa flotte', fleet_repair) FROM stock_companies",
);
pub static PRICE_GROUP: Entity = entity(
    [
        "a ajouté le groupe de prix",
        "a modifié le groupe de prix",
        "a supprimé le groupe de prix",
    ],
    "SELECT id::text, name, json_build_object('Nom', name, 'Seuil', threshold) FROM stock_price_groups",
);
pub static STOCK_ORDER: Entity = entity(
    ["a passé une commande à", "a modifié la commande à", "a supprimé la commande à"],
    "SELECT id::text, company_name, json_build_object('Statut', CASE status WHEN 'pending' \
       THEN 'En attente' WHEN 'delivered' THEN 'Livrée' ELSE 'Inconnu' END, \
       'Ajoutée au stock', applied_at IS NOT NULL, 'Total', total_price) FROM stock_company_orders",
);
pub static BLOOD_BATCH: Entity = detailed(
    [
        "a ajouté des poches de sang",
        "a modifié les poches de sang",
        "a supprimé les poches de sang",
    ],
    "SELECT id::text, 'du ' || to_char(expires_on, 'DD/MM/YYYY'), \
     json_build_object('Péremption', to_char(expires_on, 'DD/MM/YYYY'), 'Quantité', quantity) \
     FROM blood_bag_batches",
);
pub static BLOOD_SETTINGS: Entity = entity(
    ["a modifié les"; 3],
    "SELECT s.id::text, 'réglages des poches de sang', \
     json_build_object('Début de la liste', to_char(s.window_start, 'DD/MM/YYYY'), \
       'Destructeur', c.name, 'Prix par poche', s.price_per_bag, 'Seuil de don', s.donation_threshold) \
     FROM blood_bag_settings s LEFT JOIN stock_companies c ON c.id = s.destroyer_company_id",
);
pub static BLOOD_DESTRUCTION: Entity = detailed(
    [
        "a fait détruire des poches de sang chez",
        "a modifié la destruction de poches chez",
        "a supprimé la destruction de poches chez",
    ],
    "SELECT id::text, company_name, json_build_object('Quantité', quantity, \
       'Statut', CASE status WHEN 'pending' THEN 'En attente' WHEN 'delivered' THEN 'Livrée' \
         ELSE 'Inconnu' END) FROM blood_bag_destructions",
);

// --- Pôles et spécialités ---

pub static TRAINING: Entity = entity(
    ["a créé", "a modifié", "a supprimé"],
    "SELECT id::text, CASE category WHEN 'specialty' THEN 'la spécialité ' ELSE 'le pôle ' END || name, \
     json_build_object('Nom', name, 'Emoji', emoji, 'Catégorie', \
       CASE category WHEN 'specialty' THEN 'Spécialité' ELSE 'Pôle' END, '~Droits', permissions) \
     FROM trainings",
);
pub static TRAINING_MEMBER: Entity = detailed(
    ["a ajouté", "a changé le rôle de", "a retiré"],
    "SELECT m.training_id || '/' || m.employee_id, \
     trim(e.first_name || ' ' || e.last_name) || ' · ' || t.name, \
     json_build_object('Rôle', CASE m.status WHEN 'lead' THEN 'Responsable' WHEN 'second' THEN 'Second' \
       WHEN 'validated' THEN 'Validé' WHEN 'in_progress' THEN 'En cours' ELSE m.status END) \
     FROM training_members m JOIN employees e ON e.id = m.employee_id \
     JOIN trainings t ON t.id = m.training_id",
);

// --- Formation ---

pub static INTERN_MODULE: Entity = entity(
    ["a ajouté le module", "a modifié le module", "a supprimé le module"],
    "SELECT id::text, name, json_build_object('Nom', name, 'Emoji', emoji, 'Obligatoire', is_required) \
     FROM intern_modules",
);
pub static INTERN_QUESTION: Entity = entity(
    ["a ajouté la question", "a modifié la question", "a supprimé la question"],
    "SELECT id::text, question, json_build_object('Question', question, 'Réponse', answer) \
     FROM intern_questions",
);
pub static INTERN_CRITERION: Entity = entity(
    ["a ajouté le critère", "a modifié le critère", "a supprimé le critère"],
    "SELECT id::text, label, json_build_object('Nom', label) FROM intern_simulation_criteria",
);
pub static INTERN_RECORD: Entity = detailed(
    ["a modifié la formation de"; 3],
    "SELECT e.id::text, trim(e.first_name || ' ' || e.last_name), \
     json_build_object('Grade', g.name, 'Notes', i.notes, '~Simulation', i.simulation, \
       '~Simulation résident', i.resident_simulation, 'Résident', i.resident_at IS NOT NULL, \
       'Formation terminée', i.completed_at IS NOT NULL, \
       'Tuteurs', (SELECT string_agg(trim(t.first_name || ' ' || t.last_name), ', ' ORDER BY t.id) \
         FROM intern_mentors m JOIN employees t ON t.id = m.mentor_id WHERE m.intern_id = e.id)) \
     FROM employees e LEFT JOIN intern_records i ON i.employee_id = e.id \
     LEFT JOIN grades g ON g.id = e.grade_id",
);
pub static INTERN_LEVEL: Entity = detailed(
    ["a noté un module pour", "a noté un module pour", "a retiré un module à"],
    "SELECT l.employee_id || '/' || l.module_id, \
     trim(e.first_name || ' ' || e.last_name) || ' · ' || m.name, \
     json_build_object('Niveau', l.level) \
     FROM intern_module_levels l JOIN employees e ON e.id = l.employee_id \
     JOIN intern_modules m ON m.id = l.module_id",
);
pub static INTERN_ANSWER: Entity = entity(
    [
        "a validé une question pour",
        "a modifié une question pour",
        "a retiré une question à",
    ],
    "SELECT a.employee_id || '/' || a.question_id, \
     trim(e.first_name || ' ' || e.last_name) || ' · ' || q.question, json_build_object() \
     FROM intern_answers a JOIN employees e ON e.id = a.employee_id \
     JOIN intern_questions q ON q.id = a.question_id",
);

// --- Ressources humaines, Direction, Administration ---

pub static EMPLOYEE: Entity = entity(
    ["a ajouté l’employé", "a modifié l’employé", "a supprimé l’employé"],
    "SELECT e.id::text, trim(e.first_name || ' ' || e.last_name), \
     json_build_object('Prénom', e.first_name, 'Nom', e.last_name, 'Nom affiché', e.display_name, \
       'Grade', g.name, 'Actif', e.is_active, 'Astreinte validée', e.astreinte_validated, \
       '~Téléphone', e.phone, '~E-mail', e.email, '~Naissance', e.birth_date, 'Genre', e.gender, \
       'Arrivée', to_char(e.arrival_date, 'DD/MM/YYYY'), 'Diplôme', e.diploma, \
       'Permis bateau', e.boat_license, 'Date du permis bateau', to_char(e.boat_license_date, 'DD/MM/YYYY'), \
       'Permis hélicoptère', e.helicopter_license, \
       'Date du permis hélicoptère', to_char(e.helicopter_license_date, 'DD/MM/YYYY'), \
       'Compétences', e.competencies::json, 'Compte', u.discord_username) \
     FROM employees e LEFT JOIN grades g ON g.id = e.grade_id \
     LEFT JOIN users u ON u.id = e.account_user_id",
);
pub static GRADE: Entity = entity(
    ["a ajouté le grade", "a modifié le grade", "a supprimé le grade"],
    "SELECT id::text, name, json_build_object('Nom', name, 'Niveau', level, 'Couleur', color, \
       'Couleur deutéranopie', color_deuteranopia, 'Couleur tritanopie', color_tritanopia, \
       'Couleur protanopie', color_protanopia, \
       'Direction', is_direction, 'Essai', is_trial, 'Formation', is_training, \
       'Info Google Sheets', google_sheets_info_enabled, '~Droits', permissions) FROM grades",
);
pub static ACCOUNT: Entity = entity(
    ["a ajouté le compte", "a modifié le compte", "a supprimé le compte"],
    "SELECT u.id::text, coalesce(nullif(trim(concat_ws(' ', u.prenom_rp, u.nom_rp)), ''), u.discord_username), \
     json_build_object('Statut', CASE u.status WHEN 'active' THEN 'Actif' WHEN 'pending' THEN 'En attente' \
         ELSE 'Désactivé' END, \
       'Super-admin', u.is_super_admin, \
       'Rôles', (SELECT string_agg(r.name, ', ' ORDER BY r.name) FROM user_roles ur \
         JOIN roles r ON r.id = ur.role_id WHERE ur.user_id = u.id)) FROM users u",
);
pub static ROLE: Entity = entity(
    ["a ajouté le rôle", "a modifié le rôle", "a supprimé le rôle"],
    "SELECT id::text, name, json_build_object('Nom', name, 'Lecture seule', read_only, \
       '~Pages', pages, '~Droits', permissions) FROM roles",
);
pub static GROUP: Entity = entity(
    ["a ajouté le groupe", "a modifié le groupe", "a supprimé le groupe"],
    "SELECT id::text, name, json_build_object('Nom', name, 'Couleur', color) FROM affiliation_groups",
);
pub static INTERVENTION_STATUS: Entity = entity(
    [
        "a ajouté le statut d’intervention",
        "a modifié le statut d’intervention",
        "a supprimé le statut d’intervention",
    ],
    "SELECT id::text, label, json_build_object('Nom', label, 'Emoji', emoji, 'Couleur', color, \
       'Primo', is_primo) FROM intervention_statuses",
);
pub static LINK: Entity = entity(
    ["a ajouté le lien", "a modifié le lien", "a supprimé le lien"],
    "SELECT id::text, title, json_build_object('Titre', title, 'Adresse', url) FROM dispatch_links",
);
pub static API_KEY: Entity = entity(
    ["a créé la clé API", "a modifié la clé API", "a supprimé la clé API"],
    "SELECT id::text, name, json_build_object('Nom', name, 'Accès', \
       CASE WHEN scopes ? '*' THEN 'Tout' ELSE \
       (SELECT string_agg(s, ', ') FROM jsonb_array_elements_text(scopes) AS s) END) \
     FROM api_keys",
);
pub static SETTING: Entity = entity(
    ["a modifié le réglage"; 3],
    "SELECT k.key, k.label, json_build_object('Valeur', CASE s.value WHEN 'true' THEN 'Oui' \
       WHEN 'false' THEN 'Non' ELSE s.value END) \
     FROM (VALUES ('registration_open', 'Inscriptions ouvertes'), \
       ('storm_enabled', 'Tempête automatique'), ('storm_time', 'Heure de la Tempête'), \
       ('astreinte_alert_enabled', 'Alerte d’astreinte'), \
       ('astreinte_alert_delay_minutes', 'Délai de l’alerte d’astreinte (min)'), \
       ('astreinte_fin_alert_enabled', 'Alerte de fin d’astreinte'), \
       ('astreinte_fin_alert_delay_minutes', 'Délai de l’alerte de fin d’astreinte (min)'), \
       ('astreinte_to_fin_alert_enabled', 'Alerte de passage en fin d’astreinte'), \
       ('astreinte_to_fin_alert_delay_minutes', 'Délai du passage en fin d’astreinte (min)')) \
       AS k (key, label) LEFT JOIN application_settings s ON s.key = k.key",
);
pub static CALENDAR: Entity = entity(
    ["a ajouté le calendrier", "a modifié le calendrier", "a supprimé le calendrier"],
    "SELECT id::text, name, json_build_object('Nom', name, 'Couleur', color) FROM agenda_calendars",
);
