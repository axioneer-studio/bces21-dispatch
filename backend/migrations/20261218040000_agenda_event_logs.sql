-- Logs : événements de l'Agenda créés, modifiés ou supprimés (les anniversaires,
-- automatiques, ne sont pas des événements enregistrés). Les libellés sont figés
-- au moment du log ; `changes` : [{field, from, to}].
CREATE TABLE IF NOT EXISTS agenda_event_logs (
    id SERIAL PRIMARY KEY,
    logged_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    logged_by TEXT NOT NULL,
    action TEXT NOT NULL,
    event_id INTEGER,
    event_title TEXT NOT NULL,
    calendar_name TEXT,
    period TEXT NOT NULL,
    changes JSONB NOT NULL DEFAULT '[]'::jsonb
);
CREATE INDEX IF NOT EXISTS ix_agenda_event_logs_logged_at
    ON agenda_event_logs (logged_at DESC);
