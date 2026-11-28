//! Nuit automatique : l'app déroule la nuit seule, le conteur n'intervient que pour aider.
//!
//! 1. À la tombée de la nuit, chaque rôle qui doit choisir reçoit sa demande en même temps que
//!    les autres ; les informations d'équipe partent tout de suite ; les rôles absents ou morts
//!    sont passés.
//! 2. À chaque réponse, les étapes sont traitées dans l'ordre du script jusqu'à la première qui
//!    attend encore un joueur : le poison et la protection sont posés, le Diable tue (sauf joueur
//!    protégé ou Soldat), les rôles d'information reçoivent leur message, faux si leur capacité
//!    ne fonctionne pas (empoisonné, ivre, ou rôle seulement cru).
//! 3. Quand tout est traité, la nuit est « résolue » : le conteur relit les morts proposés et
//!    lève le jour.
//!
//! Les étapes ajoutées à la main (`custom`) restent au conteur : la nuit l'attend.

use std::collections::HashMap;

use diesel_async::AsyncPgConnection;
use uuid::Uuid;

use crate::common::error::ApiError;
use crate::db::game::model::{Game, GameStatus};
use crate::db::game_event::model::EventAudience;
use crate::db::game_event::repository::GameEventRepository;
use crate::db::game_player::model::GamePlayer;
use crate::db::game_player::repository::GamePlayerRepository;
use crate::db::night_action::model::{ActionStatus, NightAction, NightActionChangeset};
use crate::db::night_action::repository::NightActionRepository;
use crate::db::player_message::model::{MessageKind, NewPlayerMessage};
use crate::db::player_message::repository::PlayerMessageRepository;
use crate::db::role::model::{ActionKind, Alignment, Role};
use crate::modules::game::journal::log::log_event;
use crate::modules::game::night::effects::apply_choice;
use crate::modules::game::night::info::{Seat, fortune_teller_info, role_info};
use crate::modules::game::night::plan::{CUSTOM_STEP, DEMON_INFO, MINION_INFO};
use crate::modules::game::night::steps::send_team_info;
use crate::modules::game::roles::{FORTUNE_TELLER, IMP, RAVENKEEPER, SCARLET_WOMAN, load_roles};
use crate::modules::game::tokens::{TokenKind, is_impaired, tokens_by_player};

mod demon;
mod infos;

use demon::{demon_kill, resolve_mayor_bounce};
use infos::handle_pending;

/// Mort proposée pendant la nuit (appliquée au lever du jour).
const DEATH_EVENT: &str = "night_death_proposed";
/// Nuit entièrement traitée.
const RESOLVED_EVENT: &str = "night_resolved";

/// Étape de décision du conteur : le Diable a attaqué le Maire, qui meurt ?
pub const MAYOR_BOUNCE: &str = "mayor_bounce";

/// Rôles qui ne se réveillent que sous condition : traités à leur tour, pas à la tombée de la nuit.
fn is_conditional(role_id: &str) -> bool {
    matches!(role_id, RAVENKEEPER | SCARLET_WOMAN)
}

/// État de la nuit pour le conteur.
pub struct NightProgress {
    pub resolved: bool,
    pub proposed_deaths: Vec<Uuid>,
    /// Joueurs dont on attend encore le choix.
    pub waiting_count: usize,
}

/// Événements de la manche, hors ceux défaits par une annulation (une mort annulée ne doit plus
/// être proposée).
async fn round_events(
    conn: &mut AsyncPgConnection,
    game: &Game,
    event_type: &str,
) -> Result<Vec<serde_json::Value>, ApiError> {
    Ok(GameEventRepository::find_active_by_game(conn, game.id)
        .await?
        .into_iter()
        .filter(|e| e.round_number == game.current_round && e.event_type == event_type)
        .map(|e| e.payload)
        .collect())
}

fn player_ids(payloads: &[serde_json::Value]) -> Vec<Uuid> {
    payloads
        .iter()
        .filter_map(|p| p["player_id"].as_str())
        .filter_map(|id| id.parse().ok())
        .collect()
}

