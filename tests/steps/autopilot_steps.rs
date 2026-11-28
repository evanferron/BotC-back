//! Steps de `autopilot.feature` : la nuit se déroule seule. Les joueurs sont désignés par leur
//! rôle (« le rôle "imp" »), tiré au hasard à la distribution.

use cucumber::{then, when};

use super::world::ApiWorld;

impl ApiWorld {
    /// Pseudo du joueur qui a ce rôle réel.
    pub(super) async fn holder_of(&mut self, role_id: &str) -> String {
        self.holder(role_id).await
    }

    async fn holder(&mut self, role_id: &str) -> String {
        let uri = format!("/api/games/{}/grimoire", self.game_id());
        self.send_as("GET", &uri, Some("Conteur"), None).await;
        self.body
            .as_array()
            .expect("grimoire attendu")
            .iter()
            .find(|p| p["role"]["id"] == role_id)
            .and_then(|p| p["pseudo"].as_str())
            .unwrap_or_else(|| panic!("personne n'a le rôle {role_id}"))
            .to_string()
    }

    async fn night_state(&mut self) -> serde_json::Value {
        let uri = format!("/api/games/{}/night", self.game_id());
        self.send_as("GET", &uri, Some("Conteur"), None).await;
        self.body.clone()
    }
}

#[when(expr = "le rôle {string} désigne le rôle {string}")]
async fn when_role_chooses(world: &mut ApiWorld, actor_role: String, target_role: String) {
    let actor = world.holder(&actor_role).await;
    let target = world.holder(&target_role).await;
    let uri = format!("/api/games/{}/night/prompt/respond", world.game_id());
    let payload = serde_json::json!({ "target_id": world.player_id(&target) });
    world
        .send_as("POST", &uri, Some(&actor), Some(payload))
        .await;
    assert_eq!(
        world.status, 204,
        "réponse de {actor_role} : {}",
        world.body
    );
}

/// Tente un choix interdit : le joueur se désigne lui-même. Le statut est vérifié par le scénario.
#[when(expr = "le rôle {string} tente de se désigner lui-même")]
async fn when_role_chooses_itself(world: &mut ApiWorld, role_id: String) {
    let actor = world.holder(&role_id).await;
    let uri = format!("/api/games/{}/night/prompt/respond", world.game_id());
    let payload = serde_json::json!({ "target_id": world.player_id(&actor) });
    world
        .send_as("POST", &uri, Some(&actor), Some(payload))
        .await;
}

#[then(regex = r#"^la demande du rôle "(.+)" (permet|interdit) de se désigner soi-même$"#)]
async fn then_prompt_self_choice(world: &mut ApiWorld, role_id: String, rule: String) {
    let pseudo = world.holder(&role_id).await;
    let uri = format!("/api/games/{}/night/prompt", world.game_id());
    world.send_as("GET", &uri, Some(&pseudo), None).await;
    assert_eq!(
        world.body["prompt"]["can_choose_self"],
        rule == "permet",
        "body : {}",
        world.body
    );
}

#[then(expr = "le rôle {string} a une demande")]
async fn then_role_has_prompt(world: &mut ApiWorld, role_id: String) {
    let pseudo = world.holder(&role_id).await;
    let uri = format!("/api/games/{}/night/prompt", world.game_id());
    world.send_as("GET", &uri, Some(&pseudo), None).await;
    assert!(!world.body["prompt"].is_null(), "body : {}", world.body);
}

#[then(regex = r#"^le rôle "(.+)" a reçu (\d+) messages?$"#)]
async fn then_role_messages(world: &mut ApiWorld, role_id: String, count: usize) {
    let pseudo = world.holder(&role_id).await;
    let uri = format!("/api/games/{}/messages", world.game_id());
    world.send_as("GET", &uri, Some(&pseudo), None).await;
    let messages = world.body.as_array().expect("liste attendue");
    assert_eq!(messages.len(), count, "messages : {}", world.body);
}

#[then(expr = "la nuit attend {int} joueur(s)")]
async fn then_waiting(world: &mut ApiWorld, count: usize) {
    let night = world.night_state().await;
    assert_eq!(night["waiting_count"], count, "nuit : {night}");
    assert_eq!(night["resolved"], false, "nuit : {night}");
}

