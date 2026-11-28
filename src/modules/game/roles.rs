//! Identifiants des rôles dont le moteur applique la capacité automatiquement.
//!
//! Seule source de ces chaînes dans le code : une faute de frappe dans un `match` compilerait et
//! désactiverait le rôle en silence. Le test ci-dessous vérifie que chaque identifiant existe dans
//! un script de `data/scripts/`.

use std::collections::HashMap;

use diesel_async::AsyncPgConnection;

use crate::common::error::ApiError;
use crate::db::role::model::Role;
use crate::db::role::repository::RoleRepository;

// Villageois
pub const WASHERWOMAN: &str = "washerwoman";
pub const LIBRARIAN: &str = "librarian";
pub const INVESTIGATOR: &str = "investigator";
pub const CHEF: &str = "chef";
pub const EMPATH: &str = "empath";
pub const FORTUNE_TELLER: &str = "fortune_teller";
pub const UNDERTAKER: &str = "undertaker";
pub const MONK: &str = "monk";
pub const RAVENKEEPER: &str = "ravenkeeper";
pub const VIRGIN: &str = "virgin";
pub const SLAYER: &str = "slayer";
pub const SOLDIER: &str = "soldier";
pub const MAYOR: &str = "mayor";

// Étrangers
pub const DRUNK: &str = "drunk";
pub const SAINT: &str = "saint";

// Sbires
pub const POISONER: &str = "poisoner";
pub const SPY: &str = "spy";
pub const SCARLET_WOMAN: &str = "scarlet_woman";
pub const BARON: &str = "baron";

// Démon
pub const IMP: &str = "imp";

/// Rôles du script de la partie, indexés par id.
pub(crate) async fn load_roles(
    conn: &mut AsyncPgConnection,
    script_id: &str,
) -> Result<HashMap<String, Role>, ApiError> {
    Ok(RoleRepository::find_by_script(conn, script_id)
        .await?
        .into_iter()
        .map(|role| (role.id.clone(), role))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [&str; 20] = [
        WASHERWOMAN,
        LIBRARIAN,
        INVESTIGATOR,
        CHEF,
        EMPATH,
        FORTUNE_TELLER,
        UNDERTAKER,
        MONK,
        RAVENKEEPER,
        VIRGIN,
        SLAYER,
        SOLDIER,
        MAYOR,
        DRUNK,
        SAINT,
        POISONER,
        SPY,
        SCARLET_WOMAN,
        BARON,
        IMP,
    ];

    #[test]
    fn test_every_known_role_exists_in_a_script() {
        let scripts = crate::seed::load_scripts().expect("scripts embarqués valides");
        for id in ALL {
            assert!(
                scripts.iter().any(|s| s.roles.iter().any(|r| r.id == id)),
                "rôle « {id} » absent de data/scripts/"
            );
        }
    }
}
