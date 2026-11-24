//! Steps de `journal.feature` : journal du conteur et annulation.

use cucumber::{given, then, when};

use super::world::ApiWorld;

#[when(expr = "{string} consulte le journal")]
async fn when_read_journal(world: &mut ApiWorld, actor: String) {
    let uri = format!("/api/games/{}/journal", world.game_id());
    world.send_as("GET", &uri, Some(&actor), None).await;
}

#[given("le conteur annule la dernière action")]
#[when("le conteur annule la dernière action")]
async fn when_undo(world: &mut ApiWorld) {
    let uri = format!("/api/games/{}/undo", world.game_id());
    world.send_as("POST", &uri, Some("Conteur"), None).await;
}

#[then(expr = "l'action annulée est {string}")]
async fn then_undone_label(world: &mut ApiWorld, label: String) {
    assert_eq!(world.body["label"], label.as_str(), "body : {}", world.body);
}

/// Une ligne du journal contient tous ces fragments (titre et détail confondus).
#[then(regex = r"^le journal contient une ligne avec (.+)$")]
async fn then_journal_line(world: &mut ApiWorld, fragments: String) {
    let uri = format!("/api/games/{}/journal", world.game_id());
    world.send_as("GET", &uri, Some("Conteur"), None).await;
    let wanted: Vec<String> = fragments
        .split(" et ")
        .map(|f| f.trim().trim_matches('"').to_string())
        .collect();
    let found = world.body["entries"].as_array().unwrap().iter().any(|e| {
        let text = format!(
            "{} {}",
            e["title"].as_str().unwrap_or_default(),
            e["detail"].as_str().unwrap_or_default()
        );
        wanted.iter().all(|w| text.contains(w.as_str()))
    });
    assert!(found, "ligne absente : {wanted:?}\n{}", world.body);
}

#[then(expr = "le journal propose d'annuler {string}")]
async fn then_journal_undo(world: &mut ApiWorld, label: String) {
    let uri = format!("/api/games/{}/journal", world.game_id());
    world.send_as("GET", &uri, Some("Conteur"), None).await;
    assert_eq!(
        world.body["undo"]["label"],
        label.as_str(),
        "body : {}",
        world.body
    );
}

#[when(expr = "le rôle {string} désigne les rôles {string} et {string}")]
async fn when_role_chooses_two(world: &mut ApiWorld, actor: String, first: String, second: String) {
    let actor = world.holder_of(&actor).await;
    let first = world.holder_of(&first).await;
    let second = world.holder_of(&second).await;
    let uri = format!("/api/games/{}/night/prompt/respond", world.game_id());
    let payload = serde_json::json!({
        "target_id": world.player_id(&first),
        "second_target_id": world.player_id(&second),
    });
    world
        .send_as("POST", &uri, Some(&actor), Some(payload))
        .await;
    assert_eq!(world.status, 204, "body : {}", world.body);
}
