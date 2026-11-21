use diesel::{ExpressionMethods, OptionalExtension, QueryDsl, SelectableHelper};
use diesel_async::{AsyncPgConnection, RunQueryDsl};
use uuid::Uuid;

use crate::common::error::ApiError;
use crate::db::game_card::model::{GameCard, GameCardChangeset, NewGameCard};
use crate::db::schema::game_cards::dsl;

pub struct GameCardRepository;

crate::impl_base_repository!(
    GameCardRepository,
    GameCard,
    crate::db::schema::game_cards,
    Uuid
);

impl GameCardRepository {
    /// Cartes d'une partie, triées par position.
    pub async fn find_by_game(
        conn: &mut AsyncPgConnection,
        game_id: Uuid,
    ) -> Result<Vec<GameCard>, ApiError> {
        dsl::game_cards
            .filter(dsl::game_id.eq(game_id))
            .order(dsl::position.asc())
            .load::<GameCard>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Insère toutes les cartes d'une composition en une seule requête.
    pub async fn create_many(
        conn: &mut AsyncPgConnection,
        new_items: Vec<NewGameCard>,
    ) -> Result<Vec<GameCard>, ApiError> {
        diesel::insert_into(dsl::game_cards)
            .values(&new_items)
            .returning(GameCard::as_returning())
            .get_results::<GameCard>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Supprime toutes les cartes d'une partie (changement de composition en LOBBY).
    pub async fn delete_by_game(
        conn: &mut AsyncPgConnection,
        game_id: Uuid,
    ) -> Result<usize, ApiError> {
        diesel::delete(dsl::game_cards.filter(dsl::game_id.eq(game_id)))
            .execute(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Met à jour une carte.
    pub async fn update(
        conn: &mut AsyncPgConnection,
        id: Uuid,
        changeset: GameCardChangeset,
    ) -> Result<GameCard, ApiError> {
        diesel::update(dsl::game_cards.find(id))
            .set(&changeset)
            .returning(GameCard::as_returning())
            .get_result::<GameCard>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Prend la carte à `position` pour `player_id`, seulement si elle est encore libre.
    /// Renvoie `None` si la carte n'existe pas ou a déjà été prise : l'`UPDATE ... WHERE picked_by IS NULL`
    /// garantit qu'une carte n'a qu'un seul preneur, même avec des requêtes simultanées.
    pub async fn pick(
        conn: &mut AsyncPgConnection,
        game_id: Uuid,
        position: i32,
        player_id: Uuid,
    ) -> Result<Option<GameCard>, ApiError> {
        diesel::update(
            dsl::game_cards
                .filter(dsl::game_id.eq(game_id))
                .filter(dsl::position.eq(position))
                .filter(dsl::picked_by.is_null()),
        )
        .set((
            dsl::picked_by.eq(player_id),
            dsl::picked_at.eq(diesel::dsl::now),
        ))
        .returning(GameCard::as_returning())
        .get_result::<GameCard>(conn)
        .await
        .optional()
        .map_err(ApiError::from)
    }
}
