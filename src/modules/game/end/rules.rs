//! Conditions de victoire de Trouble Brewing. Fonctions pures, testées unitairement.

use crate::db::role::model::Alignment;

pub const DEMON_DEAD_REASON: &str = "Le Démon est mort.";
pub const TWO_LEFT_REASON: &str = "Il ne reste que deux joueurs en vie.";
pub const SAINT_REASON: &str = "Le Saint a été exécuté.";

/// Nombre minimal de vivants (avant la mort du Démon) pour que la Femme écarlate le remplace.
pub const SCARLET_WOMAN_MIN_ALIVE: usize = 5;

/// Un joueur, réduit à ce qui compte pour la victoire.
#[derive(Debug, Clone, Copy)]
pub struct Standing {
    pub alive: bool,
    /// Rôle réel de type Démon.
    pub is_demon: bool,
}

/// Vainqueur après des morts, s'il y en a un : le Démon mort fait gagner le bon camp ; deux
/// vivants seulement (Démon compris) font gagner le mauvais.
pub fn winner_after_deaths(players: &[Standing]) -> Option<(Alignment, &'static str)> {
    if !players.iter().any(|p| p.alive && p.is_demon) {
        return Some((Alignment::Good, DEMON_DEAD_REASON));
    }
    if players.iter().filter(|p| p.alive).count() <= 2 {
        return Some((Alignment::Evil, TWO_LEFT_REASON));
    }
    None
}

/// La Femme écarlate devient le Démon si au moins cinq joueurs vivaient avant sa mort.
pub fn scarlet_woman_takes_over(alive_before_death: usize) -> bool {
    alive_before_death >= SCARLET_WOMAN_MIN_ALIVE
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alive(is_demon: bool) -> Standing {
        Standing {
            alive: true,
            is_demon,
        }
    }

    fn dead(is_demon: bool) -> Standing {
        Standing {
            alive: false,
            is_demon,
        }
    }

    #[test]
    fn test_game_goes_on_with_a_living_demon_and_three_alive() {
        assert_eq!(
            winner_after_deaths(&[alive(true), alive(false), alive(false), dead(false)]),
            None
        );
    }

    #[test]
    fn test_dead_demon_means_good_wins() {
        assert_eq!(
            winner_after_deaths(&[dead(true), alive(false), alive(false)]),
            Some((Alignment::Good, DEMON_DEAD_REASON))
        );
    }

    #[test]
    fn test_two_alive_means_evil_wins() {
        assert_eq!(
            winner_after_deaths(&[alive(true), alive(false), dead(false)]),
            Some((Alignment::Evil, TWO_LEFT_REASON))
        );
    }

    #[test]
    fn test_dead_demon_wins_over_two_alive() {
        // Le Démon exécuté à trois vivants : le bon camp gagne
        assert_eq!(
            winner_after_deaths(&[dead(true), alive(false), alive(false)]).map(|w| w.0),
            Some(Alignment::Good)
        );
    }

    #[test]
    fn test_scarlet_woman_needs_five_alive() {
        assert!(scarlet_woman_takes_over(5));
        assert!(!scarlet_woman_takes_over(4));
    }
}
