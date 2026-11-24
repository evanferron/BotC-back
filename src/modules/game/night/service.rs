//! Moteur de nuit : le conteur déroule les réveils, les joueurs répondent, rien n'est public
//! avant le lever du jour.

use crate::modules::game::end::service::finish_if_over;
use crate::modules::game::undo::take_snapshot;
use crate::modules::realtime::notify;
use std::collections::HashMap;

use diesel_async::{AsyncConnection, AsyncPgConnection};
use uuid::Uuid;

use crate::common::error::{ApiError, ErrorCode};
use crate::db::demon_bluff::model::NewDemonBluff;
use crate::db::demon_bluff::repository::DemonBluffRepository;
use crate::db::game::model::{Game, GameChangeset, GameStatus};
use crate::db::game::repository::GameRepository;
use crate::db::game_event::model::EventAudience;
use crate::db::game_player::model::{GamePlayer, GamePlayerChangeset};
use crate::db::game_player::repository::GamePlayerRepository;
use crate::db::night_action::model::{
    ActionStatus, NewNightAction, NightAction, NightActionChangeset,
};
use crate::db::night_action::repository::NightActionRepository;
use crate::db::player_message::model::{MessageKind, NewPlayerMessage};
use crate::db::player_message::repository::PlayerMessageRepository;
use crate::db::repository::prelude::*;
use crate::db::role::model::{ActionKind, CharacterType, Role};
use crate::db::role::repository::RoleRepository;
use crate::modules::game::dto::RoleSummary;
use crate::modules::game::night::autopilot::{advance, open_night, progress};
use crate::modules::game::night::dto::{
    AddStepRequest, EndNightRequest, EndNightResponse, MessageResponse, NightPromptResponse,
    NightResponse, NightStepResponse, PromptResponse, ResolveStepRequest, SendMessageRequest,
    StepActor, StepChoice, StepDecision,
};
use crate::modules::game::night::effects::{apply_choice, draw_red_herring};
use crate::modules::game::night::plan::{
    CUSTOM_STEP, DEMON_INFO, MINION_INFO, draw_demon_bluffs, plan_night,
};
use crate::modules::game::service::{
    Membership, find_membership, game_not_found, load_game_for_member, load_roles, log_event,
    log_public_event, require_storyteller,
};
use crate::modules::game::tokens::expire_at_dusk;

fn is_night(status: GameStatus) -> bool {
    matches!(status, GameStatus::FirstNight | GameStatus::Night)
}

fn not_night() -> ApiError {
    ApiError::new(ErrorCode::WrongPhase).with_detail("The game is not in a night phase")
}

