-- Schéma de référence de BCES Dispatch.
--
-- Migration entièrement idempotente : sur une base créée par l'ancienne API
-- Python (SQLAlchemy create_all + ALTER au démarrage), elle n'ajoute que ce
-- qui manque ; sur une base vide, elle crée tout le schéma. Elle ne supprime
-- ni table, ni colonne, ni donnée.

-- --- Comptes ---------------------------------------------------------------

CREATE TABLE IF NOT EXISTS roles (
    id SERIAL PRIMARY KEY,
    name VARCHAR(64) NOT NULL UNIQUE,
    pages TEXT NOT NULL DEFAULT '[]',
    permissions TEXT NOT NULL DEFAULT '[]',
    read_only BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);
ALTER TABLE roles ADD COLUMN IF NOT EXISTS permissions TEXT DEFAULT '[]' NOT NULL;
ALTER TABLE roles ADD COLUMN IF NOT EXISTS read_only BOOLEAN DEFAULT FALSE NOT NULL;

CREATE TABLE IF NOT EXISTS users (
    id SERIAL PRIMARY KEY,
    discord_id VARCHAR(32) NOT NULL,
    discord_username VARCHAR(64) NOT NULL,
    discord_avatar VARCHAR(128),
    prenom_rp VARCHAR(32),
    nom_rp VARCHAR(32),
    phone VARCHAR(20),
    profile_message VARCHAR(255),
    status VARCHAR(16) NOT NULL DEFAULT 'active',
    competencies TEXT NOT NULL DEFAULT '[]',
    is_super_admin BOOLEAN NOT NULL DEFAULT FALSE,
    super_admin_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    rp_name_deadline TIMESTAMP WITH TIME ZONE,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP,
    last_login_at TIMESTAMP WITH TIME ZONE
);
ALTER TABLE users ADD COLUMN IF NOT EXISTS phone VARCHAR(20);
ALTER TABLE users ADD COLUMN IF NOT EXISTS status VARCHAR(16) DEFAULT 'active' NOT NULL;
ALTER TABLE users ADD COLUMN IF NOT EXISTS competencies TEXT DEFAULT '[]' NOT NULL;
ALTER TABLE users ADD COLUMN IF NOT EXISTS is_super_admin BOOLEAN DEFAULT FALSE NOT NULL;
ALTER TABLE users ADD COLUMN IF NOT EXISTS super_admin_enabled BOOLEAN DEFAULT TRUE NOT NULL;
ALTER TABLE users ADD COLUMN IF NOT EXISTS profile_message VARCHAR(255);
CREATE UNIQUE INDEX IF NOT EXISTS ix_users_discord_id ON users (discord_id);
CREATE INDEX IF NOT EXISTS ix_users_status ON users (status);
CREATE INDEX IF NOT EXISTS ix_users_rp_deadline ON users (rp_name_deadline);

CREATE TABLE IF NOT EXISTS user_roles (
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    role_id INTEGER NOT NULL REFERENCES roles (id) ON DELETE CASCADE,
    PRIMARY KEY (user_id, role_id)
);

