use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

use crate::db::role::model::Alignment;
use crate::modules::game::dto::RoleSummary;
use crate::modules::game::tokens::TokenKind;

/// Longueur maximale de la note privée du conteur.
pub const NOTE_MAX_LENGTH: usize = 500;

/// Distingue un champ absent (`None` : ne pas toucher) d'un `null` explicite (`Some(None)` : effacer).
fn present<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

/// Joueur tel que le conteur le voit : tout, y compris ce qui est caché aux autres.
#[derive(Debug, Serialize, ToSchema)]
pub struct GrimoirePlayerResponse {
    pub id: Uuid,
    pub user_id: Uuid,
    pub pseudo: String,
    pub seat_position: Option<i32>,
    pub is_alive: bool,
    pub has_ghost_vote: bool,
    /// Rôle réel.
    pub role: Option<RoleSummary>,
    /// Rôle que le joueur croit avoir, s'il diffère du rôle réel (l'Ivrogne).
    pub shown_role: Option<RoleSummary>,
    /// Rôle sous lequel les capacités le perçoivent (l'Espion, le Reclus), s'il diffère du rôle réel.
    pub registered_role: Option<RoleSummary>,
    pub alignment: Option<Alignment>,
    pub note: Option<String>,
    /// Statuts posés par le conteur (empoisonné, protégé…).
    pub tokens: Vec<TokenKind>,
    /// Parti en cours de partie : le conteur agit pour lui.
    pub has_left: bool,
    pub joined_at: DateTime<Utc>,
}

/// Correction de l'état d'un joueur. Un champ absent n'est pas modifié ; `null` efface les champs
/// facultatifs (rôle affiché, rôle de façade, note).
#[derive(Debug, Default, Deserialize, ToSchema, Validate)]
#[serde(deny_unknown_fields)]
pub struct UpdatePlayerStateRequest {
    pub is_alive: Option<bool>,
    pub has_ghost_vote: Option<bool>,
    /// Rôle réel.
    pub role_id: Option<String>,
    /// Rôle que le joueur croit avoir (`null` : identique au rôle réel).
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<String>)]
    pub shown_role_id: Option<Option<String>>,
    /// Rôle de façade (`null` : son rôle réel).
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<String>)]
    pub registered_role_id: Option<Option<String>>,
    /// Équipe, indépendante du rôle.
    pub alignment: Option<Alignment>,
    /// Note privée (`null` : effacée).
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<String>)]
    pub note: Option<Option<String>>,
    /// Statuts : la liste complète remplace les statuts actuels (`[]` les retire tous).
    pub tokens: Option<Vec<TokenKind>>,
}

/// Nouvel ordre de la table : tous les joueurs de la partie, chacun une fois, dans le sens des
/// aiguilles d'une montre. Le premier prend la place 1.
#[derive(Debug, Deserialize, ToSchema, Validate)]
#[serde(deny_unknown_fields)]
pub struct ReorderSeatsRequest {
    #[validate(length(min = 1, max = 30))]
    pub player_ids: Vec<Uuid>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_absent_null_and_value_are_distinct() {
        let absent: UpdatePlayerStateRequest = serde_json::from_str("{}").unwrap();
        assert_eq!(absent.shown_role_id, None);

        let null: UpdatePlayerStateRequest =
            serde_json::from_str(r#"{"shown_role_id": null}"#).unwrap();
        assert_eq!(null.shown_role_id, Some(None));

        let value: UpdatePlayerStateRequest =
            serde_json::from_str(r#"{"shown_role_id": "monk"}"#).unwrap();
        assert_eq!(value.shown_role_id, Some(Some("monk".to_string())));
    }
}
