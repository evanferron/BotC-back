use diesel::{ExpressionMethods, QueryDsl, SelectableHelper};
use diesel_async::{AsyncPgConnection, RunQueryDsl};
use uuid::Uuid;

use crate::common::error::ApiError;
use crate::db::schema::votes::dsl;
use crate::db::vote::model::{NewVote, Vote};

pub struct VoteRepository;

crate::impl_base_repository!(VoteRepository, Vote, crate::db::schema::votes, Uuid);

impl VoteRepository {
    /// Votes d'une nomination.
    pub async fn find_by_nomination(
        conn: &mut AsyncPgConnection,
        nomination_id: Uuid,
    ) -> Result<Vec<Vote>, ApiError> {
        dsl::votes
            .filter(dsl::nomination_id.eq(nomination_id))
            .load::<Vote>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Enregistre un vote. Un second vote du même joueur viole la contrainte unique (conflit).
    pub async fn create(conn: &mut AsyncPgConnection, new_item: NewVote) -> Result<Vote, ApiError> {
        diesel::insert_into(dsl::votes)
            .values(&new_item)
            .returning(Vote::as_returning())
            .get_result::<Vote>(conn)
            .await
            .map_err(ApiError::from)
    }
}
