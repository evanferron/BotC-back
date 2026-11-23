//! Informations de nuit calculées par l'app (Trouble Brewing). Fonctions pures : le hasard est
//! passé en paramètre, la table est décrite par `Seat`.
//!
//! Un joueur est perçu sous son rôle de façade s'il en a un (l'Espion, le Reclus), sinon sous son
//! rôle réel. Un rôle empoisonné, ivre ou cru (l'Ivrogne) reçoit une information fausse mais
//! plausible, tirée au hasard.

use rand::Rng;
use rand::seq::{IndexedRandom, SliceRandom};
use uuid::Uuid;

use crate::db::role::model::{CharacterType, Role};

/// Un joueur à la table, tel que les capacités le perçoivent.
#[derive(Debug, Clone)]
pub struct Seat {
    pub id: Uuid,
    /// Vivant au moment où la capacité agit (les morts de la nuit en cours comptent comme morts).
    pub alive: bool,
    /// Rôle perçu : de façade s'il y en a un, sinon réel.
    pub role_id: Option<String>,
    pub character_type: Option<CharacterType>,
    pub evil: bool,
    /// Porte la fausse piste de la Diseuse de bonne aventure.
    pub red_herring: bool,
}

/// « L'un de ces deux joueurs est ce rôle » (Lavandière, Bibliothécaire, Enquêteur).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PairInfo {
    Pair {
        players: [Uuid; 2],
        role_id: String,
    },
    /// Aucun joueur de ce type en jeu (le Bibliothécaire peut l'apprendre).
    NoneInPlay,
}

/// Information d'un rôle « deux joueurs, un rôle ». `seats` dans l'ordre de la table.
pub fn pair_info<R: Rng + ?Sized>(
    seats: &[Seat],
    roles: &[Role],
    actor: Uuid,
    kind: CharacterType,
    truthful: bool,
    rng: &mut R,
) -> PairInfo {
    let others: Vec<&Seat> = seats.iter().filter(|s| s.id != actor).collect();
    if truthful {
        let candidates: Vec<&&Seat> = others
            .iter()
            .filter(|s| s.character_type == Some(kind) && s.role_id.is_some())
            .collect();
        let Some(chosen) = candidates.choose(rng) else {
            return PairInfo::NoneInPlay;
        };
        let decoys: Vec<&&Seat> = others.iter().filter(|s| s.id != chosen.id).collect();
        let Some(decoy) = decoys.choose(rng) else {
            return PairInfo::NoneInPlay;
        };
        let mut players = [chosen.id, decoy.id];
        players.shuffle(rng);
        return PairInfo::Pair {
            players,
            role_id: chosen.role_id.clone().unwrap_or_default(),
        };
    }
    // Fausse information : un rôle du type et deux joueurs qui ne l'ont pas
    let fake_roles: Vec<&Role> = roles.iter().filter(|r| r.character_type == kind).collect();
    let Some(role) = fake_roles.choose(rng) else {
        return PairInfo::NoneInPlay;
    };
    let mut pool: Vec<&&Seat> = others
        .iter()
        .filter(|s| s.role_id.as_deref() != Some(role.id.as_str()))
        .collect();
    pool.shuffle(rng);
    match pool.as_slice() {
        [a, b, ..] => PairInfo::Pair {
            players: [a.id, b.id],
            role_id: role.id.clone(),
        },
        _ => PairInfo::NoneInPlay,
    }
}

/// Un nombre faux mais plausible : différent de `truth`, entre 0 et `max` (au moins 1).
fn false_number<R: Rng + ?Sized>(truth: u32, max: u32, rng: &mut R) -> u32 {
    let max = max.max(1);
    let options: Vec<u32> = (0..=max).filter(|n| *n != truth).collect();
    *options.choose(rng).unwrap_or(&(truth + 1))
}

/// Cuisinier : paires de voisins du mauvais camp, autour de toute la table (morts compris).
pub fn chef_info<R: Rng + ?Sized>(seats: &[Seat], truthful: bool, rng: &mut R) -> u32 {
    let n = seats.len();
    let truth = if n < 2 {
        0
    } else {
        (0..n)
            .filter(|i| seats[*i].evil && seats[(i + 1) % n].evil)
            .count() as u32
    };
    if truthful {
        truth
    } else {
        let evil = seats.iter().filter(|s| s.evil).count() as u32;
        false_number(truth, evil.saturating_sub(1).max(1), rng)
    }
}

/// Empathique : voisins vivants (en sautant les morts) du mauvais camp, de 0 à 2.
pub fn empath_info<R: Rng + ?Sized>(
    seats: &[Seat],
    actor: Uuid,
    truthful: bool,
    rng: &mut R,
) -> u32 {
    let n = seats.len();
    let truth = match seats.iter().position(|s| s.id == actor) {
        Some(me) => {
            let neighbour = |step: usize| {
                (1..n)
                    .map(|k| &seats[(me + if step == 1 { k } else { n - k }) % n])
                    .find(|s| s.alive && s.id != actor)
            };
            let left = neighbour(0);
            let right = neighbour(1);
            let mut count = 0;
            if let Some(l) = left {
                count += l.evil as u32;
            }
            if let Some(r) = right
                && Some(r.id) != left.map(|l| l.id)
            {
                count += r.evil as u32;
            }
            count
        }
        None => 0,
    };
    if truthful {
        truth
    } else {
        false_number(truth, 2, rng)
    }
}

