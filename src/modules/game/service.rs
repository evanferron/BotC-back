use diesel_async::{AsyncConnection, AsyncPgConnection};
use uuid::Uuid;

use crate::core::errors::ApiError;
use crate::core::repository::PaginationParams;
use crate::db::game::model::{Game, GameChangeset, GameStatus, NewGame};
use crate::db::game::repository::GameRepository;
use crate::db::game_event::model::{EventAudience, NewGameEvent};
use crate::db::game_event::repository::GameEventRepository;
use std::collections::HashMap;

use crate::db::composition_template::repository::CompositionTemplateRepository;
use crate::db::game_card::model::{GameCardChangeset, NewGameCard};
use crate::db::game_card::repository::GameCardRepository;
use crate::db::game_player::model::{GamePlayer, GamePlayerChangeset, NewGamePlayer};
use crate::db::game_player::repository::GamePlayerRepository;
use crate::db::role::model::Role;
use crate::db::role::repository::RoleRepository;
use crate::modules::game::composition::{draw_composition, shuffled_positions};
use crate::modules::game::dto::{
    CardResponse, CreateGameRequest, DistributionResponse, GameResponse, JoinGameRequest,
    JoinGameResponse, PickCardRequest, PickCardResponse, PlayerResponse, RoleSummary,
    UpdateGameRequest,
};

/// Génère un code de salle de 6 caractères hexadécimaux en majuscules.
fn generate_room_code() -> String {
    Uuid::new_v4().simple().to_string()[..6].to_uppercase()
}

/// Même message pour une partie inexistante et une partie dont on n'est pas membre :
/// un non-membre ne doit pas pouvoir deviner qu'une partie existe.
pub(crate) fn game_not_found(id: Uuid) -> ApiError {
    ApiError::NotFound(format!("Game '{}' not found", id))
}

// ---------------------------------------------------------------------------
// Appartenance à une partie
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

/// Charge une partie dont le compte est membre (conteur ou joueur), sinon `NotFound`.
pub(crate) async fn load_game_for_member(
    conn: &mut AsyncPgConnection,
    id: Uuid,
    user_id: Uuid,
) -> Result<Game, ApiError> {
    let game = GameRepository::find_by_id(conn, id)
        .await?
        .ok_or_else(|| game_not_found(id))?;
    match find_membership(conn, &game, user_id).await? {
        Some(_) => Ok(game),
        None => Err(game_not_found(id)),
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
        Some(Membership::Player(_)) => Err(ApiError::Authorization(format!(
            "Only the storyteller can {action}"
        ))),
        None => Err(game_not_found(game.id)),
    }
}

// ---------------------------------------------------------------------------
// Journal
// ---------------------------------------------------------------------------

/// Ajoute un événement au journal de la partie.
/// À appeler dans la transaction de l'action, après le verrou sur la partie.
pub(crate) async fn log_event(
    conn: &mut AsyncPgConnection,
    game: &Game,
    event_type: &str,
    audience: EventAudience,
    player_id: Option<Uuid>,
    actor_user_id: Uuid,
    payload: serde_json::Value,
) -> Result<(), ApiError> {
    let seq = GameEventRepository::next_seq(conn, game.id).await?;
    GameEventRepository::create(
        conn,
        NewGameEvent {
            game_id: game.id,
            seq,
            round_number: game.current_round,
            event_type: event_type.to_string(),
            audience,
            player_id,
            actor_user_id: Some(actor_user_id),
            payload,
        },
    )
    .await?;
    Ok(())
}

/// Ajoute un événement public au journal de la partie.
pub(crate) async fn log_public_event(
    conn: &mut AsyncPgConnection,
    game: &Game,
    event_type: &str,
    actor_user_id: Uuid,
    payload: serde_json::Value,
) -> Result<(), ApiError> {
    log_event(
        conn,
        game,
        event_type,
        EventAudience::Public,
        None,
        actor_user_id,
        payload,
    )
    .await
}

