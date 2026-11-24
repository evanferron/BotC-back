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

use diesel::sql_query;
use diesel::sql_types::{Integer, Uuid as SqlUuid};
use diesel_async::{AsyncPgConnection, RunQueryDsl};
use rand::seq::IndexedRandom;
use uuid::Uuid;

use crate::common::error::ApiError;
use crate::db::game::model::{Game, GameStatus};
use crate::db::game_event::model::EventAudience;
use crate::db::game_event::repository::GameEventRepository;
use crate::db::game_player::model::{GamePlayer, GamePlayerChangeset};
use crate::db::game_player::repository::GamePlayerRepository;
use crate::db::night_action::model::{
    ActionStatus, NewNightAction, NightAction, NightActionChangeset,
};
use crate::db::night_action::repository::NightActionRepository;
use crate::db::player_message::model::{MessageKind, NewPlayerMessage};
use crate::db::player_message::repository::PlayerMessageRepository;
use crate::db::role::model::{ActionKind, Alignment, CharacterType, Role};
use crate::modules::game::end::rules::scarlet_woman_takes_over;
use crate::modules::game::night::effects::apply_choice;
use crate::modules::game::night::info::{
    PairInfo, Seat, chef_info, empath_info, fortune_teller_info, pair_info, role_info,
};
use crate::modules::game::night::plan::{CUSTOM_STEP, DEMON_INFO, MINION_INFO};
use crate::modules::game::night::service::send_team_info;
use crate::modules::game::service::{load_roles, log_event};
use crate::modules::game::tokens::{TokenKind, is_impaired, tokens_by_player, tokens_of};

/// Mort proposée pendant la nuit (appliquée au lever du jour).
const DEATH_EVENT: &str = "night_death_proposed";
/// Nuit entièrement traitée.
const RESOLVED_EVENT: &str = "night_resolved";

const IMP: &str = "imp";
const SOLDIER: &str = "soldier";
const SCARLET_WOMAN: &str = "scarlet_woman";
const RAVENKEEPER: &str = "ravenkeeper";
const MAYOR: &str = "mayor";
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
    let resolved = !round_events(conn, game, RESOLVED_EVENT).await?.is_empty();
    let waiting_count =
        NightActionRepository::find_by_game_and_round(conn, game.id, game.current_round)
            .await?
            .iter()
            .filter(|s| s.status == ActionStatus::WaitingPlayer)
            .count();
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

