//! Compositions conseillées : pour chaque script, des listes de rôles par ordre de préférence
//! (`presets` dans `data/scripts/`). Pour un nombre de joueurs donné, on prend les premiers rôles
//! de chaque type selon la répartition conseillée : une même composition s'adapte ainsi de 5 à 15
//! joueurs.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::db::composition_template::model::CompositionTemplate;
use crate::db::role::model::{CharacterType, Role};

use super::draw::{baron_fits, good_counts};
use super::rules::ChosenCard;
use crate::modules::game::roles::BARON;

/// Composition conseillée d'un script (`presets` dans `data/scripts/`).
pub use crate::seed::PresetData as Preset;

/// Compositions conseillées d'un script (aucune pour un script inconnu). Lues une fois dans les
/// scripts embarqués, déjà validés au démarrage par le seed.
pub fn presets_for(script_id: &str) -> &'static [Preset] {
    static PRESETS: OnceLock<HashMap<String, Vec<Preset>>> = OnceLock::new();
    PRESETS
        .get_or_init(|| {
            crate::seed::load_scripts()
                .map(|scripts| scripts.into_iter().map(|s| (s.id, s.presets)).collect())
                .unwrap_or_default()
        })
        .get(script_id)
        .map_or(&[], Vec::as_slice)
}

/// Construit la composition conseillée pour la répartition `template`. L'Ivrogne n'a pas de rôle
/// affiché : il sera tiré à l'enregistrement parmi les Villageois absents.
pub fn build_preset(
    roles: &[Role],
    template: &CompositionTemplate,
    preset: &Preset,
) -> Result<Vec<ChosenCard>, String> {
    let take = |ids: &[String], kind: CharacterType, count: i32| -> Result<Vec<String>, String> {
        let count = usize::try_from(count).map_err(|_| "Invalid breakdown".to_string())?;
        let picked: Vec<String> = ids
            .iter()
            .filter(|id| {
                roles
                    .iter()
                    .any(|r| &r.id == *id && r.character_type == kind)
            })
            .take(count)
            .cloned()
            .collect();
        if picked.len() < count {
            return Err(format!(
                "Preset '{}' has only {} role(s) of this type, {count} needed",
                preset.id,
                picked.len()
            ));
        }
        Ok(picked)
    };

    let demons = take(&preset.demons, CharacterType::Demon, template.demons)?;
    // Sans assez d'Étrangers pour lui, le Baron cède sa place au Sbire suivant
    let minion_ids: Vec<String> = preset
        .minions
        .iter()
        .filter(|id| *id != BARON || baron_fits(roles, template))
        .cloned()
        .collect();
    let minions = take(&minion_ids, CharacterType::Minion, template.minions)?;
    let (townsfolk_count, outsider_count) = good_counts(template, &minions);
    let outsiders = take(&preset.outsiders, CharacterType::Outsider, outsider_count)?;
    let townsfolk = take(&preset.townsfolk, CharacterType::Townsfolk, townsfolk_count)?;

    Ok(demons
        .into_iter()
        .chain(minions)
        .chain(outsiders)
        .chain(townsfolk)
        .map(|role_id| ChosenCard {
            role_id,
            shown_role_id: None,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::game::composition::draw::tests::{template, trouble_brewing};
    use crate::modules::game::composition::rules::validate_composition;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    /// La table de `composition_templates` (migration).
    const TEMPLATES: [(i32, i32, i32, i32, i32); 11] = [
        (5, 3, 0, 1, 1),
        (6, 3, 1, 1, 1),
        (7, 5, 0, 1, 1),
        (8, 5, 1, 1, 1),
        (9, 5, 2, 1, 1),
        (10, 7, 0, 2, 1),
        (11, 7, 1, 2, 1),
        (12, 7, 2, 2, 1),
        (13, 9, 0, 3, 1),
        (14, 9, 1, 3, 1),
        (15, 9, 2, 3, 1),
    ];

    #[test]
    fn test_every_preset_is_playable_from_5_to_15_players() {
        let roles = trouble_brewing();
        for preset in presets_for("trouble_brewing") {
            for (n, t, o, m, d) in TEMPLATES {
                let cards = build_preset(&roles, &template(n, t, o, m, d), preset)
                    .unwrap_or_else(|e| panic!("{} à {n} joueurs : {e}", preset.id));
                let mut rng = StdRng::seed_from_u64(1);
                validate_composition(&roles, n as usize, &cards, &mut rng)
                    .unwrap_or_else(|e| panic!("{} à {n} joueurs : {e}", preset.id));
            }
        }
    }

    #[test]
    fn test_discovery_avoids_confusing_roles() {
        let roles = trouble_brewing();
        let preset = &presets_for("trouble_brewing")[0];
        for (n, t, o, m, d) in TEMPLATES {
            let cards = build_preset(&roles, &template(n, t, o, m, d), preset).unwrap();
            for confusing in ["drunk", "baron"] {
                assert!(
                    !cards.iter().any(|c| c.role_id == confusing),
                    "{confusing} à {n}"
                );
            }
        }
    }

    #[test]
    fn test_baron_adds_two_outsiders() {
        let roles = trouble_brewing();
        let chaos = presets_for("trouble_brewing")
            .iter()
            .find(|p| p.id == "chaos")
            .unwrap();
        let cards = build_preset(&roles, &template(7, 5, 0, 1, 1), chaos).unwrap();
        let ids: Vec<&str> = cards.iter().map(|c| c.role_id.as_str()).collect();
        assert!(ids.contains(&"baron"));
        assert!(ids.contains(&"drunk") && ids.contains(&"recluse"));
        assert_eq!(ids.len(), 7);
    }

    #[test]
    fn test_unknown_script_has_no_preset() {
        assert!(presets_for("bad_moon_rising").is_empty());
    }
}
