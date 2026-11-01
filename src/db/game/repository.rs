use diesel::{ExpressionMethods, QueryDsl, SelectableHelper};
use diesel_async::{AsyncPgConnection, RunQueryDsl};
use uuid::Uuid;

use crate::core::errors::ApiError;
use crate::db::game::model::{Game, GameChangeset, NewGame};
use crate::db::schema::games::dsl;

// ---------------------------------------------------------------------------
// Macros génériques
// ---------------------------------------------------------------------------

pub struct GameRepository;

crate::impl_base_repository!(GameRepository, Game, crate::db::schema::games, Uuid);
crate::impl_exists!(GameRepository, crate::db::schema::games, Uuid);
crate::impl_count!(GameRepository, crate::db::schema::games);
crate::impl_find_paginated!(GameRepository, Game, crate::db::schema::games, created_at);

// ---------------------------------------------------------------------------
// Méthodes spécifiques à Game
// ---------------------------------------------------------------------------

impl GameRepository {
    pub async fn find_by_user_id(
        conn: &mut AsyncPgConnection,
        user_id: Uuid,
    ) -> Result<Vec<Game>, ApiError> {
        dsl::games
            .filter(dsl::storyteller_id.eq(user_id))
            .order(dsl::created_at.desc())
            .load::<Game>(conn)
            .await
            .map_err(ApiError::from)
    }

    pub async fn find_paginated_by_user(
        conn: &mut AsyncPgConnection,
        user_id: Uuid,
        params: crate::core::repository::PaginationParams,
    ) -> Result<Vec<Game>, ApiError> {
        dsl::games
            .filter(dsl::storyteller_id.eq(user_id))
            .order(dsl::created_at.desc())
            .limit(params.per_page)
            .offset(params.offset())
            .load::<Game>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Insère un nouvel enregistrement.
    /// La construction de NewGame est à la charge du service.
    pub async fn create(conn: &mut AsyncPgConnection, new_item: NewGame) -> Result<Game, ApiError> {
        diesel::insert_into(dsl::games)
            .values(&new_item)
            .returning(Game::as_returning())
            .get_result::<Game>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Met à jour un enregistrement existant.
    /// La construction de GameChangeset est à la charge du service.
    pub async fn update(
        conn: &mut AsyncPgConnection,
        id: Uuid,
        changeset: GameChangeset,
    ) -> Result<Game, ApiError> {
        diesel::update(dsl::games.find(id))
            .set(&changeset)
            .returning(Game::as_returning())
            .get_result::<Game>(conn)
            .await
            .map_err(ApiError::from)
    }
}
