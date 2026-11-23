//! Effets automatiques des choix de nuit : le conteur n'a rien à reporter à la main.
//!
//! - L'Empoisonneur empoisonne le joueur choisi, le Moine protège le sien (statuts du grimoire).
//! - Un rôle qui n'est pas vraiment le sien (l'Ivrogne qui se croit Moine), empoisonné ou ivre,
//!   ou un joueur mort, ne produit aucun effet : il se réveille pour rien, comme à la vraie table.
//! - À la première nuit, la fausse piste de la Diseuse de bonne aventure est tirée au hasard
//!   parmi les joueurs du bon camp.

use diesel_async::AsyncPgConnection;
use rand::seq::IndexedRandom;
use uuid::Uuid;

use crate::common::error::ApiError;
use crate::db::game::model::Game;
use crate::db::game_event::model::EventAudience;
use crate::db::game_player::model::GamePlayer;
use crate::db::game_player::repository::GamePlayerRepository;
use crate::db::night_action::model::NightAction;
use crate::db::repository::prelude::*;
use crate::db::role::model::Alignment;
use crate::modules::game::service::log_event;
use crate::modules::game::tokens::{
    TokenKind, is_impaired, place_exclusive, set_tokens, tokens_of,
};

const POISONER: &str = "poisoner";
const MONK: &str = "monk";
const FORTUNE_TELLER: &str = "fortune_teller";

/// Statut que pose le choix d'une étape, selon son rôle.
fn token_for_role(role_id: &str) -> Option<TokenKind> {
    match role_id {
        POISONER => Some(TokenKind::Poisoned),
        MONK => Some(TokenKind::Protected),
        _ => None,
    }
}

/// Le joueur dispose réellement de la capacité de l'étape.
async fn has_working_ability(
    conn: &mut AsyncPgConnection,
    actor: &GamePlayer,
    role_id: &str,
) -> Result<bool, ApiError> {
    Ok(actor.is_alive
        && actor.role_id.as_deref() == Some(role_id)
        && !is_impaired(conn, actor.id).await?)
}

/// Applique l'effet du choix `target` de l'étape (ou le retire si `target` est `None` : choix
/// ignoré par le conteur). Sans effet pour les rôles qui ne posent pas de statut.
pub(crate) async fn apply_choice(
    conn: &mut AsyncPgConnection,
    game: &Game,
    step: &NightAction,
    target: Option<Uuid>,
    user_id: Uuid,
) -> Result<(), ApiError> {
    let Some(role_id) = step.role_id.as_deref() else {
        return Ok(());
    };
    let Some(kind) = token_for_role(role_id) else {
        return Ok(());
    };
    let actor = match step.actor_id {
        Some(actor_id) => GamePlayerRepository::find_by_id(conn, actor_id).await?,
        None => None,
    };
    let works = match &actor {
        Some(actor) => has_working_ability(conn, actor, role_id).await?,
        None => false,
    };
    let target = target.filter(|_| works);
    place_exclusive(conn, game.id, kind, target).await?;
    log_event(
        conn,
        game,
        "token_applied",
        EventAudience::Storyteller,
        None,
        user_id,
        serde_json::json!({
            "step_id": step.id,
            "token": kind,
            "player_id": target,
            "ability_works": works,
        }),
    )
    .await
}

/// Première nuit : si la Diseuse de bonne aventure est en jeu (ou crue en jeu par l'Ivrogne), une
/// fausse piste est tirée parmi les joueurs du bon camp.
pub(crate) async fn draw_red_herring(
    conn: &mut AsyncPgConnection,
    game: &Game,
    players: &[GamePlayer],
    user_id: Uuid,
) -> Result<(), ApiError> {
    let fortune_teller_in_play = players.iter().any(|p| {
        p.role_id.as_deref() == Some(FORTUNE_TELLER)
            || p.shown_role_id.as_deref() == Some(FORTUNE_TELLER)
    });
    if !fortune_teller_in_play {
        return Ok(());
    }
    let good: Vec<&GamePlayer> = players
        .iter()
        .filter(|p| p.current_alignment == Some(Alignment::Good))
        .collect();
    // `ThreadRng` ne doit pas traverser un `.await`
    let Some(chosen) = good.choose(&mut rand::rng()).map(|p| p.id) else {
        return Ok(());
    };
    let mut tokens = tokens_of(conn, chosen).await?;
    tokens.push(TokenKind::RedHerring);
    set_tokens(conn, game.id, chosen, &tokens).await?;
    log_event(
        conn,
        game,
        "token_applied",
        EventAudience::Storyteller,
        None,
        user_id,
        serde_json::json!({ "token": TokenKind::RedHerring, "player_id": chosen }),
    )
    .await
}
