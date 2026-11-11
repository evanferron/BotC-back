use diesel::{
    BoolExpressionMethods, ExpressionMethods, OptionalExtension, QueryDsl, SelectableHelper,
};
use diesel_async::{AsyncPgConnection, RunQueryDsl};
use uuid::Uuid;

use crate::core::errors::ApiError;
use crate::db::game::model::{Game, GameChangeset, NewGame};
use crate::db::schema::game_players;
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

    /// Parties dont le compte est membre : conteur ou joueur.
    pub async fn find_paginated_by_user(
        conn: &mut AsyncPgConnection,
        user_id: Uuid,
        params: crate::core::repository::PaginationParams,
    ) -> Result<Vec<Game>, ApiError> {
        let joined_games = game_players::table
            .filter(game_players::user_id.eq(user_id))
            .select(game_players::game_id);

        dsl::games
            .filter(
                dsl::storyteller_id
                    .eq(user_id)
                    .or(dsl::id.eq_any(joined_games)),
            )
            .order(dsl::created_at.desc())
            .limit(params.per_page)
            .offset(params.offset())
            .load::<Game>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Partie par son code, verrouillée (`SELECT ... FOR UPDATE`) jusqu'à la fin de la transaction :
    /// les actions concurrentes sur une même partie (rejoindre, quitter…) sont ainsi sérialisées.
    pub async fn find_by_room_code_for_update(
        conn: &mut AsyncPgConnection,
        room_code: &str,
    ) -> Result<Option<Game>, ApiError> {
        dsl::games
            .filter(dsl::room_code.eq(room_code))
            .for_update()
            .first::<Game>(conn)
            .await
            .optional()
            .map_err(ApiError::from)
    }

    /// Partie par son id, verrouillée jusqu'à la fin de la transaction (voir ci-dessus).
    pub async fn find_by_id_for_update(
        conn: &mut AsyncPgConnection,
        id: Uuid,
    ) -> Result<Option<Game>, ApiError> {
        dsl::games
            .find(id)
            .for_update()
            .first::<Game>(conn)
            .await
            .optional()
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
