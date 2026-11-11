use uuid::Uuid;

use crate::db::game_player::model::GamePlayer;

pub struct GamePlayerRepository;

crate::impl_base_repository!(
    GamePlayerRepository,
    GamePlayer,
    crate::db::schema::game_players,
    Uuid
);
