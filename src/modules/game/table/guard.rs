//! Couche HTTP : pendant une pause, rien n'avance (design/C7 23d). Toute action sur une partie en
//! pause est refusée (`GAME_PAUSED`), sauf celles qui servent à gérer la pause elle-même ou à
//! corriger la table.
//!
//! Liste blanche plutôt que noire : une nouvelle action est bloquée par défaut pendant la pause.

use axum::extract::{Request, State};
use axum::http::Method;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use uuid::Uuid;

use crate::common::error::{ApiError, ErrorCode};
use crate::common::state::AppState;
use crate::db::game::repository::GameRepository;
use crate::db::repository::prelude::*;

pub async fn block_while_paused(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let Some(game_id) = blocked_target(request.method(), request.uri().path()) else {
        return next.run(request).await;
    };
    match is_paused(&state, game_id).await {
        Ok(true) => ApiError::new(ErrorCode::GamePaused).into_response(),
        // Erreur de lecture : le service la retrouvera et répondra lui-même
        Ok(false) | Err(_) => next.run(request).await,
    }
}

async fn is_paused(state: &AppState, game_id: Uuid) -> Result<bool, ApiError> {
    let mut conn = state.pool.get().await?;
    Ok(GameRepository::find_by_id(&mut conn, game_id)
        .await?
        .is_some_and(|game| game.paused_at.is_some()))
}

/// Partie visée si la requête est une action qu'une pause doit bloquer.
fn blocked_target(method: &Method, path: &str) -> Option<Uuid> {
    if !matches!(
        *method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    ) {
        return None;
    }
    let mut segments = path.split('/').filter(|s| !s.is_empty());
    segments.find(|s| *s == "games")?;
    let game_id = segments.next()?.parse().ok()?;
    let rest: Vec<&str> = segments.collect();
    (!allowed_while_paused(&rest)).then_some(game_id)
}

/// Actions permises pendant la pause : la gérer, passer la main, fermer ou terminer la partie,
/// corriger la table (annuler, corriger un joueur, l'informer, l'exclure, réordonner les places).
fn allowed_while_paused(rest: &[&str]) -> bool {
    matches!(
        rest,
        [] | ["pause" | "resume" | "storyteller" | "close" | "end" | "undo" | "leave" | "seats"]
            | ["players", _]
            | ["players", _, "state" | "messages"]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(method: Method, rest: &str) -> Option<Uuid> {
        let id = Uuid::nil();
        blocked_target(&method, &format!("/api/games/{id}{rest}"))
    }

    #[test]
    fn game_actions_are_blocked() {
        for rest in [
            "/night/prompt/respond",
            "/night/end",
            "/night/steps/x/resolve",
            "/nominations",
            "/nominations/x/vote",
            "/day/end",
            "/day/slay",
            "/cards/3/pick",
            "/start",
        ] {
            assert!(
                target(Method::POST, rest).is_some(),
                "{rest} devrait être bloquée"
            );
        }
    }

    #[test]
    fn table_management_stays_possible() {
        for rest in [
            "/resume",
            "/pause",
            "/storyteller",
            "/close",
            "/end",
            "/undo",
            "/players/x/state",
            "/players/x/messages",
            "/players/x",
        ] {
            assert!(
                target(Method::POST, rest).is_none(),
                "{rest} devrait passer"
            );
        }
    }

    #[test]
    fn reads_are_never_blocked() {
        assert!(target(Method::GET, "/night").is_none());
    }
}
