//! Fin de partie et révélation des rôles.

use crate::modules::game::undo::take_snapshot;
use diesel_async::{AsyncConnection, AsyncPgConnection};
use uuid::Uuid;

use crate::common::error::ApiError;
use crate::db::game::model::{Game, GameChangeset, GameStatus};
use crate::db::game::repository::GameRepository;
use crate::db::game_event::model::EventAudience;
use crate::db::game_player::model::{GamePlayer, GamePlayerChangeset};
use crate::db::game_player::repository::GamePlayerRepository;
use crate::db::player_message::model::{MessageKind, NewPlayerMessage};
use crate::db::player_message::repository::PlayerMessageRepository;
use crate::db::role::model::{Alignment, CharacterType};
use crate::modules::game::access::load_game_for_member;
use crate::modules::game::access::lock_as_storyteller_during_pause;
use crate::modules::game::access::wrong_phase;
use crate::modules::game::dto::RoleSummary;
use crate::modules::game::end::dto::{
    EndGameRequest, EndGameResponse, RevealedPlayer, SummaryResponse,
};
use crate::modules::game::end::rules::{
    SAINT_REASON, Standing, scarlet_woman_takes_over, winner_after_deaths,
};
use crate::modules::game::journal::log::{log_event, log_public_event};
use crate::modules::game::roles::load_roles;
use crate::modules::game::tokens::is_impaired;

use crate::modules::game::roles::{IMP, SAINT, SCARLET_WOMAN};

/// Termine la partie : camp vainqueur et raison, annoncés à tous.
pub(crate) async fn finish_game(
    conn: &mut AsyncPgConnection,
    game: &Game,
    winner: Alignment,
    reason: &str,
    user_id: Uuid,
) -> Result<Game, ApiError> {
    let game = GameRepository::update(
        conn,
        game.id,
        GameChangeset {
            status: Some(GameStatus::Ended),
            winner: Some(Some(winner)),
            end_reason: Some(Some(reason.to_string())),
            ..Default::default()
        },
    )
    .await?;
    log_public_event(
        conn,
        &game,
        "game_ended",
        user_id,
        serde_json::json!({ "winner": winner, "reason": reason, "automatic": true }),
    )
    .await?;
    Ok(game)
}

/// Après des morts (aube, exécution) : termine la partie si un camp a gagné. Renvoie la partie
/// terminée, ou `None` si elle continue.
pub(crate) async fn finish_if_over(
    conn: &mut AsyncPgConnection,
    game: &Game,
    user_id: Uuid,
) -> Result<Option<Game>, ApiError> {
    let roles = load_roles(conn, &game.script_id).await?;
    let standings: Vec<Standing> = GamePlayerRepository::find_by_game(conn, game.id)
        .await?
        .iter()
        .map(|p| Standing {
            alive: p.is_alive,
            is_demon: p
                .role_id
                .as_ref()
                .and_then(|id| roles.get(id))
                .is_some_and(|r| r.character_type == CharacterType::Demon),
        })
        .collect();
    match winner_after_deaths(&standings) {
        Some((winner, reason)) => Ok(Some(
            finish_game(conn, game, winner, reason, user_id).await?,
        )),
        None => Ok(None),
    }
}

/// Juste après une exécution : le Saint fait perdre son camp, le Démon exécuté peut être remplacé
/// par la Femme écarlate, sinon la victoire se vérifie comme après toute mort.
/// `alive_before` : vivants avant l'exécution.
pub(crate) async fn after_execution(
    conn: &mut AsyncPgConnection,
    game: &Game,
    executed: &GamePlayer,
    alive_before: usize,
    user_id: Uuid,
) -> Result<Option<Game>, ApiError> {
    if executed.role_id.as_deref() == Some(SAINT) && !is_impaired(conn, executed.id).await? {
        return Ok(Some(
            finish_game(conn, game, Alignment::Evil, SAINT_REASON, user_id).await?,
        ));
    }

    after_death(conn, game, executed, alive_before, user_id).await
}

/// Après une mort, quelle qu'en soit la cause (exécution, Pourfendeur, correction du conteur) :
/// le Démon mort peut être remplacé par la Femme écarlate, sinon la victoire se vérifie.
/// `alive_before` : vivants avant cette mort.
pub(crate) async fn after_death(
    conn: &mut AsyncPgConnection,
    game: &Game,
    dead: &GamePlayer,
    alive_before: usize,
    user_id: Uuid,
) -> Result<Option<Game>, ApiError> {
    let roles = load_roles(conn, &game.script_id).await?;
    let role = dead.role_id.as_ref().and_then(|id| roles.get(id));
    if role.is_some_and(|r| r.character_type == CharacterType::Demon)
        && scarlet_woman_takes_over(alive_before)
    {
        let heir = GamePlayerRepository::find_by_game(conn, game.id)
            .await?
            .into_iter()
            .find(|p| p.is_alive && p.role_id.as_deref() == Some(SCARLET_WOMAN));
        if let Some(heir) = heir
            && !is_impaired(conn, heir.id).await?
        {
            become_demon(conn, game, &heir, dead, user_id).await?;
            return Ok(None);
        }
    }

    finish_if_over(conn, game, user_id).await
}

