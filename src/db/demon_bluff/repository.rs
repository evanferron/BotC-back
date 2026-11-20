use uuid::Uuid;

use crate::db::demon_bluff::model::DemonBluff;

pub struct DemonBluffRepository;

crate::impl_base_repository!(
    DemonBluffRepository,
    DemonBluff,
    crate::db::schema::demon_bluffs,
    Uuid
);

impl DemonBluffRepository {
    /// Rôles bluff d'une partie.
    pub async fn find_by_game(
        conn: &mut diesel_async::AsyncPgConnection,
        game_id: Uuid,
    ) -> Result<Vec<DemonBluff>, crate::common::error::ApiError> {
        use crate::db::schema::demon_bluffs::dsl;
        use diesel::{ExpressionMethods, QueryDsl};
        use diesel_async::RunQueryDsl;

        dsl::demon_bluffs
            .filter(dsl::game_id.eq(game_id))
            .order(dsl::role_id.asc())
            .load::<DemonBluff>(conn)
            .await
            .map_err(crate::common::error::ApiError::from)
    }

    /// Enregistre les rôles bluff tirés à la première nuit.
    pub async fn create_many(
        conn: &mut diesel_async::AsyncPgConnection,
        new_items: Vec<crate::db::demon_bluff::model::NewDemonBluff>,
    ) -> Result<usize, crate::common::error::ApiError> {
        use crate::db::schema::demon_bluffs::dsl;
        use diesel_async::RunQueryDsl;

        diesel::insert_into(dsl::demon_bluffs)
            .values(&new_items)
            .on_conflict_do_nothing()
            .execute(conn)
            .await
            .map_err(crate::common::error::ApiError::from)
    }
}
