//! Jetons du conteur (design/Jetons, statuts) : rappels posés sur un joueur dans le grimoire.
//! Ils ne sont visibles que du conteur. L'empoisonnement et l'ivresse neutralisent les capacités
//! appliquées automatiquement (Vierge, Maire) ; le poison et la protection tombent à la nuit
//! suivante, quand l'Empoisonneur et le Moine choisissent à nouveau.

use std::collections::HashMap;

use diesel_async::AsyncPgConnection;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::common::error::ApiError;
use crate::db::player_token::model::NewPlayerToken;
use crate::db::player_token::repository::PlayerTokenRepository;

/// Statut posé par le conteur sur un joueur.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, ToSchema,
)]
pub enum TokenKind {
    /// Capacité faussée jusqu'à la nuit suivante (l'Empoisonneur).
    Poisoned,
    /// Capacité faussée jusqu'à nouvel ordre.
    Drunk,
    /// Ne peut pas mourir cette nuit (le Moine).
    Protected,
    /// Fausse piste de la Diseuse de bonne aventure : vue comme le Démon, toute la partie.
    RedHerring,
    /// Rappel libre du conteur.
    Marked,
}

impl TokenKind {
    pub const ALL: [TokenKind; 5] = [
        TokenKind::Poisoned,
        TokenKind::Drunk,
        TokenKind::Protected,
        TokenKind::RedHerring,
        TokenKind::Marked,
    ];

    /// Nom en base (`player_tokens.token_name`).
    pub fn as_db_str(self) -> &'static str {
        match self {
            TokenKind::Poisoned => "poisoned",
            TokenKind::Drunk => "drunk",
            TokenKind::Protected => "protected",
            TokenKind::RedHerring => "red_herring",
            TokenKind::Marked => "marked",
        }
    }

    /// Libellé affiché (journal du conteur, grimoire vu par l'Espion).
    pub fn label(self) -> &'static str {
        match self {
            TokenKind::Poisoned => "Empoisonné",
            TokenKind::Drunk => "Ivre",
            TokenKind::Protected => "Protégé",
            TokenKind::RedHerring => "Fausse piste",
            TokenKind::Marked => "Marqué",
        }
    }

    pub fn from_db_str(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_db_str() == name)
    }

    /// Le joueur ne dispose pas vraiment de sa capacité.
    pub fn impairs_ability(self) -> bool {
        matches!(self, TokenKind::Poisoned | TokenKind::Drunk)
    }

    /// Tombe d'elle-même à la tombée de la nuit suivante.
    pub fn expires_at_dusk(self) -> bool {
        matches!(self, TokenKind::Poisoned | TokenKind::Protected)
    }
}

/// Jetons actifs de chaque joueur de la partie, triés.
pub(crate) async fn tokens_by_player(
    conn: &mut AsyncPgConnection,
    game_id: Uuid,
) -> Result<HashMap<Uuid, Vec<TokenKind>>, ApiError> {
    let mut by_player: HashMap<Uuid, Vec<TokenKind>> = HashMap::new();
    for token in PlayerTokenRepository::find_active_by_game(conn, game_id).await? {
        if let Some(kind) = TokenKind::from_db_str(&token.token_name) {
            by_player
                .entry(token.target_player_id)
                .or_default()
                .push(kind);
        }
    }
    // Un joueur ne porte qu'une fois chaque statut actif (index unique en base)
    for kinds in by_player.values_mut() {
        kinds.sort();
    }
    Ok(by_player)
}

/// Jetons actifs d'un joueur, triés.
pub(crate) async fn tokens_of(
    conn: &mut AsyncPgConnection,
    player_id: Uuid,
) -> Result<Vec<TokenKind>, ApiError> {
    let mut kinds: Vec<TokenKind> = PlayerTokenRepository::find_active_by_player(conn, player_id)
        .await?
        .iter()
        .filter_map(|t| TokenKind::from_db_str(&t.token_name))
        .collect();
    kinds.sort();
    Ok(kinds)
}

