//! Steps de `scripts.feature`.

use axum::http::Method;
use cucumber::{then, when};

use super::world::ApiWorld;

#[when("je liste les scripts")]
async fn list_scripts(world: &mut ApiWorld) {
    world
        .send_as_current(Method::GET, "/api/scripts", None)
        .await;
}

#[when("je liste les scripts sans token")]
async fn list_scripts_without_token(world: &mut ApiWorld) {
    world.send(Method::GET, "/api/scripts", None, None).await;
}

#[when(expr = "je récupère le script {string}")]
async fn get_script(world: &mut ApiWorld, id: String) {
    world
        .send_as_current(Method::GET, &format!("/api/scripts/{id}"), None)
        .await;
}

#[then(expr = "la liste des scripts contient {string}")]
async fn scripts_contain(world: &mut ApiWorld, id: String) {
    let scripts = world
        .body
        .as_array()
        .unwrap_or_else(|| panic!("liste attendue : {}", world.body));
    assert!(
        scripts.iter().any(|script| script["id"] == id.as_str()),
        "{id} absent : {}",
        world.body
    );
}

fn roles(world: &ApiWorld) -> &Vec<serde_json::Value> {
    world.body["roles"]
        .as_array()
        .unwrap_or_else(|| panic!("champ roles attendu : {}", world.body))
}

#[then(expr = "le script compte {int} rôles")]
async fn roles_count(world: &mut ApiWorld, expected: usize) {
    assert_eq!(roles(world).len(), expected, "{}", world.body);
}

#[then(expr = "le script compte {int} rôles de type {string}")]
async fn roles_count_by_type(world: &mut ApiWorld, expected: usize, character_type: String) {
    let count = roles(world)
        .iter()
        .filter(|role| role["character_type"] == character_type.as_str())
        .count();
    assert_eq!(count, expected, "{}", world.body);
}

#[then("aucun rôle du script n'expose l'ordre de nuit")]
async fn no_night_data(world: &mut ApiWorld) {
    for role in roles(world) {
        for field in [
            "first_night_order",
            "other_night_order",
            "first_night_reminder",
            "other_night_reminder",
        ] {
            assert!(role.get(field).is_none(), "{field} exposé : {role}");
        }
    }
}