// ---------------------------------------------------------------------------
// CRUD
// ---------------------------------------------------------------------------

/// Parties dont le compte est membre (conteur ou joueur), les plus récentes d'abord.
pub async fn get_all_by_user(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    params: PaginationParams,
) -> Result<Vec<GameResponse>, ApiError> {
    let items = GameRepository::find_paginated_by_user(conn, user_id, params).await?;
    Ok(items.into_iter().map(GameResponse::from).collect())
}

/// Partie réservée à ses membres : `NotFound` pour les autres.
pub async fn get_by_id(
    conn: &mut AsyncPgConnection,
    id: Uuid,
    user_id: Uuid,
) -> Result<GameResponse, ApiError> {
    load_game_for_member(conn, id, user_id)
        .await
        .map(GameResponse::from)
}

pub async fn create(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    payload: CreateGameRequest,
) -> Result<GameResponse, ApiError> {
    let new_item = NewGame {
        room_code: generate_room_code(),
        storyteller_id: user_id,
        script_id: payload.script_id,
        status: GameStatus::Lobby,
        player_count: payload.player_count,
        current_round: 0,
    };
    Ok(GameResponse::from(
        GameRepository::create(conn, new_item).await?,
    ))
}

pub async fn update(
    conn: &mut AsyncPgConnection,
    id: Uuid,
    user_id: Uuid,
    payload: UpdateGameRequest,
) -> Result<GameResponse, ApiError> {
    let item = GameRepository::find_by_id(conn, id)
        .await?
        .ok_or_else(|| game_not_found(id))?;

    if item.storyteller_id != user_id {
        return Err(ApiError::Authorization(
            "You can only update your own games".to_string(),
        ));
    }

    // Diesel refuse un UPDATE sans aucun champ à modifier.
    if payload.status.is_none() {
        return Ok(GameResponse::from(item));
    }

    let changeset = GameChangeset {
        status: payload.status,
        ..Default::default()
    };
    Ok(GameResponse::from(
        GameRepository::update(conn, id, changeset).await?,
    ))
}

pub async fn delete(conn: &mut AsyncPgConnection, id: Uuid, user_id: Uuid) -> Result<(), ApiError> {
    let item = GameRepository::find_by_id(conn, id)
        .await?
        .ok_or_else(|| game_not_found(id))?;

    if item.storyteller_id != user_id {
        return Err(ApiError::Authorization(
            "You can only delete your own games".to_string(),
        ));
    }

    GameRepository::delete(conn, id).await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Lobby
// ---------------------------------------------------------------------------

/// Rejoint une partie avec son code.
///
/// - Idempotent : un compte déjà joueur retrouve sa place, quelle que soit la phase
///   (reprise après un téléphone verrouillé ou un rechargement).
/// - Sinon : partie en `LOBBY`, non pleine, et le conteur ne peut pas être joueur de sa partie.
///
/// La partie est verrouillée pendant la transaction : deux joueurs qui rejoignent en même temps
/// la dernière place ne peuvent pas la prendre tous les deux.
pub async fn join(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    payload: JoinGameRequest,
) -> Result<JoinGameResponse, ApiError> {
    let room_code = payload.room_code.trim().to_uppercase();

    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = GameRepository::find_by_room_code_for_update(conn, &room_code)
            .await?
            .ok_or_else(|| ApiError::NotFound("No game with this room code".to_string()))?;

        if game.storyteller_id == user_id {
            return Err(ApiError::Conflict(
                "The storyteller cannot join their own game as a player".to_string(),
            ));
        }

        if let Some(player) =
            GamePlayerRepository::find_by_game_and_user(conn, game.id, user_id).await?
        {
            return Ok(JoinGameResponse {
                player_id: player.id,
                game: GameResponse::from(game),
            });
        }

        if game.status != GameStatus::Lobby {
            return Err(ApiError::Conflict(
                "The game has already started".to_string(),
            ));
        }

        let joined = GamePlayerRepository::count_by_game(conn, game.id).await?;
        if joined >= i64::from(game.player_count) {
            return Err(ApiError::Conflict("The game is full".to_string()));
        }

        let player = GamePlayerRepository::create(
            conn,
            NewGamePlayer {
                game_id: game.id,
                user_id,
                seat_position: None,
            },
        )
        .await?;

        log_public_event(
            conn,
            &game,
            "player_joined",
            user_id,
            serde_json::json!({ "player_id": player.id }),
        )
        .await?;

        Ok(JoinGameResponse {
            player_id: player.id,
            game: GameResponse::from(game),
        })
    })
    .await
}

