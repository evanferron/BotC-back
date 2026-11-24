//! Jour : conseil, nominations, votes et fin du jour.
//!
//! Tout est public (les mains se lèvent à la table) : une seule vue pour tous les membres.
//! La Vierge et le Maire sont appliqués automatiquement (voir `rules`).

use crate::db::day_action::model::{DayActionChangeset, NewDayAction};
use crate::db::day_action::repository::DayActionRepository;
use crate::db::night_action::model::ActionStatus;
use crate::db::role::model::CharacterType;
use crate::modules::game::end::service::{after_execution, finish_game};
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
use crate::db::nomination::model::{
    NewNomination, Nomination, NominationChangeset, NominationStatus,
};
use crate::db::nomination::repository::NominationRepository;
use crate::db::repository::prelude::*;
use crate::db::role::model::Alignment;
use crate::db::vote::model::{NewVote, Vote};
use crate::db::vote::repository::VoteRepository;
use crate::modules::game::day::dto::{
    DayResponse, EndDayResponse, NominateRequest, NominateResponse, NominationResponse,
    SlayRequest, SlayResponse, VirginOutcome,
};
use crate::modules::game::day::rules::{
    MAYOR_ROLE_ID, SlayCheck, VirginCheck, mayor_wins, on_the_block, slay_kills, slay_uses_ability,
    virgin_triggers, vote_threshold,
};
use crate::modules::game::night::service::enter_night;
use crate::modules::game::service::{
    Membership, find_membership, game_not_found, load_game_for_member, load_roles,
    log_public_event, require_storyteller,
};

/// Raison affichée quand le Maire fait gagner son équipe.
const MAYOR_END_REASON: &str = "Le Maire : trois joueurs en vie et aucune exécution.";

fn wrong_phase(detail: &str) -> ApiError {
    ApiError::new(ErrorCode::WrongPhase).with_detail(detail.to_string())
}

fn is_day(status: GameStatus) -> bool {
    matches!(
        status,
        GameStatus::Day | GameStatus::Council | GameStatus::Voting
    )
}

/// Partie verrouillée dont le compte est le conteur.
async fn lock_as_storyteller(
    conn: &mut AsyncPgConnection,
    id: Uuid,
    user_id: Uuid,
    action: &str,
) -> Result<Game, ApiError> {
    let game = GameRepository::find_by_id_for_update(conn, id)
        .await?
        .ok_or_else(game_not_found)?;
    require_storyteller(conn, &game, user_id, action).await?;
    Ok(game)
}

/// Nomination du jour en cours, sinon `NominationNotFound`.
async fn load_nomination(
    conn: &mut AsyncPgConnection,
    game: &Game,
    nomination_id: Uuid,
) -> Result<Nomination, ApiError> {
    NominationRepository::find_by_id(conn, nomination_id)
        .await?
        .filter(|n| n.game_id == game.id && n.round_number == game.current_round)
        .ok_or_else(|| ApiError::new(ErrorCode::NominationNotFound))
}

fn find_player(players: &[GamePlayer], id: Uuid) -> Result<&GamePlayer, ApiError> {
    players
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| ApiError::new(ErrorCode::PlayerNotFound))
}

/// Vivants, et morts qui ont encore leur vote fantôme, encore à table : un joueur parti ne peut
/// plus voter, le vote n'attend donc pas sa réponse.
fn eligible_voters(players: &[GamePlayer]) -> Vec<Uuid> {
    players
        .iter()
        .filter(|p| p.left_at.is_none() && (p.is_alive || p.has_ghost_vote))
        .map(|p| p.id)
        .collect()
}

fn alive_count(players: &[GamePlayer]) -> usize {
    players.iter().filter(|p| p.is_alive).count()
}

