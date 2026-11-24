//! Steps de `end.feature` : fin de partie et récapitulatif.

use cucumber::{given, then, when};

use super::world::ApiWorld;

impl ApiWorld {
    async fn end_game(&mut self, actor: &str, winner: &str, reason: Option<&str>) {
        let uri = format!("/api/games/{}/end", self.game_id());
        let payload = serde_json::json!({ "winner": winner, "reason": reason });
        self.send_as("POST", &uri, Some(actor), Some(payload)).await;
    }

    fn revealed(&self, pseudo: &str) -> serde_json::Value {
        self.body["players"]
            .as_array()
            .unwrap_or_else(|| panic!("récapitulatif attendu : {}", self.body))
            .iter()
            .find(|p| p["pseudo"] == pseudo)
            .expect("joueur absent du récapitulatif")
            .clone()
    }
}

#[given(expr = "le conteur termine la partie : victoire {string}, {string}")]
#[when(expr = "le conteur termine la partie : victoire {string}, {string}")]
async fn when_end_with_reason(world: &mut ApiWorld, winner: String, reason: String) {
    world.end_game("Conteur", &winner, Some(&reason)).await;
}

#[given(expr = "le conteur termine la partie : victoire {string}")]
#[when(expr = "le conteur termine la partie : victoire {string}")]
async fn when_end(world: &mut ApiWorld, winner: String) {
    world.end_game("Conteur", &winner, None).await;
    assert_eq!(world.status, 200, "body : {}", world.body);
}

#[when(expr = "{string} termine la partie : victoire {string}")]
async fn when_player_ends(world: &mut ApiWorld, actor: String, winner: String) {
    world.end_game(&actor, &winner, None).await;
}

#[when(expr = "{string} consulte le récapitulatif")]
async fn when_summary(world: &mut ApiWorld, pseudo: String) {
    let uri = format!("/api/games/{}/summary", world.game_id());
    world.send_as("GET", &uri, Some(&pseudo), None).await;
}

#[then(expr = "la raison de la fin est {string}")]
async fn then_reason(world: &mut ApiWorld, reason: String) {
    let uri = format!("/api/games/{}", world.game_id());
    world.send_as("GET", &uri, Some("Conteur"), None).await;
    assert_eq!(
        world.body["end_reason"],
        reason.as_str(),
        "body : {}",
        world.body
    );
}

#[then(expr = "le récapitulatif révèle le rôle {string} de {string}")]
async fn then_revealed_role(world: &mut ApiWorld, role_id: String, pseudo: String) {
    let player = world.revealed(&pseudo);
    assert_eq!(player["role"]["id"], role_id.as_str(), "joueur : {player}");
}

#[then(expr = "le récapitulatif indique que {string} croyait être {string}")]
async fn then_shown_role(world: &mut ApiWorld, pseudo: String, role_id: String) {
    let player = world.revealed(&pseudo);
    assert_eq!(
        player["shown_role"]["id"],
        role_id.as_str(),
        "joueur : {player}"
    );
}