#[when("le conteur ajoute une étape à la nuit")]
async fn when_add_step(world: &mut ApiWorld) {
    let uri = format!("/api/games/{}/night/steps", world.game_id());
    let payload = serde_json::json!({ "action_kind": "Confirm" });
    world
        .send_as("POST", &uri, Some("Conteur"), Some(payload))
        .await;
    assert_eq!(world.status, 204, "ajout d'étape : {}", world.body);
}

#[then("la nuit n'est pas résolue")]
async fn then_not_resolved(world: &mut ApiWorld) {
    let night = world.night_state().await;
    assert_eq!(night["resolved"], false, "nuit : {night}");
}

#[then("la nuit est résolue sans mort")]
async fn then_resolved_no_death(world: &mut ApiWorld) {
    let night = world.night_state().await;
    assert_eq!(night["resolved"], true, "nuit : {night}");
    assert_eq!(
        night["proposed_deaths"],
        serde_json::json!([]),
        "nuit : {night}"
    );
}

#[then(expr = "la nuit est résolue avec la mort du rôle {string}")]
async fn then_resolved_with_death(world: &mut ApiWorld, role_id: String) {
    let pseudo = world.holder(&role_id).await;
    let id = world.player_id(&pseudo);
    let night = world.night_state().await;
    assert_eq!(night["resolved"], true, "nuit : {night}");
    assert_eq!(
        night["proposed_deaths"],
        serde_json::json!([id]),
        "nuit : {night}"
    );
}

#[then(expr = "le rôle {string} est passé au joueur qui était {string}")]
async fn then_demon_passed(world: &mut ApiWorld, new_role: String, old_role: String) {
    let uri = format!("/api/games/{}/grimoire", world.game_id());
    world.send_as("GET", &uri, Some("Conteur"), None).await;
    let players = world.body.as_array().unwrap().clone();
    let holders: Vec<&serde_json::Value> = players
        .iter()
        .filter(|p| p["role"]["id"] == new_role.as_str())
        .collect();
    assert_eq!(
        holders.len(),
        2,
        "l'ancien et le nouveau Démon : {players:?}"
    );
    assert!(
        !players.iter().any(|p| p["role"]["id"] == old_role.as_str()),
        "le {old_role} existe encore"
    );
}

#[when(expr = "le conteur choisit à la place du rôle {string} le rôle {string}")]
async fn when_storyteller_chooses_for(
    world: &mut ApiWorld,
    actor_role: String,
    target_role: String,
) {
    let target = world.holder(&target_role).await;
    let target_id = world.player_id(&target);
    let night = world.night_state().await;
    let step_id = night["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["action_type"] == actor_role.as_str())
        .and_then(|s| s["id"].as_str())
        .expect("étape introuvable")
        .to_string();
    let uri = format!(
        "/api/games/{}/night/steps/{step_id}/resolve",
        world.game_id()
    );
    let payload = serde_json::json!({
        "decision": "Modified",
        "choice": { "target_id": target_id },
    });
    world
        .send_as("POST", &uri, Some("Conteur"), Some(payload))
        .await;
    assert_eq!(world.status, 204, "body : {}", world.body);
}

impl ApiWorld {
    async fn decide_mayor(&mut self, decision: &str) {
        let night = self.night_state().await;
        let step_id = night["steps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["action_type"] == "mayor_bounce")
            .and_then(|s| s["id"].as_str())
            .expect("pas de décision pour le Maire")
            .to_string();
        let uri = format!(
            "/api/games/{}/night/steps/{step_id}/resolve",
            self.game_id()
        );
        let payload = serde_json::json!({ "decision": decision });
        self.send_as("POST", &uri, Some("Conteur"), Some(payload))
            .await;
        assert_eq!(self.status, 204, "body : {}", self.body);
    }
}

#[when("le conteur laisse mourir le Maire")]
async fn when_mayor_dies(world: &mut ApiWorld) {
    world.decide_mayor("Accepted").await;
}

#[when("le conteur décide que personne ne meurt")]
async fn when_nobody_dies(world: &mut ApiWorld) {
    world.decide_mayor("Ignored").await;
}

#[then("la nuit attend la décision du conteur pour le Maire")]
async fn then_waits_mayor(world: &mut ApiWorld) {
    let night = world.night_state().await;
    assert_eq!(night["resolved"], false, "nuit : {night}");
    assert_eq!(night["waiting_count"], 0, "nuit : {night}");
    let step = night["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["action_type"] == "mayor_bounce")
        .cloned()
        .expect("pas de décision pour le Maire");
    assert_eq!(step["status"], "Received", "étape : {step}");
}
