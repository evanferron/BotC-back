//! Attaque du Démon : protection, Soldat, Maire, passation à un Sbire.

use std::collections::HashMap;

use diesel::sql_query;
use diesel::sql_types::{Integer, Uuid as SqlUuid};
use diesel_async::{AsyncPgConnection, RunQueryDsl};
use rand::seq::IndexedRandom;
use uuid::Uuid;

use super::{DEATH_EVENT, MAYOR_BOUNCE, send_info};
use crate::common::error::ApiError;
use crate::db::game::model::Game;
use crate::db::game_event::model::EventAudience;
use crate::db::game_player::model::{GamePlayer, GamePlayerChangeset};
use crate::db::game_player::repository::GamePlayerRepository;
use crate::db::night_action::model::{
    ActionStatus, NewNightAction, NightAction, NightActionChangeset,
};
use crate::db::night_action::repository::NightActionRepository;
use crate::db::player_message::model::MessageKind;
use crate::db::role::model::{ActionKind, Alignment, CharacterType, Role};
use crate::modules::game::end::rules::scarlet_woman_takes_over;
use crate::modules::game::journal::log::log_event;
use crate::modules::game::roles::{IMP, MAYOR, SCARLET_WOMAN, SOLDIER};
use crate::modules::game::tokens::{TokenKind, is_impaired, tokens_of};

/// Le Diable attaque `target`. Protégé par le Moine ou Soldat : rien. Lui-même : il meurt et un
/// Sbire vivant devient le Diable (la Femme écarlate en priorité).
#[allow(clippy::too_many_arguments)]
pub(super) async fn demon_kill(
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
pub(super) async fn ask_mayor_bounce(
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
pub(super) async fn resolve_mayor_bounce(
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
pub(super) async fn pass_the_demon(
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
