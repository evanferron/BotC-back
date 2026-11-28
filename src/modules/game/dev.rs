//! Outils de développement (routes refusées en production).

use diesel_async::{AsyncConnection, AsyncPgConnection};
use uuid::Uuid;

use crate::common::error::{ApiError, ErrorCode};
use crate::db::game::model::GameStatus;
use crate::modules::game::access::lock_as_storyteller;

use crate::db::game_player::model::NewGamePlayer;
use crate::db::game_player::repository::GamePlayerRepository;
use crate::modules::game::dto::PlayerResponse;
use crate::modules::game::journal::log::log_public_event;

// ---------------------------------------------------------------------------
// Outils de développement
// ---------------------------------------------------------------------------

/// Développement uniquement : complète la table avec les comptes de test `joueur1` à `joueur15`
/// (créés au besoin, mot de passe `seed::DEV_USERS_PASSWORD`). Sert à tester une partie seul.
pub async fn dev_fill(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<Vec<PlayerResponse>, ApiError> {
    use crate::db::user::repository::UserRepository;

    // Pseudos des joueurs de test, sans le compte « conteur »
    let pseudos: Vec<String> = crate::seed::dev_user_pseudos()
        .into_iter()
        .filter(|p| p.starts_with("joueur"))
        .collect();

    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = lock_as_storyteller(conn, id, user_id, "fill the table").await?;

        if game.status != GameStatus::Lobby {
            return Err(ApiError::new(ErrorCode::GameAlreadyStarted));
        }

        crate::seed::seed_dev_users(conn)
            .await
            .map_err(ApiError::internal)?;

        let joined = GamePlayerRepository::count_by_game(conn, game.id).await?;
        let missing = usize::try_from(i64::from(game.player_count) - joined).unwrap_or(0);

        let mut candidates =
            UserRepository::find_free_for_game(conn, &pseudos, game.id, game.storyteller_id)
                .await?;
        // joueur1, joueur2… joueur10 dans l'ordre numérique
        candidates.sort_by_key(|(_, pseudo)| {
            pseudo
                .trim_start_matches("joueur")
                .parse::<u32>()
                .unwrap_or(u32::MAX)
        });

        for (dev_user_id, _) in candidates.into_iter().take(missing) {
            let player = GamePlayerRepository::create(
                conn,
                NewGamePlayer {
                    game_id: game.id,
                    user_id: dev_user_id,
                    seat_position: None,
                },
            )
            .await?;
            log_public_event(
                conn,
                &game,
                "player_joined",
                dev_user_id,
                serde_json::json!({ "player_id": player.id }),
            )
            .await?;
        }

        let players = GamePlayerRepository::find_by_game_with_pseudo(conn, game.id).await?;
        Ok(players.into_iter().map(PlayerResponse::from).collect())
    })
    .await
}
