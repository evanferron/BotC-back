use diesel::{ExpressionMethods, QueryDsl, SelectableHelper};
use diesel_async::{AsyncPgConnection, RunQueryDsl};
use uuid::Uuid;

use crate::common::error::ApiError;
use crate::db::day_action::model::{DayAction, DayActionChangeset, NewDayAction};
use crate::db::schema::day_actions::dsl;

pub struct DayActionRepository;

crate::impl_base_repository!(
    DayActionRepository,
    DayAction,
    crate::db::schema::day_actions,
    Uuid
);

impl DayActionRepository {
    /// Actions de jour d'une partie pour un jour donné, dans l'ordre de création.
    pub async fn find_by_game_and_round(
        conn: &mut AsyncPgConnection,
        game_id: Uuid,
        round_number: i32,
    ) -> Result<Vec<DayAction>, ApiError> {
        dsl::day_actions
            .filter(dsl::game_id.eq(game_id))
            .filter(dsl::round_number.eq(round_number))
            .order(dsl::created_at.asc())
            .load::<DayAction>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Actions de jour d'un joueur, toutes manches confondues.
    pub async fn find_by_actor(
        conn: &mut AsyncPgConnection,
        game_id: Uuid,
        actor_id: Uuid,
    ) -> Result<Vec<DayAction>, ApiError> {
        dsl::day_actions
            .filter(dsl::game_id.eq(game_id))
            .filter(dsl::actor_id.eq(actor_id))
            .order(dsl::created_at.asc())
            .load::<DayAction>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Insère une action de jour.
    pub async fn create(
        conn: &mut AsyncPgConnection,
        new_item: NewDayAction,
    ) -> Result<DayAction, ApiError> {
        diesel::insert_into(dsl::day_actions)
            .values(&new_item)
            .returning(DayAction::as_returning())
            .get_result::<DayAction>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Met à jour une action de jour.
    pub async fn update(
        conn: &mut AsyncPgConnection,
        id: Uuid,
        changeset: DayActionChangeset,
    ) -> Result<DayAction, ApiError> {
        diesel::update(dsl::day_actions.find(id))
            .set(&changeset)
            .returning(DayAction::as_returning())
            .get_result::<DayAction>(conn)
            .await
            .map_err(ApiError::from)
    }
}