/// Diseuse de bonne aventure : l'un des deux est-il le Démon (ou la fausse piste) ?
pub fn fortune_teller_info(seats: &[Seat], chosen: [Uuid; 2], truthful: bool) -> bool {
    let truth = seats
        .iter()
        .filter(|s| chosen.contains(&s.id))
        .any(|s| s.character_type == Some(CharacterType::Demon) || s.red_herring);
    if truthful { truth } else { !truth }
}

/// Croque-mort, Gardien des corbeaux : le rôle d'un joueur, ou un autre rôle du script.
pub fn role_info<R: Rng + ?Sized>(
    seat: &Seat,
    roles: &[Role],
    truthful: bool,
    rng: &mut R,
) -> Option<String> {
    if truthful {
        return seat.role_id.clone();
    }
    let others: Vec<&Role> = roles
        .iter()
        .filter(|r| Some(r.id.as_str()) != seat.role_id.as_deref())
        .collect();
    others.choose(rng).map(|r| r.id.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::game::composition::draw::tests::trouble_brewing;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn seat(n: u128, role: &str, kind: CharacterType, evil: bool) -> Seat {
        Seat {
            id: id(n),
            alive: true,
            role_id: Some(role.to_string()),
            character_type: Some(kind),
            evil,
            red_herring: false,
        }
    }

    /// Table : 1 Lavandière, 2 Diable, 3 Empoisonneur, 4 Empathique, 5 Saint (dans cet ordre).
    fn table() -> Vec<Seat> {
        vec![
            seat(1, "washerwoman", CharacterType::Townsfolk, false),
            seat(2, "imp", CharacterType::Demon, true),
            seat(3, "poisoner", CharacterType::Minion, true),
            seat(4, "empath", CharacterType::Townsfolk, false),
            seat(5, "saint", CharacterType::Outsider, false),
        ]
    }

    fn rng() -> StdRng {
        StdRng::seed_from_u64(9)
    }

    #[test]
    fn test_washerwoman_sees_a_real_townsfolk_among_two() {
        for seed in 0..50 {
            let info = pair_info(
                &table(),
                &trouble_brewing(),
                id(1),
                CharacterType::Townsfolk,
                true,
                &mut StdRng::seed_from_u64(seed),
            );
            let PairInfo::Pair { players, role_id } = info else {
                panic!("paire attendue")
            };
            assert_eq!(
                role_id, "empath",
                "seule Villageoise autre que la Lavandière"
            );
            assert!(players.contains(&id(4)));
            assert!(!players.contains(&id(1)), "jamais soi-même");
        }
    }

    #[test]
    fn test_librarian_learns_no_outsider() {
        let seats: Vec<Seat> = table().into_iter().filter(|s| s.id != id(5)).collect();
        let info = pair_info(
            &seats,
            &trouble_brewing(),
            id(1),
            CharacterType::Outsider,
            true,
            &mut rng(),
        );
        assert_eq!(info, PairInfo::NoneInPlay);
    }

    #[test]
    fn test_false_pair_shows_players_without_that_role() {
        for seed in 0..50 {
            let info = pair_info(
                &table(),
                &trouble_brewing(),
                id(1),
                CharacterType::Minion,
                false,
                &mut StdRng::seed_from_u64(seed),
            );
            let PairInfo::Pair { players, role_id } = info else {
                panic!("paire attendue")
            };
            let seats = table();
            for p in players {
                let s = seats.iter().find(|s| s.id == p).unwrap();
                assert_ne!(s.role_id.as_deref(), Some(role_id.as_str()));
                assert_ne!(p, id(1));
            }
        }
    }

    #[test]
    fn test_chef_counts_evil_pairs_around_the_table() {
        assert_eq!(chef_info(&table(), true, &mut rng()), 1);
        let mut seats = table();
        seats[0].evil = true; // le 5 et le 1 ne sont pas voisins mauvais : le 1 et le 2 si
        assert_eq!(chef_info(&seats, true, &mut rng()), 2);
        assert_ne!(chef_info(&table(), false, &mut rng()), 1);
    }

    #[test]
    fn test_empath_skips_dead_neighbours() {
        // Voisins de l'Empathique (4) : l'Empoisonneur (3) et le Saint (5)
        assert_eq!(empath_info(&table(), id(4), true, &mut rng()), 1);
        let mut seats = table();
        seats[4].alive = false; // le Saint mort : voisin suivant, la Lavandière
        seats[2].alive = false; // l'Empoisonneur mort : voisin suivant, le Diable
        assert_eq!(empath_info(&seats, id(4), true, &mut rng()), 1);
        for seed in 0..20 {
            let lie = empath_info(&table(), id(4), false, &mut StdRng::seed_from_u64(seed));
            assert!(lie != 1 && lie <= 2);
        }
    }

    #[test]
    fn test_fortune_teller_sees_demon_and_red_herring() {
        assert!(fortune_teller_info(&table(), [id(2), id(4)], true));
        assert!(!fortune_teller_info(&table(), [id(1), id(4)], true));
        let mut seats = table();
        seats[0].red_herring = true;
        assert!(fortune_teller_info(&seats, [id(1), id(4)], true));
        assert!(fortune_teller_info(&table(), [id(1), id(4)], false));
    }

    #[test]
    fn test_role_info_lies_with_another_role() {
        let seats = table();
        assert_eq!(
            role_info(&seats[1], &trouble_brewing(), true, &mut rng()).as_deref(),
            Some("imp")
        );
        for seed in 0..20 {
            let lie = role_info(
                &seats[1],
                &trouble_brewing(),
                false,
                &mut StdRng::seed_from_u64(seed),
            );
            assert_ne!(lie.as_deref(), Some("imp"));
        }
    }
}
