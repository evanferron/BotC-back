use diesel::dsl::max;
use diesel::{ExpressionMethods, QueryDsl, SelectableHelper};
use diesel_async::{AsyncPgConnection, RunQueryDsl};
use uuid::Uuid;

use crate::common::error::ApiError;
use crate::db::game_event::model::{GameEvent, NewGameEvent};
use crate::db::schema::game_events::dsl;

pub struct GameEventRepository;

crate::impl_base_repository!(
    GameEventRepository,
    GameEvent,
    crate::db::schema::game_events,
    Uuid
);

impl GameEventRepository {
    /// Journal d'une partie, dans l'ordre (`seq` croissant).
    pub async fn find_by_game(
        conn: &mut AsyncPgConnection,
        game_id: Uuid,
    ) -> Result<Vec<GameEvent>, ApiError> {
        dsl::game_events
            .filter(dsl::game_id.eq(game_id))
            .order(dsl::seq.asc())
            .load::<GameEvent>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Événements d'une partie qui n'ont pas été défaits par une annulation, dans l'ordre.
    pub async fn find_active_by_game(
        conn: &mut AsyncPgConnection,
        game_id: Uuid,
    ) -> Result<Vec<GameEvent>, ApiError> {
        dsl::game_events
            .filter(dsl::game_id.eq(game_id))
            .filter(dsl::is_undone.eq(false))
            .order(dsl::seq.asc())
            .load::<GameEvent>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Prochain numéro d'ordre pour une partie.
    /// À appeler dans la transaction de l'action, après le verrou sur la ligne `games`
    /// (`SELECT ... FOR UPDATE`), sinon deux actions simultanées obtiendraient le même `seq`.
    pub async fn next_seq(conn: &mut AsyncPgConnection, game_id: Uuid) -> Result<i64, ApiError> {
        let current: Option<i64> = dsl::game_events
            .filter(dsl::game_id.eq(game_id))
            .select(max(dsl::seq))
            .first::<Option<i64>>(conn)
            .await
            .map_err(ApiError::from)?;
        Ok(current.unwrap_or(0) + 1)
    }

    /// Ajoute un événement au journal.
    pub async fn create(
        conn: &mut AsyncPgConnection,
        new_item: NewGameEvent,
    ) -> Result<GameEvent, ApiError> {
        diesel::insert_into(dsl::game_events)
            .values(&new_item)
            .returning(GameEvent::as_returning())
            .get_result::<GameEvent>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Marque un événement comme annulé par le conteur.
    pub async fn mark_undone(
        conn: &mut AsyncPgConnection,
        id: Uuid,
    ) -> Result<GameEvent, ApiError> {
        diesel::update(dsl::game_events.find(id))
            .set(dsl::is_undone.eq(true))
            .returning(GameEvent::as_returning())
            .get_result::<GameEvent>(conn)
            .await
            .map_err(ApiError::from)
    }
}
