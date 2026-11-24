//! Steps de `composition.feature` : composition choisie par le conteur.

use cucumber::{given, then, when};

use super::world::ApiWorld;

/// `"imp", "chef"` → `["imp", "chef"]`.
fn ids(list: &str) -> Vec<String> {
    list.split(',')
        .map(|p| p.trim().trim_matches('"').to_string())
        .filter(|p| !p.is_empty())
        .collect()
}

impl ApiWorld {
    async fn set_composition(&mut self, actor: &str, cards: serde_json::Value) {
        let uri = format!("/api/games/{}/composition", self.game_id());
        let payload = serde_json::json!({ "cards": cards });
        self.send_as("PUT", &uri, Some(actor), Some(payload)).await;
    }

    async fn roles_in_grimoire(&mut self) -> Vec<String> {
        let uri = format!("/api/games/{}/grimoire", self.game_id());
        self.send_as("GET", &uri, Some("Conteur"), None).await;
        let mut roles: Vec<String> = self
            .body
            .as_array()
            .expect("grimoire attendu")
            .iter()
            .map(|p| p["role"]["id"].as_str().unwrap().to_string())
            .collect();
        roles.sort();
        roles
    }
}

#[given(regex = r#"^le conteur choisit la composition ((?:"[^"]*"(?:, )?)+)$"#)]
#[when(regex = r#"^le conteur choisit la composition ((?:"[^"]*"(?:, )?)+)$"#)]
async fn when_choose(world: &mut ApiWorld, list: String) {
    let cards: Vec<_> = ids(&list)
        .into_iter()
        .map(|role_id| serde_json::json!({ "role_id": role_id }))
        .collect();
    world.set_composition("Conteur", cards.into()).await;
}

#[when(expr = "{string} choisit la composition {string}")]
async fn when_player_chooses(world: &mut ApiWorld, actor: String, role_id: String) {
    let cards = serde_json::json!([{ "role_id": role_id }]);
    world.set_composition(&actor, cards).await;
}

#[when(regex = r#"^le conteur choisit la composition (.+) où l'Ivrogne croit être "(.+)"$"#)]
async fn when_choose_with_drunk(world: &mut ApiWorld, list: String, shown: String) {
    let cards: Vec<_> = ids(&list)
        .into_iter()
        .map(|role_id| {
            let shown = (role_id == "drunk").then(|| shown.clone());
            serde_json::json!({ "role_id": role_id, "shown_role_id": shown })
        })
        .collect();
    world.set_composition("Conteur", cards.into()).await;
}

#[when("le conteur revient au tirage au hasard")]
async fn when_back_to_random(world: &mut ApiWorld) {
    world
        .set_composition("Conteur", serde_json::json!([]))
        .await;
    assert_eq!(world.status, 200, "body : {}", world.body);
}

#[when(expr = "{string} consulte la composition")]
async fn when_read(world: &mut ApiWorld, actor: String) {
    let uri = format!("/api/games/{}/composition", world.game_id());
    world.send_as("GET", &uri, Some(&actor), None).await;
}

#[then(expr = "la composition contient {int} cartes")]
async fn then_card_count(world: &mut ApiWorld, count: usize) {
    assert_eq!(world.body["random"], false, "body : {}", world.body);
    assert_eq!(world.body["cards"].as_array().unwrap().len(), count);
}

#[then("la composition sera tirée au hasard")]
async fn then_random(world: &mut ApiWorld) {
    assert_eq!(world.body["random"], true, "body : {}", world.body);
    assert!(world.body["cards"].as_array().unwrap().is_empty());
}

#[then(
    expr = "la répartition conseillée compte {int} Villageois, {int} Étrangers, {int} Sbires et {int} Démon"
)]
async fn then_recommended(world: &mut ApiWorld, t: i64, o: i64, m: i64, d: i64) {
    let r = &world.body["recommended"];
    assert_eq!(
        (
            r["townsfolk"].as_i64(),
            r["outsiders"].as_i64(),
            r["minions"].as_i64(),
            r["demons"].as_i64()
        ),
        (Some(t), Some(o), Some(m), Some(d)),
        "body : {}",
        world.body
    );
}

#[then(expr = "l'Ivrogne croit être {string}")]
async fn then_drunk_shown(world: &mut ApiWorld, shown: String) {
    let card = world.body["cards"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["role_id"] == "drunk")
        .expect("pas d'Ivrogne")
        .clone();
    assert_eq!(card["shown_role_id"], shown.as_str());
}

#[then("l'Ivrogne croit être un Villageois absent de la partie")]
async fn then_drunk_has_shown(world: &mut ApiWorld) {
    let cards = world.body["cards"].as_array().unwrap();
    let shown = cards
        .iter()
        .find(|c| c["role_id"] == "drunk")
        .and_then(|c| c["shown_role_id"].as_str())
        .expect("rôle affiché attendu");
    assert!(
        !cards.iter().any(|c| c["role_id"] == shown),
        "{shown} est en jeu"
    );
}

#[then(regex = r"^les rôles en jeu sont (.+)$")]
async fn then_roles_in_play(world: &mut ApiWorld, list: String) {
    let mut expected = ids(&list);
    expected.sort();
    assert_eq!(world.roles_in_grimoire().await, expected);
}

#[when(expr = "{string} demande les compositions conseillées")]
async fn when_suggestions(world: &mut ApiWorld, actor: String) {
    let uri = format!("/api/games/{}/composition/suggestions", world.game_id());
    world.send_as("GET", &uri, Some(&actor), None).await;
}

#[when(expr = "{string} tire une composition au hasard")]
async fn when_draw(world: &mut ApiWorld, actor: String) {
    let uri = format!("/api/games/{}/composition/draw", world.game_id());
    world.send_as("POST", &uri, Some(&actor), None).await;
}

#[then(regex = r"^les compositions conseillées sont (.+)$")]
async fn then_suggestion_ids(world: &mut ApiWorld, list: String) {
    let actual: Vec<&str> = world
        .body
        .as_array()
        .expect("liste attendue")
        .iter()
        .map(|s| s["id"].as_str().unwrap())
        .collect();
    assert_eq!(actual, ids(&list));
}

#[then(expr = "chaque composition conseillée compte {int} cartes")]
async fn then_suggestion_sizes(world: &mut ApiWorld, count: usize) {
    for suggestion in world.body.as_array().unwrap() {
        assert_eq!(
            suggestion["cards"].as_array().unwrap().len(),
            count,
            "{suggestion}"
        );
    }
}

#[then(expr = "le tirage compte {int} cartes")]
async fn then_draw_size(world: &mut ApiWorld, count: usize) {
    assert_eq!(
        world.body["cards"].as_array().unwrap().len(),
        count,
        "body : {}",
        world.body
    );
}