/// Morts proposés cette nuit, dans l'ordre.
async fn deaths_tonight(conn: &mut AsyncPgConnection, game: &Game) -> Result<Vec<Uuid>, ApiError> {
    Ok(player_ids(&round_events(conn, game, DEATH_EVENT).await?))
}

/// Ce que le conteur voit de la nuit automatique.
pub async fn progress(
    conn: &mut AsyncPgConnection,
    game: &Game,
) -> Result<NightProgress, ApiError> {
    let steps =
        NightActionRepository::find_by_game_and_round(conn, game.id, game.current_round).await?;
    let waiting_count = steps
        .iter()
        .filter(|s| s.status == ActionStatus::WaitingPlayer)
        .count();
    // Une étape ajoutée par le conteur après la résolution rouvre la nuit
    let open_step = steps.iter().any(|s| {
        matches!(
            s.status,
            ActionStatus::Pending | ActionStatus::WaitingPlayer | ActionStatus::Received
        )
    });
    let resolved = !open_step && !round_events(conn, game, RESOLVED_EVENT).await?.is_empty();
    Ok(NightProgress {
        resolved,
        proposed_deaths: deaths_tonight(conn, game).await?,
        waiting_count,
    })
}

async fn finish(
    conn: &mut AsyncPgConnection,
    step: &NightAction,
    status: ActionStatus,
) -> Result<(), ApiError> {
    let resolved_at = (step.resolved_at.is_none()).then(chrono::Utc::now);
    NightActionRepository::update(
        conn,
        step.id,
        NightActionChangeset {
            status: Some(status),
            resolved_at: resolved_at.map(Some),
            effects_applied: Some(true),
            ..Default::default()
        },
    )
    .await
    .map(|_| ())
}

/// Ouvre la demande d'un joueur.
async fn open_prompt(
    conn: &mut AsyncPgConnection,
    game: &Game,
    step: &NightAction,
    actor_id: Uuid,
    user_id: Uuid,
) -> Result<(), ApiError> {
    NightActionRepository::update(
        conn,
        step.id,
        NightActionChangeset {
            status: Some(ActionStatus::WaitingPlayer),
            ..Default::default()
        },
    )
    .await?;
    log_event(
        conn,
        game,
        "night_prompt",
        EventAudience::Player,
        Some(actor_id),
        user_id,
        serde_json::json!({ "step_id": step.id, "action_kind": step.action_kind }),
    )
    .await
}

/// Tombée de la nuit : informations d'équipe, demandes à tous les rôles qui choisissent, étapes
/// impossibles passées. Puis traite ce qui peut l'être.
pub(crate) async fn open_night(
    conn: &mut AsyncPgConnection,
    game: &Game,
    user_id: Uuid,
) -> Result<(), ApiError> {
    let players = GamePlayerRepository::find_by_game(conn, game.id).await?;
    for step in
        NightActionRepository::find_by_game_and_round(conn, game.id, game.current_round).await?
    {
        if step.status != ActionStatus::Pending || step.action_type == CUSTOM_STEP {
            continue;
        }
        if step.action_type == MINION_INFO || step.action_type == DEMON_INFO {
            send_team_info(conn, game, &step, user_id).await?;
            finish(conn, &step, ActionStatus::Accepted).await?;
            continue;
        }
        let Some(actor) = step
            .actor_id
            .and_then(|id| players.iter().find(|p| p.id == id))
        else {
            // Rôle absent : personne à réveiller
            finish(conn, &step, ActionStatus::Skipped).await?;
            continue;
        };
        if step.role_id.as_deref().is_some_and(is_conditional) {
            continue;
        }
        if !actor.is_alive {
            finish(conn, &step, ActionStatus::Skipped).await?;
            continue;
        }
        match step.action_kind {
            ActionKind::None => finish(conn, &step, ActionStatus::Accepted).await?,
            // Information : calculée à son tour, quand les étapes précédentes sont traitées
            ActionKind::Confirm => {}
            _ => open_prompt(conn, game, &step, actor.id, user_id).await?,
        }
    }
    advance(conn, game, user_id).await
}