/// Nominations du jour (hors annulées) et leurs votes.
async fn day_nominations(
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
fn block_of(nominations: &[(Nomination, Vec<Vote>)], threshold: i32) -> Option<Uuid> {
    let results: Vec<(Uuid, i32)> = nominations
        .iter()
        .filter(|(n, _)| n.status == NominationStatus::Closed)
        .map(|(n, _)| (n.nominee_id, n.yes_count.unwrap_or(0)))
        .collect();
    on_the_block(&results, threshold)
}

/// Fait mourir un joueur exécuté et l'annonce.
async fn execute_player(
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
    let threshold = vote_threshold(alive_count(&players));
    Ok(DayResponse {
        round: game.current_round,
        status: game.status,
        alive_count: alive_count(&players) as i32,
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

/// Le conteur enregistre une nomination annoncée à voix haute. Ouvre le conseil au besoin.
///
/// - Un mort ne peut pas nommer.
/// - Chaque joueur nomme au plus une fois et est nommé au plus une fois par jour.
/// - Vierge : si elle se déclenche, celui qui nomme est exécuté et la nuit tombe.
pub async fn nominate(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
    payload: NominateRequest,
) -> Result<NominateResponse, ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = lock_as_storyteller(conn, id, user_id, "record a nomination").await?;
        take_snapshot(conn, &game, "Nomination").await?;
        if !matches!(game.status, GameStatus::Day | GameStatus::Council) {
            return Err(wrong_phase(
                "Nominations happen during the day, outside a vote",
            ));
        }
        let players = GamePlayerRepository::find_by_game(conn, game.id).await?;
        let nominee = find_player(&players, payload.nominee_id)?.clone();
        let nominator = find_player(&players, payload.nominator_id)?.clone();
        if !nominator.is_alive {
            return Err(ApiError::new(ErrorCode::NominationNotAllowed)
                .with_detail("A dead player cannot nominate"));
        }

        let all = NominationRepository::find_by_game(conn, game.id).await?;
        let active = |n: &&Nomination| n.status != NominationStatus::Cancelled;
        let today: Vec<&Nomination> = all
            .iter()
            .filter(active)
            .filter(|n| n.round_number == game.current_round)
            .collect();
        if today.iter().any(|n| n.nominator_id == Some(nominator.id)) {
            return Err(ApiError::new(ErrorCode::NominationNotAllowed)
                .with_detail("This player has already nominated today"));
        }
        if today.iter().any(|n| n.nominee_id == nominee.id) {
            return Err(ApiError::new(ErrorCode::NominationNotAllowed)
                .with_detail("This player has already been nominated today"));
        }
        let nominee_already_nominated = all
            .iter()
            .filter(active)
            .any(|n| n.nominee_id == nominee.id);

        let game = if game.status == GameStatus::Day {
            GameRepository::update(
                conn,
                game.id,
                GameChangeset {
                    status: Some(GameStatus::Council),
                    ..Default::default()
                },
            )
            .await?
        } else {
            game
        };
        let nomination = NominationRepository::create(
            conn,
            NewNomination {
                game_id: game.id,
                round_number: game.current_round,
                nominee_id: nominee.id,
                nominator_id: Some(nominator.id),
            },
        )
        .await?;
        log_public_event(
            conn,
            &game,
            "player_nominated",
            user_id,
            serde_json::json!({
                "nomination_id": nomination.id,
                "nominee_id": nominee.id,
                "nominator_id": nominator.id,
            }),
        )
        .await?;

        let roles = load_roles(conn, &game.script_id).await?;
        // Vierge empoisonnée ou ivre : sa capacité ne se déclenche pas
        let nominee_impaired = is_impaired(conn, nominee.id).await?;
        let check = VirginCheck {
            nominee_role_id: nominee.role_id.as_deref(),
            nominee_alive: nominee.is_alive,
            nominee_already_nominated,
            // Rôle de façade s'il y en a un : l'Espion qui passe pour un Villageois est exécuté
            nominator_type: nominator
                .registered_role_id
                .as_deref()
                .or(nominator.role_id.as_deref())
                .and_then(|role| roles.get(role))
                .map(|role| role.character_type),
            suppressed: payload.suppress_abilities || nominee_impaired,
        };
        if !virgin_triggers(&check) {
            return Ok(NominateResponse {
                nomination: NominationResponse::new(&nomination, &[]),
                virgin: None,
                game_status: game.status,
            });
        }

        // Vierge : exécution sur-le-champ, c'est l'exécution du jour, la nuit tombe
        execute_player(conn, &game, nominator.id, user_id, "virgin").await?;
        log_public_event(
            conn,
            &game,
            "day_ended",
            user_id,
            serde_json::json!({ "executed_player_id": nominator.id }),
        )
        .await?;
        let virgin = Some(VirginOutcome {
            executed_player_id: nominator.id,
        });
        if let Some(ended) =
            after_execution(conn, &game, &nominator, alive_count(&players), user_id).await?
        {
            return Ok(NominateResponse {
                nomination: NominationResponse::new(&nomination, &[]),
                virgin,
                game_status: ended.status,
            });
        }
        let game = enter_night(conn, game, user_id).await?;
        Ok(NominateResponse {
            nomination: NominationResponse::new(&nomination, &[]),
            virgin,
            game_status: game.status,
        })
    })
    .await
}

/// Annule une nomination (mauvais clic). Un vote en cours est effacé : les votes fantômes
/// consommés par ce vote sont rendus.
pub async fn cancel_nomination(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
    nomination_id: Uuid,
) -> Result<(), ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = lock_as_storyteller(conn, id, user_id, "cancel a nomination").await?;
        take_snapshot(conn, &game, "Nomination annulée").await?;
        let nomination = load_nomination(conn, &game, nomination_id).await?;
        match nomination.status {
            NominationStatus::Nominated => {}
            NominationStatus::Voting => {
                for vote in VoteRepository::find_by_nomination(conn, nomination.id).await? {
                    if vote.used_ghost_vote {
                        GamePlayerRepository::update(
                            conn,
                            vote.voter_id,
                            GamePlayerChangeset {
                                has_ghost_vote: Some(true),
                                ..Default::default()
                            },
                        )
                        .await?;
                    }
                }
                GameRepository::update(
                    conn,
                    game.id,
                    GameChangeset {
                        status: Some(GameStatus::Council),
                        ..Default::default()
                    },
                )
                .await?;
            }
            _ => {
                return Err(ApiError::new(ErrorCode::InvalidNominationState)
                    .with_detail("Only a nomination without a result can be cancelled"));
            }
        }
        NominationRepository::update(
            conn,
            nomination.id,
            NominationChangeset {
                status: Some(NominationStatus::Cancelled),
                ..Default::default()
            },
        )
        .await?;
        log_public_event(
            conn,
            &game,
            "nomination_cancelled",
            user_id,
            serde_json::json!({ "nomination_id": nomination.id }),
        )
        .await
    })
    .await
}

