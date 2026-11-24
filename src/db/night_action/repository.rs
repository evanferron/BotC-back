use diesel::{ExpressionMethods, OptionalExtension, QueryDsl, SelectableHelper};
use diesel_async::{AsyncPgConnection, RunQueryDsl};
use uuid::Uuid;

use crate::common::error::ApiError;
use crate::db::night_action::model::{
    ActionStatus, NewNightAction, NightAction, NightActionChangeset,
};
use crate::db::schema::night_actions::dsl;

pub struct NightActionRepository;

crate::impl_base_repository!(
    NightActionRepository,
    NightAction,
    crate::db::schema::night_actions,
    Uuid
);

impl NightActionRepository {
    /// Étapes d'une nuit, dans l'ordre.
    pub async fn find_by_game_and_round(
        conn: &mut AsyncPgConnection,
        game_id: Uuid,
        round_number: i32,
    ) -> Result<Vec<NightAction>, ApiError> {
        dsl::night_actions
            .filter(dsl::game_id.eq(game_id))
            .filter(dsl::round_number.eq(round_number))
            .order(dsl::step_order.asc())
            .load::<NightAction>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Insère les étapes d'une nuit en une seule requête.
    pub async fn create_many(
        conn: &mut AsyncPgConnection,
        new_items: Vec<NewNightAction>,
    ) -> Result<Vec<NightAction>, ApiError> {
        diesel::insert_into(dsl::night_actions)
            .values(&new_items)
            .returning(NightAction::as_returning())
            .get_results::<NightAction>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Met à jour une étape.
    pub async fn update(
        conn: &mut AsyncPgConnection,
        id: Uuid,
        changeset: NightActionChangeset,
    ) -> Result<NightAction, ApiError> {
        diesel::update(dsl::night_actions.find(id))
            .set(&changeset)
            .returning(NightAction::as_returning())
            .get_result::<NightAction>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Toutes les étapes de nuit d'une partie (journal).
    pub async fn find_by_game(
        conn: &mut AsyncPgConnection,
        game_id: Uuid,
    ) -> Result<Vec<NightAction>, ApiError> {
        dsl::night_actions
            .filter(dsl::game_id.eq(game_id))
            .load::<NightAction>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Première étape de la nuit qui attend le choix de ce joueur.
    pub async fn find_waiting_for_actor(
        conn: &mut AsyncPgConnection,
        game_id: Uuid,
        round_number: i32,
        actor_id: Uuid,
    ) -> Result<Option<NightAction>, ApiError> {
        dsl::night_actions
            .filter(dsl::game_id.eq(game_id))
            .filter(dsl::round_number.eq(round_number))
            .filter(dsl::actor_id.eq(actor_id))
            .filter(dsl::status.eq(ActionStatus::WaitingPlayer))
            .order(dsl::step_order.asc())
            .first::<NightAction>(conn)
            .await
            .optional()
            .map_err(ApiError::from)
    }

    /// Dernière position utilisée dans la nuit (0 si la nuit n'a pas d'étape).
    pub async fn max_step_order(
        conn: &mut AsyncPgConnection,
        game_id: Uuid,
        round_number: i32,
    ) -> Result<i32, ApiError> {
        dsl::night_actions
            .filter(dsl::game_id.eq(game_id))
            .filter(dsl::round_number.eq(round_number))
            .select(diesel::dsl::max(dsl::step_order))
            .first::<Option<i32>>(conn)
            .await
            .map(|max| max.unwrap_or(0))
            .map_err(ApiError::from)
    }
}
