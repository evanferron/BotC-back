//! Validation du choix d'une étape de nuit (forme et contraintes du rôle). Fonctions pures.

//! Moteur de nuit : le conteur déroule les réveils, les joueurs répondent, rien n'est public
//! avant le lever du jour.

use std::collections::HashMap;

use uuid::Uuid;

use crate::common::error::{ApiError, ErrorCode};
use crate::db::game_player::model::GamePlayer;
use crate::db::night_action::model::NightAction;
use crate::db::role::model::{ActionKind, Role};
use crate::modules::game::night::dto::StepChoice;

pub(super) fn ensure_player_in_game(players: &[GamePlayer], id: Uuid) -> Result<(), ApiError> {
    if players.iter().any(|p| p.id == id) {
        Ok(())
    } else {
        Err(ApiError::new(ErrorCode::BadRequest)
            .with_detail(format!("Player '{id}' is not in this game")))
    }
}

pub(super) fn ensure_role_in_script(
    roles: &HashMap<String, Role>,
    id: &str,
) -> Result<(), ApiError> {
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
pub(super) fn validate_choice(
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
pub(super) fn validate_shape(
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
