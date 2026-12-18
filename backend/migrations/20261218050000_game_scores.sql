-- Jeux cachés : meilleur score de chaque compte, par jeu. Au Démineur, `score` est
-- un temps en secondes (le plus petit gagne).
CREATE TABLE IF NOT EXISTS game_scores (
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    game TEXT NOT NULL,
    score INTEGER NOT NULL,
    achieved_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (game, user_id)
);
CREATE INDEX IF NOT EXISTS ix_game_scores_user_id ON game_scores (user_id);
