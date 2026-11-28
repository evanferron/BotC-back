//! Génération des étapes d'une nuit à partir de l'ordre de nuit du script.
//!
//! Fonctions pures, testables sans base de données : la liste des réveils seulement. Les effets
//! des rôles sont appliqués ensuite, étape par étape, par la nuit automatique (`autopilot`).

use rand::Rng;
use rand::seq::IndexedRandom;
use uuid::Uuid;

use crate::db::game_player::model::GamePlayer;
use crate::db::role::model::{ActionKind, CharacterType, Role};
use crate::db::script::model::Script;

/// Étape sans rôle : les Sbires apprennent qui sont leurs alliés et le Démon.
pub const MINION_INFO: &str = "minion_info";
/// Étape sans rôle : le Démon apprend qui sont ses Sbires et reçoit trois rôles bluff.
pub const DEMON_INFO: &str = "demon_info";
/// Étape ajoutée à la main par le conteur.
pub const CUSTOM_STEP: &str = "custom";

/// Les informations d'équipe ne sont données qu'à partir de 7 joueurs.
pub const TEAM_INFO_MIN_PLAYERS: usize = 7;
/// Nombre de rôles bluff montrés au Démon.
pub const DEMON_BLUFF_COUNT: usize = 3;

/// Place des informations d'équipe dans la première nuit, définie par le script
/// (`minion_info_order`, `demon_info_order` dans `data/scripts/`).
#[derive(Debug, Clone, Copy)]
pub struct TeamInfoOrder {
    pub minion: i32,
    pub demon: i32,
}

impl From<&Script> for TeamInfoOrder {
    fn from(script: &Script) -> Self {
        Self {
            minion: script.minion_info_order,
            demon: script.demon_info_order,
        }
    }
}

/// Une étape prévue, avant son insertion en base.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedStep {
    pub role_id: Option<String>,
    pub actor_id: Option<Uuid>,
    pub action_type: String,
    pub action_kind: ActionKind,
}

/// Joueur qui se réveille pour `role` : celui qui a ce rôle réel, sinon celui qui croit l'avoir
/// (l'Ivrogne se réveille comme le rôle qu'il pense être).
pub fn find_actor<'a>(players: &'a [GamePlayer], role_id: &str) -> Option<&'a GamePlayer> {
    players
        .iter()
        .find(|p| p.role_id.as_deref() == Some(role_id))
        .or_else(|| {
            players
                .iter()
                .find(|p| p.shown_role_id.as_deref() == Some(role_id))
        })
}

/// Étapes d'une nuit, dans l'ordre du script.
///
/// Tous les rôles du script qui se réveillent cette nuit ont une étape, même absents : le conteur
/// fait semblant de les réveiller pour ne rien trahir (le joueur est alors `None`).
/// Un joueur mort garde son étape : le conteur décide de la passer.
pub fn plan_night(
    roles: &[Role],
    players: &[GamePlayer],
    first_night: bool,
    team_info: TeamInfoOrder,
) -> Vec<PlannedStep> {
    let mut ordered: Vec<(i32, PlannedStep)> = roles
        .iter()
        .filter_map(|role| {
            let (order, kind) = if first_night {
                (role.first_night_order?, role.first_night_action)
            } else {
                (role.other_night_order?, role.other_night_action)
            };
            Some((
                order,
                PlannedStep {
                    role_id: Some(role.id.clone()),
                    actor_id: find_actor(players, &role.id).map(|p| p.id),
                    action_type: role.id.clone(),
                    action_kind: kind,
                },
            ))
        })
        .collect();

    if first_night && players.len() >= TEAM_INFO_MIN_PLAYERS {
        for (order, action_type) in [
            (team_info.minion, MINION_INFO),
            (team_info.demon, DEMON_INFO),
        ] {
            ordered.push((
                order,
                PlannedStep {
                    role_id: None,
                    actor_id: None,
                    action_type: action_type.to_string(),
                    action_kind: ActionKind::Confirm,
                },
            ));
        }
    }

    ordered.sort_by_key(|(order, _)| *order);
    ordered.into_iter().map(|(_, step)| step).collect()
}

