//! Jour : conseil, nominations, votes et fin du jour.
//!
//! Tout est public (les mains se lèvent à la table) : une seule vue pour tous les membres.
//! La Vierge et le Maire sont appliqués automatiquement (voir `rules`).

use crate::modules::game::end::service::{after_execution, finish_game};
use crate::modules::game::roles::MAYOR;
use crate::modules::game::tokens::is_impaired;
use crate::modules::game::undo::take_snapshot;
use std::collections::HashMap;

use diesel_async::{AsyncConnection, AsyncPgConnection};
use uuid::Uuid;

use crate::common::error::{ApiError, ErrorCode};
use crate::db::game::model::{Game, GameChangeset, GameStatus};
use crate::db::game::repository::GameRepository;
use crate::db::game_player::model::{GamePlayer, GamePlayerChangeset};
use crate::db::game_player::repository::GamePlayerRepository;
use crate::db::nomination::model::{Nomination, NominationChangeset, NominationStatus};
use crate::db::nomination::repository::NominationRepository;
use crate::db::repository::prelude::*;
use crate::db::role::model::Alignment;
use crate::db::vote::model::Vote;
use crate::db::vote::repository::VoteRepository;
use crate::modules::game::access::{load_game_for_member, lock_as_storyteller, wrong_phase};
use crate::modules::game::day::dto::{DayResponse, EndDayResponse, NominationResponse};
use crate::modules::game::day::rules::{mayor_wins, on_the_block, vote_threshold};
use crate::modules::game::journal::log::log_public_event;
use crate::modules::game::night::steps::enter_night;

/// Raison affichée quand le Maire fait gagner son équipe.
const MAYOR_END_REASON: &str = "Le Maire : trois joueurs en vie et aucune exécution.";

/// Nomination du jour en cours, sinon `NominationNotFound`.
pub(super) async fn load_nomination(
    conn: &mut AsyncPgConnection,
    game: &Game,
    nomination_id: Uuid,
) -> Result<Nomination, ApiError> {
    NominationRepository::find_by_id(conn, nomination_id)
        .await?
        .filter(|n| n.game_id == game.id && n.round_number == game.current_round)
        .ok_or_else(|| ApiError::new(ErrorCode::NominationNotFound))
}

/// Vivants, et morts qui ont encore leur vote fantôme, encore à table : un joueur parti ne peut
/// plus voter (le conteur ne vote jamais), le vote n'attend donc pas sa réponse.
pub(super) fn eligible_voters(players: &[GamePlayer]) -> Vec<Uuid> {
    players
        .iter()
        .filter(|p| p.left_at.is_none() && (p.is_alive || p.has_ghost_vote))
        .map(|p| p.id)
        .collect()
}

/// Vivants, partis compris : base des règles de fin de partie (deux vivants, Maire).
pub(super) fn alive_count(players: &[GamePlayer]) -> usize {
    players.iter().filter(|p| p.is_alive).count()
}

/// Vivants encore à table : base du seuil d'exécution. Un joueur parti ne votera plus, il ne
/// doit donc pas relever le seuil.
pub(super) fn voting_alive_count(players: &[GamePlayer]) -> usize {
    players
        .iter()
        .filter(|p| p.is_alive && p.left_at.is_none())
        .count()
}

/// Nominations du jour (hors annulées) et leurs votes.
pub(super) async fn day_nominations(
    conn: &mut AsyncPgConnection,
    game: &Game,
) -> Result<Vec<(Nomination, Vec<Vote>)>, ApiError> {
    let mut result = Vec::new();
    for nomination in
        NominationRepository::find_by_game_and_round(conn, game.id, game.current_round).await?
    {
        if nomination.status == NominationStatus::Cancelled {
            continue;
        }
        let votes = VoteRepository::find_by_nomination(conn, nomination.id).await?;
        result.push((nomination, votes));
    }
    Ok(result)
}

/// Joueur sur l'échafaud d'après les votes clos du jour.
pub(super) fn block_of(nominations: &[(Nomination, Vec<Vote>)], threshold: i32) -> Option<Uuid> {
    let results: Vec<(Uuid, i32)> = nominations
        .iter()
        .filter(|(n, _)| n.status == NominationStatus::Closed)
        .map(|(n, _)| (n.nominee_id, n.yes_count.unwrap_or(0)))
        .collect();
    on_the_block(&results, threshold)
}

/// Fait mourir un joueur exécuté et l'annonce.
pub(super) async fn execute_player(
    conn: &mut AsyncPgConnection,
    game: &Game,
    player_id: Uuid,
    user_id: Uuid,
    cause: &str,
) -> Result<(), ApiError> {
    GamePlayerRepository::update(
        conn,
        player_id,
        GamePlayerChangeset {
            is_alive: Some(false),
            ..Default::default()
        },
    )
    .await?;
    log_public_event(
        conn,
        game,
        "player_executed",
        user_id,
        serde_json::json!({ "player_id": player_id, "cause": cause }),
    )
    .await
}

// ---------------------------------------------------------------------------
// Lecture
// ---------------------------------------------------------------------------

