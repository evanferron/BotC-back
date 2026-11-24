use diesel::{ExpressionMethods, OptionalExtension, QueryDsl, SelectableHelper};
use diesel_async::{AsyncPgConnection, RunQueryDsl};
use uuid::Uuid;

use crate::common::error::ApiError;
use crate::db::game_player::model::{GamePlayer, GamePlayerChangeset, NewGamePlayer};
use crate::db::schema::{game_players::dsl, users};

pub struct GamePlayerRepository;

crate::impl_base_repository!(
    GamePlayerRepository,
    GamePlayer,
    crate::db::schema::game_players,
    Uuid
);

// ---------------------------------------------------------------------------
// Méthodes spécifiques à GamePlayer
// ---------------------------------------------------------------------------

impl GamePlayerRepository {
    /// Joueur d'un compte dans une partie, s'il l'a rejointe et ne l'a pas quittée.
    pub async fn find_by_game_and_user(
        conn: &mut AsyncPgConnection,
        game_id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<GamePlayer>, ApiError> {
        dsl::game_players
            .filter(dsl::game_id.eq(game_id))
            .filter(dsl::user_id.eq(user_id))
            // Un joueur parti n'est plus membre de la partie
            .filter(dsl::left_at.is_null())
            .first::<GamePlayer>(conn)
            .await
            .optional()
            .map_err(ApiError::from)
    }

    /// Nombre de joueurs ayant rejoint une partie (hors conteur).
    pub async fn count_by_game(
        conn: &mut AsyncPgConnection,
        game_id: Uuid,
    ) -> Result<i64, ApiError> {
        dsl::game_players
            .filter(dsl::game_id.eq(game_id))
            .count()
            .get_result::<i64>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Joueurs d'une partie avec le pseudo de leur compte, dans l'ordre de la table
    /// (puis d'arrivée pour ceux qui n'ont pas encore de place).
    pub async fn find_by_game_with_pseudo(
        conn: &mut AsyncPgConnection,
        game_id: Uuid,
    ) -> Result<Vec<(GamePlayer, String)>, ApiError> {
        dsl::game_players
            .inner_join(users::table)
            .filter(dsl::game_id.eq(game_id))
            .order((
                dsl::seat_position.asc(), // Postgres : NULL en dernier en ASC
                dsl::joined_at.asc(),
                dsl::id.asc(),
            ))
            .select((GamePlayer::as_select(), users::pseudo))
            .load::<(GamePlayer, String)>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Insère un joueur. La construction de NewGamePlayer est à la charge du service.
    pub async fn create(
        conn: &mut AsyncPgConnection,
        new_item: NewGamePlayer,
    ) -> Result<GamePlayer, ApiError> {
        diesel::insert_into(dsl::game_players)
            .values(&new_item)
            .returning(GamePlayer::as_returning())
            .get_result::<GamePlayer>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Joueurs d'une partie, dans l'ordre de la table (puis d'arrivée pour ceux sans place).
    pub async fn find_by_game(
        conn: &mut AsyncPgConnection,
        game_id: Uuid,
    ) -> Result<Vec<GamePlayer>, ApiError> {
        dsl::game_players
            .filter(dsl::game_id.eq(game_id))
            .order((
                dsl::seat_position.asc(), // Postgres : NULL en dernier en ASC
                dsl::joined_at.asc(),
                dsl::id.asc(),
            ))
            .load::<GamePlayer>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Joueur dont c'est le tour de choisir une carte : le plus petit `pick_order` sans rôle.
    pub async fn find_current_picker(
        conn: &mut AsyncPgConnection,
        game_id: Uuid,
    ) -> Result<Option<GamePlayer>, ApiError> {
        dsl::game_players
            .filter(dsl::game_id.eq(game_id))
            .filter(dsl::role_id.is_null())
            .filter(dsl::pick_order.is_not_null())
            .order(dsl::pick_order.asc())
            .first::<GamePlayer>(conn)
            .await
            .optional()
            .map_err(ApiError::from)
    }

    /// Met à jour un joueur.
    pub async fn update(
        conn: &mut AsyncPgConnection,
        id: Uuid,
        changeset: GamePlayerChangeset,
    ) -> Result<GamePlayer, ApiError> {
        diesel::update(dsl::game_players.find(id))
            .set(&changeset)
            .returning(GamePlayer::as_returning())
            .get_result::<GamePlayer>(conn)
            .await
            .map_err(ApiError::from)
    }
}