/// Vrai si le joueur est empoisonné ou ivre : ses capacités automatiques ne s'appliquent pas.
pub(crate) async fn is_impaired(
    conn: &mut AsyncPgConnection,
    player_id: Uuid,
) -> Result<bool, ApiError> {
    Ok(tokens_of(conn, player_id)
        .await?
        .into_iter()
        .any(TokenKind::impairs_ability))
}

/// Remplace les jetons d'un joueur : retire ceux qui manquent, pose les nouveaux.
pub(crate) async fn set_tokens(
    conn: &mut AsyncPgConnection,
    game_id: Uuid,
    player_id: Uuid,
    wanted: &[TokenKind],
) -> Result<(), ApiError> {
    let current = tokens_of(conn, player_id).await?;
    let removed: Vec<&str> = current
        .iter()
        .filter(|k| !wanted.contains(k))
        .map(|k| k.as_db_str())
        .collect();
    if !removed.is_empty() {
        PlayerTokenRepository::deactivate_for_player(conn, player_id, &removed).await?;
    }
    let mut added: Vec<TokenKind> = wanted
        .iter()
        .copied()
        .filter(|k| !current.contains(k))
        .collect();
    added.sort();
    added.dedup();
    if !added.is_empty() {
        let new_tokens = added
            .into_iter()
            .map(|kind| NewPlayerToken {
                game_id,
                target_player_id: player_id,
                token_name: kind.as_db_str().to_string(),
            })
            .collect();
        PlayerTokenRepository::create_many(conn, new_tokens).await?;
    }
    Ok(())
}

/// Pose un statut qui n'appartient qu'à un joueur à la fois (le poison de l'Empoisonneur, la
/// protection du Moine) : le retire à tous, puis le pose sur `target` s'il y en a un.
pub(crate) async fn place_exclusive(
    conn: &mut AsyncPgConnection,
    game_id: Uuid,
    kind: TokenKind,
    target: Option<Uuid>,
) -> Result<(), ApiError> {
    PlayerTokenRepository::deactivate_for_game(conn, game_id, &[kind.as_db_str()]).await?;
    if let Some(player_id) = target {
        PlayerTokenRepository::create_many(
            conn,
            vec![NewPlayerToken {
                game_id,
                target_player_id: player_id,
                token_name: kind.as_db_str().to_string(),
            }],
        )
        .await?;
    }
    Ok(())
}

/// À la tombée de la nuit : retire le poison et la protection de la veille. Renvoie le nombre de
/// jetons retirés.
pub(crate) async fn expire_at_dusk(
    conn: &mut AsyncPgConnection,
    game_id: Uuid,
) -> Result<usize, ApiError> {
    let names: Vec<&str> = TokenKind::ALL
        .into_iter()
        .filter(|k| k.expires_at_dusk())
        .map(TokenKind::as_db_str)
        .collect();
    Ok(
        PlayerTokenRepository::deactivate_for_game(conn, game_id, &names)
            .await?
            .len(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_db_names_round_trip() {
        for kind in TokenKind::ALL {
            assert_eq!(TokenKind::from_db_str(kind.as_db_str()), Some(kind));
        }
        assert_eq!(TokenKind::from_db_str("unknown"), None);
    }

    #[test]
    fn test_only_poison_and_drunkenness_impair() {
        let impairing: Vec<TokenKind> = TokenKind::ALL
            .into_iter()
            .filter(|k| k.impairs_ability())
            .collect();
        assert_eq!(impairing, [TokenKind::Poisoned, TokenKind::Drunk]);
    }

    #[test]
    fn test_only_poison_and_protection_expire_at_dusk() {
        let expiring: Vec<TokenKind> = TokenKind::ALL
            .into_iter()
            .filter(|k| k.expires_at_dusk())
            .collect();
        assert_eq!(expiring, [TokenKind::Poisoned, TokenKind::Protected]);
    }
}
