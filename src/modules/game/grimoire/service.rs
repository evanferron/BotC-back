//! Grimoire : le conteur voit l'état complet de chaque joueur et le corrige.
//! Le conteur est souverain : une correction n'est soumise à aucune règle du jeu, seulement à la
//! cohérence des données (rôles du script, joueur de la partie). Chaque correction est journalisée.

use crate::modules::game::undo::take_snapshot;
use std::collections::{HashMap, HashSet};

use diesel_async::{AsyncConnection, AsyncPgConnection};
use uuid::Uuid;

use crate::common::error::{ApiError, ErrorCode};
use crate::db::game::model::{Game, GameStatus};
use crate::db::game::repository::GameRepository;
use crate::db::game_event::model::EventAudience;
use crate::db::game_player::model::{GamePlayer, GamePlayerChangeset};
use crate::db::game_player::repository::GamePlayerRepository;
use crate::db::repository::prelude::*;
use crate::db::role::model::Role;
use crate::modules::game::dto::RoleSummary;
use crate::modules::game::end::service::after_death;
use crate::modules::game::grimoire::dto::{
    GrimoirePlayerResponse, NOTE_MAX_LENGTH, ReorderSeatsRequest, UpdatePlayerStateRequest,
};
use crate::modules::game::service::{
    game_not_found, load_roles, log_event, log_public_event, require_storyteller,
};
use crate::modules::game::tokens::{TokenKind, set_tokens, tokens_by_player, tokens_of};

/// Phases où les rôles sont attribués et la partie en cours.
fn is_correctable(status: GameStatus) -> bool {
    matches!(
        status,
        GameStatus::FirstNight
            | GameStatus::Day
            | GameStatus::Council
            | GameStatus::Voting
            | GameStatus::Night
    )
}

fn summary(roles: &HashMap<String, Role>, role_id: Option<&str>) -> Option<RoleSummary> {
    role_id.and_then(|id| roles.get(id)).map(RoleSummary::from)
}

fn to_response(
    roles: &HashMap<String, Role>,
    player: GamePlayer,
    pseudo: String,
    tokens: Vec<TokenKind>,
) -> GrimoirePlayerResponse {
    GrimoirePlayerResponse {
        id: player.id,
        user_id: player.user_id,
        pseudo,
        seat_position: player.seat_position,
        is_alive: player.is_alive,
        has_ghost_vote: player.has_ghost_vote,
        role: summary(roles, player.role_id.as_deref()),
        shown_role: summary(roles, player.shown_role_id.as_deref()),
        registered_role: summary(roles, player.registered_role_id.as_deref()),
        alignment: player.current_alignment,
        note: player.storyteller_note,
        tokens,
        has_left: player.left_at.is_some(),
        joined_at: player.joined_at,
    }
}

fn ensure_role(roles: &HashMap<String, Role>, role_id: &str) -> Result<(), ApiError> {
    if roles.contains_key(role_id) {
        Ok(())
    } else {
        Err(ApiError::new(ErrorCode::BadRequest)
            .with_detail(format!("Role '{role_id}' is not in this game's script")))
    }
}