/// Ouvre le vote sur une nomination. Un seul vote ouvert à la fois.
pub async fn open_vote(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
    nomination_id: Uuid,
) -> Result<(), ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = lock_as_storyteller(conn, id, user_id, "open a vote").await?;
        take_snapshot(conn, &game, "Ouverture du vote").await?;
        if !matches!(game.status, GameStatus::Day | GameStatus::Council) {
            return Err(wrong_phase("A vote can only be opened during the council"));
        }
        let nomination = load_nomination(conn, &game, nomination_id).await?;
        if nomination.status != NominationStatus::Nominated {
            return Err(ApiError::new(ErrorCode::InvalidNominationState)
                .with_detail("This nomination has already been voted on"));
        }
        NominationRepository::update(
            conn,
            nomination.id,
            NominationChangeset {
                status: Some(NominationStatus::Voting),
                ..Default::default()
            },
        )
        .await?;
        let game = GameRepository::update(
            conn,
            game.id,
            GameChangeset {
                status: Some(GameStatus::Voting),
                ..Default::default()
            },
        )
        .await?;
        log_public_event(
            conn,
            &game,
            "vote_opened",
            user_id,
            serde_json::json!({ "nomination_id": nomination.id }),
        )
        .await
    })
    .await
}

/// Clôt le vote : décompte définitif, retour au conseil.
async fn close(
    conn: &mut AsyncPgConnection,
    game: &Game,
    nomination: &Nomination,
    user_id: Uuid,
) -> Result<(), ApiError> {
    let votes = VoteRepository::find_by_nomination(conn, nomination.id).await?;
    let yes = votes.iter().filter(|v| v.is_yes).count() as i32;
    NominationRepository::update(
        conn,
        nomination.id,
        NominationChangeset {
            status: Some(NominationStatus::Closed),
            yes_count: Some(Some(yes)),
            ..Default::default()
        },
    )
    .await?;
    let game = GameRepository::update(
        conn,
        game.id,
        GameChangeset {
            status: Some(GameStatus::Council),
            ..Default::default()
        },
    )
    .await?;
    log_public_event(
        conn,
        &game,
        "vote_closed",
        user_id,
        serde_json::json!({
            "nomination_id": nomination.id,
            "yes_count": yes,
            "no_count": votes.len() as i32 - yes,
        }),
    )
    .await
}