/// Partie verrouillée dont le compte est le conteur.
async fn lock_game_as_storyteller(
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

/// Partie dont le compte est joueur (le conteur reçoit 403 : ces routes sont celles des joueurs).
async fn load_game_as_player(
    conn: &mut AsyncPgConnection,
    id: Uuid,
    user_id: Uuid,
    lock: bool,
) -> Result<(Game, GamePlayer), ApiError> {
    let game = if lock {
        GameRepository::find_by_id_for_update(conn, id).await?
    } else {
        GameRepository::find_by_id(conn, id).await?
    }
    .ok_or_else(game_not_found)?;
    match find_membership(conn, &game, user_id).await? {
        Some(Membership::Player(player)) => Ok((game, player)),
        Some(Membership::Storyteller) => {
            Err(ApiError::new(ErrorCode::Forbidden)
                .with_detail("This route is reserved to players"))
        }
        None => Err(game_not_found()),
    }
}

/// Étape de la nuit en cours, sinon `NotFound`.
async fn load_step(
    conn: &mut AsyncPgConnection,
    game: &Game,
    step_id: Uuid,
) -> Result<NightAction, ApiError> {
    NightActionRepository::find_by_id(conn, step_id)
        .await?
        .filter(|s| s.game_id == game.id && s.round_number == game.current_round)
        .ok_or_else(|| ApiError::new(ErrorCode::NightStepNotFound))
}

fn ensure_player_in_game(players: &[GamePlayer], id: Uuid) -> Result<(), ApiError> {
    if players.iter().any(|p| p.id == id) {
        Ok(())
    } else {
        Err(ApiError::new(ErrorCode::BadRequest)
            .with_detail(format!("Player '{id}' is not in this game")))
    }
}

fn ensure_role_in_script(roles: &HashMap<String, Role>, id: &str) -> Result<(), ApiError> {
    if roles.contains_key(id) {
        Ok(())
    } else {
        Err(ApiError::new(ErrorCode::BadRequest)
            .with_detail(format!("Role '{id}' is not in this script")))
    }
}

/// Cibles d'une étape : premier joueur, second joueur, rôle.
type Targets = (Option<Uuid>, Option<Uuid>, Option<String>);

/// Le rôle de l'étape permet-il à son joueur de se désigner lui-même ? (le Moine : non).
/// Vaut pour le rôle de l'étape, celui que le joueur croit avoir : l'Ivrogne qui se croit Moine
/// suit la même règle.
pub(crate) fn can_choose_self(step: &NightAction, roles: &HashMap<String, Role>) -> bool {
    step.role_id
        .as_ref()
        .and_then(|id| roles.get(id))
        .is_none_or(|role| role.can_choose_self)
}

/// Vérifie un choix selon le gabarit et le rôle de l'étape, et renvoie
/// `(cible, seconde cible, rôle)`.
fn validate_choice(
    step: &NightAction,
    choice: &StepChoice,
    players: &[GamePlayer],
    roles: &HashMap<String, Role>,
) -> Result<Targets, ApiError> {
    let targets = validate_shape(step.action_kind, choice, players, roles)?;
    if let Some(actor) = step.actor_id
        && !can_choose_self(step, roles)
        && (targets.0 == Some(actor) || targets.1 == Some(actor))
    {
        return Err(ApiError::new(ErrorCode::BadRequest)
            .with_detail("This role cannot choose its own player"));
    }
    Ok(targets)
}

/// Vérifie la forme d'un choix selon le gabarit de l'étape.
fn validate_shape(
    kind: ActionKind,
    choice: &StepChoice,
    players: &[GamePlayer],
    roles: &HashMap<String, Role>,
) -> Result<Targets, ApiError> {
    let bad = |msg: &str| Err(ApiError::new(ErrorCode::BadRequest).with_detail(msg));
    match kind {
        ActionKind::ChooseOnePlayer => {
            let (Some(target), None, None) = (
                choice.target_id,
                choice.second_target_id,
                &choice.target_role_id,
            ) else {
                return bad("Exactly one player is expected");
            };
            ensure_player_in_game(players, target)?;
            Ok((Some(target), None, None))
        }
        ActionKind::ChooseTwoPlayers => {
            let (Some(first), Some(second), None) = (
                choice.target_id,
                choice.second_target_id,
                &choice.target_role_id,
            ) else {
                return bad("Exactly two players are expected");
            };
            if first == second {
                return bad("The two players must be different");
            }
            ensure_player_in_game(players, first)?;
            ensure_player_in_game(players, second)?;
            Ok((Some(first), Some(second), None))
        }
        ActionKind::ChooseRole => {
            let (None, None, Some(role_id)) = (
                choice.target_id,
                choice.second_target_id,
                &choice.target_role_id,
            ) else {
                return bad("Exactly one role is expected");
            };
            ensure_role_in_script(roles, role_id)?;
            Ok((None, None, Some(role_id.clone())))
        }
        ActionKind::Confirm | ActionKind::None => {
            if choice.target_id.is_some()
                || choice.second_target_id.is_some()
                || choice.target_role_id.is_some()
            {
                return bad("No choice is expected for this step");
            }
            Ok((None, None, None))
        }
    }
}

// ---------------------------------------------------------------------------
// Entrée dans une nuit
// ---------------------------------------------------------------------------

/// Crée les étapes de la nuit `game.current_round`. À la première nuit, tire aussi les rôles
/// bluff du Démon. À appeler dans la transaction qui fait entrer la partie dans la nuit.
pub async fn create_night_steps(
    conn: &mut AsyncPgConnection,
    game: &Game,
    user_id: Uuid,
) -> Result<(), ApiError> {
    let first_night = game.status == GameStatus::FirstNight;
    let roles = RoleRepository::find_by_script(conn, &game.script_id).await?;
    let players = GamePlayerRepository::find_by_game(conn, game.id).await?;

    let planned = plan_night(&roles, &players, first_night);
    let needs_bluffs = planned.iter().any(|s| s.action_type == DEMON_INFO);
    let new_steps = planned
        .into_iter()
        .enumerate()
        .map(|(index, step)| NewNightAction {
            game_id: game.id,
            round_number: game.current_round,
            step_order: index as i32 + 1,
            role_id: step.role_id,
            actor_id: step.actor_id,
            action_type: step.action_type,
            action_kind: step.action_kind,
        })
        .collect::<Vec<_>>();
    if !new_steps.is_empty() {
        NightActionRepository::create_many(conn, new_steps).await?;
    }

    if needs_bluffs {
        // `ThreadRng` ne doit pas traverser un `.await`
        let bluffs = draw_demon_bluffs(&roles, &players, &mut rand::rng());
        let new_bluffs = bluffs
            .into_iter()
            .map(|role_id| NewDemonBluff {
                game_id: game.id,
                role_id,
            })
            .collect();
        DemonBluffRepository::create_many(conn, new_bluffs).await?;
    }
    if first_night {
        draw_red_herring(conn, game, &players, user_id).await?;
    }
    open_night(conn, game, user_id).await
}

// ---------------------------------------------------------------------------
// Vue conteur
// ---------------------------------------------------------------------------

/// Étapes de la nuit en cours (ou de la dernière nuit jouée), réservé au conteur.
pub async fn get_night(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<NightResponse, ApiError> {
    let game = GameRepository::find_by_id(conn, id)
        .await?
        .ok_or_else(game_not_found)?;
    require_storyteller(conn, &game, user_id, "see the night steps").await?;

    let is_first_night = game.current_round == 1;
    let roles = load_roles(conn, &game.script_id).await?;
    let players: HashMap<Uuid, (GamePlayer, String)> =
        GamePlayerRepository::find_by_game_with_pseudo(conn, game.id)
            .await?
            .into_iter()
            .map(|(player, pseudo)| (player.id, (player, pseudo)))
            .collect();

    let steps = NightActionRepository::find_by_game_and_round(conn, game.id, game.current_round)
        .await?
        .into_iter()
        .map(|step| {
            let role = step.role_id.as_ref().and_then(|id| roles.get(id));
            let reminder = role.and_then(|r| {
                if is_first_night {
                    r.first_night_reminder.clone()
                } else {
                    r.other_night_reminder.clone()
                }
            });
            let actor = step
                .actor_id
                .and_then(|id| players.get(&id))
                .map(|(player, pseudo)| StepActor {
                    id: player.id,
                    pseudo: pseudo.clone(),
                    is_alive: player.is_alive,
                    believes_role: step.role_id.is_some() && player.role_id != step.role_id,
                });
            NightStepResponse {
                can_choose_self: can_choose_self(&step, &roles),
                id: step.id,
                step_order: step.step_order,
                action_type: step.action_type,
                action_kind: step.action_kind,
                status: step.status,
                role: role.map(RoleSummary::from),
                reminder,
                actor,
                target_id: step.target_id,
                second_target_id: step.second_target_id,
                target_role_id: step.target_role_id,
                storyteller_note: step.storyteller_note,
            }
        })
        .collect();

    let demon_bluffs = DemonBluffRepository::find_by_game(conn, game.id)
        .await?
        .iter()
        .filter_map(|b| roles.get(&b.role_id).map(RoleSummary::from))
        .collect();

    let progress = progress(conn, &game).await?;
    Ok(NightResponse {
        round: game.current_round,
        is_first_night,
        steps,
        demon_bluffs,
        resolved: progress.resolved,
        proposed_deaths: progress.proposed_deaths,
        waiting_count: progress.waiting_count,
    })
}

/// Envoie les informations d'équipe : alliés et Démon aux Sbires, Sbires et bluffs au Démon.
pub(crate) async fn send_team_info(
    conn: &mut AsyncPgConnection,
    game: &Game,
    step: &NightAction,
    user_id: Uuid,
) -> Result<(), ApiError> {
    let roles = load_roles(conn, &game.script_id).await?;
    let players = GamePlayerRepository::find_by_game(conn, game.id).await?;
    let of_type = |kind: CharacterType| -> Vec<Uuid> {
        players
            .iter()
            .filter(|p| {
                p.role_id
                    .as_ref()
                    .and_then(|id| roles.get(id))
                    .is_some_and(|r| r.character_type == kind)
            })
            .map(|p| p.id)
            .collect()
    };
    let demons = of_type(CharacterType::Demon);
    let minions = of_type(CharacterType::Minion);

    let messages: Vec<(Uuid, serde_json::Value)> = if step.action_type == MINION_INFO {
        minions
            .iter()
            .map(|me| {
                let allies: Vec<Uuid> = minions.iter().copied().filter(|id| id != me).collect();
                (
                    *me,
                    serde_json::json!({ "demon_ids": demons, "minion_ids": allies }),
                )
            })
            .collect()
    } else {
        let bluffs: Vec<String> = DemonBluffRepository::find_by_game(conn, game.id)
            .await?
            .into_iter()
            .map(|b| b.role_id)
            .collect();
        demons
            .iter()
            .map(|me| {
                (
                    *me,
                    serde_json::json!({ "minion_ids": minions, "bluff_role_ids": bluffs }),
                )
            })
            .collect()
    };

    for (recipient_id, payload) in messages {
        let message = PlayerMessageRepository::create(
            conn,
            NewPlayerMessage {
                game_id: game.id,
                recipient_id,
                night_action_id: Some(step.id),
                round_number: game.current_round,
                kind: MessageKind::TeamInfo,
                content: None,
                payload,
            },
        )
        .await?;
        log_event(
            conn,
            game,
            "storyteller_message",
            EventAudience::Player,
            Some(recipient_id),
            user_id,
            serde_json::json!({ "message_id": message.id }),
        )
        .await?;
    }
    Ok(())
}

/// Le conteur active une étape : le joueur reçoit sa demande.
/// Les étapes d'équipe envoient directement les informations et sont terminées.
pub async fn activate_step(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
    step_id: Uuid,
) -> Result<(), ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = lock_game_as_storyteller(conn, id, user_id, "run the night").await?;
        take_snapshot(conn, &game, "Étape de nuit lancée").await?;
        if !is_night(game.status) {
            return Err(not_night());
        }
        let step = load_step(conn, &game, step_id).await?;
        if step.status != ActionStatus::Pending {
            return Err(ApiError::new(ErrorCode::InvalidStepState)
                .with_detail("Only a pending step can be activated"));
        }

        let status = if step.action_type == MINION_INFO || step.action_type == DEMON_INFO {
            send_team_info(conn, &game, &step, user_id).await?;
            ActionStatus::Accepted
        } else {
            let actor_id = step.actor_id.ok_or_else(|| {
                ApiError::new(ErrorCode::InvalidStepState)
                    .with_detail("No player has this role: skip the step")
            })?;
            if step.action_kind == ActionKind::None {
                ActionStatus::Accepted
            } else {
                log_event(
                    conn,
                    &game,
                    "night_prompt",
                    EventAudience::Player,
                    Some(actor_id),
                    user_id,
                    serde_json::json!({ "step_id": step.id, "action_kind": step.action_kind }),
                )
                .await?;
                ActionStatus::WaitingPlayer
            }
        };

        let resolved_at = (status == ActionStatus::Accepted).then(chrono::Utc::now);
        NightActionRepository::update(
            conn,
            step.id,
            NightActionChangeset {
                status: Some(status),
                resolved_at: Some(resolved_at),
                ..Default::default()
            },
        )
        .await?;
        advance(conn, &game, user_id).await
    })
    .await
}

