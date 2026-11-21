//! Steps de `grimoire.feature` : lecture du grimoire et corrections du conteur.

use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use super::world::{ApiWorld, table_json};

impl ApiWorld {
    async fn correct(&mut self, actor: &str, pseudo: &str, payload: serde_json::Value) {
        let uri = format!(
            "/api/games/{}/players/{}/state",
            self.game_id(),
            self.player_id(pseudo)
        );
        self.send_as("PUT", &uri, Some(actor), Some(payload)).await;
    }
}

#[when("le conteur consulte le grimoire")]
async fn when_read_grimoire(world: &mut ApiWorld) {
    let uri = format!("/api/games/{}/grimoire", world.game_id());
    world.send_as("GET", &uri, Some("Conteur"), None).await;
}

#[when(expr = "{string} consulte le grimoire")]
async fn when_player_reads_grimoire(world: &mut ApiWorld, pseudo: String) {
    let uri = format!("/api/games/{}/grimoire", world.game_id());
    world.send_as("GET", &uri, Some(&pseudo), None).await;
}

#[given(expr = "le conteur corrige {string} avec:")]
#[when(expr = "le conteur corrige {string} avec:")]
async fn when_correct(world: &mut ApiWorld, pseudo: String, step: &Step) {
    world.correct("Conteur", &pseudo, table_json(step)).await;
    assert!(
        world.status == 200 || world.status >= 400,
        "body : {}",
        world.body
    );
}

#[when(expr = "{string} corrige {string} avec:")]
async fn when_player_corrects(world: &mut ApiWorld, actor: String, pseudo: String, step: &Step) {
    world.correct(&actor, &pseudo, table_json(step)).await;
}

#[when(expr = "le conteur efface le rôle affiché de {string}")]
async fn when_clear_shown_role(world: &mut ApiWorld, pseudo: String) {
    let payload = serde_json::json!({ "shown_role_id": null });
    world.correct("Conteur", &pseudo, payload).await;
    assert_eq!(world.status, 200, "body : {}", world.body);
}

#[when(expr = "le conteur écrit une note de {int} caractères pour {string}")]
async fn when_long_note(world: &mut ApiWorld, length: usize, pseudo: String) {
    let payload = serde_json::json!({ "note": "a".repeat(length) });
    world.correct("Conteur", &pseudo, payload).await;
}

#[then(expr = "le grimoire donne le rôle {string} à {string}")]
async fn then_grimoire_role(world: &mut ApiWorld, role_id: String, pseudo: String) {
    let uri = format!("/api/games/{}/grimoire", world.game_id());
    world.send_as("GET", &uri, Some("Conteur"), None).await;
    let player = world
        .body
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["pseudo"] == pseudo.as_str())
        .expect("joueur introuvable")
        .clone();
    assert_eq!(player["role"]["id"], role_id.as_str(), "joueur : {player}");
}

#[then(expr = "{string} voit le rôle {string}")]
async fn then_sees_role(world: &mut ApiWorld, pseudo: String, role_id: String) {
    let uri = format!("/api/games/{}/cards", world.game_id());
    world.send_as("GET", &uri, Some(&pseudo), None).await;
    assert_eq!(
        world.body["my_role"]["id"],
        role_id.as_str(),
        "body : {}",
        world.body
    );
}
