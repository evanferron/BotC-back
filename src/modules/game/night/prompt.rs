//! Nuit côté joueur : demande en cours et réponse.

//! Moteur de nuit : le conteur déroule les réveils, les joueurs répondent, rien n'est public
//! avant le lever du jour.

use crate::modules::realtime::notify;

use diesel_async::{AsyncConnection, AsyncPgConnection};
use uuid::Uuid;

use crate::common::error::{ApiError, ErrorCode};
use crate::db::game_event::model::EventAudience;
use crate::db::game_player::repository::GamePlayerRepository;
use crate::db::night_action::model::{ActionStatus, NightActionChangeset};
use crate::db::night_action::repository::NightActionRepository;
use crate::modules::game::access::load_as_player;
use crate::modules::game::journal::log::log_event;
use crate::modules::game::night::autopilot::advance;
use crate::modules::game::night::choice::{can_choose_self, validate_choice};
use crate::modules::game::night::dto::{NightPromptResponse, PromptResponse, StepChoice};
use crate::modules::game::night::steps::not_night;
use crate::modules::game::roles::load_roles;

// ---------------------------------------------------------------------------
// Vue joueur
// ---------------------------------------------------------------------------

/// Demande en cours du joueur, ou `null`. Même forme pour tous, jour comme nuit.
pub async fn get_prompt(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<NightPromptResponse, ApiError> {
    let (game, player) = load_as_player(conn, id, user_id, false).await?;
    let step = if game.status.is_night() {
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
        let (game, player) = load_as_player(conn, id, user_id, true).await?;
        if !game.status.is_night() {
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