/// Ferme la demande d'un joueur (étape passée ou décidée par le conteur avant sa réponse).
async fn close_prompt(
    conn: &mut AsyncPgConnection,
    game: &Game,
    step: &NightAction,
    user_id: Uuid,
) -> Result<(), ApiError> {
    if step.status == ActionStatus::WaitingPlayer {
        log_event(
            conn,
            game,
            "night_prompt_closed",
            EventAudience::Player,
            step.actor_id,
            user_id,
            serde_json::json!({ "step_id": step.id }),
        )
        .await?;
    }
    Ok(())
}

/// Le conteur accepte, modifie ou ignore un choix. Il peut aussi décider sans attendre le joueur
/// (« choisir à sa place ») : la demande du joueur est alors fermée.
pub async fn resolve_step(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
    step_id: Uuid,
    payload: ResolveStepRequest,
) -> Result<(), ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = lock_game_as_storyteller(conn, id, user_id, "run the night").await?;
        take_snapshot(conn, &game, "Décision sur une étape de nuit").await?;
        if !is_night(game.status) {
            return Err(not_night());
        }
        let step = load_step(conn, &game, step_id).await?;
        if !matches!(
            step.status,
            ActionStatus::WaitingPlayer | ActionStatus::Received
        ) {
            return Err(ApiError::new(ErrorCode::InvalidStepState)
                .with_detail("Only a step waiting for or holding a choice can be resolved"));
        }

        let mut changeset = NightActionChangeset {
            storyteller_note: Some(payload.note.clone()),
            resolved_at: Some(Some(chrono::Utc::now())),
            ..Default::default()
        };
        match payload.decision {
            StepDecision::Accepted => {
                if step.status != ActionStatus::Received {
                    return Err(ApiError::new(ErrorCode::InvalidStepState)
                        .with_detail("There is no choice to accept yet"));
                }
                changeset.status = Some(ActionStatus::Accepted);
            }
            StepDecision::Ignored => changeset.status = Some(ActionStatus::Ignored),
            StepDecision::Modified => {
                let choice = payload.choice.as_ref().ok_or_else(|| {
                    ApiError::new(ErrorCode::BadRequest)
                        .with_detail("A modified decision needs a choice")
                })?;
                let players = GamePlayerRepository::find_by_game(conn, game.id).await?;
                let roles = load_roles(conn, &game.script_id).await?;
                let (target, second, role) = validate_choice(&step, choice, &players, &roles)?;
                log_event(
                    conn,
                    &game,
                    "night_choice_modified",
                    EventAudience::Storyteller,
                    None,
                    user_id,
                    serde_json::json!({
                        "step_id": step.id,
                        "player_id": step.actor_id,
                        "original": {
                            "target_id": step.target_id,
                            "second_target_id": step.second_target_id,
                            "target_role_id": step.target_role_id,
                        },
                    }),
                )
                .await?;
                changeset.status = Some(ActionStatus::Modified);
                changeset.target_id = Some(target);
                changeset.second_target_id = Some(second);
                changeset.target_role_id = Some(role);
            }
        }

        close_prompt(conn, &game, &step, user_id).await?;
        let effect_target = match payload.decision {
            StepDecision::Accepted => Some(step.target_id),
            StepDecision::Modified => Some(changeset.target_id.flatten()),
            StepDecision::Ignored => Some(None),
        };
        NightActionRepository::update(conn, step.id, changeset).await?;
        if let Some(target) = effect_target {
            apply_choice(conn, &game, &step, target, user_id).await?;
        }
        advance(conn, &game, user_id).await
    })
    .await
}

