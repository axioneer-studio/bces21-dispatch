-- Logs : interventions (créées, modifiées, supprimées) et changements de la
-- case Centrale. `target` : 'intervention' ou 'centrale' ; `action` : 'created',
-- 'updated' ou 'deleted' ; `changes` : [{field, from, to}] avec des libellés lisibles.
CREATE TABLE IF NOT EXISTS dispatch_slot_logs (
    id SERIAL PRIMARY KEY,
    logged_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    logged_by TEXT NOT NULL,
    target TEXT NOT NULL,
    action TEXT NOT NULL,
    slot_id INTEGER,
    slot_label TEXT NOT NULL,
    changes JSONB NOT NULL DEFAULT '[]'::jsonb
);
CREATE INDEX IF NOT EXISTS ix_dispatch_slot_logs_target_logged_at
    ON dispatch_slot_logs (target, logged_at DESC);
