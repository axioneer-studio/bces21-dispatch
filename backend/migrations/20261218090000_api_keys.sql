-- Clés API (Administration › Clés API) : lecture seule, par partie du site.
-- Seule l'empreinte SHA-256 de la clé est gardée ; `prefix` sert à la
-- reconnaître. `scopes` : parties du site, ou `["*"]` pour tout.
CREATE TABLE IF NOT EXISTS api_keys (
    id SERIAL PRIMARY KEY,
    name TEXT NOT NULL,
    prefix TEXT NOT NULL,
    digest TEXT NOT NULL UNIQUE,
    scopes JSONB NOT NULL,
    created_by TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_used_at TIMESTAMPTZ
);
