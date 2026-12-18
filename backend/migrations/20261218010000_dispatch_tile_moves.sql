-- Logs : déplacements des tuiles du Dispatch (qui, quand, de où à où).
-- Les noms sont figés au moment du déplacement : une case ou un compte
-- supprimé plus tard reste lisible dans l'historique.
CREATE TABLE IF NOT EXISTS dispatch_tile_moves (
    id SERIAL PRIMARY KEY,
    moved_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    moved_by TEXT NOT NULL,
    employee_id INTEGER,
    employee_name TEXT NOT NULL,
    from_label TEXT,
    to_label TEXT
);
CREATE INDEX IF NOT EXISTS ix_dispatch_tile_moves_moved_at ON dispatch_tile_moves (moved_at DESC);
