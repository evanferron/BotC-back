//! Accès à une partie : appartenance, verrou, pause, phase.
//!
//! Toute action passe par l'un des `lock_*` : la partie est verrouillée (`SELECT … FOR UPDATE`)
//! pour la transaction, et la pause est vérifiée sous ce verrou (une mise en pause ne peut pas
//! s'intercaler). Par défaut une action est refusée pendant la pause (`GAME_PAUSED`) ; seules les
//! actions qui gèrent la table l'acceptent, en le disant explicitement
//! (`lock_as_storyteller_during_pause`).

use diesel_async::AsyncPgConnection;
use uuid::Uuid;

use crate::common::error::{ApiError, ErrorCode};
use crate::db::game::model::Game;
use crate::db::game::repository::GameRepository;
use crate::db::game_player::model::GamePlayer;
use crate::db::game_player::repository::GamePlayerRepository;
use crate::db::repository::prelude::*;

/// Même message pour une partie inexistante et une partie dont on n'est pas membre :
/// un non-membre ne doit pas pouvoir deviner qu'une partie existe.
pub(crate) fn game_not_found() -> ApiError {
    ErrorCode::GameNotFound.into()
}

/// Action impossible dans la phase actuelle de la partie (`WRONG_PHASE`).
pub(crate) fn wrong_phase(detail: impl Into<String>) -> ApiError {
    ApiError::new(ErrorCode::WrongPhase).with_detail(detail.into())
}

// ---------------------------------------------------------------------------
// Appartenance
// ---------------------------------------------------------------------------

/// Place d'un compte dans une partie.
pub(crate) enum Membership {
    Storyteller,
    Player(GamePlayer),
}

/// Retrouve la place du compte dans la partie, ou `None` s'il n'en est pas membre.
pub(crate) async fn find_membership(
    conn: &mut AsyncPgConnection,
    game: &Game,
    user_id: Uuid,
) -> Result<Option<Membership>, ApiError> {
    if game.storyteller_id == user_id {
        return Ok(Some(Membership::Storyteller));
    }
    Ok(
        GamePlayerRepository::find_by_game_and_user(conn, game.id, user_id)
            .await?
            .map(Membership::Player),
    )
}

/// Charge une partie dont le compte est membre (conteur ou joueur), sinon `NotFound`. Lecture
/// seule : pas de verrou.
pub(crate) async fn load_game_for_member(
    conn: &mut AsyncPgConnection,
    id: Uuid,
    user_id: Uuid,
) -> Result<Game, ApiError> {
    let game = GameRepository::find_by_id(conn, id)
        .await?
        .ok_or_else(game_not_found)?;
    match find_membership(conn, &game, user_id).await? {
        Some(_) => Ok(game),
        None => Err(game_not_found()),
    }
}

/// Vérifie que le compte est le conteur de la partie : 403 pour un joueur, 404 pour un non-membre.
pub(crate) async fn require_storyteller(
    conn: &mut AsyncPgConnection,
    game: &Game,
    user_id: Uuid,
    action: &str,
) -> Result<(), ApiError> {
    match find_membership(conn, game, user_id).await? {
        Some(Membership::Storyteller) => Ok(()),
        Some(Membership::Player(_)) => Err(ApiError::new(ErrorCode::Forbidden)
            .with_detail(format!("Only the storyteller can {action}"))),
        None => Err(game_not_found()),
    }
}

/// Refuse une action de jeu pendant la pause (`GAME_PAUSED`).
pub(crate) fn ensure_not_paused(game: &Game) -> Result<(), ApiError> {
    match game.paused_at {
        Some(_) => Err(ApiError::new(ErrorCode::GamePaused)),
        None => Ok(()),
    }
}

/// Partie dont le compte est le conteur, en lecture (pas de verrou, pause sans effet).
pub(crate) async fn load_as_storyteller(
    conn: &mut AsyncPgConnection,
    id: Uuid,
    user_id: Uuid,
    action: &str,
) -> Result<Game, ApiError> {
    let game = GameRepository::find_by_id(conn, id)
        .await?
        .ok_or_else(game_not_found)?;
    require_storyteller(conn, &game, user_id, action).await?;
    Ok(game)
}

// ---------------------------------------------------------------------------
// Verrous
// ---------------------------------------------------------------------------

/// Verrouille la partie pour la transaction, sans contrôle d'accès (l'appelant le fait).
pub(crate) async fn lock_game(conn: &mut AsyncPgConnection, id: Uuid) -> Result<Game, ApiError> {
    GameRepository::find_by_id_for_update(conn, id)
        .await?
        .ok_or_else(game_not_found)
}

/// Partie verrouillée dont le compte est le conteur, hors pause.
pub(crate) async fn lock_as_storyteller(
    conn: &mut AsyncPgConnection,
    id: Uuid,
    user_id: Uuid,
    action: &str,
) -> Result<Game, ApiError> {
    let game = lock_as_storyteller_during_pause(conn, id, user_id, action).await?;
    ensure_not_paused(&game)?;
    Ok(game)
}

/// Partie verrouillée dont le compte est le conteur, même en pause : réservé aux actions qui gèrent
/// la table (pause, passation, fermeture, fin, annulation, corrections du grimoire, messages,
/// exclusion).
pub(crate) async fn lock_as_storyteller_during_pause(
    conn: &mut AsyncPgConnection,
    id: Uuid,
    user_id: Uuid,
    action: &str,
) -> Result<Game, ApiError> {
    let game = lock_game(conn, id).await?;
    require_storyteller(conn, &game, user_id, action).await?;
    Ok(game)
}

/// Partie dont le compte est joueur (le conteur reçoit 403 : ces routes sont celles des joueurs).
/// Avec `lock`, la partie est verrouillée et l'action refusée pendant la pause ; sans, c'est une
/// lecture.
pub(crate) async fn load_as_player(
    conn: &mut AsyncPgConnection,
    id: Uuid,
    user_id: Uuid,
    lock: bool,
) -> Result<(Game, GamePlayer), ApiError> {
    let game = if lock {
        lock_game(conn, id).await?
    } else {
        GameRepository::find_by_id(conn, id)
            .await?
            .ok_or_else(game_not_found)?
    };
    let player = match find_membership(conn, &game, user_id).await? {
        Some(Membership::Player(player)) => player,
        Some(Membership::Storyteller) => {
            return Err(ApiError::new(ErrorCode::Forbidden)
                .with_detail("This route is reserved to players"));
        }
        None => return Err(game_not_found()),
    };
    if lock {
        ensure_not_paused(&game)?;
    }
    Ok((game, player))
}

// ---------------------------------------------------------------------------
// Joueurs
// ---------------------------------------------------------------------------

/// Joueur de la liste, sinon `PLAYER_NOT_FOUND`.
pub(crate) fn find_player(players: &[GamePlayer], id: Uuid) -> Result<&GamePlayer, ApiError> {
    players
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| ApiError::new(ErrorCode::PlayerNotFound))
}

/// Joueur de la partie encore à table, sinon `PLAYER_NOT_FOUND`.
pub(crate) async fn active_player(
    conn: &mut AsyncPgConnection,
    game: &Game,
    player_id: Uuid,
) -> Result<GamePlayer, ApiError> {
    GamePlayerRepository::find_by_id(conn, player_id)
        .await?
        .filter(|p| p.game_id == game.id && p.left_at.is_none())
        .ok_or_else(|| ApiError::new(ErrorCode::PlayerNotFound))
}