/// Le conteur clôt le vote sans attendre les derniers : ceux qui n'ont pas voté comptent contre.
pub async fn close_vote(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
    nomination_id: Uuid,
) -> Result<(), ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = lock_as_storyteller(conn, id, user_id, "close a vote").await?;
        take_snapshot(conn, &game, "Clôture du vote").await?;
        let nomination = load_nomination(conn, &game, nomination_id).await?;
        if nomination.status != NominationStatus::Voting {
            return Err(ApiError::new(ErrorCode::InvalidNominationState)
                .with_detail("This vote is not open"));
        }
        close(conn, &game, &nomination, user_id).await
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
        let block = block_of(&nominations, vote_threshold(alive_count(&players)));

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
        let mayor = alive
            .values()
            .find(|p| p.role_id.as_deref() == Some(MAYOR_ROLE_ID));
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

// ---------------------------------------------------------------------------
// Joueur
// ---------------------------------------------------------------------------

/// Vote d'un joueur, définitif. Un mort qui vote pour consomme son vote fantôme.
/// Quand tous ceux qui peuvent voter ont répondu, le vote se clôt tout seul.
pub async fn vote(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
    nomination_id: Uuid,
    is_yes: bool,
) -> Result<(), ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = GameRepository::find_by_id_for_update(conn, id)
            .await?
            .ok_or_else(game_not_found)?;
        let voter = match find_membership(conn, &game, user_id).await? {
            Some(Membership::Player(player)) => player,
            Some(Membership::Storyteller) => {
                return Err(ApiError::new(ErrorCode::Forbidden)
                    .with_detail("The storyteller does not vote"));
            }
            None => return Err(game_not_found()),
        };
        if !is_day(game.status) {
            return Err(wrong_phase("The game is not in a day phase"));
        }
        let nomination = load_nomination(conn, &game, nomination_id).await?;
        if nomination.status != NominationStatus::Voting {
            return Err(ApiError::new(ErrorCode::InvalidNominationState)
                .with_detail("This vote is not open"));
        }
        let votes = VoteRepository::find_by_nomination(conn, nomination.id).await?;
        if votes.iter().any(|v| v.voter_id == voter.id) {
            return Err(ApiError::new(ErrorCode::AlreadyVoted));
        }
        if !voter.is_alive && !voter.has_ghost_vote {
            return Err(ApiError::new(ErrorCode::CannotVote));
        }

        let uses_ghost_vote = !voter.is_alive && is_yes;
        VoteRepository::create(
            conn,
            NewVote {
                nomination_id: nomination.id,
                voter_id: voter.id,
                is_yes,
                used_ghost_vote: uses_ghost_vote,
            },
        )
        .await?;
        if uses_ghost_vote {
            GamePlayerRepository::update(
                conn,
                voter.id,
                GamePlayerChangeset {
                    has_ghost_vote: Some(false),
                    ..Default::default()
                },
            )
            .await?;
        }
        log_public_event(
            conn,
            &game,
            "vote_cast",
            user_id,
            serde_json::json!({
                "nomination_id": nomination.id,
                "voter_id": voter.id,
                "is_yes": is_yes,
                "used_ghost_vote": uses_ghost_vote,
            }),
        )
        .await?;

        // Tout le monde a répondu : le résultat s'affiche, définitif
        let players = GamePlayerRepository::find_by_game(conn, game.id).await?;
        let votes = VoteRepository::find_by_nomination(conn, nomination.id).await?;
        let everyone_voted = eligible_voters(&players)
            .iter()
            .all(|id| votes.iter().any(|v| v.voter_id == *id));
        if everyone_voted {
            close(conn, &game, &nomination, user_id).await?;
        }
        Ok(())
    })
    .await
}

// ---------------------------------------------------------------------------
// Pourfendeur
// ---------------------------------------------------------------------------

