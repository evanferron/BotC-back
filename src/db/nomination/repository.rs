use diesel::{ExpressionMethods, QueryDsl, SelectableHelper};
use diesel_async::{AsyncPgConnection, RunQueryDsl};
use uuid::Uuid;

use crate::common::error::ApiError;
use crate::db::nomination::model::{NewNomination, Nomination, NominationChangeset};
use crate::db::schema::nominations::dsl;

pub struct NominationRepository;

crate::impl_base_repository!(
    NominationRepository,
    Nomination,
    crate::db::schema::nominations,
    Uuid
);

impl NominationRepository {
    /// Nominations d'un jour, dans l'ordre de création.
    pub async fn find_by_game_and_round(
        conn: &mut AsyncPgConnection,
        game_id: Uuid,
        round_number: i32,
    ) -> Result<Vec<Nomination>, ApiError> {
        dsl::nominations
            .filter(dsl::game_id.eq(game_id))
            .filter(dsl::round_number.eq(round_number))
            .order(dsl::created_at.asc())
            .load::<Nomination>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Toutes les nominations d'une partie, toutes manches confondues.
    pub async fn find_by_game(
        conn: &mut AsyncPgConnection,
        game_id: Uuid,
    ) -> Result<Vec<Nomination>, ApiError> {
        dsl::nominations
            .filter(dsl::game_id.eq(game_id))
            .order(dsl::created_at.asc())
            .load::<Nomination>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Insère une nomination.
    pub async fn create(
        conn: &mut AsyncPgConnection,
        new_item: NewNomination,
    ) -> Result<Nomination, ApiError> {
        diesel::insert_into(dsl::nominations)
            .values(&new_item)
            .returning(Nomination::as_returning())
            .get_result::<Nomination>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Met à jour une nomination.
    pub async fn update(
        conn: &mut AsyncPgConnection,
        id: Uuid,
        changeset: NominationChangeset,
    ) -> Result<Nomination, ApiError> {
        diesel::update(dsl::nominations.find(id))
            .set(&changeset)
            .returning(Nomination::as_returning())
            .get_result::<Nomination>(conn)
            .await
            .map_err(ApiError::from)
    }
}
