//! Jeux cachés : classement et meilleurs scores, ouverts à tout compte connecté.

use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use utoipa::ToSchema;

use crate::errors::{AppError, AppResult, ErrorBody};
use crate::extractors::{Path, ValidJson};
use crate::middleware::auth::Auth;
use crate::models::game::{Game, GameScore};
use crate::models::user::User;
use crate::state::AppState;
use crate::utils::checks::{Checks, Input};
use crate::views::games::GameScoreOut;

/// Nombre de places affichées.
const RANKING_LIMIT: i64 = 10;
/// Garde-fou : aucun jeu n'approche ce score.
const MAX_SCORE: i32 = 10_000_000;

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct GameScoreRequest {
    /// Points, ou secondes au Démineur.
    pub score: i32,
}

impl Input for GameScoreRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        checks.range(&["score"], self.score, 1, MAX_SCORE);
    }
}

fn find_game(key: &str) -> AppResult<Game> {
    Game::find(key).ok_or_else(|| AppError::not_found("Jeu introuvable."))
}

async fn ranking(
    state: &AppState,
    game: Game,
    user_id: i32,
) -> AppResult<Json<Vec<GameScoreOut>>> {
    let rows = GameScore::ranking(&state.db, game, user_id, RANKING_LIMIT).await?;
    let ids: Vec<i32> = rows.iter().map(|row| row.user_id).collect();
    let mut names = User::display_names(&state.db, &ids).await?;
    Ok(Json(
        rows.into_iter()
            .map(|row| GameScoreOut {
                rank: row.rank,
                name: names.remove(&row.user_id).unwrap_or_default(),
                score: row.score,
                is_me: row.user_id == user_id,
            })
            .collect(),
    ))
}

/// Classement d'un jeu : les dix premiers, plus la place du compte connecté.
#[utoipa::path(get, path = "/api/games/{game}/scores", tag = "games", security(("session" = [])),
    params(("game" = String, Path, description = "`cargo`, `snake`, `mines-small`, `mines-medium` ou `mines-large`")),
    responses((status = 200, body = [GameScoreOut]), (status = 404, body = ErrorBody)))]
pub async fn list_scores(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(game): Path<String>,
) -> AppResult<Json<Vec<GameScoreOut>>> {
    ranking(&state, find_game(&game)?, user.user.id).await
}

/// Enregistre un score s'il bat le précédent ; renvoie le classement à jour.
#[utoipa::path(put, path = "/api/games/{game}/scores", tag = "games", security(("session" = [])),
    params(("game" = String, Path, description = "`cargo`, `snake`, `mines-small`, `mines-medium` ou `mines-large`")),
    request_body = GameScoreRequest,
    responses((status = 200, body = [GameScoreOut]), (status = 404, body = ErrorBody), (status = 422)))]
pub async fn submit_score(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(game): Path<String>,
    ValidJson(payload): ValidJson<GameScoreRequest>,
) -> AppResult<Json<Vec<GameScoreOut>>> {
    let game = find_game(&game)?;
    GameScore::submit(&state.db, game, user.user.id, payload.score).await?;
    ranking(&state, game, user.user.id).await
}