/// Le conteur passe une étape (rôle absent, joueur mort, choix inutile…).
pub async fn skip_step(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
    step_id: Uuid,
) -> Result<(), ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = lock_game_as_storyteller(conn, id, user_id, "run the night").await?;
        take_snapshot(conn, &game, "Étape de nuit passée").await?;
        if !is_night(game.status) {
            return Err(not_night());
        }
        let step = load_step(conn, &game, step_id).await?;
        if !matches!(
            step.status,
            ActionStatus::Pending | ActionStatus::WaitingPlayer | ActionStatus::Received
        ) {
            return Err(
                ApiError::new(ErrorCode::InvalidStepState).with_detail("This step is already done")
            );
        }
        close_prompt(conn, &game, &step, user_id).await?;
        NightActionRepository::update(
            conn,
            step.id,
            NightActionChangeset {
                status: Some(ActionStatus::Skipped),
                resolved_at: Some(Some(chrono::Utc::now())),
                ..Default::default()
            },
        )
        .await?;
        advance(conn, &game, user_id).await
    })
    .await
}

/// Le conteur ajoute une étape à la fin de la nuit.
pub async fn add_step(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
    payload: AddStepRequest,
) -> Result<(), ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = lock_game_as_storyteller(conn, id, user_id, "run the night").await?;
        take_snapshot(conn, &game, "Étape de nuit ajoutée").await?;
        if !is_night(game.status) {
            return Err(not_night());
        }
        if let Some(role_id) = &payload.role_id {
            ensure_role_in_script(&load_roles(conn, &game.script_id).await?, role_id)?;
        }
        if let Some(actor_id) = payload.actor_id {
            ensure_player_in_game(
                &GamePlayerRepository::find_by_game(conn, game.id).await?,
                actor_id,
            )?;
        }
        let step_order =
            NightActionRepository::max_step_order(conn, game.id, game.current_round).await? + 1;
        NightActionRepository::create_many(
            conn,
            vec![NewNightAction {
                game_id: game.id,
                round_number: game.current_round,
                step_order,
                role_id: payload.role_id,
                actor_id: payload.actor_id,
                action_type: CUSTOM_STEP.to_string(),
                action_kind: payload.action_kind,
            }],
        )
        .await?;
        Ok(())
    })
    .await
}