/// Tous les joueurs avec leur état complet, dans l'ordre de la table.
pub async fn get_grimoire(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<Vec<GrimoirePlayerResponse>, ApiError> {
    let game = GameRepository::find_by_id(conn, id)
        .await?
        .ok_or_else(game_not_found)?;
    require_storyteller(conn, &game, user_id, "read the grimoire").await?;
    grimoire_rows(conn, &game).await
}

/// Tous les joueurs avec leur état complet et leurs statuts, dans l'ordre de la table.
async fn grimoire_rows(
    conn: &mut AsyncPgConnection,
    game: &Game,
) -> Result<Vec<GrimoirePlayerResponse>, ApiError> {
    let roles = load_roles(conn, &game.script_id).await?;
    let players = GamePlayerRepository::find_by_game_with_pseudo(conn, game.id).await?;
    let mut tokens = tokens_by_player(conn, game.id).await?;
    Ok(players
        .into_iter()
        .map(|(player, pseudo)| {
            let player_tokens = tokens.remove(&player.id).unwrap_or_default();
            to_response(&roles, player, pseudo, player_tokens)
        })
        .collect())
}

/// Corrige l'état d'un joueur (mauvais clic, capacité mal arbitrée, changement de rôle).
pub async fn update_player_state(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
    player_id: Uuid,
    payload: UpdatePlayerStateRequest,
) -> Result<GrimoirePlayerResponse, ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = GameRepository::find_by_id_for_update(conn, id)
            .await?
            .ok_or_else(game_not_found)?;
        require_storyteller(conn, &game, user_id, "correct a player").await?;
        take_snapshot(conn, &game, "Correction d'un joueur").await?;
        if !is_correctable(game.status) {
            return Err(ApiError::new(ErrorCode::WrongPhase)
                .with_detail("Players can only be corrected while the game is being played"));
        }
        let (player, pseudo) = GamePlayerRepository::find_by_game_with_pseudo(conn, game.id)
            .await?
            .into_iter()
            .find(|(p, _)| p.id == player_id)
            .ok_or_else(|| ApiError::new(ErrorCode::PlayerNotFound))?;

        let roles = load_roles(conn, &game.script_id).await?;
        for role_id in [
            payload.role_id.as_deref(),
            payload.shown_role_id.clone().flatten().as_deref(),
            payload.registered_role_id.clone().flatten().as_deref(),
        ]
        .into_iter()
        .flatten()
        {
            ensure_role(&roles, role_id)?;
        }
        if let Some(Some(note)) = &payload.note
            && note.chars().count() > NOTE_MAX_LENGTH
        {
            return Err(
                ApiError::new(ErrorCode::ValidationFailed).with_detail(format!(
                    "The note is limited to {NOTE_MAX_LENGTH} characters"
                )),
            );
        }

        let note = payload
            .note
            .clone()
            .map(|note| note.map(|n| n.trim().to_string()).filter(|n| !n.is_empty()));
        let changeset = GamePlayerChangeset {
            is_alive: payload.is_alive,
            has_ghost_vote: payload.has_ghost_vote,
            role_id: payload.role_id.clone().map(Some),
            shown_role_id: payload.shown_role_id.clone(),
            registered_role_id: payload.registered_role_id.clone(),
            current_alignment: payload.alignment.map(Some),
            storyteller_note: note,
            ..Default::default()
        };
        let tokens_before = tokens_of(conn, player.id).await?;
        let tokens_after = match &payload.tokens {
            Some(wanted) => {
                let mut wanted = wanted.clone();
                wanted.sort();
                wanted.dedup();
                wanted
            }
            None => tokens_before.clone(),
        };
        let is_empty = tokens_after == tokens_before
            && changeset.is_alive.is_none()
            && changeset.has_ghost_vote.is_none()
            && changeset.role_id.is_none()
            && changeset.shown_role_id.is_none()
            && changeset.registered_role_id.is_none()
            && changeset.current_alignment.is_none()
            && changeset.storyteller_note.is_none();
        if is_empty {
            return Ok(to_response(&roles, player, pseudo, tokens_before));
        }

        if tokens_after != tokens_before {
            set_tokens(conn, game.id, player.id, &tokens_after).await?;
        }
        let has_player_change = changeset.is_alive.is_some()
            || changeset.has_ghost_vote.is_some()
            || changeset.role_id.is_some()
            || changeset.shown_role_id.is_some()
            || changeset.registered_role_id.is_some()
            || changeset.current_alignment.is_some()
            || changeset.storyteller_note.is_some();
        let updated = if has_player_change {
            GamePlayerRepository::update(conn, player.id, changeset).await?
        } else {
            player.clone()
        };
        log_correction(
            conn,
            &game,
            user_id,
            (&player, &tokens_before),
            (&updated, &tokens_after),
        )
        .await?;
        // Le conteur tue un joueur : la mort du Démon (Femme écarlate) ou le nombre de vivants
        // peuvent terminer la partie, comme pour toute autre mort
        if player.is_alive && !updated.is_alive {
            let alive_before = GamePlayerRepository::find_by_game(conn, game.id)
                .await?
                .iter()
                .filter(|p| p.is_alive || p.id == updated.id)
                .count();
            after_death(conn, &game, &updated, alive_before, user_id).await?;
        }
        Ok(to_response(&roles, updated, pseudo, tokens_after))
    })
    .await
}