/// Étape sans choix : rôle conditionnel ou information à calculer.
async fn handle_pending(
    conn: &mut AsyncPgConnection,
    game: &Game,
    step: &NightAction,
    roles: &HashMap<String, Role>,
    deaths: &[Uuid],
    user_id: Uuid,
) -> Result<Outcome, ApiError> {
    let players = GamePlayerRepository::find_by_game_with_pseudo(conn, game.id).await?;
    let pseudos: HashMap<Uuid, String> = players.iter().map(|(p, n)| (p.id, n.clone())).collect();
    let players: Vec<GamePlayer> = players.into_iter().map(|(p, _)| p).collect();
    let role_id = step.role_id.clone().unwrap_or_default();

    // Gardien des corbeaux : ne se réveille que s'il meurt cette nuit
    if role_id == RAVENKEEPER {
        let actor = step
            .actor_id
            .and_then(|id| players.iter().find(|p| p.id == id));
        return Ok(match actor {
            Some(actor) if deaths.contains(&actor.id) => {
                open_prompt(conn, game, step, actor.id, user_id).await?;
                Outcome::Blocked
            }
            _ => Outcome::Done(ActionStatus::Skipped),
        });
    }

    let Some(actor) = live_actor(step, &players, deaths) else {
        return Ok(Outcome::Done(ActionStatus::Skipped));
    };
    if step.action_kind != ActionKind::Confirm {
        return Ok(Outcome::Done(ActionStatus::Skipped));
    }
    let truthful = ability_works(conn, step, actor).await?;
    let table = seats(conn, game, &players, roles, deaths).await?;
    let role_list: Vec<Role> = roles.values().cloned().collect();
    let actor_id = actor.id;

    let pair = |kind: CharacterType| {
        pair_info(
            &table,
            &role_list,
            actor_id,
            kind,
            truthful,
            &mut rand::rng(),
        )
    };
    let pair_message = |info: PairInfo, label: &str| match info {
        PairInfo::Pair { players, role_id } => (
            MessageKind::Players,
            format!("L'un de ces deux joueurs est ce {label}."),
            serde_json::json!({ "player_ids": players, "role_ids": [role_id] }),
        ),
        PairInfo::NoneInPlay => (
            MessageKind::Text,
            format!("Aucun {label} n'est en jeu."),
            serde_json::json!({}),
        ),
    };

    let message = match role_id.as_str() {
        "washerwoman" => Some(pair_message(pair(CharacterType::Townsfolk), "Villageois")),
        "librarian" => Some(pair_message(pair(CharacterType::Outsider), "Étranger")),
        "investigator" => Some(pair_message(pair(CharacterType::Minion), "Sbire")),
        "chef" => {
            let n = chef_info(&table, truthful, &mut rand::rng());
            Some((
                MessageKind::Number,
                "Paires de voisins du mauvais camp autour de la table.".to_string(),
                serde_json::json!({ "number": n }),
            ))
        }
        "empath" => {
            let n = empath_info(&table, actor_id, truthful, &mut rand::rng());
            Some((
                MessageKind::Number,
                "Vos voisins vivants du mauvais camp.".to_string(),
                serde_json::json!({ "number": n }),
            ))
        }
        "undertaker" => {
            let executed = player_ids(&executions_of_last_day(conn, game).await?);
            match executed
                .first()
                .and_then(|id| table.iter().find(|s| s.id == *id))
            {
                Some(seat) => role_info(seat, &role_list, truthful, &mut rand::rng()).map(|r| {
                    (
                        MessageKind::Roles,
                        format!(
                            "Rôle de {}, exécuté aujourd'hui.",
                            pseudos.get(&seat.id).cloned().unwrap_or_default()
                        ),
                        serde_json::json!({ "role_ids": [r] }),
                    )
                }),
                // Personne n'a été exécuté : le Croque-mort ne se réveille pas
                None => None,
            }
        }
        "spy" => {
            let lines: Vec<String> = players
                .iter()
                .map(|p| {
                    let role = p.role_id.as_ref().and_then(|id| roles.get(id));
                    let shown = p.shown_role_id.as_ref().and_then(|id| roles.get(id));
                    let mut line = format!(
                        "{} : {}",
                        pseudos.get(&p.id).cloned().unwrap_or_default(),
                        role.map(|r| r.name.as_str()).unwrap_or("?")
                    );
                    if let Some(shown) = shown {
                        line.push_str(&format!(" (croit être {})", shown.name));
                    }
                    if !p.is_alive {
                        line.push_str(", mort");
                    }
                    line
                })
                .collect();
            Some((
                MessageKind::Text,
                format!("Le grimoire :\n{}", lines.join("\n")),
                serde_json::json!({}),
            ))
        }
        _ => None,
    };
    match message {
        Some((kind, content, payload)) => {
            send_info(
                conn, game, step, actor_id, kind, &content, payload, truthful, user_id,
            )
            .await?;
            Ok(Outcome::Done(ActionStatus::Accepted))
        }
        None => Ok(Outcome::Done(ActionStatus::Skipped)),
    }
}