/// La table telle que les capacités la perçoivent, dans l'ordre des places.
async fn seats(
    conn: &mut AsyncPgConnection,
    game: &Game,
    players: &[GamePlayer],
    roles: &HashMap<String, Role>,
    deaths: &[Uuid],
) -> Result<Vec<Seat>, ApiError> {
    let tokens = tokens_by_player(conn, game.id).await?;
    Ok(players
        .iter()
        .map(|p| {
            let perceived = p.registered_role_id.as_ref().or(p.role_id.as_ref());
            let role = perceived.and_then(|id| roles.get(id));
            let evil = match (&p.registered_role_id, role) {
                (Some(_), Some(role)) => role.default_alignment == Alignment::Evil,
                _ => p.current_alignment == Some(Alignment::Evil),
            };
            Seat {
                id: p.id,
                alive: p.is_alive && !deaths.contains(&p.id),
                role_id: perceived.cloned(),
                character_type: role.map(|r| r.character_type),
                evil,
                red_herring: tokens
                    .get(&p.id)
                    .is_some_and(|t| t.contains(&TokenKind::RedHerring)),
            }
        })
        .collect())
}

/// Envoie une information de nuit à un joueur.
#[allow(clippy::too_many_arguments)]
async fn send_info(
    conn: &mut AsyncPgConnection,
    game: &Game,
    step: &NightAction,
    recipient_id: Uuid,
    kind: MessageKind,
    content: &str,
    payload: serde_json::Value,
    truthful: bool,
    user_id: Uuid,
) -> Result<(), ApiError> {
    let message = PlayerMessageRepository::create(
        conn,
        NewPlayerMessage {
            game_id: game.id,
            recipient_id,
            night_action_id: Some(step.id),
            round_number: game.current_round,
            kind,
            content: Some(content.to_string()),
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
        // `truthful` reste dans le journal du conteur : le message du joueur n'en dit rien
        serde_json::json!({ "message_id": message.id, "automatic": true, "truthful": truthful }),
    )
    .await
}

/// Le joueur de l'étape, vivant à ce moment de la nuit.
fn live_actor<'a>(
    step: &NightAction,
    players: &'a [GamePlayer],
    deaths: &[Uuid],
) -> Option<&'a GamePlayer> {
    step.actor_id
        .and_then(|id| players.iter().find(|p| p.id == id))
        .filter(|p| p.is_alive && !deaths.contains(&p.id))
}

/// La capacité fonctionne : vrai rôle (pas seulement cru) et ni empoisonné ni ivre.
async fn ability_works(
    conn: &mut AsyncPgConnection,
    step: &NightAction,
    actor: &GamePlayer,
) -> Result<bool, ApiError> {
    Ok(actor.role_id == step.role_id && !is_impaired(conn, actor.id).await?)
}

enum Outcome {
    Done(ActionStatus),
    /// Une demande vient d'être ouverte : la nuit attend ce joueur.
    Blocked,
}

/// Fait avancer la nuit : traite dans l'ordre toutes les étapes qui peuvent l'être.
pub(crate) async fn advance(
    conn: &mut AsyncPgConnection,
    game: &Game,
    user_id: Uuid,
) -> Result<(), ApiError> {
    if !matches!(game.status, GameStatus::FirstNight | GameStatus::Night) {
        return Ok(());
    }
    let roles = load_roles(conn, &game.script_id).await?;
    let mut deaths = deaths_tonight(conn, game).await?;
    let steps =
        NightActionRepository::find_by_game_and_round(conn, game.id, game.current_round).await?;
    for step in steps {
        if step.effects_applied {
            continue;
        }
        // Étapes du conteur : la nuit attend sa décision
        let is_custom = step.action_type == CUSTOM_STEP || step.action_type == MAYOR_BOUNCE;
        let outcome = match step.status {
            ActionStatus::WaitingPlayer => return Ok(()),
            // Une étape du conteur attend sa décision
            ActionStatus::Pending | ActionStatus::Received if is_custom => return Ok(()),
            ActionStatus::Pending => {
                handle_pending(conn, game, &step, &roles, &deaths, user_id).await?
            }
            ActionStatus::Received | ActionStatus::Accepted | ActionStatus::Modified => {
                let decision_needed =
                    handle_choice(conn, game, &step, &roles, &mut deaths, user_id).await?;
                let status = if step.status == ActionStatus::Received {
                    ActionStatus::Accepted
                } else {
                    step.status
                };
                if decision_needed {
                    // Une décision du conteur vient d'être insérée juste après : la nuit l'attend
                    finish(conn, &step, status).await?;
                    return Ok(());
                }
                Outcome::Done(status)
            }
            ActionStatus::Skipped | ActionStatus::Ignored => Outcome::Done(step.status),
        };
        match outcome {
            Outcome::Done(status) => finish(conn, &step, status).await?,
            Outcome::Blocked => return Ok(()),
        }
    }

    if round_events(conn, game, RESOLVED_EVENT).await?.is_empty() {
        log_event(
            conn,
            game,
            RESOLVED_EVENT,
            EventAudience::Storyteller,
            None,
            user_id,
            serde_json::json!({ "deaths": deaths }),
        )
        .await?;
    }
    Ok(())
}

