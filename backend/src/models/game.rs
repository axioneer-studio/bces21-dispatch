//! Jeux cachés : meilleur score de chaque compte.

use sqlx::{FromRow, PgExecutor};

/// Jeu, ou niveau du Démineur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Game {
    pub key: &'static str,
    /// Score en secondes : le plus petit gagne.
    pub timed: bool,
}

const GAMES: [Game; 5] = [
    Game {
        key: "cargo",
        timed: false,
    },
    Game {
        key: "snake",
        timed: false,
    },
    Game {
        key: "mines-small",
        timed: true,
    },
    Game {
        key: "mines-medium",
        timed: true,
    },
    Game {
        key: "mines-large",
        timed: true,
    },
];

impl Game {
    pub fn find(key: &str) -> Option<Self> {
        GAMES.into_iter().find(|game| game.key == key)
    }
}

/// Ligne du classement.
#[derive(Clone, Debug, FromRow)]
pub struct GameScore {
    pub rank: i64,
    pub user_id: i32,
    pub score: i32,
}

impl GameScore {
    /// Les `limit` premiers comptes actifs, et toujours la ligne de `user_id` s'il a
    /// joué. À égalité, le premier arrivé passe devant.
    pub async fn ranking(
        db: impl PgExecutor<'_>,
        game: Game,
        user_id: i32,
        limit: i64,
    ) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(
            "SELECT rank, user_id, score FROM ( \
                 SELECT s.user_id, s.score, row_number() OVER ( \
                     ORDER BY CASE WHEN $2 THEN s.score ELSE -s.score END, \
                              s.achieved_at, s.user_id \
                 ) AS rank \
                 FROM game_scores s JOIN users u ON u.id = s.user_id \
                 WHERE s.game = $1 AND u.status = 'active' \
             ) ranked WHERE rank <= $3 OR user_id = $4 ORDER BY rank",
        )
        .bind(game.key)
        .bind(game.timed)
        .bind(limit)
        .bind(user_id)
        .fetch_all(db)
        .await
    }

    /// Enregistre le score s'il bat le précédent du compte.
    pub async fn submit(
        db: impl PgExecutor<'_>,
        game: Game,
        user_id: i32,
        score: i32,
    ) -> sqlx::Result<()> {
        sqlx::query(
            "INSERT INTO game_scores AS s (user_id, game, score) VALUES ($1, $2, $3) \
             ON CONFLICT (game, user_id) DO UPDATE \
             SET score = EXCLUDED.score, achieved_at = now() \
             WHERE CASE WHEN $4 THEN EXCLUDED.score < s.score \
                        ELSE EXCLUDED.score > s.score END",
        )
        .bind(user_id)
        .bind(game.key)
        .bind(score)
        .bind(game.timed)
        .execute(db)
        .await?;
        Ok(())
    }
}