/// Phases où les places existent : attribuées au lancement, figées une fois la partie terminée.
fn is_seated(status: GameStatus) -> bool {
    status == GameStatus::Distribution || is_correctable(status)
}

/// Vrai si `player_ids` contient chaque joueur de la partie, exactement une fois.
fn is_full_permutation(players: &[GamePlayer], player_ids: &[Uuid]) -> bool {
    let unique: HashSet<&Uuid> = player_ids.iter().collect();
    unique.len() == player_ids.len()
        && player_ids.len() == players.len()
        && players.iter().all(|p| unique.contains(&p.id))
}

/// Réordonne la table : le joueur d'indice `i` prend la place `i + 1`.
pub async fn reorder_seats(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
    payload: ReorderSeatsRequest,
) -> Result<Vec<GrimoirePlayerResponse>, ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = GameRepository::find_by_id_for_update(conn, id)
            .await?
            .ok_or_else(game_not_found)?;
        require_storyteller(conn, &game, user_id, "reorder the table").await?;
        take_snapshot(conn, &game, "Ordre de la table").await?;
        if !is_seated(game.status) {
            return Err(ApiError::new(ErrorCode::WrongPhase).with_detail(
                "Seats can only be changed between the distribution and the end of the game",
            ));
        }
        let players = GamePlayerRepository::find_by_game(conn, game.id).await?;
        if !is_full_permutation(&players, &payload.player_ids) {
            return Err(ApiError::new(ErrorCode::ValidationFailed)
                .with_detail("player_ids must list every player of the game exactly once"));
        }

        // La contrainte d'unicité (partie, place) n'est pas différable : on libère d'abord toutes
        // les places (NULL est toujours distinct), puis on les réattribue.
        for player in &players {
            GamePlayerRepository::update(
                conn,
                player.id,
                GamePlayerChangeset {
                    seat_position: Some(None),
                    ..Default::default()
                },
            )
            .await?;
        }
        for (index, player_id) in payload.player_ids.iter().enumerate() {
            GamePlayerRepository::update(
                conn,
                *player_id,
                GamePlayerChangeset {
                    seat_position: Some(Some(index as i32 + 1)),
                    ..Default::default()
                },
            )
            .await?;
        }

        log_public_event(
            conn,
            &game,
            "seats_reordered",
            user_id,
            serde_json::json!({ "player_ids": payload.player_ids }),
        )
        .await?;

        grimoire_rows(conn, &game).await
    })
    .await
}

/// Journal : le détail (secret) pour le conteur, la vie ou la mort pour tous.
async fn log_correction(
    conn: &mut AsyncPgConnection,
    game: &Game,
    user_id: Uuid,
    (before, tokens_before): (&GamePlayer, &[TokenKind]),
    (after, tokens_after): (&GamePlayer, &[TokenKind]),
) -> Result<(), ApiError> {
    log_event(
        conn,
        game,
        "player_corrected",
        EventAudience::Storyteller,
        None,
        user_id,
        serde_json::json!({
            "player_id": after.id,
            "before": snapshot(before, tokens_before),
            "after": snapshot(after, tokens_after),
        }),
    )
    .await?;
    if before.is_alive != after.is_alive {
        let event = if after.is_alive {
            "player_revived"
        } else {
            "player_died"
        };
        log_public_event(
            conn,
            game,
            event,
            user_id,
            serde_json::json!({ "player_id": after.id, "cause": "correction" }),
        )
        .await?;
    }
    Ok(())
}

fn snapshot(player: &GamePlayer, tokens: &[TokenKind]) -> serde_json::Value {
    serde_json::json!({
        "is_alive": player.is_alive,
        "has_ghost_vote": player.has_ghost_vote,
        "role_id": player.role_id,
        "shown_role_id": player.shown_role_id,
        "registered_role_id": player.registered_role_id,
        "alignment": player.current_alignment,
        "note": player.storyteller_note,
        "tokens": tokens,
    })
}