CREATE TABLE IF NOT EXISTS application_settings (
    key VARCHAR(64) PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS revoked_sessions (
    token_hash VARCHAR(64) PRIMARY KEY,
    expires_at TIMESTAMP WITH TIME ZONE NOT NULL
);
CREATE INDEX IF NOT EXISTS ix_revoked_sessions_expires_at ON revoked_sessions (expires_at);

CREATE TABLE IF NOT EXISTS user_avatar_objects (
    user_id INTEGER PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    object_key VARCHAR(255) NOT NULL,
    content_type VARCHAR(32) NOT NULL,
    updated_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);

-- --- Employés et grades -----------------------------------------------------

CREATE TABLE IF NOT EXISTS grades (
    id SERIAL PRIMARY KEY,
    name VARCHAR(64) NOT NULL UNIQUE,
    level INTEGER NOT NULL,
    color VARCHAR(7) NOT NULL DEFAULT '#46996d',
    permissions TEXT NOT NULL DEFAULT '[]',
    is_direction BOOLEAN NOT NULL DEFAULT FALSE,
    google_sheets_info_enabled BOOLEAN NOT NULL DEFAULT FALSE,
    is_trial BOOLEAN NOT NULL DEFAULT FALSE,
    is_training BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);
ALTER TABLE grades ADD COLUMN IF NOT EXISTS color VARCHAR(7) DEFAULT '#46996d' NOT NULL;
ALTER TABLE grades ADD COLUMN IF NOT EXISTS is_direction BOOLEAN DEFAULT FALSE NOT NULL;
ALTER TABLE grades ADD COLUMN IF NOT EXISTS google_sheets_info_enabled BOOLEAN DEFAULT FALSE NOT NULL;
ALTER TABLE grades ADD COLUMN IF NOT EXISTS is_trial BOOLEAN DEFAULT FALSE NOT NULL;
ALTER TABLE grades ADD COLUMN IF NOT EXISTS is_training BOOLEAN DEFAULT FALSE NOT NULL;
CREATE INDEX IF NOT EXISTS ix_grades_level ON grades (level);

CREATE TABLE IF NOT EXISTS employees (
    id SERIAL PRIMARY KEY,
    first_name VARCHAR(64) NOT NULL,
    last_name VARCHAR(64) NOT NULL DEFAULT '',
    display_name VARCHAR(32),
    astreinte_validated BOOLEAN NOT NULL DEFAULT FALSE,
    phone VARCHAR(20),
    email VARCHAR(254),
    arrival_date DATE,
    gender VARCHAR(12),
    birth_date DATE,
    diploma BOOLEAN NOT NULL DEFAULT FALSE,
    boat_license BOOLEAN NOT NULL DEFAULT FALSE,
    boat_license_date DATE,
    helicopter_license BOOLEAN NOT NULL DEFAULT FALSE,
    helicopter_license_date DATE,
    competencies TEXT NOT NULL DEFAULT '[]',
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    is_temporary BOOLEAN NOT NULL DEFAULT FALSE,
    account_user_id INTEGER UNIQUE REFERENCES users (id) ON DELETE SET NULL,
    grade_id INTEGER REFERENCES grades (id) ON DELETE SET NULL,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);
ALTER TABLE employees ADD COLUMN IF NOT EXISTS grade_id INTEGER REFERENCES grades (id) ON DELETE SET NULL;
ALTER TABLE employees ADD COLUMN IF NOT EXISTS email VARCHAR(254);
ALTER TABLE employees ADD COLUMN IF NOT EXISTS arrival_date DATE;
ALTER TABLE employees ADD COLUMN IF NOT EXISTS gender VARCHAR(12);
ALTER TABLE employees ADD COLUMN IF NOT EXISTS birth_date DATE;
ALTER TABLE employees ADD COLUMN IF NOT EXISTS diploma BOOLEAN DEFAULT FALSE NOT NULL;
ALTER TABLE employees ADD COLUMN IF NOT EXISTS boat_license BOOLEAN DEFAULT FALSE NOT NULL;
ALTER TABLE employees ADD COLUMN IF NOT EXISTS boat_license_date DATE;
ALTER TABLE employees ADD COLUMN IF NOT EXISTS helicopter_license BOOLEAN DEFAULT FALSE NOT NULL;
ALTER TABLE employees ADD COLUMN IF NOT EXISTS helicopter_license_date DATE;
ALTER TABLE employees ADD COLUMN IF NOT EXISTS display_name VARCHAR(32);
ALTER TABLE employees ADD COLUMN IF NOT EXISTS astreinte_validated BOOLEAN DEFAULT FALSE NOT NULL;
ALTER TABLE employees ADD COLUMN IF NOT EXISTS is_temporary BOOLEAN DEFAULT FALSE NOT NULL;
CREATE INDEX IF NOT EXISTS ix_employees_grade_id ON employees (grade_id);

-- --- Dispatch ---------------------------------------------------------------

CREATE TABLE IF NOT EXISTS dispatch_slots (
    id SERIAL PRIMARY KEY,
    kind VARCHAR(32) NOT NULL,
    title VARCHAR(64),
    status VARCHAR(32),
    zip_code VARCHAR(16),
    consultation_room VARCHAR(32),
    location VARCHAR(64),
    type_label VARCHAR(32),
    "order" INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);
ALTER TABLE dispatch_slots ADD COLUMN IF NOT EXISTS consultation_room VARCHAR(32);
CREATE INDEX IF NOT EXISTS ix_dispatch_slots_kind ON dispatch_slots (kind);

CREATE TABLE IF NOT EXISTS dispatch_employee_assignments (
    id SERIAL PRIMARY KEY,
    slot_id INTEGER NOT NULL REFERENCES dispatch_slots (id) ON DELETE CASCADE,
    employee_id INTEGER NOT NULL REFERENCES employees (id) ON DELETE CASCADE,
    "order" INTEGER NOT NULL DEFAULT 0,
    astreinte_fin_from_astreinte BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT uq_dispatch_employee_assignments_employee UNIQUE (employee_id)
);
ALTER TABLE dispatch_employee_assignments
    ADD COLUMN IF NOT EXISTS astreinte_fin_from_astreinte BOOLEAN DEFAULT FALSE NOT NULL;
CREATE INDEX IF NOT EXISTS ix_dispatch_employee_assignments_slot_id ON dispatch_employee_assignments (slot_id);
CREATE INDEX IF NOT EXISTS ix_dispatch_employee_assignments_employee_id ON dispatch_employee_assignments (employee_id);

CREATE TABLE IF NOT EXISTS dispatch_radios (
    id SERIAL PRIMARY KEY,
    serial VARCHAR(16) NOT NULL DEFAULT '',
    doctor_id INTEGER REFERENCES users (id) ON DELETE SET NULL,
    employee_id INTEGER REFERENCES employees (id) ON DELETE SET NULL,
    is_on BOOLEAN NOT NULL DEFAULT FALSE,
    is_loading BOOLEAN NOT NULL DEFAULT FALSE,
    is_direction BOOLEAN NOT NULL DEFAULT FALSE,
    "order" INTEGER NOT NULL DEFAULT 0,
    updated_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);
ALTER TABLE dispatch_radios ADD COLUMN IF NOT EXISTS employee_id INTEGER REFERENCES employees (id) ON DELETE SET NULL;
CREATE INDEX IF NOT EXISTS ix_dispatch_radios_is_direction ON dispatch_radios (is_direction);

CREATE TABLE IF NOT EXISTS dispatch_state (
    id SERIAL PRIMARY KEY,
    hospital_status VARCHAR(16) NOT NULL DEFAULT 'ouvert',
    lses_status VARCHAR(16) NOT NULL DEFAULT 'ferme',
    safd_status VARCHAR(16) NOT NULL DEFAULT 'disponible',
    freq_bces VARCHAR(16),
    freq_shared VARCHAR(16),
    radio_codes TEXT NOT NULL DEFAULT '',
    updated_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);

-- Anciennes fréquences (freq_147 / freq_570) : renommées, sans perte.
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM information_schema.columns
               WHERE table_schema = current_schema() AND table_name = 'dispatch_state' AND column_name = 'freq_147')
       AND NOT EXISTS (SELECT 1 FROM information_schema.columns
               WHERE table_schema = current_schema() AND table_name = 'dispatch_state' AND column_name = 'freq_bces') THEN
        ALTER TABLE dispatch_state RENAME COLUMN freq_147 TO freq_bces;
    END IF;
    IF EXISTS (SELECT 1 FROM information_schema.columns
               WHERE table_schema = current_schema() AND table_name = 'dispatch_state' AND column_name = 'freq_570')
       AND NOT EXISTS (SELECT 1 FROM information_schema.columns
               WHERE table_schema = current_schema() AND table_name = 'dispatch_state' AND column_name = 'freq_shared') THEN
        ALTER TABLE dispatch_state RENAME COLUMN freq_570 TO freq_shared;
    END IF;
