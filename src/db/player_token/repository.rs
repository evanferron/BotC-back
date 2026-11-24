use diesel::{ExpressionMethods, QueryDsl};
use diesel_async::{AsyncPgConnection, RunQueryDsl};
use uuid::Uuid;

use crate::common::error::ApiError;
use crate::db::player_token::model::{NewPlayerToken, PlayerToken};
use crate::db::schema::player_tokens::dsl;

pub struct PlayerTokenRepository;

crate::impl_base_repository!(
    PlayerTokenRepository,
    PlayerToken,
    crate::db::schema::player_tokens,
    Uuid
);

impl PlayerTokenRepository {
    /// Jetons actifs d'une partie.
    pub async fn find_active_by_game(
        conn: &mut AsyncPgConnection,
        game_id: Uuid,
    ) -> Result<Vec<PlayerToken>, ApiError> {
        dsl::player_tokens
            .filter(dsl::game_id.eq(game_id))
            .filter(dsl::is_active.eq(true))
            .load::<PlayerToken>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Jetons actifs d'un joueur.
    pub async fn find_active_by_player(
        conn: &mut AsyncPgConnection,
        player_id: Uuid,
    ) -> Result<Vec<PlayerToken>, ApiError> {
        dsl::player_tokens
            .filter(dsl::target_player_id.eq(player_id))
            .filter(dsl::is_active.eq(true))
            .load::<PlayerToken>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Retire (désactive) les jetons actifs d'un joueur portant ces noms. Ils restent en base
    /// pour l'historique.
    pub async fn deactivate_for_player(
        conn: &mut AsyncPgConnection,
        player_id: Uuid,
        names: &[&str],
    ) -> Result<usize, ApiError> {
        diesel::update(
            dsl::player_tokens
                .filter(dsl::target_player_id.eq(player_id))
                .filter(dsl::is_active.eq(true))
                .filter(dsl::token_name.eq_any(names)),
        )
        .set(dsl::is_active.eq(false))
        .execute(conn)
        .await
        .map_err(ApiError::from)
    }

    /// Retire les jetons actifs de toute la partie portant ces noms. Renvoie les jetons retirés.
    pub async fn deactivate_for_game(
        conn: &mut AsyncPgConnection,
        game_id: Uuid,
        names: &[&str],
    ) -> Result<Vec<PlayerToken>, ApiError> {
        diesel::update(
            dsl::player_tokens
                .filter(dsl::game_id.eq(game_id))
                .filter(dsl::is_active.eq(true))
                .filter(dsl::token_name.eq_any(names)),
        )
        .set(dsl::is_active.eq(false))
        .get_results::<PlayerToken>(conn)
        .await
        .map_err(ApiError::from)
    }

    /// Pose des jetons.
    pub async fn create_many(
        conn: &mut AsyncPgConnection,
        new_items: Vec<NewPlayerToken>,
    ) -> Result<usize, ApiError> {
        diesel::insert_into(dsl::player_tokens)
            .values(&new_items)
            .execute(conn)
            .await
            .map_err(ApiError::from)
    }
}
