use diesel::upsert::excluded;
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

    /// Enregistre le vote d'un joueur, ou le remplace s'il a déjà voté (vote modifiable tant qu'il est ouvert).
    pub async fn upsert(conn: &mut AsyncPgConnection, new_item: NewVote) -> Result<Vote, ApiError> {
        diesel::insert_into(dsl::votes)
            .values(&new_item)
            .on_conflict((dsl::nomination_id, dsl::voter_id))
            .do_update()
            .set(dsl::is_yes.eq(excluded(dsl::is_yes)))
            .returning(Vote::as_returning())
            .get_result::<Vote>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Marque le vote comme ayant consommé le vote fantôme (à la clôture du vote).
    pub async fn mark_ghost_vote_used(
        conn: &mut AsyncPgConnection,
        id: Uuid,
    ) -> Result<Vote, ApiError> {
        diesel::update(dsl::votes.find(id))
            .set(dsl::used_ghost_vote.eq(true))
            .returning(Vote::as_returning())
            .get_result::<Vote>(conn)
            .await
            .map_err(ApiError::from)
    }
}
