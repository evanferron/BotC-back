//! Règles du jour, en fonctions pures : seuil d'exécution, échafaud, Vierge et Maire.
//!
//! Exception assumée à « le code ne calcule aucun effet de rôle » : la Vierge et le Maire sont
//! appliqués automatiquement (décision produit du 21/11/2026). Le conteur garde la main : il peut
//! neutraliser ces capacités (rôle empoisonné, par exemple) et corriger l'état ensuite.

use uuid::Uuid;

use crate::db::role::model::CharacterType;

/// Identifiant du rôle Vierge dans le catalogue (`data/scripts/`).
pub const VIRGIN_ROLE_ID: &str = "virgin";
/// Identifiant du rôle Maire dans le catalogue (`data/scripts/`).
pub const MAYOR_ROLE_ID: &str = "mayor";

/// Voix « pour » nécessaires pour monter sur l'échafaud : la moitié des vivants, arrondie au-dessus.
pub fn vote_threshold(alive_count: usize) -> i32 {
    alive_count.div_ceil(2) as i32
}

/// Joueur sur l'échafaud après les votes clos du jour : le plus voté, s'il atteint le seuil.
/// Une égalité au plus haut score ne met personne sur l'échafaud.
pub fn on_the_block(results: &[(Uuid, i32)], threshold: i32) -> Option<Uuid> {
    let best = results
        .iter()
        .map(|(_, yes)| *yes)
        .filter(|yes| *yes >= threshold)
        .max()?;
    let mut leaders = results.iter().filter(|(_, yes)| *yes == best);
    let (leader, _) = leaders.next()?;
    match leaders.next() {
        Some(_) => None,
        None => Some(*leader),
    }
}

/// Ce qu'il faut savoir pour appliquer la Vierge à une nomination.
pub struct VirginCheck<'a> {
    /// Rôle réel du joueur nommé.
    pub nominee_role_id: Option<&'a str>,
    pub nominee_alive: bool,
    /// Le joueur nommé l'a-t-il déjà été (nomination non annulée), toutes manches confondues ?
    pub nominee_already_nominated: bool,
    /// Type du joueur qui nomme, tel que les capacités le perçoivent : son rôle de façade s'il en a
    /// un (l'Espion qui passe pour un Villageois), sinon son rôle réel (un Ivrogne est un Étranger).
    pub nominator_type: Option<CharacterType>,
    /// Le conteur a neutralisé les capacités (empoisonnement…).
    pub suppressed: bool,
}

/// La Vierge se déclenche : le joueur qui nomme est exécuté sur-le-champ.
pub fn virgin_triggers(check: &VirginCheck) -> bool {
    !check.suppressed
        && check.nominee_alive
        && check.nominee_role_id == Some(VIRGIN_ROLE_ID)
        && !check.nominee_already_nominated
        && check.nominator_type == Some(CharacterType::Townsfolk)
}

/// Le Maire fait gagner son équipe : trois vivants, aucune exécution aujourd'hui, Maire vivant.
pub fn mayor_wins(alive_count: usize, executed: bool, mayor_alive: bool, suppressed: bool) -> bool {
    !suppressed && mayor_alive && !executed && alive_count == 3
}

/// Ce qu'il faut savoir pour appliquer un tir du Pourfendeur, annoncé à voix haute.
pub struct SlayCheck {
    /// Le tireur a vraiment le rôle (un bluff ne fait rien).
    pub shooter_is_slayer: bool,
    pub shooter_alive: bool,
    /// Empoisonné ou ivre : le tir échoue mais compte.
    pub shooter_impaired: bool,
    /// Le Pourfendeur a déjà tiré dans la partie.
    pub already_used: bool,
    pub target_alive: bool,
    /// La cible passe pour le Démon : son rôle de façade s'il en a un (le Reclus), sinon le réel.
    pub target_is_demon: bool,
}

/// Le tir tue la cible.
pub fn slay_kills(check: &SlayCheck) -> bool {
    check.shooter_is_slayer
        && check.shooter_alive
        && !check.shooter_impaired
        && !check.already_used
        && check.target_alive
        && check.target_is_demon
}

