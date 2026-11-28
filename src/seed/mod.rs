//! Seeder des données de référence : scripts et rôles.
//!
//! Les données vivent dans `data/scripts/*.json` (embarquées dans le binaire), pas dans le code.
//! Le seeder est idempotent : il insère ou met à jour, il peut être relancé à tout moment.
//! Appelé au démarrage du serveur (`app::server`), par `bin/seed` et par les tests.

use std::collections::HashSet;

use diesel::prelude::*;
use diesel::upsert::excluded;
use diesel_async::{AsyncConnection, AsyncPgConnection, RunQueryDsl};
use serde::Deserialize;

use crate::common::password::hash_password;

use crate::db::role::model::{ActionKind, Alignment, CharacterType, NewRole};
use crate::db::schema::{roles, scripts};
use crate::db::script::model::NewScript;

/// Erreur du seeder : données invalides ou échec d'écriture (message destiné au développeur).
pub type SeedError = Box<dyn std::error::Error + Send + Sync>;

/// Arrête la fonction avec un message d'erreur formaté.
macro_rules! bail {
    ($($arg:tt)*) => {
        return Err(format!($($arg)*).into())
    };
}

/// Fichiers de scripts embarqués. Ajouter ici un nouveau script.
const SCRIPT_FILES: &[(&str, &str)] = &[(
    "data/scripts/trouble_brewing.json",
    include_str!("../../data/scripts/trouble_brewing.json"),
)];

// ---------------------------------------------------------------------------
// Format des fichiers de données
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScriptData {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    /// Place des informations des Sbires dans la première nuit (échelle de `first_night_order`).
    pub minion_info_order: i32,
    /// Place des informations du Démon dans la première nuit.
    pub demon_info_order: i32,
    /// Compositions conseillées, de la plus simple à la plus retorse.
    #[serde(default)]
    pub presets: Vec<PresetData>,
    pub roles: Vec<RoleData>,
}

/// Composition conseillée : rôles de chaque type, du plus au moins souhaité. Pour un nombre de
/// joueurs donné, on prend les premiers de chaque type selon la répartition conseillée.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PresetData {
    pub id: String,
    pub name: String,
    pub description: String,
    pub townsfolk: Vec<String>,
    pub outsiders: Vec<String>,
    pub minions: Vec<String>,
    pub demons: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoleData {
    pub id: String,
    pub name: String,
    pub character_type: CharacterType,
    /// Texte de capacité (rédaction originale, pas de reprise du texte officiel).
    pub ability: String,
    /// Ordre de réveil la première nuit ; absent = ne se réveille pas.
    #[serde(default)]
    pub first_night_order: Option<i32>,
    /// Ordre de réveil les nuits suivantes ; absent = ne se réveille pas.
    #[serde(default)]
    pub other_night_order: Option<i32>,
    #[serde(default = "no_action")]
    pub first_night_action: ActionKind,
    #[serde(default = "no_action")]
    pub other_night_action: ActionKind,
    #[serde(default = "no_action")]
    pub day_action: ActionKind,
    #[serde(default)]
    pub first_night_reminder: Option<String>,
    #[serde(default)]
    pub other_night_reminder: Option<String>,
    /// Le joueur peut se désigner lui-même dans ses choix ; absent = oui (le Moine : `false`).
    #[serde(default = "yes")]
    pub can_choose_self: bool,
}

fn yes() -> bool {
    true
}

fn no_action() -> ActionKind {
    ActionKind::None
}

/// L'alignement de départ découle du type : il n'est pas saisi dans les données.
fn default_alignment(character_type: CharacterType) -> Alignment {
    match character_type {
        CharacterType::Townsfolk | CharacterType::Outsider => Alignment::Good,
        CharacterType::Minion | CharacterType::Demon => Alignment::Evil,
    }
}

impl RoleData {
    fn to_new_role(&self, script_id: &str) -> NewRole {
        NewRole {
            id: self.id.clone(),
            script_id: Some(script_id.to_string()),
            name: self.name.clone(),
            character_type: self.character_type,
            default_alignment: default_alignment(self.character_type),
            ability_description: Some(self.ability.clone()),
            first_night_order: self.first_night_order,
            other_night_order: self.other_night_order,
            first_night_action: self.first_night_action,
            other_night_action: self.other_night_action,
            day_action: self.day_action,
            first_night_reminder: self.first_night_reminder.clone(),
            other_night_reminder: self.other_night_reminder.clone(),
            can_choose_self: self.can_choose_self,
        }
    }
}

