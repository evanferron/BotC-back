use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

/// Joueur qui devient le conteur.
#[derive(Debug, Deserialize, ToSchema, Validate)]
pub struct TransferStorytellerRequest {
    pub player_id: Uuid,
}
