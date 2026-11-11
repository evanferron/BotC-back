use serde::Deserialize;
use uuid::Uuid;
use validator::Validate;

// ---------------------------------------------------------------------------
// Path params
// ---------------------------------------------------------------------------

#[derive(Deserialize, Validate)]
pub struct GameIdParams {
    pub id: Uuid,
}

#[derive(Deserialize, Validate)]
pub struct GamePlayerParams {
    pub id: Uuid,
    pub player_id: Uuid,
}

// ---------------------------------------------------------------------------
// Query params
// ---------------------------------------------------------------------------

#[derive(Deserialize, Validate)]
pub struct GameQuery {
    #[validate(range(min = 1))]
    pub page: Option<i64>,
    #[validate(range(min = 1, max = 100))]
    pub per_page: Option<i64>,
}

#[derive(Deserialize, Validate)]
pub struct GameCardParams {
    pub id: Uuid,
    #[validate(range(min = 1, max = 15))]
    pub position: i32,
}
