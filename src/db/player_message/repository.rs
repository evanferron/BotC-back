use diesel::{ExpressionMethods, QueryDsl, SelectableHelper};
use diesel_async::{AsyncPgConnection, RunQueryDsl};
use uuid::Uuid;

use crate::common::error::ApiError;
use crate::db::player_message::model::{NewPlayerMessage, PlayerMessage};
use crate::db::schema::player_messages::dsl;

pub struct PlayerMessageRepository;

crate::impl_base_repository!(
    PlayerMessageRepository,
    PlayerMessage,
    crate::db::schema::player_messages,
    Uuid
);

impl PlayerMessageRepository {
    /// Tous les messages d'une partie (journal du conteur).
    pub async fn find_by_game(
        conn: &mut AsyncPgConnection,
        game_id: Uuid,
    ) -> Result<Vec<PlayerMessage>, ApiError> {
        dsl::player_messages
            .filter(dsl::game_id.eq(game_id))
            .load::<PlayerMessage>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Messages reçus par un joueur, du plus ancien au plus récent.
    pub async fn find_by_recipient(
        conn: &mut AsyncPgConnection,
        recipient_id: Uuid,
    ) -> Result<Vec<PlayerMessage>, ApiError> {
        dsl::player_messages
            .filter(dsl::recipient_id.eq(recipient_id))
            .order(dsl::created_at.asc())
            .load::<PlayerMessage>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Insère un message.
    pub async fn create(
        conn: &mut AsyncPgConnection,
        new_item: NewPlayerMessage,
    ) -> Result<PlayerMessage, ApiError> {
        diesel::insert_into(dsl::player_messages)
            .values(&new_item)
            .returning(PlayerMessage::as_returning())
            .get_result::<PlayerMessage>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Marque un message comme lu.
    pub async fn mark_read(
        conn: &mut AsyncPgConnection,
        id: Uuid,
    ) -> Result<PlayerMessage, ApiError> {
        diesel::update(dsl::player_messages.find(id))
            .set(dsl::read_at.eq(diesel::dsl::now))
            .returning(PlayerMessage::as_returning())
            .get_result::<PlayerMessage>(conn)
            .await
            .map_err(ApiError::from)
    }
}
