-- Logs d'activité : toutes les actions du site hors tuiles, interventions, Tempêtes
-- et événements de l'Agenda (déjà dans leurs tables). Phrase affichée :
-- « logged_by verb label ». `action` : 'created', 'updated', 'deleted' ou 'event' ;
-- `changes` : [{field, from, to}] avec des libellés lisibles.
CREATE TABLE IF NOT EXISTS activity_logs (
    id SERIAL PRIMARY KEY,
    logged_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    logged_by TEXT NOT NULL,
    kind TEXT NOT NULL,
    action TEXT NOT NULL,
    verb TEXT NOT NULL,
    item_id TEXT,
    label TEXT NOT NULL,
    changes JSONB NOT NULL DEFAULT '[]'::jsonb
);
CREATE INDEX IF NOT EXISTS ix_activity_logs_kind_logged_at
    ON activity_logs (kind, logged_at DESC);