/// Rôles bluff du Démon : des rôles du bon camp que personne n'a, ni ne croit avoir.
pub fn draw_demon_bluffs<R: Rng + ?Sized>(
    roles: &[Role],
    players: &[GamePlayer],
    rng: &mut R,
) -> Vec<String> {
    let in_play = |id: &str| {
        players
            .iter()
            .any(|p| p.role_id.as_deref() == Some(id) || p.shown_role_id.as_deref() == Some(id))
    };
    let candidates: Vec<&Role> = roles
        .iter()
        .filter(|r| {
            matches!(
                r.character_type,
                CharacterType::Townsfolk | CharacterType::Outsider
            )
        })
        .filter(|r| !in_play(&r.id))
        .collect();
    candidates
        .sample(rng, DEMON_BLUFF_COUNT)
        .map(|r| r.id.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::role::model::Alignment;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    fn role(id: &str, kind: CharacterType, first: Option<i32>, other: Option<i32>) -> Role {
        Role {
            id: id.to_string(),
            script_id: Some("trouble_brewing".to_string()),
            name: id.to_string(),
            character_type: kind,
            default_alignment: Alignment::Good,
            ability_description: None,
            first_night_order: first,
            other_night_order: other,
            first_night_action: ActionKind::ChooseOnePlayer,
            other_night_action: ActionKind::ChooseOnePlayer,
            day_action: ActionKind::None,
            first_night_reminder: None,
            other_night_reminder: None,
            can_choose_self: true,
        }
    }

    fn player(role_id: &str, shown: Option<&str>) -> GamePlayer {
        GamePlayer {
            id: Uuid::new_v4(),
            game_id: Uuid::nil(),
            user_id: Uuid::new_v4(),
            role_id: Some(role_id.to_string()),
            shown_role_id: shown.map(str::to_string),
            current_alignment: None,
            is_alive: true,
            has_ghost_vote: true,
            seat_position: None,
            pick_order: None,
            joined_at: chrono::DateTime::<chrono::Utc>::default(),
            registered_role_id: None,
            storyteller_note: None,
            left_at: None,
        }
    }

    const TEAM_INFO: TeamInfoOrder = TeamInfoOrder {
        minion: 5,
        demon: 8,
    };

    fn script() -> Vec<Role> {
        vec![
            role("poisoner", CharacterType::Minion, Some(10), Some(10)),
            role("monk", CharacterType::Townsfolk, None, Some(20)),
            role("imp", CharacterType::Demon, None, Some(40)),
            role("empath", CharacterType::Townsfolk, Some(60), Some(60)),
            role("washerwoman", CharacterType::Townsfolk, Some(20), None),
            role("soldier", CharacterType::Townsfolk, None, None),
            role("drunk", CharacterType::Outsider, None, None),
            role("saint", CharacterType::Outsider, None, None),
            role("mayor", CharacterType::Townsfolk, None, None),
            role("chef", CharacterType::Townsfolk, None, None),
        ]
    }

    fn types(steps: &[PlannedStep]) -> Vec<&str> {
        steps.iter().map(|s| s.action_type.as_str()).collect()
    }

    #[test]
    fn test_first_night_follows_script_order_with_absent_roles() {
        let players = vec![
            player("empath", None),
            player("imp", None),
            player("soldier", None),
        ];
        let steps = plan_night(&script(), &players, true, TEAM_INFO);
        assert_eq!(types(&steps), ["poisoner", "washerwoman", "empath"]);
        // Rôles absents : étape sans joueur
        assert_eq!(steps[0].actor_id, None);
        assert_eq!(steps[2].actor_id, Some(players[0].id));
    }

    #[test]
    fn test_other_nights_use_other_order() {
        let players = vec![player("imp", None), player("monk", None)];
        let steps = plan_night(&script(), &players, false, TEAM_INFO);
        assert_eq!(types(&steps), ["poisoner", "monk", "imp", "empath"]);
    }

    #[test]
    fn test_team_info_only_from_seven_players_on_first_night() {
        let six: Vec<GamePlayer> = (0..6).map(|_| player("soldier", None)).collect();
        assert!(!types(&plan_night(&script(), &six, true, TEAM_INFO)).contains(&MINION_INFO));

        let seven: Vec<GamePlayer> = (0..7).map(|_| player("soldier", None)).collect();
        let steps = plan_night(&script(), &seven, true, TEAM_INFO);
        let first = types(&steps);
        assert_eq!(first[..3], [MINION_INFO, DEMON_INFO, "poisoner"]);
        assert!(!types(&plan_night(&script(), &seven, false, TEAM_INFO)).contains(&MINION_INFO));
    }

    #[test]
    fn test_drunk_wakes_as_the_role_they_believe_in() {
        let drunk = player("drunk", Some("monk"));
        let players = vec![drunk.clone(), player("imp", None)];
        let steps = plan_night(&script(), &players, false, TEAM_INFO);
        let monk = steps.iter().find(|s| s.action_type == "monk").unwrap();
        assert_eq!(monk.actor_id, Some(drunk.id));
    }

    #[test]
    fn test_bluffs_are_good_roles_out_of_play() {
        let players = vec![
            player("imp", None),
            player("drunk", Some("monk")),
            player("empath", None),
        ];
        for seed in 0..50 {
            let bluffs = draw_demon_bluffs(&script(), &players, &mut StdRng::seed_from_u64(seed));
            assert_eq!(bluffs.len(), DEMON_BLUFF_COUNT);
            for id in &bluffs {
                assert!(!["imp", "drunk", "monk", "empath", "poisoner"].contains(&id.as_str()));
            }
        }
    }
}