/// Le conteur clôt la nuit : les morts sont annoncés et le jour se lève.
/// Les étapes non traitées sont passées et renvoyées.
pub async fn end_night(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
    payload: EndNightRequest,
) -> Result<EndNightResponse, ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = lock_game_as_storyteller(conn, id, user_id, "end the night").await?;
        take_snapshot(conn, &game, "Lever du jour").await?;
        if !is_night(game.status) {
            return Err(not_night());
        }

        let players = GamePlayerRepository::find_by_game(conn, game.id).await?;
        let mut deaths = payload.deaths.clone();
        deaths.sort();
        deaths.dedup();
        for player_id in &deaths {
            let player = players.iter().find(|p| p.id == *player_id).ok_or_else(|| {
                ApiError::new(ErrorCode::BadRequest)
                    .with_detail(format!("Player '{player_id}' is not in this game"))
            })?;
            if !player.is_alive {
                return Err(ApiError::new(ErrorCode::BadRequest)
                    .with_detail(format!("Player '{player_id}' is already dead")));
            }
        }

        let mut skipped_step_ids = Vec::new();
        for step in
            NightActionRepository::find_by_game_and_round(conn, game.id, game.current_round).await?
        {
            if matches!(
                step.status,
                ActionStatus::Pending | ActionStatus::WaitingPlayer | ActionStatus::Received
            ) {
                close_prompt(conn, &game, &step, user_id).await?;
                NightActionRepository::update(
                    conn,
                    step.id,
                    NightActionChangeset {
                        status: Some(ActionStatus::Skipped),
                        resolved_at: Some(Some(chrono::Utc::now())),
                        ..Default::default()
                    },
                )
                .await?;
                skipped_step_ids.push(step.id);
            }
        }

        for player_id in &deaths {
            GamePlayerRepository::update(
                conn,
                *player_id,
                GamePlayerChangeset {
                    is_alive: Some(false),
                    ..Default::default()
                },
            )
            .await?;
        }

        let game = GameRepository::update(
            conn,
            game.id,
            GameChangeset {
                status: Some(GameStatus::Day),
                ..Default::default()
            },
        )
        .await?;
        log_public_event(
            conn,
            &game,
            "day_started",
            user_id,
            serde_json::json!({ "round": game.current_round }),
        )
        .await?;
        for player_id in &deaths {
            log_public_event(
                conn,
                &game,
                "player_died",
                user_id,
                serde_json::json!({ "player_id": player_id }),
            )
            .await?;
        }

        // Démon mort ou deux vivants : la partie s'arrête à l'aube
        let game_status = match finish_if_over(conn, &game, user_id).await? {
            Some(ended) => ended.status,
            None => game.status,
        };
        Ok(EndNightResponse {
            skipped_step_ids,
            game_status,
        })
    })
    .await
}

