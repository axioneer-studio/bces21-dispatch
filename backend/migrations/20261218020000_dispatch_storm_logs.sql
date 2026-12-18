-- Logs : Tempêtes du Dispatch (manuelles ou automatiques).
-- `triggered_by` vide = Tempête automatique ; `people` = personnes retirées
-- de leur case, noms figés au moment de la Tempête.
CREATE TABLE IF NOT EXISTS dispatch_storm_logs (
    id SERIAL PRIMARY KEY,
    triggered_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    triggered_by TEXT,
    people TEXT[] NOT NULL DEFAULT '{}',
    with_interventions BOOLEAN NOT NULL DEFAULT false,
    deleted_interventions INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS ix_dispatch_storm_logs_triggered_at ON dispatch_storm_logs (triggered_at DESC);