// ---------------------------------------------------------------------------
// Chargement et validation
// ---------------------------------------------------------------------------

/// Lit et valide tous les scripts embarqués.
pub fn load_scripts() -> Result<Vec<ScriptData>, SeedError> {
    SCRIPT_FILES
        .iter()
        .map(|(path, content)| {
            let script: ScriptData =
                serde_json::from_str(content).map_err(|err| format!("{path} illisible : {err}"))?;
            validate_script(&script).map_err(|err| format!("{path} invalide : {err}"))?;
            Ok(script)
        })
        .collect()
}

/// Vérifie la cohérence d'un script avant de l'écrire en base.
fn validate_script(script: &ScriptData) -> Result<(), SeedError> {
    if script.roles.is_empty() {
        bail!("le script {} n'a aucun rôle", script.id);
    }

    validate_presets(script)?;
    if script.minion_info_order == script.demon_info_order {
        bail!("informations des Sbires et du Démon à la même place de la première nuit");
    }

    let mut ids = HashSet::new();
    let mut first_orders = HashSet::new();
    let mut other_orders = HashSet::new();

    for role in &script.roles {
        if role.id.is_empty()
            || !role
                .id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        {
            bail!(
                "id de rôle invalide : « {} » (attendu : slug en minuscules)",
                role.id
            );
        }
        if !ids.insert(role.id.as_str()) {
            bail!("rôle en double : {}", role.id);
        }
        if role.name.trim().is_empty() || role.ability.trim().is_empty() {
            bail!("rôle {} : nom ou capacité vide", role.id);
        }

        // Un rôle qui agit la nuit doit avoir une place dans l'ordre de réveil, et inversement.
        check_night(
            &role.id,
            "première nuit",
            role.first_night_order,
            role.first_night_action,
        )?;
        check_night(
            &role.id,
            "nuits suivantes",
            role.other_night_order,
            role.other_night_action,
        )?;

        if let Some(order) = role.first_night_order
            && (!first_orders.insert(order)
                || order == script.minion_info_order
                || order == script.demon_info_order)
        {
            bail!("ordre de première nuit {order} partagé (rôle {})", role.id);
        }
        if let Some(order) = role.other_night_order
            && !other_orders.insert(order)
        {
            bail!(
                "ordre des nuits suivantes {order} partagé (rôle {})",
                role.id
            );
        }
    }
    Ok(())
}

/// Chaque rôle d'une composition conseillée existe dans le script, avec le bon type.
fn validate_presets(script: &ScriptData) -> Result<(), SeedError> {
    let mut ids = HashSet::new();
    for preset in &script.presets {
        if !ids.insert(preset.id.as_str()) {
            bail!("composition conseillée en double : {}", preset.id);
        }
        for (role_ids, kind) in [
            (&preset.townsfolk, CharacterType::Townsfolk),
            (&preset.outsiders, CharacterType::Outsider),
            (&preset.minions, CharacterType::Minion),
            (&preset.demons, CharacterType::Demon),
        ] {
            for role_id in role_ids {
                if !script
                    .roles
                    .iter()
                    .any(|r| &r.id == role_id && r.character_type == kind)
                {
                    bail!(
                        "composition {} : {role_id} n'est pas un rôle {kind:?} du script",
                        preset.id
                    );
                }
            }
        }
    }
    Ok(())
}

fn check_night(
    role_id: &str,
    night: &str,
    order: Option<i32>,
    action: ActionKind,
) -> Result<(), SeedError> {
    match (order, action) {
        (Some(_), ActionKind::None) => {
            bail!("rôle {role_id} : réveillé ({night}) sans gabarit d'action")
        }
        (None, action) if action != ActionKind::None => {
            bail!("rôle {role_id} : gabarit d'action ({night}) sans ordre de réveil")
        }
        (Some(order), _) if order <= 0 => {
            bail!("rôle {role_id} : ordre de réveil ({night}) doit être positif")
        }
        _ => Ok(()),
    }
}

// ---------------------------------------------------------------------------
// Écriture en base
// ---------------------------------------------------------------------------

/// Résumé d'un passage du seeder.
#[derive(Debug, Default)]
pub struct SeedReport {
    pub scripts: usize,
    pub roles: usize,
}

