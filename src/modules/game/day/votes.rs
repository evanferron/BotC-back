//! Nominations et votes du jour.

//! Jour : conseil, nominations, votes et fin du jour.
//!
//! Tout est public (les mains se lèvent à la table) : une seule vue pour tous les membres.
//! La Vierge et le Maire sont appliqués automatiquement (voir `rules`).

use crate::modules::game::end::service::after_execution;
use crate::modules::game::tokens::is_impaired;
use crate::modules::game::undo::take_snapshot;

use diesel_async::{AsyncConnection, AsyncPgConnection};
use uuid::Uuid;

use crate::common::error::{ApiError, ErrorCode};
use crate::db::game::model::{Game, GameChangeset, GameStatus};
use crate::db::game::repository::GameRepository;
use crate::db::game_player::model::GamePlayerChangeset;
use crate::db::game_player::repository::GamePlayerRepository;
use crate::db::nomination::model::{
    NewNomination, Nomination, NominationChangeset, NominationStatus,
};
use crate::db::nomination::repository::NominationRepository;
use crate::db::vote::model::NewVote;
use crate::db::vote::repository::VoteRepository;
use crate::modules::game::access::{find_player, load_as_player, lock_as_storyteller, wrong_phase};
use crate::modules::game::day::dto::{
    NominateRequest, NominateResponse, NominationResponse, VirginOutcome,
};
use crate::modules::game::day::rules::{VirginCheck, virgin_triggers};
use crate::modules::game::day::service::{
    alive_count, eligible_voters, execute_player, load_nomination,
};
use crate::modules::game::journal::log::log_public_event;
use crate::modules::game::night::steps::enter_night;
use crate::modules::game::roles::load_roles;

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
        // Le conteur ne vote jamais (403)
        let (game, voter) = load_as_player(conn, id, user_id, true).await?;
        if !game.status.is_day() {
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
