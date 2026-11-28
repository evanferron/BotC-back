//! Validation d'une composition choisie par le conteur. Fonctions pures, testées unitairement.
//!
//! Seules les contraintes sans lesquelles la partie ne peut pas se jouer sont imposées : autant de
//! cartes que de joueurs, des rôles du script, chacun une fois, au moins un Démon. S'écarter de la
//! répartition conseillée (plus de Sbires, pas d'Étranger…) reste le choix du conteur.

use std::collections::HashSet;

use rand::Rng;
use rand::seq::IndexedRandom;

use crate::db::role::model::{CharacterType, Role};

use super::draw::DrawnCard;
use crate::modules::game::roles::DRUNK;

/// Carte choisie par le conteur : le rôle réel et, éventuellement, le rôle que le joueur croira avoir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChosenCard {
    pub role_id: String,
    pub shown_role_id: Option<String>,
}

/// Vérifie la composition et la complète : l'Ivrogne sans rôle affiché en reçoit un, tiré parmi les
/// Villageois absents de la partie.
pub fn validate_composition<R: Rng + ?Sized>(
    roles: &[Role],
    player_count: usize,
    cards: &[ChosenCard],
    rng: &mut R,
) -> Result<Vec<DrawnCard>, String> {
    if cards.len() != player_count {
        return Err(format!(
            "The composition has {} cards for {player_count} players",
            cards.len()
        ));
    }
    let find = |id: &str| roles.iter().find(|r| r.id == id);
    let mut in_play = HashSet::new();
    for card in cards {
        if find(&card.role_id).is_none() {
            return Err(format!("Role '{}' is not in this script", card.role_id));
        }
        if !in_play.insert(card.role_id.as_str()) {
            return Err(format!("Role '{}' appears twice", card.role_id));
        }
    }
    let has_demon = cards
        .iter()
        .any(|c| find(&c.role_id).is_some_and(|r| r.character_type == CharacterType::Demon));
    if !has_demon {
        return Err("The composition needs a demon".to_string());
    }

    // Villageois qu'un joueur peut croire être : du script et absents de la partie
    let is_free_townsfolk = |id: &str| {
        find(id).is_some_and(|r| r.character_type == CharacterType::Townsfolk)
            && !in_play.contains(id)
    };
    let free_townsfolk: Vec<&Role> = roles.iter().filter(|r| is_free_townsfolk(&r.id)).collect();

    cards
        .iter()
        .map(|card| {
            let shown_role_id = match &card.shown_role_id {
                Some(shown) if !is_free_townsfolk(shown) => {
                    return Err(format!(
                        "Role '{shown}' must be a townsfolk of the script that is not in play"
                    ));
                }
                Some(shown) => Some(shown.clone()),
                None if card.role_id == DRUNK => Some(
                    free_townsfolk
                        .choose(rng)
                        .ok_or("No townsfolk left to show to the drunk")?
                        .id
                        .clone(),
                ),
                None => None,
            };
            Ok(DrawnCard {
                role_id: card.role_id.clone(),
                shown_role_id,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::game::composition::draw::tests::trouble_brewing;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    fn card(role_id: &str) -> ChosenCard {
        ChosenCard {
            role_id: role_id.to_string(),
            shown_role_id: None,
        }
    }

    fn cards(ids: &[&str]) -> Vec<ChosenCard> {
        ids.iter().map(|id| card(id)).collect()
    }

    fn check(chosen: &[ChosenCard], player_count: usize) -> Result<Vec<DrawnCard>, String> {
        validate_composition(
            &trouble_brewing(),
            player_count,
            chosen,
            &mut StdRng::seed_from_u64(3),
        )
    }

    const FIVE: [&str; 5] = ["imp", "poisoner", "chef", "empath", "monk"];

    #[test]
    fn test_valid_composition_is_kept_as_is() {
        let drawn = check(&cards(&FIVE), 5).unwrap();
        let ids: Vec<&str> = drawn.iter().map(|c| c.role_id.as_str()).collect();
        assert_eq!(ids, FIVE);
        assert!(drawn.iter().all(|c| c.shown_role_id.is_none()));
    }

    #[test]
    fn test_unusual_breakdown_is_allowed() {
        // Trois Sbires à cinq joueurs : inhabituel, mais c'est le choix du conteur
        let chosen = cards(&["imp", "poisoner", "spy", "baron", "chef"]);
        assert!(check(&chosen, 5).is_ok());
    }

    #[test]
    fn test_card_count_must_match_players() {
        assert!(check(&cards(&FIVE), 6).is_err());
    }

    #[test]
    fn test_role_outside_script_is_refused() {
        let chosen = cards(&["imp", "poisoner", "chef", "empath", "vortox"]);
        assert!(check(&chosen, 5).is_err());
    }

    #[test]
    fn test_duplicate_role_is_refused() {
        let chosen = cards(&["imp", "poisoner", "chef", "chef", "monk"]);
        assert!(check(&chosen, 5).is_err());
    }

    #[test]
    fn test_a_demon_is_required() {
        let chosen = cards(&["poisoner", "spy", "chef", "empath", "monk"]);
        assert!(check(&chosen, 5).is_err());
    }

    #[test]
    fn test_drunk_without_shown_role_gets_a_free_townsfolk() {
        let chosen = cards(&["imp", "poisoner", "drunk", "empath", "monk"]);
        let drawn = check(&chosen, 5).unwrap();
        let shown = drawn[2].shown_role_id.as_deref().expect("rôle affiché");
        assert!(!["empath", "monk"].contains(&shown));
        assert!(
            trouble_brewing()
                .iter()
                .any(|r| r.id == shown && r.character_type == CharacterType::Townsfolk)
        );
    }

    #[test]
    fn test_chosen_shown_role_is_kept() {
        let mut chosen = cards(&["imp", "poisoner", "drunk", "empath", "monk"]);
        chosen[2].shown_role_id = Some("chef".to_string());
        assert_eq!(
            check(&chosen, 5).unwrap()[2].shown_role_id.as_deref(),
            Some("chef")
        );
    }

    #[test]
    fn test_shown_role_must_be_a_townsfolk_out_of_play() {
        let mut chosen = cards(&["imp", "poisoner", "drunk", "empath", "monk"]);
        chosen[2].shown_role_id = Some("empath".to_string());
        assert!(check(&chosen, 5).is_err(), "Villageois déjà en jeu");
        chosen[2].shown_role_id = Some("saint".to_string());
        assert!(check(&chosen, 5).is_err(), "Étranger");
    }
}