/// Le conteur fait tomber la nuit depuis le jour : nouvelle manche et nouvelles étapes.
pub async fn start_night(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<(), ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = lock_game_as_storyteller(conn, id, user_id, "start the night").await?;
        take_snapshot(conn, &game, "Tombée de la nuit").await?;
        if !matches!(game.status, GameStatus::Day | GameStatus::Council) {
            return Err(ApiError::new(ErrorCode::WrongPhase)
                .with_detail("The night can only start during the day"));
        }
        enter_night(conn, game, user_id).await.map(|_| ())
    })
    .await
}

/// Passe la partie à la nuit suivante : nouvelle manche et nouvelles étapes.
/// À appeler dans la transaction de l'action, partie verrouillée (fin du jour, Vierge…).
pub(crate) async fn enter_night(
    conn: &mut AsyncPgConnection,
    game: Game,
    user_id: Uuid,
) -> Result<Game, ApiError> {
    let game = GameRepository::update(
        conn,
        game.id,
        GameChangeset {
            status: Some(GameStatus::Night),
            current_round: Some(game.current_round + 1),
            ..Default::default()
        },
    )
    .await?;
    create_night_steps(conn, &game, user_id).await?;
    // Le poison et la protection de la veille tombent : l'Empoisonneur et le Moine rechoisissent
    let expired = expire_at_dusk(conn, game.id).await?;
    if expired > 0 {
        log_event(
            conn,
            &game,
            "tokens_expired",
            EventAudience::Storyteller,
            None,
            user_id,
            serde_json::json!({ "count": expired }),
        )
        .await?;
    }
    log_public_event(
        conn,
        &game,
        "night_started",
        user_id,
        serde_json::json!({ "round": game.current_round }),
    )
    .await?;
    Ok(game)
}

