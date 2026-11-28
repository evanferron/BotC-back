//! Comptes exclus du lobby d'une partie (table `game_kicks`).

use diesel::{ExpressionMethods, QueryDsl};
use diesel_async::{AsyncPgConnection, RunQueryDsl};
use uuid::Uuid;

use crate::common::error::ApiError;
use crate::db::schema::game_kicks::dsl;

pub struct GameKickRepository;

impl GameKickRepository {
    /// Note l'exclusion du compte (sans effet s'il l'était déjà).
    pub async fn record(
        conn: &mut AsyncPgConnection,
        game_id: Uuid,
        user_id: Uuid,
    ) -> Result<(), ApiError> {
        diesel::insert_into(dsl::game_kicks)
            .values((dsl::game_id.eq(game_id), dsl::user_id.eq(user_id)))
            .on_conflict_do_nothing()
            .execute(conn)
            .await
            .map(|_| ())
            .map_err(ApiError::from)
    }

    /// Le compte a-t-il été exclu de cette partie ?
    pub async fn exists(
        conn: &mut AsyncPgConnection,
        game_id: Uuid,
        user_id: Uuid,
    ) -> Result<bool, ApiError> {
        diesel::select(diesel::dsl::exists(
            dsl::game_kicks
                .filter(dsl::game_id.eq(game_id))
                .filter(dsl::user_id.eq(user_id)),
        ))
        .get_result::<bool>(conn)
        .await
        .map_err(ApiError::from)
    }
}
