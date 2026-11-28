//! Steps de `table.feature` : pause, conteur qui passe la main ou ferme la table, joueur parti.

use cucumber::{given, then, when};

use super::world::ApiWorld;

impl ApiWorld {
    async fn table_action(&mut self, actor: &str, action: &str, json: Option<serde_json::Value>) {
        let uri = format!("/api/games/{}/{action}", self.game_id());
        self.send_as("POST", &uri, Some(actor), json).await;
    }

    async fn game_seen_by(&mut self, pseudo: &str) -> serde_json::Value {
        let uri = format!("/api/games/{}", self.game_id());
        self.send_as("GET", &uri, Some(pseudo), None).await;
        assert_eq!(self.status, 200, "partie vue par {pseudo} : {}", self.body);
        self.body.clone()
    }
}

#[given("le conteur met la partie en pause")]
#[when("le conteur met la partie en pause")]
async fn when_pause(world: &mut ApiWorld) {
    world.table_action("Conteur", "pause", None).await;
}

#[when(expr = "{string} met la partie en pause")]
async fn when_someone_pauses(world: &mut ApiWorld, pseudo: String) {
    world.table_action(&pseudo, "pause", None).await;
}

#[when("le conteur reprend la partie")]
async fn when_resume(world: &mut ApiWorld) {
    world.table_action("Conteur", "resume", None).await;
}

#[when(expr = "le conteur passe la main à {string}")]
async fn when_transfer(world: &mut ApiWorld, pseudo: String) {
    let payload = serde_json::json!({ "player_id": world.player_id(&pseudo) });
    world
        .table_action("Conteur", "storyteller", Some(payload))
        .await;
}

#[given("le conteur ferme la table")]
#[when("le conteur ferme la table")]
async fn when_close(world: &mut ApiWorld) {
    world.table_action("Conteur", "close", None).await;
}

#[then(expr = "{string} voit la partie en pause")]
async fn then_paused(world: &mut ApiWorld, pseudo: String) {
    let game = world.game_seen_by(&pseudo).await;
    assert_eq!(game["paused"], true, "partie : {game}");
}

#[then(expr = "{string} voit la partie reprise")]
async fn then_resumed(world: &mut ApiWorld, pseudo: String) {
    let game = world.game_seen_by(&pseudo).await;
    assert_eq!(game["paused"], false, "partie : {game}");
}

#[then(expr = "{string} voit {string} comme conteur")]
async fn then_storyteller_is(world: &mut ApiWorld, pseudo: String, storyteller: String) {
    let expected = world.user_id_of(&storyteller).await;
    let game = world.game_seen_by(&pseudo).await;
    assert_eq!(game["storyteller_id"], expected.as_str(), "partie : {game}");
}

#[then(expr = "{string} voit la partie terminée sans vainqueur")]
async fn then_closed(world: &mut ApiWorld, pseudo: String) {
    let game = world.game_seen_by(&pseudo).await;
    assert_eq!(game["status"], "Ended", "partie : {game}");
    assert!(game["winner"].is_null(), "partie : {game}");
    assert_eq!(
        game["end_reason"], "Table fermée par le conteur",
        "partie : {game}"
    );
}

#[then(expr = "{string} voit que {string} est à table")]
async fn then_at_table(world: &mut ApiWorld, viewer: String, pseudo: String) {
    let player = player_seen_by(world, &viewer, &pseudo).await;
    assert_eq!(player["has_left"], false, "joueur : {player}");
}

async fn player_seen_by(world: &mut ApiWorld, viewer: &str, pseudo: &str) -> serde_json::Value {
    let uri = format!("/api/games/{}/players", world.game_id());
    world.send_as("GET", &uri, Some(viewer), None).await;
    assert_eq!(world.status, 200, "body : {}", world.body);
    world
        .body
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["pseudo"] == pseudo)
        .unwrap_or_else(|| panic!("{pseudo} n'est plus dans la liste : {}", world.body))
        .clone()
}

#[then(expr = "{string} voit que {string} a quitté la table")]
async fn then_has_left(world: &mut ApiWorld, viewer: String, pseudo: String) {
    let player = player_seen_by(world, &viewer, &pseudo).await;
    assert_eq!(player["has_left"], true, "joueur : {player}");
}