/// Le tir consomme la capacité : celui du vrai Pourfendeur vivant, réussi ou non.
pub fn slay_uses_ability(check: &SlayCheck) -> bool {
    check.shooter_is_slayer && check.shooter_alive
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    #[test]
    fn test_threshold_is_half_of_alive_rounded_up() {
        assert_eq!(vote_threshold(7), 4);
        assert_eq!(vote_threshold(8), 4);
        assert_eq!(vote_threshold(5), 3);
        assert_eq!(vote_threshold(3), 2);
    }

    #[test]
    fn test_block_is_the_most_voted_above_threshold() {
        assert_eq!(on_the_block(&[(id(1), 5), (id(2), 3)], 4), Some(id(1)));
        assert_eq!(on_the_block(&[(id(1), 3), (id(2), 4)], 4), Some(id(2)));
    }

    #[test]
    fn test_block_is_empty_below_threshold() {
        assert_eq!(on_the_block(&[(id(1), 3), (id(2), 2)], 4), None);
        assert_eq!(on_the_block(&[], 4), None);
    }

    #[test]
    fn test_tie_at_the_top_empties_the_block() {
        assert_eq!(on_the_block(&[(id(1), 5), (id(2), 5)], 4), None);
        // L'égalité sous le seuil ne compte pas
        assert_eq!(
            on_the_block(&[(id(1), 5), (id(2), 2), (id(3), 2)], 4),
            Some(id(1))
        );
    }

    fn virgin<'a>() -> VirginCheck<'a> {
        VirginCheck {
            nominee_role_id: Some(VIRGIN_ROLE_ID),
            nominee_alive: true,
            nominee_already_nominated: false,
            nominator_type: Some(CharacterType::Townsfolk),
            suppressed: false,
        }
    }

    #[test]
    fn test_virgin_triggers_on_first_nomination_by_townsfolk() {
        assert!(virgin_triggers(&virgin()));
    }

    #[test]
    fn test_virgin_does_not_trigger_otherwise() {
        let outsider = VirginCheck {
            nominator_type: Some(CharacterType::Outsider),
            ..virgin()
        };
        let second = VirginCheck {
            nominee_already_nominated: true,
            ..virgin()
        };
        let dead = VirginCheck {
            nominee_alive: false,
            ..virgin()
        };
        let other_role = VirginCheck {
            nominee_role_id: Some("monk"),
            ..virgin()
        };
        let suppressed = VirginCheck {
            suppressed: true,
            ..virgin()
        };
        for check in [outsider, second, dead, other_role, suppressed] {
            assert!(!virgin_triggers(&check));
        }
    }

    #[test]
    fn test_mayor_wins_with_three_alive_and_no_execution() {
        assert!(mayor_wins(3, false, true, false));
        assert!(!mayor_wins(3, true, true, false));
        assert!(!mayor_wins(4, false, true, false));
        assert!(!mayor_wins(3, false, false, false));
        assert!(!mayor_wins(3, false, true, true));
    }

    fn slay() -> SlayCheck {
        SlayCheck {
            shooter_is_slayer: true,
            shooter_alive: true,
            shooter_impaired: false,
            already_used: false,
            target_alive: true,
            target_is_demon: true,
        }
    }

    #[test]
    fn test_slayer_kills_the_demon() {
        assert!(slay_kills(&slay()));
    }

    #[test]
    fn test_slay_fails_on_a_non_demon_but_uses_the_ability() {
        let check = SlayCheck {
            target_is_demon: false,
            ..slay()
        };
        assert!(!slay_kills(&check));
        assert!(slay_uses_ability(&check));
    }

    #[test]
    fn test_a_bluff_does_nothing() {
        let check = SlayCheck {
            shooter_is_slayer: false,
            ..slay()
        };
        assert!(!slay_kills(&check));
        assert!(!slay_uses_ability(&check));
    }

    #[test]
    fn test_poisoned_or_used_slayer_does_nothing() {
        assert!(!slay_kills(&SlayCheck {
            shooter_impaired: true,
            ..slay()
        }));
        assert!(!slay_kills(&SlayCheck {
            already_used: true,
            ..slay()
        }));
    }
}
