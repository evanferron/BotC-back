use uuid::Uuid;

use crate::db::night_action::model::NightAction;

pub struct NightActionRepository;

crate::impl_base_repository!(
    NightActionRepository,
    NightAction,
    crate::db::schema::night_actions,
    Uuid
);