/// Étape où le joueur (ou le conteur) a choisi : applique l'effet du rôle.
async fn handle_choice(
    conn: &mut AsyncPgConnection,
    game: &Game,
    step: &NightAction,
    roles: &HashMap<String, Role>,
    deaths: &mut Vec<Uuid>,
    user_id: Uuid,
) -> Result<bool, ApiError> {
    if step.status == ActionStatus::Ignored {
        return Ok(false);
    }
    if step.action_type == MAYOR_BOUNCE {
        resolve_mayor_bounce(conn, game, step, roles, deaths, user_id).await?;
        return Ok(false);
    }
    // Poison et protection, dans l'ordre de la nuit
    apply_choice(conn, game, step, step.target_id, user_id).await?;

    let players = GamePlayerRepository::find_by_game_with_pseudo(conn, game.id).await?;
    let pseudos: HashMap<Uuid, String> = players.iter().map(|(p, n)| (p.id, n.clone())).collect();
    let players: Vec<GamePlayer> = players.into_iter().map(|(p, _)| p).collect();
    let role_id = step.role_id.clone().unwrap_or_default();
    // Le Gardien des corbeaux agit en mourant : seul rôle qui n'a pas besoin d'être vivant
    let actor = if role_id == RAVENKEEPER {
        step.actor_id
            .and_then(|id| players.iter().find(|p| p.id == id))
    } else {
        live_actor(step, &players, deaths)
    };
    let Some(actor) = actor else {
        return Ok(false);
    };
    let truthful = ability_works(conn, step, actor).await?;

    let mut decision_needed = false;
    match role_id.as_str() {
        IMP if truthful => {
            if let Some(target) = step.target_id {
                decision_needed = demon_kill(
                    conn, game, step, actor, target, &players, roles, deaths, true, user_id,
                )
                .await?;
            }
        }
        FORTUNE_TELLER => {
            if let (Some(a), Some(b)) = (step.target_id, step.second_target_id) {
                let table = seats(conn, game, &players, roles, deaths).await?;
                let answer = fortune_teller_info(&table, [a, b], truthful);
                send_info(
                    conn,
                    game,
                    step,
                    actor.id,
                    MessageKind::YesNo,
                    "L'un de ces deux joueurs est-il le Démon ?",
                    serde_json::json!({ "answer": answer, "player_ids": [a, b] }),
                    truthful,
                    user_id,
                )
                .await?;
            }
        }
        RAVENKEEPER => {
            let table = seats(conn, game, &players, roles, deaths).await?;
            let role_list: Vec<Role> = roles.values().cloned().collect();
            let seat = step
                .target_id
                .and_then(|t| table.iter().find(|s| s.id == t));
            // `ThreadRng` ne doit pas traverser un `.await`
            let role =
                seat.and_then(|seat| role_info(seat, &role_list, truthful, &mut rand::rng()));
            if let (Some(seat), Some(role)) = (seat, role) {
                send_info(
                    conn,
                    game,
                    step,
                    actor.id,
                    MessageKind::Roles,
                    &format!(
                        "Rôle de {}.",
                        pseudos.get(&seat.id).cloned().unwrap_or_default()
                    ),
                    serde_json::json!({ "role_ids": [role] }),
                    truthful,
                    user_id,
                )
                .await?;
            }
        }
        _ => {}
    }
    Ok(decision_needed)
}
