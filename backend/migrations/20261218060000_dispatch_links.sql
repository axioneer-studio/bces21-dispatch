-- Liens importants du Dispatch (bouton globe de la prise de note, gérés dans
-- Administration › Liens). `logo` : icône du site récupérée automatiquement,
-- en PNG (NULL = introuvable).
CREATE TABLE IF NOT EXISTS dispatch_links (
    id SERIAL PRIMARY KEY,
    title TEXT NOT NULL,
    url TEXT NOT NULL,
    logo BYTEA,
    logo_version INTEGER NOT NULL DEFAULT 0,
    "order" INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