/// Exécutions du jour qui vient de finir (manche précédente).
async fn executions_of_last_day(
    conn: &mut AsyncPgConnection,
    game: &Game,
) -> Result<Vec<serde_json::Value>, ApiError> {
    Ok(GameEventRepository::find_active_by_game(conn, game.id)
        .await?
        .into_iter()
        .filter(|e| e.round_number == game.current_round - 1 && e.event_type == "player_executed")
        .map(|e| e.payload)
        .collect())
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
        "fortune_teller" => {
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

/// Le Diable attaque `target`. Protégé par le Moine ou Soldat : rien. Lui-même : il meurt et un
/// Sbire vivant devient le Diable (la Femme écarlate en priorité).
#[allow(clippy::too_many_arguments)]
async fn demon_kill(
    conn: &mut AsyncPgConnection,
    game: &Game,
    step: &NightAction,
    imp: &GamePlayer,
    target: Uuid,
    players: &[GamePlayer],
    roles: &HashMap<String, Role>,
    deaths: &mut Vec<Uuid>,
    allow_bounce: bool,
    user_id: Uuid,
) -> Result<bool, ApiError> {
    let Some(victim) = players.iter().find(|p| p.id == target) else {
        return Ok(false);
    };
    if !victim.is_alive || deaths.contains(&victim.id) {
        return Ok(false);
    }
    let protected = tokens_of(conn, victim.id)
        .await?
        .contains(&TokenKind::Protected);
    let soldier =
        victim.role_id.as_deref() == Some(SOLDIER) && !is_impaired(conn, victim.id).await?;
    let is_self = victim.id == imp.id;
    if !is_self && (protected || soldier) {
        log_event(
            conn,
            game,
            "demon_attack_blocked",
            EventAudience::Storyteller,
            None,
            user_id,
            serde_json::json!({
                "step_id": step.id,
                "player_id": victim.id,
                "reason": if protected { "protected" } else { "soldier" },
            }),
        )
        .await?;
        return Ok(false);
    }

    // Maire en état d'agir : le conteur peut faire mourir quelqu'un d'autre à sa place
    if allow_bounce
        && victim.role_id.as_deref() == Some(MAYOR)
        && !is_impaired(conn, victim.id).await?
    {
        ask_mayor_bounce(conn, game, step, victim, user_id).await?;
        return Ok(true);
    }

    deaths.push(victim.id);
    log_event(
        conn,
        game,
        DEATH_EVENT,
        EventAudience::Storyteller,
        None,
        user_id,
        serde_json::json!({ "player_id": victim.id, "step_id": step.id }),
    )
    .await?;

    if is_self {
        pass_the_demon(conn, game, step, imp, players, roles, deaths, user_id).await?;
    }
    Ok(false)
}

/// Insère, juste après l'étape du Diable, la décision du conteur : le Maire meurt (choix proposé),
/// un autre joueur meurt à sa place, ou personne.
async fn ask_mayor_bounce(
    conn: &mut AsyncPgConnection,
    game: &Game,
    imp_step: &NightAction,
    mayor: &GamePlayer,
    user_id: Uuid,
) -> Result<(), ApiError> {
    // Libère la place suivante : l'ordre des étapes est unique dans la nuit
    sql_query(
        "UPDATE night_actions SET step_order = step_order + 10000
          WHERE game_id = $1 AND round_number = $2 AND step_order > $3",
    )
    .bind::<SqlUuid, _>(game.id)
    .bind::<Integer, _>(game.current_round)
    .bind::<Integer, _>(imp_step.step_order)
    .execute(conn)
    .await?;
    sql_query(
        "UPDATE night_actions SET step_order = step_order - 9999
          WHERE game_id = $1 AND round_number = $2 AND step_order > 10000",
    )
    .bind::<SqlUuid, _>(game.id)
    .bind::<Integer, _>(game.current_round)
    .execute(conn)
    .await?;
    let created = NightActionRepository::create_many(
        conn,
        vec![NewNightAction {
            game_id: game.id,
            round_number: game.current_round,
            step_order: imp_step.step_order + 1,
            role_id: Some(MAYOR.to_string()),
            actor_id: Some(mayor.id),
            action_type: MAYOR_BOUNCE.to_string(),
            action_kind: ActionKind::ChooseOnePlayer,
        }],
    )
    .await?;
    if let Some(step) = created.first() {
        NightActionRepository::update(
            conn,
            step.id,
            NightActionChangeset {
                status: Some(ActionStatus::Received),
                target_id: Some(Some(mayor.id)),
                ..Default::default()
            },
        )
        .await?;
    }
    log_event(
        conn,
        game,
        "mayor_attacked",
        EventAudience::Storyteller,
        None,
        user_id,
        serde_json::json!({ "player_id": mayor.id }),
    )
    .await
}

/// Décision du conteur pour le Maire attaqué : la cible choisie subit l'attaque du Diable (morte,
/// Soldat ou protégée : personne ne meurt ; le Diable lui-même : un Sbire prend sa place).
async fn resolve_mayor_bounce(
    conn: &mut AsyncPgConnection,
    game: &Game,
    step: &NightAction,
    roles: &HashMap<String, Role>,
    deaths: &mut Vec<Uuid>,
    user_id: Uuid,
) -> Result<(), ApiError> {
    let players = GamePlayerRepository::find_by_game(conn, game.id).await?;
    // L'attaquant est celui qui a joué l'étape du Diable juste avant
    let attacker = NightActionRepository::find_by_game_and_round(conn, game.id, game.current_round)
        .await?
        .into_iter()
        .filter(|s| s.action_type == IMP && s.step_order < step.step_order)
        .max_by_key(|s| s.step_order)
        .and_then(|s| s.actor_id);
    let (Some(target), Some(imp)) = (
        step.target_id,
        attacker.and_then(|id| players.iter().find(|p| p.id == id)),
    ) else {
        return Ok(());
    };
    demon_kill(
        conn, game, step, imp, target, &players, roles, deaths, false, user_id,
    )
    .await
    .map(|_| ())
}

/// Le Diable s'est tué : un Sbire vivant le devient.
#[allow(clippy::too_many_arguments)]
async fn pass_the_demon(
    conn: &mut AsyncPgConnection,
    game: &Game,
    step: &NightAction,
    old_imp: &GamePlayer,
    players: &[GamePlayer],
    roles: &HashMap<String, Role>,
    deaths: &[Uuid],
    user_id: Uuid,
) -> Result<(), ApiError> {
    let minions: Vec<&GamePlayer> = players
        .iter()
        .filter(|p| p.is_alive && !deaths.contains(&p.id) && p.id != old_imp.id)
        .filter(|p| {
            p.role_id
                .as_ref()
                .and_then(|id| roles.get(id))
                .is_some_and(|r| r.character_type == CharacterType::Minion)
        })
        .collect();
    // La Femme écarlate en priorité s'il restait au moins cinq vivants (Démon compris) et
    // qu'elle est en état d'agir ; sinon n'importe quel Sbire vivant, au choix du conteur (tiré)
    let alive_before = players
        .iter()
        .filter(|p| p.is_alive && (!deaths.contains(&p.id) || p.id == old_imp.id))
        .count();
    let scarlet_woman = match minions
        .iter()
        .find(|p| p.role_id.as_deref() == Some(SCARLET_WOMAN))
    {
        Some(sw) if scarlet_woman_takes_over(alive_before) && !is_impaired(conn, sw.id).await? => {
            Some(*sw)
        }
        _ => None,
    };
    // `ThreadRng` ne doit pas traverser un `.await`
    let heir = scarlet_woman.or_else(|| minions.choose(&mut rand::rng()).copied());
    let Some(heir) = heir else {
        return Ok(());
    };
    GamePlayerRepository::update(
        conn,
        heir.id,
        GamePlayerChangeset {
            role_id: Some(Some(IMP.to_string())),
            shown_role_id: Some(None),
            registered_role_id: Some(None),
            current_alignment: Some(Some(Alignment::Evil)),
            ..Default::default()
        },
    )
    .await?;
    log_event(
        conn,
        game,
        "demon_passed",
        EventAudience::Storyteller,
        None,
        user_id,
        serde_json::json!({ "from": old_imp.id, "to": heir.id, "previous_role": heir.role_id }),
    )
    .await?;
    send_info(
        conn,
        game,
        step,
        heir.id,
        MessageKind::Roles,
        "Le Démon s'est sacrifié : vous êtes désormais le Diable.",
        serde_json::json!({ "role_ids": [IMP] }),
        true,
        user_id,
    )
    .await
}