/// Insère ou met à jour tous les scripts embarqués et leurs rôles, en une transaction.
/// Les rôles absents des données ne sont pas supprimés (une partie peut encore les référencer).
pub async fn seed_reference_data(conn: &mut AsyncPgConnection) -> Result<SeedReport, SeedError> {
    let scripts_data = load_scripts()?;

    conn.transaction::<_, SeedError, _>(async move |conn| {
        let mut report = SeedReport::default();
        for script in &scripts_data {
            report.roles += seed_script(conn, script).await?;
            report.scripts += 1;
        }
        Ok(report)
    })
    .await
}

async fn seed_script(
    conn: &mut AsyncPgConnection,
    script: &ScriptData,
) -> Result<usize, SeedError> {
    diesel::insert_into(scripts::table)
        .values(&NewScript {
            id: script.id.clone(),
            name: script.name.clone(),
            description: script.description.clone(),
            minion_info_order: script.minion_info_order,
            demon_info_order: script.demon_info_order,
        })
        .on_conflict(scripts::id)
        .do_update()
        .set((
            scripts::name.eq(excluded(scripts::name)),
            scripts::description.eq(excluded(scripts::description)),
            scripts::minion_info_order.eq(excluded(scripts::minion_info_order)),
            scripts::demon_info_order.eq(excluded(scripts::demon_info_order)),
        ))
        .execute(conn)
        .await
        .map_err(|err| format!("écriture du script {} : {err}", script.id))?;

    // L'ordre de nuit est unique par script : on libère les places avant de réécrire,
    // sinon échanger deux rôles de place violerait l'index unique en cours de route.
    diesel::update(roles::table.filter(roles::script_id.eq(&script.id)))
        .set((
            roles::first_night_order.eq(None::<i32>),
            roles::other_night_order.eq(None::<i32>),
        ))
        .execute(conn)
        .await?;

    // Rôle retiré du script (ex. le Majordome) : détaché plutôt que supprimé, les parties passées
    // le référencent encore
    let kept: Vec<&str> = script.roles.iter().map(|r| r.id.as_str()).collect();
    diesel::update(
        roles::table
            .filter(roles::script_id.eq(&script.id))
            .filter(roles::id.ne_all(&kept)),
    )
    .set(roles::script_id.eq(None::<String>))
    .execute(conn)
    .await?;

    let new_roles: Vec<NewRole> = script
        .roles
        .iter()
        .map(|role| role.to_new_role(&script.id))
        .collect();

    diesel::insert_into(roles::table)
        .values(&new_roles)
        .on_conflict(roles::id)
        .do_update()
        .set((
            roles::script_id.eq(excluded(roles::script_id)),
            roles::name.eq(excluded(roles::name)),
            roles::character_type.eq(excluded(roles::character_type)),
            roles::default_alignment.eq(excluded(roles::default_alignment)),
            roles::ability_description.eq(excluded(roles::ability_description)),
            roles::first_night_order.eq(excluded(roles::first_night_order)),
            roles::other_night_order.eq(excluded(roles::other_night_order)),
            roles::first_night_action.eq(excluded(roles::first_night_action)),
            roles::other_night_action.eq(excluded(roles::other_night_action)),
            roles::day_action.eq(excluded(roles::day_action)),
            roles::first_night_reminder.eq(excluded(roles::first_night_reminder)),
            roles::other_night_reminder.eq(excluded(roles::other_night_reminder)),
            roles::can_choose_self.eq(excluded(roles::can_choose_self)),
        ))
        .execute(conn)
        .await
        .map_err(|err| format!("écriture des rôles du script {} : {err}", script.id).into())
}

// ---------------------------------------------------------------------------
// Comptes de test (développement uniquement)
// ---------------------------------------------------------------------------

/// Mot de passe commun des comptes de test.
pub const DEV_USERS_PASSWORD: &str = "motdepasse";

/// Pseudos des comptes de test : un conteur et quinze joueurs (le maximum d'une partie).
pub fn dev_user_pseudos() -> Vec<String> {
    std::iter::once("conteur".to_string())
        .chain((1..=15).map(|i| format!("joueur{i}")))
        .collect()
}