END $$;
ALTER TABLE dispatch_state ADD COLUMN IF NOT EXISTS freq_bces VARCHAR(16);
ALTER TABLE dispatch_state ADD COLUMN IF NOT EXISTS freq_shared VARCHAR(16);
ALTER TABLE dispatch_state ALTER COLUMN freq_bces DROP DEFAULT;
ALTER TABLE dispatch_state ALTER COLUMN freq_bces DROP NOT NULL;
ALTER TABLE dispatch_state ALTER COLUMN freq_shared DROP DEFAULT;
ALTER TABLE dispatch_state ALTER COLUMN freq_shared DROP NOT NULL;

-- Anciennes fréquences des radios : plus utilisées. Elles ne sont pas
-- supprimées (aucune migration destructive automatique) ; elles deviennent
-- seulement facultatives pour ne pas bloquer l'ajout d'une radio.
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM information_schema.columns
               WHERE table_schema = current_schema() AND table_name = 'dispatch_radios' AND column_name = 'frequency') THEN
        ALTER TABLE dispatch_radios ALTER COLUMN frequency DROP NOT NULL;
    END IF;
    IF EXISTS (SELECT 1 FROM information_schema.columns
               WHERE table_schema = current_schema() AND table_name = 'dispatch_radios' AND column_name = 'common_frequency') THEN
        ALTER TABLE dispatch_radios ALTER COLUMN common_frequency DROP NOT NULL;
    END IF;