/// Joueurs de la partie (vue publique), réservé aux membres.
pub async fn get_players(
    conn: &mut AsyncPgConnection,
    id: Uuid,
    user_id: Uuid,
) -> Result<Vec<PlayerResponse>, ApiError> {
    let game = load_game_for_member(conn, id, user_id).await?;
    let players = GamePlayerRepository::find_by_game_with_pseudo(conn, game.id).await?;
    Ok(players.into_iter().map(PlayerResponse::from).collect())
}

/// Un joueur quitte la partie, seulement pendant le `LOBBY`.
pub async fn leave(conn: &mut AsyncPgConnection, id: Uuid, user_id: Uuid) -> Result<(), ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = GameRepository::find_by_id_for_update(conn, id)
            .await?
            .ok_or_else(|| game_not_found(id))?;

        let player = match find_membership(conn, &game, user_id).await? {
            Some(Membership::Player(player)) => player,
            Some(Membership::Storyteller) => {
                return Err(ApiError::Conflict(
                    "The storyteller cannot leave their own game".to_string(),
                ));
            }
            None => return Err(game_not_found(id)),
        };

        if game.status != GameStatus::Lobby {
            return Err(ApiError::Conflict(
                "Players can only leave before the game starts".to_string(),
            ));
        }

        GamePlayerRepository::delete(conn, player.id).await?;
        log_public_event(
            conn,
            &game,
            "player_left",
            user_id,
            serde_json::json!({ "player_id": player.id }),
        )
        .await
    })
    .await
}

/// Le conteur exclut un joueur, seulement pendant le `LOBBY`.
pub async fn kick_player(
    conn: &mut AsyncPgConnection,
    id: Uuid,
    player_id: Uuid,
    user_id: Uuid,
) -> Result<(), ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = GameRepository::find_by_id_for_update(conn, id)
            .await?
            .ok_or_else(|| game_not_found(id))?;

        match find_membership(conn, &game, user_id).await? {
            Some(Membership::Storyteller) => {}
            Some(Membership::Player(_)) => {
                return Err(ApiError::Authorization(
                    "Only the storyteller can remove a player".to_string(),
                ));
            }
            None => return Err(game_not_found(id)),
        }

        if game.status != GameStatus::Lobby {
            return Err(ApiError::Conflict(
                "Players can only be removed before the game starts".to_string(),
            ));
        }

        let player = GamePlayerRepository::find_by_id(conn, player_id)
            .await?
            .filter(|p| p.game_id == game.id)
            .ok_or_else(|| {
                ApiError::NotFound(format!("Player '{}' not found in this game", player_id))
            })?;

        GamePlayerRepository::delete(conn, player.id).await?;
        log_public_event(
            conn,
            &game,
            "player_kicked",
            user_id,
            serde_json::json!({ "player_id": player.id }),
        )
        .await
    })
    .await
}

// ---------------------------------------------------------------------------
// Lancement et distribution
// ---------------------------------------------------------------------------

/// Rôles du script de la partie, indexés par id.
pub(crate) async fn load_roles(
    conn: &mut AsyncPgConnection,
    script_id: &str,
) -> Result<HashMap<String, Role>, ApiError> {
    Ok(RoleRepository::find_by_script(conn, script_id)
        .await?
        .into_iter()
        .map(|role| (role.id.clone(), role))
        .collect())
}

