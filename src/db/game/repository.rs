use diesel::{
    BoolExpressionMethods, ExpressionMethods, OptionalExtension, QueryDsl, SelectableHelper,
};
use diesel_async::{AsyncPgConnection, RunQueryDsl};
use uuid::Uuid;

use crate::common::error::ApiError;
use crate::db::game::model::{Game, GameChangeset, GameStatus, NewGame};
use crate::db::repository::prelude::*;
use crate::db::schema::game_players;
use crate::db::schema::games::dsl;

// ---------------------------------------------------------------------------
// Macros génériques
// ---------------------------------------------------------------------------

pub struct GameRepository;

crate::impl_base_repository!(GameRepository, Game, crate::db::schema::games, Uuid);
crate::impl_exists!(GameRepository, crate::db::schema::games, Uuid);
crate::impl_count!(GameRepository, crate::db::schema::games);
crate::impl_paginate!(GameRepository, Game, crate::db::schema::games, created_at);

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

    /// Code de salle déjà pris (les codes restent uniques, parties terminées comprises).
    pub async fn room_code_taken(
        conn: &mut AsyncPgConnection,
        room_code: &str,
    ) -> Result<bool, ApiError> {
        diesel::select(diesel::dsl::exists(
            dsl::games.filter(dsl::room_code.eq(room_code)),
        ))
        .get_result::<bool>(conn)
        .await
        .map_err(ApiError::from)
    }

    /// Le compte est-il conteur, ou joueur encore à table, d'une partie pas encore terminée ?
    pub async fn has_unfinished_for_member(
        conn: &mut AsyncPgConnection,
        user_id: Uuid,
    ) -> Result<bool, ApiError> {
        let seated = game_players::table
            .filter(game_players::user_id.eq(user_id))
            .filter(game_players::left_at.is_null())
            .select(game_players::game_id);
        diesel::select(diesel::dsl::exists(
            dsl::games
                .filter(dsl::status.ne(GameStatus::Ended))
                .filter(dsl::storyteller_id.eq(user_id).or(dsl::id.eq_any(seated))),
        ))
        .get_result::<bool>(conn)
        .await
        .map_err(ApiError::from)
    }

    /// Parties dont le compte est membre (conteur ou joueur), les plus récentes d'abord.
    pub async fn find_paginated_by_member(
        conn: &mut AsyncPgConnection,
        user_id: Uuid,
        params: PaginationParams,
    ) -> Result<PaginatedResponse<Game>, ApiError> {
        Self::find_paginated_by(conn, params, || {
            let joined_games = game_players::table
                .filter(game_players::user_id.eq(user_id))
                .filter(game_players::left_at.is_null())
                .select(game_players::game_id);
            Box::new(
                dsl::storyteller_id
                    .eq(user_id)
                    .or(dsl::id.eq_any(joined_games)),
            )
        })
        .await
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
