-- Répa flotte : entreprises qui peuvent la faire (sans prix), entreprise de la
-- dernière répa (en-tête de la flotte du Dispatch) et historique (page Stock).
ALTER TABLE stock_companies ADD COLUMN IF NOT EXISTS fleet_repair BOOLEAN NOT NULL DEFAULT FALSE;
ALTER TABLE dispatch_state ADD COLUMN IF NOT EXISTS fleet_repaired_company TEXT;

CREATE TABLE IF NOT EXISTS fleet_repairs (
    id SERIAL PRIMARY KEY,
    company_id INTEGER REFERENCES stock_companies (id) ON DELETE SET NULL,
    company_name TEXT NOT NULL,
    repaired_by TEXT NOT NULL,
    removed_entries INTEGER NOT NULL DEFAULT 0,
    repaired_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS fleet_repairs_repaired_at_idx ON fleet_repairs (repaired_at DESC);
