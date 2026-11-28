//! Tir du Pourfendeur, saisi par le conteur.

//! Jour : conseil, nominations, votes et fin du jour.
//!
//! Tout est public (les mains se lèvent à la table) : une seule vue pour tous les membres.
//! La Vierge et le Maire sont appliqués automatiquement (voir `rules`).

use crate::db::day_action::model::{DayActionChangeset, NewDayAction};
use crate::db::day_action::repository::DayActionRepository;
use crate::db::night_action::model::ActionStatus;
use crate::db::role::model::CharacterType;
use crate::modules::game::end::service::after_death;
use crate::modules::game::roles::SLAYER;
use crate::modules::game::tokens::is_impaired;
use crate::modules::game::undo::take_snapshot;

use diesel_async::{AsyncConnection, AsyncPgConnection};
use uuid::Uuid;

use crate::common::error::ApiError;
use crate::db::game::model::GameStatus;
use crate::db::game_player::model::GamePlayerChangeset;
use crate::db::game_player::repository::GamePlayerRepository;
use crate::modules::game::access::{find_player, lock_as_storyteller, wrong_phase};
use crate::modules::game::day::dto::{SlayRequest, SlayResponse};
use crate::modules::game::day::rules::{SlayCheck, slay_kills, slay_uses_ability};
use crate::modules::game::day::service::alive_count;
use crate::modules::game::journal::log::log_public_event;
use crate::modules::game::night::steps::enter_night;
use crate::modules::game::roles::load_roles;

// ---------------------------------------------------------------------------
// Pourfendeur
// ---------------------------------------------------------------------------

/// Type d'action de jour d'un tir du Pourfendeur.
const SLAY: &str = "slay";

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
            .any(|a| a.action_type == SLAY && a.role_id.as_deref() == Some(SLAYER));
        let check = SlayCheck {
            shooter_is_slayer: shooter.role_id.as_deref() == Some(SLAYER),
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
                role_id: slay_uses_ability(&check).then(|| SLAYER.to_string()),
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

        // Démon mort : Femme écarlate, sinon victoire du bon camp ; sinon la nuit tombe.
        // Un tir n'est pas une exécution : la règle du Saint ne s'applique pas
        if let Some(ended) =
            after_death(conn, &game, &target, alive_count(&players), user_id).await?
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