/// Type d'action de jour d'un tir du Pourfendeur.
const SLAY: &str = "slay";
const SLAYER_ROLE_ID: &str = "slayer";

/// Le conteur saisit un tir annoncé à voix haute (« je pourfends X »). Le tir ne tue que si le
/// tireur est vraiment le Pourfendeur, en état d'agir, n'a pas encore tiré, et que la cible passe
/// pour le Démon : elle meurt et le jour se termine. Un bluff, ou un tir raté, ne fait rien.
pub async fn slay(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
    payload: SlayRequest,
) -> Result<SlayResponse, ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = lock_as_storyteller(conn, id, user_id, "record a slay").await?;
        take_snapshot(conn, &game, "Pourfendeur").await?;
        if !matches!(game.status, GameStatus::Day | GameStatus::Council) {
            return Err(wrong_phase(
                "The slayer acts during the day, outside a vote",
            ));
        }
        let players = GamePlayerRepository::find_by_game(conn, game.id).await?;
        let shooter = find_player(&players, payload.shooter_id)?.clone();
        let target = find_player(&players, payload.target_id)?.clone();
        let roles = load_roles(conn, &game.script_id).await?;

        let already_used = DayActionRepository::find_by_actor(conn, game.id, shooter.id)
            .await?
            .iter()
            .any(|a| a.action_type == SLAY && a.role_id.as_deref() == Some(SLAYER_ROLE_ID));
        let check = SlayCheck {
            shooter_is_slayer: shooter.role_id.as_deref() == Some(SLAYER_ROLE_ID),
            shooter_alive: shooter.is_alive,
            shooter_impaired: is_impaired(conn, shooter.id).await?,
            already_used,
            target_alive: target.is_alive,
            target_is_demon: target
                .registered_role_id
                .as_ref()
                .or(target.role_id.as_ref())
                .and_then(|role| roles.get(role))
                .is_some_and(|role| role.character_type == CharacterType::Demon),
        };
        let killed = slay_kills(&check);

        let action = DayActionRepository::create(
            conn,
            NewDayAction {
                game_id: game.id,
                round_number: game.current_round,
                actor_id: shooter.id,
                // Seul le tir du vrai Pourfendeur consomme la capacité
                role_id: slay_uses_ability(&check).then(|| SLAYER_ROLE_ID.to_string()),
                action_type: SLAY.to_string(),
                target_id: Some(target.id),
            },
        )
        .await?;
        DayActionRepository::update(
            conn,
            action.id,
            DayActionChangeset {
                status: Some(if killed {
                    ActionStatus::Accepted
                } else {
                    ActionStatus::Ignored
                }),
                resolved_at: Some(Some(chrono::Utc::now())),
                ..Default::default()
            },
        )
        .await?;
        log_public_event(
            conn,
            &game,
            "slayer_shot",
            user_id,
            serde_json::json!({
                "shooter_id": shooter.id,
                "target_id": target.id,
                "killed": killed,
            }),
        )
        .await?;

        if !killed {
            return Ok(SlayResponse {
                target_died: false,
                game_status: game.status,
                winner: None,
            });
        }

        GamePlayerRepository::update(
            conn,
            target.id,
            GamePlayerChangeset {
                is_alive: Some(false),
                ..Default::default()
            },
        )
        .await?;
        log_public_event(
            conn,
            &game,
            "player_died",
            user_id,
            serde_json::json!({ "player_id": target.id, "cause": "slayer" }),
        )
        .await?;
        log_public_event(
            conn,
            &game,
            "day_ended",
            user_id,
            serde_json::json!({ "executed_player_id": null, "slain_player_id": target.id }),
        )
        .await?;

        // Démon mort : Femme écarlate, sinon victoire du bon camp ; sinon la nuit tombe
        if let Some(ended) =
            after_execution(conn, &game, &target, alive_count(&players), user_id).await?
        {
            return Ok(SlayResponse {
                target_died: true,
                game_status: ended.status,
                winner: ended.winner,
            });
        }
        let game = enter_night(conn, game, user_id).await?;
        Ok(SlayResponse {
            target_died: true,
            game_status: game.status,
            winner: None,
        })
    })
    .await
}
