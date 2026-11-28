//! Rôles d'information : message calculé à leur tour, faux si leur capacité ne fonctionne pas.

use std::collections::HashMap;

use diesel_async::AsyncPgConnection;
use uuid::Uuid;

use super::{Outcome, ability_works, live_actor, open_prompt, player_ids, seats, send_info};
use crate::common::error::ApiError;
use crate::db::game::model::Game;
use crate::db::game_event::repository::GameEventRepository;
use crate::db::game_player::model::GamePlayer;
use crate::db::game_player::repository::GamePlayerRepository;
use crate::db::night_action::model::{ActionStatus, NightAction};
use crate::db::player_message::model::MessageKind;
use crate::db::role::model::{ActionKind, CharacterType, Role};
use crate::modules::game::night::info::{
    GrimoireLine, PairInfo, chef_info, empath_info, pair_info, role_info, spy_grimoire,
};
use crate::modules::game::roles::{
    CHEF, EMPATH, INVESTIGATOR, LIBRARIAN, RAVENKEEPER, SPY, UNDERTAKER, WASHERWOMAN,
};
use crate::modules::game::tokens::tokens_by_player;

/// Étape sans choix : rôle conditionnel ou information à calculer.
pub(super) async fn handle_pending(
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
        WASHERWOMAN => Some(pair_message(pair(CharacterType::Townsfolk), "Villageois")),
        LIBRARIAN => Some(pair_message(pair(CharacterType::Outsider), "Étranger")),
        INVESTIGATOR => Some(pair_message(pair(CharacterType::Minion), "Sbire")),
        CHEF => {
            let n = chef_info(&table, truthful, &mut rand::rng());
            Some((
                MessageKind::Number,
                "Paires de voisins du mauvais camp autour de la table.".to_string(),
                serde_json::json!({ "number": n }),
            ))
        }
        EMPATH => {
            let n = empath_info(&table, actor_id, truthful, &mut rand::rng());
            Some((
                MessageKind::Number,
                "Vos voisins vivants du mauvais camp.".to_string(),
                serde_json::json!({ "number": n }),
            ))
        }
        UNDERTAKER => {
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
        SPY => {
            let tokens = tokens_by_player(conn, game.id).await?;
            let role_name = |id: &Option<String>| {
                id.as_ref()
                    .and_then(|id| roles.get(id))
                    .map(|r| r.name.clone())
            };
            let lines = players
                .iter()
                .map(|p| GrimoireLine {
                    pseudo: pseudos.get(&p.id).cloned().unwrap_or_default(),
                    role: role_name(&p.role_id),
                    shown_role: role_name(&p.shown_role_id),
                    alive: p.is_alive,
                    tokens: tokens
                        .get(&p.id)
                        .map(|kinds| kinds.iter().map(|k| k.label()).collect())
                        .unwrap_or_default(),
                })
                .collect();
            Some((
                MessageKind::Text,
                spy_grimoire(lines, truthful, &mut rand::rng()),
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
pub(super) async fn executions_of_last_day(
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