/// La Femme écarlate devient le Démon exécuté.
async fn become_demon(
    conn: &mut AsyncPgConnection,
    game: &Game,
    heir: &GamePlayer,
    old_demon: &GamePlayer,
    user_id: Uuid,
) -> Result<(), ApiError> {
    let demon_role = old_demon.role_id.clone().unwrap_or_else(|| IMP.to_string());
    GamePlayerRepository::update(
        conn,
        heir.id,
        GamePlayerChangeset {
            role_id: Some(Some(demon_role.clone())),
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
        serde_json::json!({ "from": old_demon.id, "to": heir.id, "previous_role": SCARLET_WOMAN }),
    )
    .await?;
    let message = PlayerMessageRepository::create(
        conn,
        NewPlayerMessage {
            game_id: game.id,
            recipient_id: heir.id,
            night_action_id: None,
            round_number: game.current_round,
            kind: MessageKind::Roles,
            content: Some("Le Démon est mort : vous êtes désormais le Démon.".to_string()),
            payload: serde_json::json!({ "role_ids": [demon_role] }),
        },
    )
    .await?;
    log_event(
        conn,
        game,
        "storyteller_message",
        EventAudience::Player,
        Some(heir.id),
        user_id,
        serde_json::json!({ "message_id": message.id, "automatic": true }),
    )
    .await
}

/// Le conteur déclare la fin : camp vainqueur et raison. Sur une partie déjà terminée, la même
/// action corrige le camp ou la raison (design/C6-Fin, écran 18b : « Changer le camp »).
pub async fn end_game(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
    payload: EndGameRequest,
) -> Result<EndGameResponse, ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = lock_as_storyteller_during_pause(conn, id, user_id, "end the game").await?;
        take_snapshot(conn, &game, "Fin de partie déclarée").await?;
        if matches!(game.status, GameStatus::Lobby | GameStatus::Distribution) {
            return Err(wrong_phase("The game has not started yet"));
        }
        let reason = payload
            .reason
            .map(|r| r.trim().to_string())
            .filter(|r| !r.is_empty());
        let was_ended = game.status == GameStatus::Ended;
        // Changer seulement le camp d'une partie terminée garde la raison annoncée (« Le Maire… »)
        let reason = if was_ended && reason.is_none() {
            game.end_reason.clone()
        } else {
            reason
        };
        let game = GameRepository::update(
            conn,
            game.id,
            GameChangeset {
                status: Some(GameStatus::Ended),
                winner: Some(Some(payload.winner)),
                end_reason: Some(reason.clone()),
                ..Default::default()
            },
        )
        .await?;
        let event = if was_ended {
            "game_result_corrected"
        } else {
            "game_ended"
        };
        log_public_event(
            conn,
            &game,
            event,
            user_id,
            serde_json::json!({ "winner": payload.winner, "reason": reason }),
        )
        .await?;
        Ok(EndGameResponse {
            game_status: game.status,
            winner: payload.winner,
            reason,
        })
    })
    .await
}

/// Récapitulatif d'une partie terminée : camp vainqueur et tous les rôles. Refusé avant la fin,
/// pour ne jamais révéler un rôle en cours de partie.
pub async fn get_summary(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<SummaryResponse, ApiError> {
    let game = load_game_for_member(conn, id, user_id).await?;
    if game.status != GameStatus::Ended {
        return Err(wrong_phase(
            "Roles are only revealed once the game has ended",
        ));
    }
    let roles = load_roles(conn, &game.script_id).await?;
    let summary = |role_id: Option<&str>| role_id.and_then(|r| roles.get(r)).map(RoleSummary::from);
    let players = GamePlayerRepository::find_by_game_with_pseudo(conn, game.id).await?;
    Ok(SummaryResponse {
        winner: game.winner,
        reason: game.end_reason,
        rounds: game.current_round,
        players: players
            .into_iter()
            .map(|(player, pseudo)| RevealedPlayer {
                id: player.id,
                pseudo,
                seat_position: player.seat_position,
                is_alive: player.is_alive,
                role: summary(player.role_id.as_deref()),
                shown_role: summary(player.shown_role_id.as_deref()),
                alignment: player.current_alignment,
            })
            .collect(),
    })
}
