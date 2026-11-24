//! Tirage d'une composition par défaut, quand le conteur lance une partie sans l'avoir choisie.
//!
//! Fonctions pures (le hasard est passé en paramètre) : testables sans base de données.

use rand::Rng;
use rand::seq::{IndexedRandom, SliceRandom};

use crate::db::composition_template::model::CompositionTemplate;
use crate::db::role::model::{CharacterType, Role};

/// Rôle qui ajoute deux Étrangers à la place de deux Habitants.
pub(super) const BARON: &str = "baron";
/// Rôle qui se croit Habitant : il voit un Habitant qui n'est pas en jeu.
pub(super) const DRUNK: &str = "drunk";

/// Une carte tirée : rôle réel et, s'il diffère, rôle vu par le joueur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawnCard {
    pub role_id: String,
    pub shown_role_id: Option<String>,
}

/// Le Baron n'est possible que si le script a assez d'Étrangers pour les deux qu'il ajoute.
pub(super) fn baron_fits(roles: &[Role], template: &CompositionTemplate) -> bool {
    let outsiders = roles
        .iter()
        .filter(|r| r.character_type == CharacterType::Outsider)
        .count() as i32;
    outsiders >= template.outsiders + template.townsfolk.min(2)
}

/// Nombre de Villageois et d'Étrangers : le Baron remplace deux Villageois par deux Étrangers.
pub(super) fn good_counts(template: &CompositionTemplate, minions: &[String]) -> (i32, i32) {
    let shift = if minions.iter().any(|id| id == BARON) {
        template.townsfolk.min(2)
    } else {
        0
    };
    (template.townsfolk - shift, template.outsiders + shift)
}

/// Tire une composition respectant la répartition `template` parmi les rôles du script.
///
/// - Le Baron remplace deux Habitants par deux Étrangers.
/// - L'Ivrogne voit un Habitant tiré parmi ceux qui ne sont pas en jeu.
pub fn draw_composition<R: Rng + ?Sized>(
    roles: &[Role],
    template: &CompositionTemplate,
    rng: &mut R,
) -> Result<Vec<DrawnCard>, String> {
    let of_type = |kind: CharacterType| -> Vec<&Role> {
        roles.iter().filter(|r| r.character_type == kind).collect()
    };
    let pick = |pool: Vec<&Role>, count: i32, rng: &mut R| -> Result<Vec<String>, String> {
        let count = usize::try_from(count).map_err(|_| "Répartition invalide".to_string())?;
        if pool.len() < count {
            return Err(format!(
                "Le script n'a que {} rôle(s) de ce type, {count} demandé(s)",
                pool.len()
            ));
        }
        Ok(pool.sample(rng, count).map(|r| r.id.clone()).collect())
    };

    let demons = pick(of_type(CharacterType::Demon), template.demons, rng)?;
    // Sans assez d'Étrangers pour lui, le Baron n'est pas tiré
    let minion_pool: Vec<&Role> = of_type(CharacterType::Minion)
        .into_iter()
        .filter(|r| r.id != BARON || baron_fits(roles, template))
        .collect();
    let minions = pick(minion_pool, template.minions, rng)?;

    let (townsfolk_count, outsider_count) = good_counts(template, &minions);

    let outsiders = pick(of_type(CharacterType::Outsider), outsider_count, rng)?;
    let townsfolk = pick(of_type(CharacterType::Townsfolk), townsfolk_count, rng)?;

    // Rôle affiché à l'Ivrogne : un Habitant absent de la partie
    let drunk_shown = if outsiders.iter().any(|id| id == DRUNK) {
        let unused: Vec<&Role> = of_type(CharacterType::Townsfolk)
            .into_iter()
            .filter(|r| !townsfolk.contains(&r.id))
            .collect();
        Some(
            unused
                .choose(rng)
                .ok_or("Aucun Habitant libre à montrer à l'Ivrogne")?
                .id
                .clone(),
        )
    } else {
        None
    };

    let mut cards: Vec<DrawnCard> = demons
        .into_iter()
        .chain(minions)
        .chain(outsiders)
        .chain(townsfolk)
        .map(|role_id| DrawnCard {
            shown_role_id: (role_id == DRUNK).then(|| drunk_shown.clone()).flatten(),
            role_id,
        })
        .collect();
    cards.shuffle(rng);
    Ok(cards)
}