/// État du jour en cours, le même pour le conteur et les joueurs.
pub async fn get_day(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<DayResponse, ApiError> {
    let game = load_game_for_member(conn, id, user_id).await?;
    let players = GamePlayerRepository::find_by_game(conn, game.id).await?;
    let nominations = day_nominations(conn, &game).await?;
    let threshold = vote_threshold(voting_alive_count(&players));
    Ok(DayResponse {
        round: game.current_round,
        status: game.status,
        alive_count: voting_alive_count(&players) as i32,
        threshold,
        eligible_voter_ids: eligible_voters(&players),
        on_the_block: block_of(&nominations, threshold),
        nominations: nominations
            .iter()
            .map(|(n, votes)| NominationResponse::new(n, votes))
            .collect(),
    })
}

// ---------------------------------------------------------------------------
// Conteur
// ---------------------------------------------------------------------------

/// Ouvre ou ferme le conseil (passage `DAY` ⇄ `COUNCIL`).
pub async fn set_council(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
    open: bool,
) -> Result<(), ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = lock_as_storyteller(conn, id, user_id, "run the council").await?;
        take_snapshot(conn, &game, "Conseil").await?;
        let status = match (game.status, open) {
            (GameStatus::Day | GameStatus::Council, true) => GameStatus::Council,
            (GameStatus::Day | GameStatus::Council, false) => GameStatus::Day,
            (GameStatus::Voting, _) => return Err(wrong_phase("A vote is in progress")),
            _ => return Err(wrong_phase("The game is not in a day phase")),
        };
        let game = GameRepository::update(
            conn,
            game.id,
            GameChangeset {
                status: Some(status),
                ..Default::default()
            },
        )
        .await?;
        let event = if open {
            "council_opened"
        } else {
            "council_closed"
        };
        log_public_event(conn, &game, event, user_id, serde_json::json!({})).await
    })
    .await
}

/// Fin du jour : exécution du joueur sur l'échafaud, victoire du Maire, ou nuit suivante.
pub async fn end_day(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
    execute: bool,
    suppress_abilities: bool,
) -> Result<EndDayResponse, ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = lock_as_storyteller(conn, id, user_id, "end the day").await?;
        take_snapshot(conn, &game, "Fin du jour").await?;
        match game.status {
            GameStatus::Day | GameStatus::Council => {}
            GameStatus::Voting => return Err(wrong_phase("Close the vote before ending the day")),
            _ => return Err(wrong_phase("The game is not in a day phase")),
        }
        let players = GamePlayerRepository::find_by_game(conn, game.id).await?;
        let nominations = day_nominations(conn, &game).await?;
        let block = block_of(&nominations, vote_threshold(voting_alive_count(&players)));

        let executed_player_id = match block.filter(|_| execute) {
            Some(nominee_id) => {
                if let Some((nomination, _)) =
                    nominations.iter().find(|(n, _)| n.nominee_id == nominee_id)
                {
                    NominationRepository::update(
                        conn,
                        nomination.id,
                        NominationChangeset {
                            executed: Some(Some(true)),
                            ..Default::default()
                        },
                    )
                    .await?;
                }
                execute_player(conn, &game, nominee_id, user_id, "vote").await?;
                Some(nominee_id)
            }
            None => None,
        };
        log_public_event(
            conn,
            &game,
            "day_ended",
            user_id,
            serde_json::json!({ "executed_player_id": executed_player_id }),
        )
        .await?;

        // Exécution : Saint, Femme écarlate, Démon mort, deux vivants
        if let Some(executed) =
            executed_player_id.and_then(|id| players.iter().find(|p| p.id == id))
            && let Some(ended) =
                after_execution(conn, &game, executed, alive_count(&players), user_id).await?
        {
            return Ok(EndDayResponse {
                executed_player_id,
                game_status: ended.status,
                winner: ended.winner,
            });
        }

        // Maire : trois vivants et aucune exécution, son équipe gagne
        let alive: HashMap<Uuid, &GamePlayer> = players
            .iter()
            .filter(|p| p.is_alive && Some(p.id) != executed_player_id)
            .map(|p| (p.id, p))
            .collect();
        let mayor = alive.values().find(|p| p.role_id.as_deref() == Some(MAYOR));
        // Maire empoisonné ou ivre : pas de victoire
        let mayor_impaired = match mayor {
            Some(p) => is_impaired(conn, p.id).await?,
            None => false,
        };
        if mayor_wins(
            alive.len(),
            executed_player_id.is_some(),
            mayor.is_some(),
            suppress_abilities || mayor_impaired,
        ) {
            let winner = mayor
                .and_then(|p| p.current_alignment)
                .unwrap_or(Alignment::Good);
            let game = finish_game(conn, &game, winner, MAYOR_END_REASON, user_id).await?;
            return Ok(EndDayResponse {
                executed_player_id,
                game_status: game.status,
                winner: Some(winner),
            });
        }

        let game = enter_night(conn, game, user_id).await?;
        Ok(EndDayResponse {
            executed_player_id,
            game_status: game.status,
            winner: None,
        })
    })
    .await
}