// ---------------------------------------------------------------------------
// Vue joueur
// ---------------------------------------------------------------------------

/// Demande en cours du joueur, ou `null`. Même forme pour tous, jour comme nuit.
pub async fn get_prompt(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<NightPromptResponse, ApiError> {
    let (game, player) = load_game_as_player(conn, id, user_id, false).await?;
    let step = if is_night(game.status) {
        NightActionRepository::find_waiting_for_actor(conn, game.id, game.current_round, player.id)
            .await?
    } else {
        None
    };
    let prompt = match step {
        Some(step) => {
            let roles = load_roles(conn, &game.script_id).await?;
            Some(PromptResponse {
                step_id: step.id,
                action_kind: step.action_kind,
                can_choose_self: can_choose_self(&step, &roles),
            })
        }
        None => None,
    };
    Ok(NightPromptResponse { prompt })
}

/// Le joueur répond à sa demande en cours.
pub async fn respond(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
    choice: StepChoice,
) -> Result<(), ApiError> {
    // Un joueur qui répond la nuit ne fait pas vibrer toute la table : seuls le conteur et les
    // joueurs que sa réponse touche (information envoyée, demande ouverte) sont prévenus
    notify::concerned_only(user_id);
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let (game, player) = load_game_as_player(conn, id, user_id, true).await?;
        if !is_night(game.status) {
            return Err(not_night());
        }
        let step = NightActionRepository::find_waiting_for_actor(
            conn,
            game.id,
            game.current_round,
            player.id,
        )
        .await?
        .ok_or_else(|| {
            ApiError::new(ErrorCode::InvalidStepState).with_detail("Nothing is expected from you")
        })?;

        let players = GamePlayerRepository::find_by_game(conn, game.id).await?;
        let roles = load_roles(conn, &game.script_id).await?;
        let (target, second, role) = validate_choice(&step, &choice, &players, &roles)?;

        NightActionRepository::update(
            conn,
            step.id,
            NightActionChangeset {
                status: Some(ActionStatus::Received),
                target_id: Some(target),
                second_target_id: Some(second),
                target_role_id: Some(role.clone()),
                ..Default::default()
            },
        )
        .await?;
        // L'effet s'applique dès la réponse : le conteur n'a rien à reporter
        apply_choice(conn, &game, &step, target, user_id).await?;
        log_event(
            conn,
            &game,
            "night_choice_received",
            EventAudience::Storyteller,
            None,
            user_id,
            serde_json::json!({
                "step_id": step.id,
                "player_id": player.id,
                "target_id": target,
                "second_target_id": second,
                "target_role_id": role,
            }),
        )
        .await?;
        // La nuit avance seule : effets, informations, morts
        advance(conn, &game, user_id).await
    })
    .await
}

// ---------------------------------------------------------------------------
// Messages du conteur
// ---------------------------------------------------------------------------

