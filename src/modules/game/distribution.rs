//! Lancement de la partie et distribution des cartes.

use diesel_async::{AsyncConnection, AsyncPgConnection};
use uuid::Uuid;

use crate::common::error::{ApiError, ErrorCode};
use crate::db::game::model::{GameChangeset, GameStatus};
use crate::db::game::repository::GameRepository;
use crate::db::game_event::model::EventAudience;
use crate::db::repository::prelude::*;
use crate::modules::game::access::lock_as_storyteller;
use crate::modules::game::access::lock_game;
use crate::modules::game::access::wrong_phase;
use std::collections::HashMap;

use crate::db::composition_template::repository::CompositionTemplateRepository;
use crate::db::game_card::model::{GameCardChangeset, NewGameCard};
use crate::db::game_card::repository::GameCardRepository;
use crate::db::game_player::model::GamePlayerChangeset;
use crate::db::game_player::repository::GamePlayerRepository;
use crate::db::role::model::Role;
use crate::db::role::repository::RoleRepository;
use crate::modules::game::access::{
    Membership, ensure_not_paused, find_membership, game_not_found,
};
use crate::modules::game::composition::{draw_composition, shuffled_positions};
use crate::modules::game::dto::{
    CardResponse, DistributionResponse, GameResponse, PickCardRequest, PickCardResponse,
    RoleSummary,
};
use crate::modules::game::journal::log::{log_event, log_public_event};
use crate::modules::game::roles::load_roles;

// ---------------------------------------------------------------------------
// Lancement et distribution
// ---------------------------------------------------------------------------

pub(crate) fn role_summary(
    roles: &HashMap<String, Role>,
    role_id: &str,
) -> Result<RoleSummary, ApiError> {
    roles
        .get(role_id)
        .map(RoleSummary::from)
        .ok_or_else(|| ApiError::internal(format!("Unknown role '{role_id}'")))
}

/// Le conteur lance la partie : passage en `DISTRIBUTION`.
///
/// - La table doit être complète (`player_count` joueurs).
/// - Sans composition choisie, une composition par défaut est tirée selon la répartition officielle.
/// - Les joueurs sans place reçoivent une place dans l'ordre d'arrivée.
/// - Les cartes sont mélangées (leur position ne révèle rien) et l'ordre de pioche est tiré au hasard.
pub async fn start(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<GameResponse, ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = lock_as_storyteller(conn, id, user_id, "start the game").await?;

        if game.status != GameStatus::Lobby {
            return Err(ApiError::new(ErrorCode::GameAlreadyStarted));
        }

        let players = GamePlayerRepository::find_by_game(conn, game.id).await?;
        if players.len() != game.player_count as usize {
            return Err(
                ApiError::new(ErrorCode::TableIncomplete).with_detail(format!(
                    "The table is not complete: {}/{} players",
                    players.len(),
                    game.player_count
                )),
            );
        }

        // Composition : celle du conteur, sinon une composition par défaut
        let mut cards = GameCardRepository::find_by_game(conn, game.id).await?;
        if cards.is_empty() {
            let template = CompositionTemplateRepository::find_by_id(conn, game.player_count)
                .await?
                .ok_or_else(|| {
                    ApiError::new(ErrorCode::BadRequest).with_detail(format!(
                        "No default composition for {} players",
                        game.player_count
                    ))
                })?;
            let roles = RoleRepository::find_by_script(conn, &game.script_id).await?;
            let drawn = draw_composition(&roles, &template, &mut rand::rng())
                .map_err(ApiError::internal)?;
            let new_cards = drawn
                .into_iter()
                .map(|card| NewGameCard {
                    game_id: game.id,
                    role_id: card.role_id,
                    shown_role_id: card.shown_role_id,
                })
                .collect();
            cards = GameCardRepository::create_many(conn, new_cards).await?;
        }
        if cards.len() != players.len() {
            return Err(ApiError::new(ErrorCode::Conflict).with_detail(format!(
                "The composition has {} cards for {} players",
                cards.len(),
                players.len()
            )));
        }

        // Le hasard est tiré d'un coup : `ThreadRng` ne doit pas traverser un `.await`
        let (card_positions, pick_orders) = {
            let mut rng = rand::rng();
            (
                shuffled_positions(cards.len(), &mut rng),
                shuffled_positions(players.len(), &mut rng),
            )
        };

        for (card, position) in cards.iter().zip(card_positions) {
            GameCardRepository::update(
                conn,
                card.id,
                GameCardChangeset {
                    position: Some(Some(position)),
                    ..Default::default()
                },
            )
            .await?;
        }

        let taken_seats: Vec<i32> = players.iter().filter_map(|p| p.seat_position).collect();
        let mut free_seats = (1..=players.len() as i32).filter(|seat| !taken_seats.contains(seat));
        for (player, pick_order) in players.iter().zip(pick_orders) {
            let seat_position = match player.seat_position {
                Some(_) => None,
                None => Some(free_seats.next()),
            };
            GamePlayerRepository::update(
                conn,
                player.id,
                GamePlayerChangeset {
                    pick_order: Some(Some(pick_order)),
                    seat_position,
                    ..Default::default()
                },
            )
            .await?;
        }

        let game = GameRepository::update(
            conn,
            game.id,
            GameChangeset {
                status: Some(GameStatus::Distribution),
                ..Default::default()
            },
        )
        .await?;

        log_public_event(
            conn,
            &game,
            "distribution_started",
            user_id,
            serde_json::json!({ "card_count": cards.len() }),
        )
        .await?;

        Ok(GameResponse::from(game))
    })
    .await
}