END $$;

CREATE TABLE IF NOT EXISTS dispatch_notes (
    id SERIAL PRIMARY KEY,
    content TEXT NOT NULL DEFAULT '',
    updated_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);

-- --- Agenda -----------------------------------------------------------------

CREATE TABLE IF NOT EXISTS agenda_calendars (
    id SERIAL PRIMARY KEY,
    name VARCHAR(60) NOT NULL,
    color VARCHAR(16) NOT NULL DEFAULT '#58ad7b',
    position INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS agenda_events (
    id SERIAL PRIMARY KEY,
    calendar_id INTEGER REFERENCES agenda_calendars (id) ON DELETE CASCADE,
    title VARCHAR(120) NOT NULL,
    starts_at TIMESTAMP WITH TIME ZONE NOT NULL,
    ends_at TIMESTAMP WITH TIME ZONE,
    all_day BOOLEAN NOT NULL DEFAULT FALSE,
    location VARCHAR(255),
    description TEXT,
    color VARCHAR(16) NOT NULL DEFAULT '#46996d',
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);
ALTER TABLE agenda_events ADD COLUMN IF NOT EXISTS all_day BOOLEAN DEFAULT FALSE NOT NULL;
ALTER TABLE agenda_events ADD COLUMN IF NOT EXISTS location VARCHAR(255);
ALTER TABLE agenda_events ADD COLUMN IF NOT EXISTS calendar_id INTEGER REFERENCES agenda_calendars (id) ON DELETE CASCADE;
CREATE INDEX IF NOT EXISTS ix_agenda_events_calendar_id ON agenda_events (calendar_id);
CREATE INDEX IF NOT EXISTS ix_agenda_events_starts_at ON agenda_events (starts_at);

-- --- Flotte -----------------------------------------------------------------

CREATE TABLE IF NOT EXISTS vehicles (
    id SERIAL PRIMARY KEY,
    name VARCHAR(64) NOT NULL,
    plate VARCHAR(16),
    model VARCHAR(64),
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);
ALTER TABLE vehicles ADD COLUMN IF NOT EXISTS model VARCHAR(64);

CREATE TABLE IF NOT EXISTS parking_spots (
    id SERIAL PRIMARY KEY,
    name VARCHAR(64) NOT NULL UNIQUE,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS dispatch_fleet_entries (
    id SERIAL PRIMARY KEY,
    vehicle_id INTEGER REFERENCES vehicles (id) ON DELETE SET NULL,
    location VARCHAR(64) NOT NULL DEFAULT '',
    note VARCHAR(500) NOT NULL DEFAULT '',
    "order" INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS ix_dispatch_fleet_entries_vehicle_id ON dispatch_fleet_entries (vehicle_id);

-- --- Hôpital et morgue --------------------------------------------------------

CREATE TABLE IF NOT EXISTS hospital_rooms (
    id SERIAL PRIMARY KEY,
    name VARCHAR(64) NOT NULL UNIQUE,
    "order" INTEGER NOT NULL DEFAULT 0,
    is_place BOOLEAN NOT NULL DEFAULT FALSE,
    is_consultation BOOLEAN NOT NULL DEFAULT FALSE,
    color VARCHAR(7),
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);
ALTER TABLE hospital_rooms ADD COLUMN IF NOT EXISTS is_place BOOLEAN DEFAULT FALSE NOT NULL;
ALTER TABLE hospital_rooms ADD COLUMN IF NOT EXISTS is_consultation BOOLEAN DEFAULT FALSE NOT NULL;
ALTER TABLE hospital_rooms ADD COLUMN IF NOT EXISTS color VARCHAR(7);

CREATE TABLE IF NOT EXISTS hospital_beds (
    id SERIAL PRIMARY KEY,
    room_id INTEGER NOT NULL REFERENCES hospital_rooms (id) ON DELETE CASCADE,
    label VARCHAR(32) NOT NULL,
    is_place BOOLEAN NOT NULL DEFAULT FALSE,
    is_consultation BOOLEAN NOT NULL DEFAULT FALSE,
    color VARCHAR(7),
    patient_name VARCHAR(120),
    assigned_by VARCHAR(120),
    accident VARCHAR(200) NOT NULL DEFAULT '',
    arrival_date DATE,
    care_done BOOLEAN NOT NULL DEFAULT FALSE,
    police_status VARCHAR(16) NOT NULL DEFAULT 'none',
    reason VARCHAR(64) NOT NULL DEFAULT '',
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);
ALTER TABLE hospital_beds ADD COLUMN IF NOT EXISTS is_place BOOLEAN DEFAULT FALSE NOT NULL;
ALTER TABLE hospital_beds ADD COLUMN IF NOT EXISTS is_consultation BOOLEAN DEFAULT FALSE NOT NULL;
ALTER TABLE hospital_beds ADD COLUMN IF NOT EXISTS assigned_by VARCHAR(120);
ALTER TABLE hospital_beds ADD COLUMN IF NOT EXISTS color VARCHAR(7);
CREATE INDEX IF NOT EXISTS ix_hospital_beds_room_id ON hospital_beds (room_id);

CREATE TABLE IF NOT EXISTS hospital_bed_reasons (
    id SERIAL PRIMARY KEY,
    name VARCHAR(64) NOT NULL UNIQUE,
    color VARCHAR(7),
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);
ALTER TABLE hospital_bed_reasons ADD COLUMN IF NOT EXISTS color VARCHAR(7);

CREATE TABLE IF NOT EXISTS morgue_entries (
    id SERIAL PRIMARY KEY,
    death_date DATE NOT NULL,
    identity VARCHAR(120) NOT NULL DEFAULT '',
    affiliation VARCHAR(64) NOT NULL DEFAULT '',
    info_shareable BOOLEAN NOT NULL DEFAULT FALSE,
    autopsy_done BOOLEAN NOT NULL DEFAULT FALSE,
    examiner_id INTEGER REFERENCES employees (id) ON DELETE SET NULL,
    emergency_contacts VARCHAR(500) NOT NULL DEFAULT '',
    recoverable BOOLEAN NOT NULL DEFAULT FALSE,
    incinerated_at TIMESTAMP WITH TIME ZONE,
    coffined_at TIMESTAMP WITH TIME ZONE,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);
ALTER TABLE morgue_entries ADD COLUMN IF NOT EXISTS coffined_at TIMESTAMP WITH TIME ZONE;
CREATE INDEX IF NOT EXISTS ix_morgue_entries_death_date ON morgue_entries (death_date);

-- --- Statuts, groupes, crise --------------------------------------------------

CREATE TABLE IF NOT EXISTS intervention_statuses (
    id SERIAL PRIMARY KEY,
    key VARCHAR(32) NOT NULL UNIQUE,
    label VARCHAR(64) NOT NULL,
    emoji VARCHAR(16) NOT NULL DEFAULT '',
    color VARCHAR(7),
    is_primo BOOLEAN NOT NULL DEFAULT FALSE,
    kind VARCHAR(16) NOT NULL DEFAULT 'status',
    "order" INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);
-- La colonne `kind` est ajoutée au démarrage par l'API (database::bootstrap),
-- qui range alors les lieux d'origine parmi les lieux.

CREATE TABLE IF NOT EXISTS affiliation_groups (
    id SERIAL PRIMARY KEY,
    name VARCHAR(64) NOT NULL UNIQUE,
    color VARCHAR(7),
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);
ALTER TABLE affiliation_groups ADD COLUMN IF NOT EXISTS color VARCHAR(7);

CREATE TABLE IF NOT EXISTS crisis_state (
    id SERIAL PRIMARY KEY,
    zip_code VARCHAR(16),
    slot_id INTEGER REFERENCES dispatch_slots (id) ON DELETE SET NULL
);

CREATE TABLE IF NOT EXISTS crisis_members (
    employee_id INTEGER PRIMARY KEY REFERENCES employees (id) ON DELETE CASCADE,
    is_primo BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS crisis_victims (
    id SERIAL PRIMARY KEY,
    full_name VARCHAR(120) NOT NULL DEFAULT '',
    affiliation VARCHAR(64) NOT NULL DEFAULT '',
    coma BOOLEAN NOT NULL DEFAULT FALSE,
    severe BOOLEAN NOT NULL DEFAULT FALSE,
    unconscious BOOLEAN NOT NULL DEFAULT FALSE,
    injuries VARCHAR(500) NOT NULL DEFAULT '',
    repatriating_doctor VARCHAR(120) NOT NULL DEFAULT '',
    treating_doctor VARCHAR(120) NOT NULL DEFAULT '',
    arrived_at TIMESTAMP WITH TIME ZONE,
    care_done BOOLEAN NOT NULL DEFAULT FALSE,
    channel_added BOOLEAN NOT NULL DEFAULT FALSE,
    bed_id INTEGER REFERENCES hospital_beds (id) ON DELETE SET NULL,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);

-- --- Formations -----------------------------------------------------------------

CREATE TABLE IF NOT EXISTS trainings (
    id SERIAL PRIMARY KEY,
    name VARCHAR(64) NOT NULL,
    emoji VARCHAR(16) UNIQUE,
    kind VARCHAR(16) NOT NULL DEFAULT 'general',
    category VARCHAR(16) NOT NULL DEFAULT 'pole',
    permissions TEXT NOT NULL DEFAULT '[]',
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);
ALTER TABLE trainings ADD COLUMN IF NOT EXISTS permissions TEXT DEFAULT '[]' NOT NULL;
ALTER TABLE trainings ADD COLUMN IF NOT EXISTS category VARCHAR(16) DEFAULT 'pole' NOT NULL;
ALTER TABLE trainings ALTER COLUMN emoji DROP NOT NULL;

CREATE TABLE IF NOT EXISTS training_members (
    training_id INTEGER NOT NULL REFERENCES trainings (id) ON DELETE CASCADE,
    employee_id INTEGER NOT NULL REFERENCES employees (id) ON DELETE CASCADE,
    status VARCHAR(16) NOT NULL,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (training_id, employee_id)
);

CREATE TABLE IF NOT EXISTS intern_modules (
    id SERIAL PRIMARY KEY,
    category VARCHAR(16) NOT NULL,
    name VARCHAR(64) NOT NULL,
    emoji VARCHAR(16) UNIQUE,
    is_required BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);
ALTER TABLE intern_modules ADD COLUMN IF NOT EXISTS is_required BOOLEAN DEFAULT FALSE NOT NULL;

CREATE TABLE IF NOT EXISTS intern_questions (
    id SERIAL PRIMARY KEY,
    question TEXT NOT NULL,
    answer TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS intern_simulation_criteria (
    id SERIAL PRIMARY KEY,
    stage VARCHAR(16) NOT NULL,
    key VARCHAR(32) NOT NULL,
    label VARCHAR(64) NOT NULL,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (stage, key)
);
CREATE INDEX IF NOT EXISTS ix_intern_simulation_criteria_stage ON intern_simulation_criteria (stage);

CREATE TABLE IF NOT EXISTS intern_records (
    employee_id INTEGER PRIMARY KEY REFERENCES employees (id) ON DELETE CASCADE,
    notes TEXT NOT NULL DEFAULT '',
    simulation TEXT NOT NULL DEFAULT '{}',
    resident_simulation TEXT NOT NULL DEFAULT '{}',
    resident_at TIMESTAMP WITH TIME ZONE,
    previous_grade_id INTEGER REFERENCES grades (id) ON DELETE SET NULL,
    completed_at TIMESTAMP WITH TIME ZONE,
    completed_from_grade_id INTEGER REFERENCES grades (id) ON DELETE SET NULL,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS intern_mentors (
    intern_id INTEGER NOT NULL REFERENCES employees (id) ON DELETE CASCADE,
    mentor_id INTEGER NOT NULL REFERENCES employees (id) ON DELETE CASCADE,
    PRIMARY KEY (intern_id, mentor_id)
);

CREATE TABLE IF NOT EXISTS intern_module_levels (
    employee_id INTEGER NOT NULL REFERENCES employees (id) ON DELETE CASCADE,
    module_id INTEGER NOT NULL REFERENCES intern_modules (id) ON DELETE CASCADE,
    level INTEGER NOT NULL,
    PRIMARY KEY (employee_id, module_id)
);

CREATE TABLE IF NOT EXISTS intern_answers (
    employee_id INTEGER NOT NULL REFERENCES employees (id) ON DELETE CASCADE,
    question_id INTEGER NOT NULL REFERENCES intern_questions (id) ON DELETE CASCADE,
    PRIMARY KEY (employee_id, question_id)
);

-- --- Stock ----------------------------------------------------------------------

CREATE TABLE IF NOT EXISTS stock_companies (
    id SERIAL PRIMARY KEY,
    name VARCHAR(80) NOT NULL UNIQUE,
    logo_url VARCHAR(500) NOT NULL DEFAULT '',
    orderable BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS stock_price_groups (
    id SERIAL PRIMARY KEY,
    name VARCHAR(80) NOT NULL UNIQUE,
    threshold INTEGER NOT NULL DEFAULT 100
);

CREATE TABLE IF NOT EXISTS stock_items (
    id SERIAL PRIMARY KEY,
    location VARCHAR(16) NOT NULL,
    position INTEGER NOT NULL DEFAULT 0,
    name VARCHAR(120) NOT NULL,
    emoji VARCHAR(16) NOT NULL DEFAULT '',
    image_url VARCHAR(500) NOT NULL DEFAULT '',
    unit_price FLOAT NOT NULL DEFAULT 0,
    unit_weight FLOAT NOT NULL DEFAULT 0,
    base_stock INTEGER NOT NULL DEFAULT 0,
    current_stock INTEGER NOT NULL DEFAULT 0,
    out_of_stock BOOLEAN NOT NULL DEFAULT FALSE,
    is_blood BOOLEAN NOT NULL DEFAULT FALSE,
    price_group_id INTEGER REFERENCES stock_price_groups (id) ON DELETE SET NULL,
    bulk_price FLOAT NOT NULL DEFAULT 0,
    day_price FLOAT NOT NULL DEFAULT 0,
    day_price_days VARCHAR(20) NOT NULL DEFAULT '',
    updated_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);
ALTER TABLE stock_items ADD COLUMN IF NOT EXISTS is_blood BOOLEAN DEFAULT FALSE NOT NULL;
ALTER TABLE stock_items ADD COLUMN IF NOT EXISTS price_group_id INTEGER REFERENCES stock_price_groups (id) ON DELETE SET NULL;
ALTER TABLE stock_items ADD COLUMN IF NOT EXISTS bulk_price FLOAT DEFAULT 0 NOT NULL;
ALTER TABLE stock_items ADD COLUMN IF NOT EXISTS day_price FLOAT DEFAULT 0 NOT NULL;
ALTER TABLE stock_items ADD COLUMN IF NOT EXISTS day_price_days VARCHAR(20) DEFAULT '' NOT NULL;
ALTER TABLE stock_items ADD COLUMN IF NOT EXISTS emoji VARCHAR(16) DEFAULT '' NOT NULL;
CREATE INDEX IF NOT EXISTS ix_stock_items_location ON stock_items (location);

CREATE TABLE IF NOT EXISTS stock_item_companies (
    item_id INTEGER NOT NULL REFERENCES stock_items (id) ON DELETE CASCADE,
    company_id INTEGER NOT NULL REFERENCES stock_companies (id) ON DELETE CASCADE,
    PRIMARY KEY (item_id, company_id)
);

CREATE TABLE IF NOT EXISTS stock_locations (
    key VARCHAR(16) PRIMARY KEY,
    capacity_kg FLOAT NOT NULL DEFAULT 0,
    updated_at TIMESTAMP WITH TIME ZONE,
    updated_by VARCHAR(120) NOT NULL DEFAULT ''
);

CREATE TABLE IF NOT EXISTS blood_bag_batches (
    id SERIAL PRIMARY KEY,
    expires_on DATE NOT NULL,
    quantity INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS ix_blood_bag_batches_expires_on ON blood_bag_batches (expires_on);

CREATE TABLE IF NOT EXISTS blood_bag_settings (
    id SERIAL PRIMARY KEY,
    window_start DATE,
    destroyer_company_id INTEGER REFERENCES stock_companies (id) ON DELETE SET NULL,
    price_per_bag FLOAT NOT NULL DEFAULT 100,
    donation_threshold INTEGER NOT NULL DEFAULT 140
);
ALTER TABLE blood_bag_settings ADD COLUMN IF NOT EXISTS donation_threshold INTEGER DEFAULT 140 NOT NULL;

CREATE TABLE IF NOT EXISTS blood_bag_destructions (
    id SERIAL PRIMARY KEY,
    company_id INTEGER REFERENCES stock_companies (id) ON DELETE SET NULL,
    company_name VARCHAR(80) NOT NULL,
    quantity INTEGER NOT NULL,
    unit_price FLOAT NOT NULL DEFAULT 0,
    destroyed_by VARCHAR(120) NOT NULL DEFAULT '',
    status VARCHAR(16) NOT NULL DEFAULT 'pending',
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS ix_blood_bag_destructions_created_at ON blood_bag_destructions (created_at);

CREATE TABLE IF NOT EXISTS stock_company_orders (
    id SERIAL PRIMARY KEY,
    company_id INTEGER REFERENCES stock_companies (id) ON DELETE SET NULL,
    company_name VARCHAR(80) NOT NULL,
    ordered_by VARCHAR(120) NOT NULL DEFAULT '',
    status VARCHAR(16) NOT NULL DEFAULT 'pending',
    lines TEXT NOT NULL DEFAULT '[]',
    total_price FLOAT NOT NULL DEFAULT 0,
    total_weight FLOAT NOT NULL DEFAULT 0,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS ix_stock_company_orders_company_id ON stock_company_orders (company_id);
CREATE INDEX IF NOT EXISTS ix_stock_company_orders_created_at ON stock_company_orders (created_at);

-- --- Documents -----------------------------------------------------------------

CREATE TABLE IF NOT EXISTS document_folders (
    id SERIAL PRIMARY KEY,
    name VARCHAR(120) NOT NULL,
    parent_id INTEGER REFERENCES document_folders (id) ON DELETE CASCADE,
    created_by_user_id INTEGER REFERENCES users (id) ON DELETE SET NULL,
    grade_ids TEXT NOT NULL DEFAULT '[]',
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);
ALTER TABLE document_folders ADD COLUMN IF NOT EXISTS grade_ids TEXT DEFAULT '[]' NOT NULL;
CREATE INDEX IF NOT EXISTS ix_document_folders_parent_id ON document_folders (parent_id);

CREATE TABLE IF NOT EXISTS documents (
    id SERIAL PRIMARY KEY,
    folder_id INTEGER REFERENCES document_folders (id) ON DELETE CASCADE,
    name VARCHAR(200) NOT NULL,
    object_key VARCHAR(255) NOT NULL UNIQUE,
    content_type VARCHAR(120) NOT NULL DEFAULT 'application/octet-stream',
    size INTEGER NOT NULL DEFAULT 0,
    search_text TEXT NOT NULL DEFAULT '',
    content_text TEXT NOT NULL DEFAULT '',
    content_indexed BOOLEAN NOT NULL DEFAULT FALSE,
    ocr_pending BOOLEAN NOT NULL DEFAULT FALSE,
    created_by_user_id INTEGER REFERENCES users (id) ON DELETE SET NULL,
    updated_by_user_id INTEGER REFERENCES users (id) ON DELETE SET NULL,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);
ALTER TABLE documents ADD COLUMN IF NOT EXISTS content_text TEXT DEFAULT '' NOT NULL;
CREATE INDEX IF NOT EXISTS ix_documents_folder_id ON documents (folder_id);
-- La colonne `ocr_pending` et les index d'unicité des noms sont posés au
-- démarrage (database::bootstrap) : la première fois, les fichiers déjà
-- envoyés sont marqués pour l'OCR, et un doublon existant n'empêche pas l'API
-- de démarrer.