pub(crate) fn role_summary(
    roles: &HashMap<String, Role>,
    role_id: &str,
) -> Result<RoleSummary, ApiError> {
    roles
        .get(role_id)
        .map(RoleSummary::from)
        .ok_or_else(|| ApiError::InternalServer(format!("Unknown role '{role_id}'")))
}

/// Le conteur lance la partie : passage en `DISTRIBUTION`.
///
/// - La table doit être complète (`player_count` joueurs).
/// - Sans composition choisie, une composition par défaut est tirée selon la répartition officielle.
/// - Les joueurs sans place reçoivent une place dans l'ordre d'arrivée.
/// - Les cartes sont mélangées (leur position ne révèle rien) et l'ordre de pioche est tiré au hasard.
pub async fn start(
    conn: &mut AsyncPgConnection,
    id: Uuid,
    user_id: Uuid,
) -> Result<GameResponse, ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = GameRepository::find_by_id_for_update(conn, id)
            .await?
            .ok_or_else(|| game_not_found(id))?;
        require_storyteller(conn, &game, user_id, "start the game").await?;

        if game.status != GameStatus::Lobby {
            return Err(ApiError::Conflict(
                "The game has already started".to_string(),
            ));
        }

        let players = GamePlayerRepository::find_by_game(conn, game.id).await?;
        if players.len() != game.player_count as usize {
            return Err(ApiError::Conflict(format!(
                "The table is not complete: {}/{} players",
                players.len(),
                game.player_count
            )));
        }

        // Composition : celle du conteur, sinon une composition par défaut
        let mut cards = GameCardRepository::find_by_game(conn, game.id).await?;
        if cards.is_empty() {
            let template = CompositionTemplateRepository::find_by_id(conn, game.player_count)
                .await?
                .ok_or_else(|| {
                    ApiError::BadRequest(format!(
                        "No default composition for {} players",
                        game.player_count
                    ))
                })?;
            let roles = RoleRepository::find_by_script(conn, &game.script_id).await?;
            let drawn = draw_composition(&roles, &template, &mut rand::rng())
                .map_err(ApiError::InternalServer)?;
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
            return Err(ApiError::Conflict(format!(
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
    id: Uuid,
    user_id: Uuid,
) -> Result<DistributionResponse, ApiError> {
    let game = GameRepository::find_by_id(conn, id)
        .await?
        .ok_or_else(|| game_not_found(id))?;
    let membership = find_membership(conn, &game, user_id)
        .await?
        .ok_or_else(|| game_not_found(id))?;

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
    id: Uuid,
    position: i32,
    user_id: Uuid,
    payload: PickCardRequest,
) -> Result<PickCardResponse, ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = GameRepository::find_by_id_for_update(conn, id)
            .await?
            .ok_or_else(|| game_not_found(id))?;
        let membership = find_membership(conn, &game, user_id)
            .await?
            .ok_or_else(|| game_not_found(id))?;

        if game.status != GameStatus::Distribution {
            return Err(ApiError::Conflict(
                "Cards can only be picked during the distribution".to_string(),
            ));
        }

        let current = GamePlayerRepository::find_current_picker(conn, game.id)
            .await?
            .ok_or_else(|| ApiError::Conflict("All cards have been picked".to_string()))?;

        let not_your_turn = || ApiError::Authorization("It is not your turn to pick".to_string());
        match membership {
            Membership::Player(player) if player.id == current.id => {}
            Membership::Player(_) => return Err(not_your_turn()),
            Membership::Storyteller => match payload.player_id {
                Some(player_id) if player_id == current.id => {}
                Some(_) => return Err(not_your_turn()),
                None => {
                    return Err(ApiError::BadRequest(
                        "The storyteller must give the player_id of the current player".to_string(),
                    ));
                }
            },
        }

        let card = GameCardRepository::pick(conn, game.id, position, current.id)
            .await?
            .ok_or_else(|| ApiError::Conflict(format!("Card {position} is not available")))?;

        let roles = load_roles(conn, &game.script_id).await?;
        let real_role = roles
            .get(&card.role_id)
            .ok_or_else(|| ApiError::InternalServer(format!("Unknown role '{}'", card.role_id)))?;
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
            crate::modules::night::service::create_night_steps(conn, &game).await?;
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

// ---------------------------------------------------------------------------
// Outils de développement
// ---------------------------------------------------------------------------

/// Développement uniquement : complète la table avec les comptes de test `joueur1` à `joueur15`
/// (créés au besoin, mot de passe `seed::DEV_USERS_PASSWORD`). Sert à tester une partie seul.
pub async fn dev_fill(
    conn: &mut AsyncPgConnection,
    id: Uuid,
    user_id: Uuid,
) -> Result<Vec<PlayerResponse>, ApiError> {
    use crate::db::schema::{game_players, users};
    use crate::db::user::model::NewUser;
    use diesel::{ExpressionMethods, QueryDsl};
    use diesel_async::RunQueryDsl;

    // Pseudos des joueurs de test, sans le compte « conteur »
    let pseudos: Vec<String> = crate::seed::dev_user_pseudos()
        .into_iter()
        .filter(|p| p.starts_with("joueur"))
        .collect();

    // Coût bcrypt minimal, comme le seeder : ces comptes ne servent qu'en local
    let hash = bcrypt::hash(crate::seed::DEV_USERS_PASSWORD, 4)
        .map_err(|e| ApiError::InternalServer(e.to_string()))?;
    let new_users: Vec<NewUser> = pseudos
        .iter()
        .map(|pseudo| NewUser {
            id: Uuid::new_v4(),
            pseudo: pseudo.clone(),
            password: hash.clone(),
        })
        .collect();

    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = GameRepository::find_by_id_for_update(conn, id)
            .await?
            .ok_or_else(|| game_not_found(id))?;
        require_storyteller(conn, &game, user_id, "fill the table").await?;

        if game.status != GameStatus::Lobby {
            return Err(ApiError::Conflict(
                "The game has already started".to_string(),
            ));
        }

        diesel::insert_into(users::table)
            .values(&new_users)
            .on_conflict(users::pseudo)
            .do_nothing()
            .execute(conn)
            .await?;

        let joined = GamePlayerRepository::count_by_game(conn, game.id).await?;
        let missing = usize::try_from(i64::from(game.player_count) - joined).unwrap_or(0);

        let already_in = game_players::table
            .filter(game_players::game_id.eq(game.id))
            .select(game_players::user_id);
        let mut candidates: Vec<(Uuid, String)> = users::table
            .filter(users::pseudo.eq_any(&pseudos))
            .filter(users::id.ne(game.storyteller_id))
            .filter(users::id.ne_all(already_in))
            .select((users::id, users::pseudo))
            .load(conn)
            .await?;
        // joueur1, joueur2… joueur10 dans l'ordre numérique
        candidates.sort_by_key(|(_, pseudo)| {
            pseudo
                .trim_start_matches("joueur")
                .parse::<u32>()
                .unwrap_or(u32::MAX)
        });

        for (dev_user_id, _) in candidates.into_iter().take(missing) {
            let player = GamePlayerRepository::create(
                conn,
                NewGamePlayer {
                    game_id: game.id,
                    user_id: dev_user_id,
                    seat_position: None,
                },
            )
            .await?;
            log_public_event(
                conn,
                &game,
                "player_joined",
                dev_user_id,
                serde_json::json!({ "player_id": player.id }),
            )
            .await?;
        }

        let players = GamePlayerRepository::find_by_game_with_pseudo(conn, game.id).await?;
        Ok(players.into_iter().map(PlayerResponse::from).collect())
    })
    .await
}
