use uuid::Uuid;

use crate::db::player_token::model::PlayerToken;

pub struct PlayerTokenRepository;

crate::impl_base_repository!(
    PlayerTokenRepository,
    PlayerToken,
    crate::db::schema::player_tokens,
    Uuid
);