/// Crée les comptes de test qui n'existent pas encore (les autres sont laissés tels quels).
/// Retourne le nombre de comptes créés.
pub async fn seed_dev_users(conn: &mut AsyncPgConnection) -> Result<usize, SeedError> {
    use crate::db::user::model::NewUser;
    use crate::db::user::repository::UserRepository;

    // Un seul hachage pour tous les comptes (coût bcrypt réduit en debug, cf. common::password)
    let hash = hash_password(DEV_USERS_PASSWORD)
        .await
        .map_err(|err| format!("hachage du mot de passe : {err}"))?;
    let new_users: Vec<NewUser> = dev_user_pseudos()
        .into_iter()
        .map(|pseudo| NewUser {
            id: uuid::Uuid::new_v4(),
            pseudo,
            password: hash.clone(),
        })
        .collect();

    UserRepository::create_missing(conn, &new_users)
        .await
        .map_err(|err| format!("création des comptes de test : {err}").into())
}

// ---------------------------------------------------------------------------
// Tests unitaires : les données embarquées sont valides
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn trouble_brewing() -> ScriptData {
        load_scripts()
            .expect("les scripts embarqués doivent être valides")
            .into_iter()
            .find(|s| s.id == "trouble_brewing")
            .expect("trouble_brewing manquant")
    }

    fn ids_by_order(script: &ScriptData, first_night: bool) -> Vec<&str> {
        let mut woken: Vec<(i32, &str)> = script
            .roles
            .iter()
            .filter_map(|r| {
                let order = if first_night {
                    r.first_night_order
                } else {
                    r.other_night_order
                };
                order.map(|o| (o, r.id.as_str()))
            })
            .collect();
        woken.sort();
        woken.into_iter().map(|(_, id)| id).collect()
    }

    #[test]
    fn test_trouble_brewing_has_21_characters() {
        let script = trouble_brewing();
        let count = |t: CharacterType| {
            script
                .roles
                .iter()
                .filter(|r| r.character_type == t)
                .count()
        };
        // Le Majordome est retiré du jeu
        assert_eq!(script.roles.len(), 21);
        assert_eq!(count(CharacterType::Townsfolk), 13);
        assert_eq!(count(CharacterType::Outsider), 3);
        assert_eq!(count(CharacterType::Minion), 4);
        assert_eq!(count(CharacterType::Demon), 1);
    }

    #[test]
    fn test_trouble_brewing_first_night_order() {
        assert_eq!(
            ids_by_order(&trouble_brewing(), true),
            [
                "poisoner",
                "washerwoman",
                "librarian",
                "investigator",
                "chef",
                "empath",
                "fortune_teller",
                "spy"
            ]
        );
    }

    #[test]
    fn test_trouble_brewing_other_nights_order() {
        assert_eq!(
            ids_by_order(&trouble_brewing(), false),
            [
                "poisoner",
                "monk",
                "scarlet_woman",
                "imp",
                "ravenkeeper",
                "empath",
                "fortune_teller",
                "undertaker",
                "spy"
            ]
        );
    }

    #[test]
    fn test_dev_user_pseudos_are_valid_accounts() {
        let pseudos = dev_user_pseudos();
        assert_eq!(pseudos.len(), 16);
        // Mêmes contraintes que l'inscription (RegisterRequest)
        assert!(pseudos.iter().all(|p| (5..=50).contains(&p.len())));
        assert!(DEV_USERS_PASSWORD.len() >= 8);
    }

    #[test]
    fn test_alignment_follows_character_type() {
        assert_eq!(default_alignment(CharacterType::Townsfolk), Alignment::Good);
        assert_eq!(default_alignment(CharacterType::Outsider), Alignment::Good);
        assert_eq!(default_alignment(CharacterType::Minion), Alignment::Evil);
        assert_eq!(default_alignment(CharacterType::Demon), Alignment::Evil);
    }

    #[test]
    fn test_validation_rejects_action_without_order() {
        let mut script = trouble_brewing();
        script.roles[0].first_night_order = None;
        assert!(validate_script(&script).is_err());
    }

    #[test]
    fn test_validation_rejects_duplicate_order() {
        let mut script = trouble_brewing();
        let order = script.roles[0].first_night_order;
        script.roles[1].first_night_order = order;
        assert!(validate_script(&script).is_err());
    }

    #[test]
    fn test_validation_rejects_duplicate_id() {
        let mut script = trouble_brewing();
        script.roles[1].id = script.roles[0].id.clone();
        assert!(validate_script(&script).is_err());
    }
}
