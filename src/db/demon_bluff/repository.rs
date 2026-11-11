use uuid::Uuid;

use crate::db::demon_bluff::model::DemonBluff;

pub struct DemonBluffRepository;

crate::impl_base_repository!(
    DemonBluffRepository,
    DemonBluff,
    crate::db::schema::demon_bluffs,
    Uuid
);