/// Le conteur envoie une information privée à un joueur.
pub async fn send_message(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
    recipient_id: Uuid,
    payload: SendMessageRequest,
) -> Result<MessageResponse, ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = lock_game_as_storyteller(conn, id, user_id, "send a message").await?;
        take_snapshot(conn, &game, "Information envoyée").await?;
        if matches!(
            game.status,
            GameStatus::Lobby | GameStatus::Distribution | GameStatus::Ended
        ) {
            return Err(ApiError::new(ErrorCode::WrongPhase)
                .with_detail("Messages can only be sent while the game is being played"));
        }
        let players = GamePlayerRepository::find_by_game(conn, game.id).await?;
        if !players.iter().any(|p| p.id == recipient_id) {
            return Err(ApiError::new(ErrorCode::PlayerNotFound));
        }
        if let Some(step_id) = payload.night_action_id {
            NightActionRepository::find_by_id(conn, step_id)
                .await?
                .filter(|s| s.game_id == game.id)
                .ok_or_else(|| {
                    ApiError::new(ErrorCode::BadRequest).with_detail("Unknown night step")
                })?;
        }

        let content = payload
            .content
            .as_deref()
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .map(str::to_string);
        let bad = |msg: &str| Err(ApiError::new(ErrorCode::BadRequest).with_detail(msg));
        let data = match payload.kind {
            MessageKind::Text => {
                if content.is_none() {
                    return bad("A text message needs a content");
                }
                serde_json::json!({})
            }
            MessageKind::Players => {
                if payload.player_ids.is_empty() {
                    return bad("Show at least one player");
                }
                for player_id in &payload.player_ids {
                    ensure_player_in_game(&players, *player_id)?;
                }
                serde_json::json!({ "player_ids": payload.player_ids })
            }
            MessageKind::Roles => {
                if payload.role_ids.is_empty() {
                    return bad("Show at least one role");
                }
                let roles = load_roles(conn, &game.script_id).await?;
                for role_id in &payload.role_ids {
                    ensure_role_in_script(&roles, role_id)?;
                }
                serde_json::json!({ "role_ids": payload.role_ids })
            }
            MessageKind::Number => match payload.number {
                Some(number) => serde_json::json!({ "number": number }),
                None => return bad("A number message needs a number"),
            },
            MessageKind::YesNo => match payload.answer {
                Some(answer) => serde_json::json!({ "answer": answer }),
                None => return bad("A yes/no message needs an answer"),
            },
            MessageKind::TeamInfo => {
                return bad("Team information is sent by its night step");
            }
        };

        let message = PlayerMessageRepository::create(
            conn,
            NewPlayerMessage {
                game_id: game.id,
                recipient_id,
                night_action_id: payload.night_action_id,
                round_number: game.current_round,
                kind: payload.kind,
                content,
                payload: data,
            },
        )
        .await?;
        log_event(
            conn,
            &game,
            "storyteller_message",
            EventAudience::Player,
            Some(recipient_id),
            user_id,
            serde_json::json!({ "message_id": message.id }),
        )
        .await?;
        Ok(MessageResponse::from(message))
    })
    .await
}

/// Messages reçus par le joueur, du plus ancien au plus récent.
pub async fn get_messages(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<Vec<MessageResponse>, ApiError> {
    let (_, player) = load_game_as_player(conn, id, user_id, false).await?;
    Ok(PlayerMessageRepository::find_by_recipient(conn, player.id)
        .await?
        .into_iter()
        .map(MessageResponse::from)
        .collect())
}

/// Le joueur a lu un message (« Compris »).
pub async fn read_message(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
    message_id: Uuid,
) -> Result<(), ApiError> {
    // Lire un message n'intéresse que son destinataire et le conteur : le signaler à la table
    // révélerait qui reçoit des informations
    notify::concerned_only(user_id);
    let (_, player) = load_game_as_player(conn, id, user_id, false).await?;
    let message = PlayerMessageRepository::find_by_id(conn, message_id)
        .await?
        .filter(|m| m.recipient_id == player.id)
        .ok_or_else(|| ApiError::new(ErrorCode::MessageNotFound))?;
    if message.read_at.is_none() {
        PlayerMessageRepository::mark_read(conn, message.id).await?;
    }
    Ok(())
}

/// Rôles du script de la partie, pour les membres (choix d'un rôle, rôles bluff…).
pub async fn get_script_roles(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<Vec<RoleSummary>, ApiError> {
    let game = load_game_for_member(conn, id, user_id).await?;
    Ok(RoleRepository::find_by_script(conn, &game.script_id)
        .await?
        .iter()
        .map(RoleSummary::from)
        .collect())
}