/// Positions de 1 à `count` dans un ordre aléatoire (positions des cartes, ordre de pioche).
pub fn shuffled_positions<R: Rng + ?Sized>(count: usize, rng: &mut R) -> Vec<i32> {
    let mut positions: Vec<i32> = (1..=count as i32).collect();
    positions.shuffle(rng);
    positions
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::db::role::model::{ActionKind, Alignment};
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    pub(crate) fn role(id: &str, character_type: CharacterType) -> Role {
        Role {
            id: id.to_string(),
            script_id: Some("trouble_brewing".to_string()),
            name: id.to_string(),
            character_type,
            default_alignment: match character_type {
                CharacterType::Minion | CharacterType::Demon => Alignment::Evil,
                _ => Alignment::Good,
            },
            ability_description: None,
            first_night_order: None,
            other_night_order: None,
            first_night_action: ActionKind::None,
            other_night_action: ActionKind::None,
            day_action: ActionKind::None,
            first_night_reminder: None,
            other_night_reminder: None,
            can_choose_self: true,
        }
    }

    /// Les rôles de Trouble Brewing, sans les données de jeu.
    pub(crate) fn trouble_brewing() -> Vec<Role> {
        let townsfolk = [
            "washerwoman",
            "librarian",
            "investigator",
            "chef",
            "empath",
            "fortune_teller",
            "undertaker",
            "monk",
            "ravenkeeper",
            "virgin",
            "slayer",
            "soldier",
            "mayor",
        ];
        townsfolk
            .iter()
            .map(|id| role(id, CharacterType::Townsfolk))
            .chain(
                ["drunk", "recluse", "saint"]
                    .iter()
                    .map(|id| role(id, CharacterType::Outsider)),
            )
            .chain(
                ["poisoner", "spy", "scarlet_woman", "baron"]
                    .iter()
                    .map(|id| role(id, CharacterType::Minion)),
            )
            .chain(std::iter::once(role("imp", CharacterType::Demon)))
            .collect()
    }

    pub(crate) fn template(
        player_count: i32,
        t: i32,
        o: i32,
        m: i32,
        d: i32,
    ) -> CompositionTemplate {
        CompositionTemplate {
            player_count,
            townsfolk: t,
            outsiders: o,
            minions: m,
            demons: d,
        }
    }

    fn count(cards: &[DrawnCard], roles: &[Role], kind: CharacterType) -> usize {
        cards
            .iter()
            .filter(|c| {
                roles
                    .iter()
                    .any(|r| r.id == c.role_id && r.character_type == kind)
            })
            .count()
    }

    #[test]
    fn test_composition_respects_template_and_has_no_duplicates() {
        let roles = trouble_brewing();
        for seed in 0..200 {
            let mut rng = StdRng::seed_from_u64(seed);
            let cards = draw_composition(&roles, &template(10, 7, 0, 2, 1), &mut rng).unwrap();
            assert_eq!(cards.len(), 10);

            let mut ids: Vec<&str> = cards.iter().map(|c| c.role_id.as_str()).collect();
            ids.sort();
            ids.dedup();
            assert_eq!(ids.len(), 10, "rôle en double");
            assert_eq!(count(&cards, &roles, CharacterType::Demon), 1);
            assert_eq!(count(&cards, &roles, CharacterType::Minion), 2);
        }
    }

    #[test]
    fn test_baron_swaps_two_townsfolk_for_two_outsiders() {
        let roles = trouble_brewing();
        let mut seen_baron = false;
        for seed in 0..300 {
            let mut rng = StdRng::seed_from_u64(seed);
            let cards = draw_composition(&roles, &template(7, 5, 0, 1, 1), &mut rng).unwrap();
            assert_eq!(cards.len(), 7);
            let has_baron = cards.iter().any(|c| c.role_id == BARON);
            seen_baron |= has_baron;
            let (expected_t, expected_o) = if has_baron { (3, 2) } else { (5, 0) };
            assert_eq!(count(&cards, &roles, CharacterType::Townsfolk), expected_t);
            assert_eq!(count(&cards, &roles, CharacterType::Outsider), expected_o);
        }
        assert!(seen_baron, "le Baron n'a jamais été tiré");
    }

    #[test]
    fn test_drunk_sees_a_townsfolk_not_in_play() {
        let roles = trouble_brewing();
        let mut seen_drunk = false;
        for seed in 0..300 {
            let mut rng = StdRng::seed_from_u64(seed);
            let cards = draw_composition(&roles, &template(15, 9, 2, 3, 1), &mut rng).unwrap();
            for card in &cards {
                if card.role_id == DRUNK {
                    seen_drunk = true;
                    let shown = card
                        .shown_role_id
                        .as_deref()
                        .expect("rôle affiché manquant");
                    assert!(
                        roles
                            .iter()
                            .any(|r| r.id == shown && r.character_type == CharacterType::Townsfolk)
                    );
                    assert!(
                        !cards.iter().any(|c| c.role_id == shown),
                        "{shown} est en jeu"
                    );
                } else {
                    assert_eq!(card.shown_role_id, None);
                }
            }
        }
        assert!(seen_drunk, "l'Ivrogne n'a jamais été tiré");
    }

    #[test]
    fn test_baron_is_never_drawn_without_room_for_two_outsiders() {
        // 9 joueurs : 2 Étrangers prévus, le Baron en voudrait 4, le script n'en a que 3
        let roles = trouble_brewing();
        for seed in 0..300 {
            let mut rng = StdRng::seed_from_u64(seed);
            let cards = draw_composition(&roles, &template(9, 5, 2, 1, 1), &mut rng).unwrap();
            assert!(!cards.iter().any(|c| c.role_id == BARON), "seed {seed}");
        }
    }

    #[test]
    fn test_not_enough_roles_is_an_error() {
        let roles = trouble_brewing();
        let mut rng = StdRng::seed_from_u64(1);
        assert!(draw_composition(&roles, &template(7, 0, 0, 5, 2), &mut rng).is_err());
    }

    #[test]
    fn test_shuffled_positions_is_a_permutation() {
        let mut rng = StdRng::seed_from_u64(7);
        let mut positions = shuffled_positions(12, &mut rng);
        positions.sort();
        assert_eq!(positions, (1..=12).collect::<Vec<_>>());
    }
}
