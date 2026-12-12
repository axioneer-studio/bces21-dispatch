-- Rapport d'autopsie : brouillon du formulaire, PDF généré dans les Documents.
-- Restriction des dossiers des Documents par rôles et pôles, en plus des grades.
-- Migration additive et idempotente.

-- --- Documents : restriction par rôles et par pôles -----------------------------

-- Listes JSON d'identifiants, comme `grade_ids` ; vides : pas de restriction
-- de ce côté. Un dossier est restreint dès qu'une des trois listes est remplie.
ALTER TABLE document_folders ADD COLUMN IF NOT EXISTS role_ids TEXT DEFAULT '[]' NOT NULL;
ALTER TABLE document_folders ADD COLUMN IF NOT EXISTS pole_ids TEXT DEFAULT '[]' NOT NULL;

-- --- Morgue : CID du défunt ---------------------------------------------------

ALTER TABLE morgue_entries ADD COLUMN IF NOT EXISTS cid VARCHAR(32) DEFAULT '' NOT NULL;

-- --- Rapports d'autopsie --------------------------------------------------------

CREATE TABLE IF NOT EXISTS autopsy_reports (
    id SERIAL PRIMARY KEY,
    morgue_entry_id INTEGER NOT NULL UNIQUE REFERENCES morgue_entries (id) ON DELETE CASCADE,
    -- Contenu du formulaire (voir `models::autopsy::AutopsyReportData`).
    data JSONB NOT NULL DEFAULT '{}'::jsonb,
    -- Capture de la carte (balise), objet privé du S3.
    map_object_key VARCHAR(255),
    map_content_type VARCHAR(120),
    -- Dernier PDF généré, rangé dans les Documents.
    document_id INTEGER REFERENCES documents (id) ON DELETE SET NULL,
    generated_at TIMESTAMP WITH TIME ZONE,
    generated_by_user_id INTEGER REFERENCES users (id) ON DELETE SET NULL,
    updated_by_user_id INTEGER REFERENCES users (id) ON DELETE SET NULL,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS ix_autopsy_reports_document_id ON autopsy_reports (document_id);