/// Cartes de la partie. Un joueur voit les positions, qui les a prises et son propre rôle ;
/// le conteur voit aussi le rôle réel et le rôle affiché de chaque carte.
pub async fn get_cards(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<DistributionResponse, ApiError> {
    let game = GameRepository::find_by_id(conn, id)
        .await?
        .ok_or_else(game_not_found)?;
    let membership = find_membership(conn, &game, user_id)
        .await?
        .ok_or_else(game_not_found)?;

    let roles = load_roles(conn, &game.script_id).await?;
    let is_storyteller = matches!(membership, Membership::Storyteller);

    let cards = GameCardRepository::find_by_game(conn, game.id)
        .await?
        .into_iter()
        .filter_map(|card| {
            let position = card.position?;
            let (role, shown_role) = if is_storyteller {
                (
                    roles.get(&card.role_id).map(RoleSummary::from),
                    card.shown_role_id
                        .as_ref()
                        .and_then(|id| roles.get(id))
                        .map(RoleSummary::from),
                )
            } else {
                (None, None)
            };
            Some(CardResponse {
                position,
                picked_by: card.picked_by,
                role,
                shown_role,
            })
        })
        .collect();

    let current_picker_id = if game.status == GameStatus::Distribution {
        GamePlayerRepository::find_current_picker(conn, game.id)
            .await?
            .map(|p| p.id)
    } else {
        None
    };

    let my_role = match membership {
        Membership::Player(player) => match player.shown_role_id.or(player.role_id) {
            Some(role_id) => Some(role_summary(&roles, &role_id)?),
            None => None,
        },
        Membership::Storyteller => None,
    };

    Ok(DistributionResponse {
        cards,
        current_picker_id,
        my_role,
    })
}

/// Un joueur choisit une carte face cachée, à son tour.
/// Le conteur peut choisir à la place du joueur dont c'est le tour (joueur absent, partie de test).
/// Après la dernière carte, la partie passe en `FIRST_NIGHT`.
pub async fn pick_card(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
    position: i32,
    payload: PickCardRequest,
) -> Result<PickCardResponse, ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = lock_game(conn, id).await?;
        let membership = find_membership(conn, &game, user_id)
            .await?
            .ok_or_else(game_not_found)?;
        ensure_not_paused(&game)?;

        if game.status != GameStatus::Distribution {
            return Err(wrong_phase(
                "Cards can only be picked during the distribution",
            ));
        }

        let current = GamePlayerRepository::find_current_picker(conn, game.id)
            .await?
            .ok_or_else(|| {
                ApiError::new(ErrorCode::Conflict).with_detail("All cards have been picked")
            })?;

        let not_your_turn = || ApiError::new(ErrorCode::NotYourTurn);
        match membership {
            Membership::Player(player) if player.id == current.id => {}
            Membership::Player(_) => return Err(not_your_turn()),
            Membership::Storyteller => match payload.player_id {
                Some(player_id) if player_id == current.id => {}
                Some(_) => return Err(not_your_turn()),
                None => {
                    return Err(ApiError::new(ErrorCode::BadRequest).with_detail(
                        "The storyteller must give the player_id of the current player",
                    ));
                }
            },
        }

        let card = GameCardRepository::pick(conn, game.id, position, current.id)
            .await?
            .ok_or_else(|| {
                ApiError::new(ErrorCode::CardNotAvailable)
                    .with_detail(format!("Card {position} is not available"))
            })?;

        let roles = load_roles(conn, &game.script_id).await?;
        let real_role = roles
            .get(&card.role_id)
            .ok_or_else(|| ApiError::internal(format!("Unknown role '{}'", card.role_id)))?;
        let alignment = real_role.default_alignment;
        let shown_role = role_summary(
            &roles,
            card.shown_role_id.as_deref().unwrap_or(&card.role_id),
        )?;

        GamePlayerRepository::update(
            conn,
            current.id,
            GamePlayerChangeset {
                role_id: Some(Some(card.role_id.clone())),
                shown_role_id: Some(card.shown_role_id.clone()),
                current_alignment: Some(Some(alignment)),
                ..Default::default()
            },
        )
        .await?;

        log_public_event(
            conn,
            &game,
            "card_picked",
            user_id,
            serde_json::json!({ "position": position, "player_id": current.id }),
        )
        .await?;
        log_event(
            conn,
            &game,
            "your_role",
            EventAudience::Player,
            Some(current.id),
            user_id,
            serde_json::json!({ "role_id": shown_role.id }),
        )
        .await?;
        log_event(
            conn,
            &game,
            "role_assigned",
            EventAudience::Storyteller,
            None,
            user_id,
            serde_json::json!({
                "player_id": current.id,
                "role_id": card.role_id,
                "shown_role_id": card.shown_role_id,
            }),
        )
        .await?;

        // Dernière carte : la première nuit commence
        let mut game_status = game.status;
        if GamePlayerRepository::find_current_picker(conn, game.id)
            .await?
            .is_none()
        {
            let game = GameRepository::update(
                conn,
                game.id,
                GameChangeset {
                    status: Some(GameStatus::FirstNight),
                    current_round: Some(1),
                    ..Default::default()
                },
            )
            .await?;
            crate::modules::game::night::steps::create_night_steps(conn, &game, user_id).await?;
            log_public_event(
                conn,
                &game,
                "night_started",
                user_id,
                serde_json::json!({ "round": 1 }),
            )
            .await?;
            game_status = game.status;
        }

        Ok(PickCardResponse {
            position,
            player_id: current.id,
            role: shown_role,
            game_status,
        })
    })
    .await
}
