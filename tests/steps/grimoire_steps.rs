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

    async fn reorder(&mut self, actor: &str, list: &str) {
        let ids: Vec<String> = pseudos(list).map(|p| self.player_id(p)).collect();
        let uri = format!("/api/games/{}/seats", self.game_id());
        let payload = serde_json::json!({ "player_ids": ids });
        self.send_as("PUT", &uri, Some(actor), Some(payload)).await;
    }
}

/// `"Alice", "Bruno"` → `Alice`, `Bruno`.
fn pseudos(list: &str) -> impl Iterator<Item = &str> {
    list.split(',').map(|p| p.trim().trim_matches('"'))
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

#[given(regex = r"^le conteur place la table dans l'ordre (.+)$")]
#[when(regex = r"^le conteur place la table dans l'ordre (.+)$")]
async fn when_reorder(world: &mut ApiWorld, list: String) {
    world.reorder("Conteur", &list).await;
}

#[when(regex = r"^(\w+) place la table dans l'ordre (.+)$")]
async fn when_player_reorders(world: &mut ApiWorld, actor: String, list: String) {
    world.reorder(&actor, &list).await;
}

/// Vérifie l'ordre vu par les joueurs (liste des joueurs) et les places 1, 2, 3…
#[then(regex = r"^la table est dans l'ordre (.+)$")]
async fn then_table_order(world: &mut ApiWorld, list: String) {
    let expected: Vec<&str> = pseudos(&list).collect();
    let uri = format!("/api/games/{}/players", world.game_id());
    world.send_as("GET", &uri, Some("Alice"), None).await;
    let players = world.body.as_array().expect("liste attendue");
    let actual: Vec<(&str, i64)> = players
        .iter()
        .map(|p| {
            (
                p["pseudo"].as_str().unwrap(),
                p["seat_position"].as_i64().expect("place attendue"),
            )
        })
        .collect();
    let wanted: Vec<(&str, i64)> = expected.iter().zip(1..).map(|(p, s)| (*p, s)).collect();
    assert_eq!(actual, wanted);
}

#[then(regex = r"^le grimoire est dans l'ordre (.+)$")]
async fn then_grimoire_order(world: &mut ApiWorld, list: String) {
    let uri = format!("/api/games/{}/grimoire", world.game_id());
    world.send_as("GET", &uri, Some("Conteur"), None).await;
    let actual: Vec<&str> = world
        .body
        .as_array()
        .expect("liste attendue")
        .iter()
        .map(|p| p["pseudo"].as_str().unwrap())
        .collect();
    assert_eq!(actual, pseudos(&list).collect::<Vec<_>>());
}

/// `"Poisoned, Protected"` → `["Poisoned", "Protected"]` ; `""` → aucun.
fn token_list(list: &str) -> Vec<String> {
    list.split(',')
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .collect()
}

#[given(expr = "le conteur pose les statuts {string} sur {string}")]
#[when(expr = "le conteur pose les statuts {string} sur {string}")]
async fn when_set_tokens(world: &mut ApiWorld, list: String, pseudo: String) {
    let payload = serde_json::json!({ "tokens": token_list(&list) });
    world.correct("Conteur", &pseudo, payload).await;
    assert!(
        world.status == 200 || world.status >= 400,
        "body : {}",
        world.body
    );
}

#[then(expr = "le grimoire donne les statuts {string} à {string}")]
async fn then_tokens(world: &mut ApiWorld, list: String, pseudo: String) {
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
    let actual: Vec<String> = player["tokens"]
        .as_array()
        .expect("statuts attendus")
        .iter()
        .map(|t| t.as_str().unwrap().to_string())
        .collect();
    let mut expected = token_list(&list);
    expected.sort_by_key(|t| {
        ["Poisoned", "Drunk", "Protected", "RedHerring", "Marked"]
            .iter()
            .position(|k| k == t)
    });
    assert_eq!(actual, expected);
}

#[then("aucun joueur n'expose de statut")]
async fn then_no_tokens_for_players(world: &mut ApiWorld) {
    let uri = format!("/api/games/{}/players", world.game_id());
    world.send_as("GET", &uri, Some("Alice"), None).await;
    assert!(
        !world.body.to_string().contains("tokens"),
        "body : {}",
        world.body
    );
}

/// Nombre de joueurs portant ce statut, et leur camp.
async fn holders(world: &mut ApiWorld, token: &str) -> Vec<serde_json::Value> {
    let uri = format!("/api/games/{}/grimoire", world.game_id());
    world.send_as("GET", &uri, Some("Conteur"), None).await;
    world
        .body
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["tokens"].as_array().unwrap().iter().any(|t| t == token))
        .cloned()
        .collect()
}

#[then(expr = "un seul joueur du bon camp porte le statut {string}")]
async fn then_one_good_holder(world: &mut ApiWorld, token: String) {
    let holders = holders(world, &token).await;
    assert_eq!(holders.len(), 1, "porteurs : {holders:?}");
    assert_eq!(holders[0]["alignment"], "Good");
}

#[then(expr = "personne ne porte le statut {string}")]
async fn then_no_holder(world: &mut ApiWorld, token: String) {
    let holders = holders(world, &token).await;
    assert!(holders.is_empty(), "porteurs : {holders:?}");
}
