use std::collections::HashMap;

use axum::{
    Router,
    body::Body,
    http::{Request, header},
};
use cucumber::{World, given, then, when};
use tower::ServiceExt;

use crate::common::{clean_db, get_test_app, seed_user_and_login};

const PASSWORD: &str = "securepass";

// ---------------------------------------------------------------------------
// World
// ---------------------------------------------------------------------------

#[derive(Debug, World)]
#[world(init = Self::new)]
pub struct GameWorld {
    app: Router,
    /// Access tokens indexés par pseudo
    tokens: HashMap<String, String>,
    /// Partie du scénario
    game_id: Option<String>,
    room_code: Option<String>,
    /// Id de joueur obtenu au premier `join`, indexé par pseudo
    player_ids: HashMap<String, String>,
    /// Étape de nuit suivie par le scénario
    step_id: Option<String>,
    /// Dernier code HTTP reçu
    status: u16,
    /// Dernier body JSON reçu
    body: serde_json::Value,
}

impl GameWorld {
    async fn new() -> Self {
        Self {
            app: get_test_app().await.clone(),
            tokens: HashMap::new(),
            game_id: None,
            room_code: None,
            player_ids: HashMap::new(),
            step_id: None,
            status: 0,
            body: serde_json::Value::Null,
        }
    }

    fn token(&self, pseudo: &str) -> String {
        self.tokens.get(pseudo).cloned().unwrap_or_else(|| {
            panic!("Compte {pseudo} inconnu — ajoute-le dans « les comptes … existent »")
        })
    }

    fn game_id(&self) -> String {
        self.game_id.clone().expect("Aucune partie créée")
    }

    fn room_code(&self) -> String {
        self.room_code.clone().expect("Aucune partie créée")
    }

    /// Envoie une requête, avec le token du compte si `pseudo` est fourni.
    async fn send(
        &mut self,
        method: &str,
        uri: &str,
        pseudo: Option<&str>,
        payload: Option<serde_json::Value>,
    ) {
        let mut builder = Request::builder().method(method).uri(uri);
        if let Some(pseudo) = pseudo {
            builder = builder.header(
                header::AUTHORIZATION,
                format!("Bearer {}", self.token(pseudo)),
            );
        }
        let body = match payload {
            Some(json) => {
                builder = builder.header(header::CONTENT_TYPE, "application/json");
                Body::from(json.to_string())
            }
            None => Body::empty(),
        };

        let response = self
            .app
            .clone()
            .oneshot(builder.body(body).unwrap())
            .await
            .unwrap();
        self.status = response.status().as_u16();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        self.body = if bytes.is_empty() {
            serde_json::Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null)
        };
    }

    async fn join_with_code(&mut self, pseudo: &str, room_code: &str) {
        let payload = serde_json::json!({ "room_code": room_code });
        self.send("POST", "/api/games/join", Some(pseudo), Some(payload))
            .await;

        // Mémorise la place obtenue au premier join réussi
        if self.status == 200
            && let Some(player_id) = self.body["player_id"].as_str()
        {
            self.player_ids
                .entry(pseudo.to_string())
                .or_insert_with(|| player_id.to_string());
        }
    }
}

// ---------------------------------------------------------------------------
// Given — mise en place
// ---------------------------------------------------------------------------

/// Vide les tables plutôt que rejouer les migrations (voir `clean_db`).
#[given("la base de données est réinitialisée")]
async fn reset_database(_world: &mut GameWorld) {
    clean_db();
}

/// Crée et connecte chaque compte de la liste : `"Alice", "Bruno"`.
#[given(regex = r"^les comptes (.+) existent$")]
async fn given_accounts(world: &mut GameWorld, list: String) {
    for pseudo in list.split(',').map(|p| p.trim().trim_matches('"')) {
        let token = seed_user_and_login(&world.app, pseudo, PASSWORD).await;
        world.tokens.insert(pseudo.to_string(), token);
    }
}

#[given(expr = "{string} a créé une partie de {int} joueurs")]
async fn given_game_created(world: &mut GameWorld, pseudo: String, player_count: i32) {
    let payload = serde_json::json!({
        "script_id": "trouble_brewing",
        "player_count": player_count,
    });
    world
        .send("POST", "/api/games", Some(&pseudo), Some(payload))
        .await;
    assert_eq!(world.status, 201, "création de partie : {}", world.body);
    world.game_id = world.body["id"].as_str().map(str::to_string);
    world.room_code = world.body["room_code"].as_str().map(str::to_string);
}

/// Le conteur passe la partie en distribution (le lancement réel arrive à l'étape 5 du plan).
#[given("la partie est lancée")]
async fn given_game_started(world: &mut GameWorld) {
    let uri = format!("/api/games/{}", world.game_id());
    let payload = serde_json::json!({ "status": "Distribution" });
    world
        .send("PUT", &uri, Some("Conteur"), Some(payload))
        .await;
    assert_eq!(world.status, 200, "lancement : {}", world.body);
}

// ---------------------------------------------------------------------------
// When — rejoindre
// ---------------------------------------------------------------------------

#[given(expr = "{string} rejoint la partie")]
#[when(expr = "{string} rejoint la partie")]
async fn when_join(world: &mut GameWorld, pseudo: String) {
    let code = world.room_code();
    world.join_with_code(&pseudo, &code).await;
}

#[when(expr = "{string} rejoint la partie avec le code en minuscules")]
async fn when_join_lowercase(world: &mut GameWorld, pseudo: String) {
    let code = format!("  {}  ", world.room_code().to_lowercase());
    world.join_with_code(&pseudo, &code).await;
}

#[when(expr = "{string} rejoint la partie avec le code {string}")]
async fn when_join_with_code(world: &mut GameWorld, pseudo: String, code: String) {
    world.join_with_code(&pseudo, &code).await;
}

#[when("un visiteur sans compte rejoint la partie")]
async fn when_join_anonymous(world: &mut GameWorld) {
    let payload = serde_json::json!({ "room_code": world.room_code() });
    world
        .send("POST", "/api/games/join", None, Some(payload))
        .await;
}

// ---------------------------------------------------------------------------
// When — consulter, quitter, exclure
// ---------------------------------------------------------------------------

#[when(expr = "{string} consulte la partie")]
async fn when_get_game(world: &mut GameWorld, pseudo: String) {
    let uri = format!("/api/games/{}", world.game_id());
    world.send("GET", &uri, Some(&pseudo), None).await;
}

#[when(expr = "{string} liste les joueurs")]
async fn when_list_players(world: &mut GameWorld, pseudo: String) {
    let uri = format!("/api/games/{}/players", world.game_id());
    world.send("GET", &uri, Some(&pseudo), None).await;
}

#[when(expr = "{string} liste ses parties")]
async fn when_list_games(world: &mut GameWorld, pseudo: String) {
    world.send("GET", "/api/games", Some(&pseudo), None).await;
}

#[when(expr = "{string} quitte la partie")]
async fn when_leave(world: &mut GameWorld, pseudo: String) {
    let uri = format!("/api/games/{}/leave", world.game_id());
    world.send("POST", &uri, Some(&pseudo), None).await;
}

#[when(expr = "{string} exclut {string}")]
async fn when_kick(world: &mut GameWorld, actor: String, target: String) {
    let player_id = world
        .player_ids
        .get(&target)
        .cloned()
        .unwrap_or_else(|| panic!("{target} n'a pas rejoint la partie"));
    let uri = format!("/api/games/{}/players/{player_id}", world.game_id());
    world.send("DELETE", &uri, Some(&actor), None).await;
}

// ---------------------------------------------------------------------------
// Then
// ---------------------------------------------------------------------------

#[then(expr = "le statut de la réponse est {int}")]
async fn then_status_is(world: &mut GameWorld, expected: u16) {
    assert_eq!(
        world.status, expected,
        "statut inattendu, body : {}",
        world.body
    );
}

#[then(regex = r"^la réponse contient (\d+) (?:joueurs?|parties?)$")]
async fn then_list_len(world: &mut GameWorld, expected: usize) {
    let items = world
        .body
        .as_array()
        .expect("la réponse n'est pas une liste");
    assert_eq!(items.len(), expected, "body : {}", world.body);
}

#[then(expr = "la liste des joueurs contient {string}")]
async fn then_players_contain(world: &mut GameWorld, pseudo: String) {
    let items = world
        .body
        .as_array()
        .expect("la réponse n'est pas une liste");
    assert!(
        items.iter().any(|p| p["pseudo"] == pseudo.as_str()),
        "{pseudo} absent de {}",
        world.body
    );
}

#[then("aucun joueur n'expose de rôle")]
async fn then_no_role_exposed(world: &mut GameWorld) {
    let items = world
        .body
        .as_array()
        .expect("la réponse n'est pas une liste");
    for player in items {
        for secret in [
            "role_id",
            "shown_role_id",
            "current_alignment",
            "pick_order",
        ] {
            assert!(
                player.get(secret).is_none(),
                "le champ secret {secret} est exposé : {player}"
            );
        }
    }
}

#[then(expr = "{string} a retrouvé sa place")]
async fn then_same_seat(world: &mut GameWorld, pseudo: String) {
    let expected = world
        .player_ids
        .get(&pseudo)
        .cloned()
        .unwrap_or_else(|| panic!("{pseudo} n'a jamais rejoint la partie"));
    assert_eq!(
        world.body["player_id"].as_str(),
        Some(expected.as_str()),
        "body : {}",
        world.body
    );
}

// ---------------------------------------------------------------------------
// Lancement et distribution
// ---------------------------------------------------------------------------

impl GameWorld {
    /// État de la distribution vu par le conteur.
    async fn storyteller_cards(&mut self) -> serde_json::Value {
        let uri = format!("/api/games/{}/cards", self.game_id());
        self.send("GET", &uri, Some("Conteur"), None).await;
        assert_eq!(self.status, 200, "cartes : {}", self.body);
        self.body.clone()
    }

    /// Pseudo d'un joueur à partir de son id.
    fn pseudo_of(&self, player_id: &str) -> String {
        self.player_ids
            .iter()
            .find(|(_, id)| id.as_str() == player_id)
            .map(|(pseudo, _)| pseudo.clone())
            .unwrap_or_else(|| panic!("joueur {player_id} inconnu"))
    }

    /// Joueur dont c'est le tour, d'après les cartes vues par le conteur.
    fn current_picker(cards: &serde_json::Value) -> String {
        cards["current_picker_id"]
            .as_str()
            .expect("personne n'a la main")
            .to_string()
    }

    async fn pick(&mut self, pseudo: &str, position: i64, player_id: Option<&str>) {
        let uri = format!("/api/games/{}/cards/{position}/pick", self.game_id());
        let payload = match player_id {
            Some(id) => serde_json::json!({ "player_id": id }),
            None => serde_json::json!({}),
        };
        self.send("POST", &uri, Some(pseudo), Some(payload)).await;
    }
}

fn find_position(cards: &serde_json::Value, picked: bool) -> i64 {
    cards["cards"]
        .as_array()
        .expect("pas de cartes")
        .iter()
        .find(|c| c["picked_by"].is_null() != picked)
        .and_then(|c| c["position"].as_i64())
        .expect("aucune carte correspondante")
}

#[given(regex = r"^(.+) rejoignent la partie$")]
async fn given_many_join(world: &mut GameWorld, list: String) {
    for pseudo in list.split(',').map(|p| p.trim().trim_matches('"')) {
        let code = world.room_code();
        world.join_with_code(pseudo, &code).await;
        assert_eq!(world.status, 200, "{pseudo} rejoint : {}", world.body);
    }
}

#[given(expr = "{string} a lancé la partie")]
#[when(expr = "{string} lance la partie")]
async fn when_start(world: &mut GameWorld, pseudo: String) {
    let uri = format!("/api/games/{}/start", world.game_id());
    world.send("POST", &uri, Some(&pseudo), None).await;
}

#[when(expr = "{string} remplit la table avec les comptes de test")]
async fn when_dev_fill(world: &mut GameWorld, pseudo: String) {
    let uri = format!("/api/games/{}/dev/fill", world.game_id());
    world.send("POST", &uri, Some(&pseudo), None).await;
}

#[when(expr = "{string} consulte les cartes")]
async fn when_get_cards(world: &mut GameWorld, pseudo: String) {
    let uri = format!("/api/games/{}/cards", world.game_id());
    world.send("GET", &uri, Some(&pseudo), None).await;
}

#[given("le joueur dont c'est le tour choisit une carte libre")]
#[when("le joueur dont c'est le tour choisit une carte libre")]
async fn when_current_picks(world: &mut GameWorld) {
    let cards = world.storyteller_cards().await;
    let pseudo = world.pseudo_of(&GameWorld::current_picker(&cards));
    world
        .pick(&pseudo, find_position(&cards, false), None)
        .await;
}

#[when("un joueur qui n'a pas la main choisit une carte libre")]
async fn when_other_picks(world: &mut GameWorld) {
    let cards = world.storyteller_cards().await;
    let current = GameWorld::current_picker(&cards);
    let other = world
        .player_ids
        .iter()
        .find(|(_, id)| **id != current)
        .map(|(pseudo, _)| pseudo.clone())
        .expect("aucun autre joueur");
    world.pick(&other, find_position(&cards, false), None).await;
}

#[when("le joueur dont c'est le tour choisit une carte déjà prise")]
async fn when_current_picks_taken(world: &mut GameWorld) {
    let cards = world.storyteller_cards().await;
    let pseudo = world.pseudo_of(&GameWorld::current_picker(&cards));
    world.pick(&pseudo, find_position(&cards, true), None).await;
}

#[when("le conteur choisit une carte pour le joueur dont c'est le tour")]
async fn when_storyteller_picks(world: &mut GameWorld) {
    let cards = world.storyteller_cards().await;
    let current = GameWorld::current_picker(&cards);
    world
        .pick("Conteur", find_position(&cards, false), Some(&current))
        .await;
}

#[given("toutes les cartes sont choisies")]
#[when("toutes les cartes sont choisies")]
async fn when_all_pick(world: &mut GameWorld) {
    loop {
        let cards = world.storyteller_cards().await;
        let Some(current) = cards["current_picker_id"].as_str().map(str::to_string) else {
            break;
        };
        let pseudo = world.pseudo_of(&current);
        world
            .pick(&pseudo, find_position(&cards, false), None)
            .await;
        assert_eq!(world.status, 200, "choix : {}", world.body);
    }
}

#[then(expr = "la partie est en {string}")]
async fn then_game_status(world: &mut GameWorld, expected: String) {
    let uri = format!("/api/games/{}", world.game_id());
    world.send("GET", &uri, Some("Conteur"), None).await;
    assert_eq!(
        world.body["status"],
        expected.as_str(),
        "body : {}",
        world.body
    );
}

#[then(expr = "il y a {int} cartes face cachée")]
async fn then_card_count(world: &mut GameWorld, expected: usize) {
    let cards = world.body["cards"].as_array().expect("pas de cartes");
    assert_eq!(cards.len(), expected, "body : {}", world.body);
}

#[then("aucune carte n'expose de rôle")]
async fn then_cards_hide_roles(world: &mut GameWorld) {
    for card in world.body["cards"].as_array().expect("pas de cartes") {
        assert!(card.get("role").is_none(), "rôle exposé : {card}");
        assert!(card.get("shown_role").is_none(), "rôle exposé : {card}");
    }
}

#[then("chaque carte montre son rôle")]
async fn then_cards_show_roles(world: &mut GameWorld) {
    for card in world.body["cards"].as_array().expect("pas de cartes") {
        assert!(card["role"]["id"].is_string(), "rôle absent : {card}");
    }
}

#[then("la réponse donne le rôle choisi")]
async fn then_pick_gives_role(world: &mut GameWorld) {
    assert!(
        world.body["role"]["name"].is_string(),
        "body : {}",
        world.body
    );
}

#[then(expr = "{string} voit son rôle")]
async fn then_sees_own_role(world: &mut GameWorld, pseudo: String) {
    let uri = format!("/api/games/{}/cards", world.game_id());
    world.send("GET", &uri, Some(&pseudo), None).await;
    assert!(
        world.body["my_role"]["id"].is_string(),
        "body : {}",
        world.body
    );
}

// ---------------------------------------------------------------------------
// Nuit
// ---------------------------------------------------------------------------

impl GameWorld {
    fn player_id(&self, pseudo: &str) -> String {
        self.player_ids
            .get(pseudo)
            .cloned()
            .unwrap_or_else(|| panic!("{pseudo} n'a pas rejoint la partie"))
    }

    fn step_id(&self) -> String {
        self.step_id.clone().expect("aucune étape suivie")
    }

    /// Nuit vue par le conteur.
    async fn night(&mut self) -> serde_json::Value {
        let uri = format!("/api/games/{}/night", self.game_id());
        self.send("GET", &uri, Some("Conteur"), None).await;
        assert_eq!(self.status, 200, "nuit : {}", self.body);
        self.body.clone()
    }

    async fn step_action(&mut self, action: &str, payload: Option<serde_json::Value>) {
        let uri = format!(
            "/api/games/{}/night/steps/{}/{action}",
            self.game_id(),
            self.step_id()
        );
        self.send("POST", &uri, Some("Conteur"), payload).await;
    }
}

#[when(expr = "{string} consulte la nuit")]
async fn when_get_night(world: &mut GameWorld, pseudo: String) {
    let uri = format!("/api/games/{}/night", world.game_id());
    world.send("GET", &uri, Some(&pseudo), None).await;
}

#[then("les étapes suivent l'ordre du script")]
async fn then_steps_ordered(world: &mut GameWorld) {
    let steps = world.body["steps"].as_array().expect("pas d'étapes");
    assert!(!steps.is_empty(), "nuit sans étape : {}", world.body);
    for (index, step) in steps.iter().enumerate() {
        assert_eq!(
            step["step_order"],
            index as i64 + 1,
            "ordre : {}",
            world.body
        );
        assert_eq!(step["status"], "Pending", "statut : {step}");
    }
}

/// Étape ajoutée par le conteur, réveillant un joueur précis avec un gabarit connu.
#[given(expr = "le conteur ajoute une étape {string} pour {string}")]
async fn given_custom_step(world: &mut GameWorld, kind: String, pseudo: String) {
    let uri = format!("/api/games/{}/night/steps", world.game_id());
    let payload = serde_json::json!({
        "actor_id": world.player_id(&pseudo),
        "action_kind": kind,
    });
    world
        .send("POST", &uri, Some("Conteur"), Some(payload))
        .await;
    assert_eq!(world.status, 204, "ajout d'étape : {}", world.body);
    let night = world.night().await;
    let last = night["steps"].as_array().unwrap().last().unwrap().clone();
    world.step_id = last["id"].as_str().map(str::to_string);
}

#[given("le conteur active cette étape")]
#[when("le conteur active cette étape")]
async fn when_activate(world: &mut GameWorld) {
    world.step_action("activate", None).await;
}

#[when("le conteur passe cette étape")]
async fn when_skip(world: &mut GameWorld) {
    world.step_action("skip", None).await;
}

#[when("le conteur accepte le choix")]
async fn when_accept(world: &mut GameWorld) {
    let payload = serde_json::json!({ "decision": "Accepted" });
    world.step_action("resolve", Some(payload)).await;
}

#[when(expr = "le conteur remplace le choix par {string}")]
async fn when_modify(world: &mut GameWorld, pseudo: String) {
    let payload = serde_json::json!({
        "decision": "Modified",
        "choice": { "target_id": world.player_id(&pseudo) },
        "note": "Empoisonné",
    });
    world.step_action("resolve", Some(payload)).await;
}

#[then(expr = "l'étape est {string}")]
async fn then_step_status(world: &mut GameWorld, expected: String) {
    let id = world.step_id();
    let night = world.night().await;
    let step = night["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == id.as_str())
        .expect("étape introuvable")
        .clone();
    assert_eq!(step["status"], expected.as_str(), "étape : {step}");
}

#[then(expr = "l'étape désigne {string}")]
async fn then_step_target(world: &mut GameWorld, pseudo: String) {
    let id = world.step_id();
    let expected = world.player_id(&pseudo);
    let night = world.night().await;
    let step = night["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == id.as_str())
        .expect("étape introuvable")
        .clone();
    assert_eq!(step["target_id"], expected.as_str(), "étape : {step}");
}

#[when(expr = "{string} consulte sa demande")]
async fn when_get_prompt(world: &mut GameWorld, pseudo: String) {
    let uri = format!("/api/games/{}/night/prompt", world.game_id());
    world.send("GET", &uri, Some(&pseudo), None).await;
}

#[then(expr = "la demande attend {string}")]
async fn then_prompt_kind(world: &mut GameWorld, kind: String) {
    assert_eq!(
        world.body["prompt"]["action_kind"],
        kind.as_str(),
        "body : {}",
        world.body
    );
}

#[then("il n'y a aucune demande")]
async fn then_no_prompt(world: &mut GameWorld) {
    assert_eq!(world.status, 200, "body : {}", world.body);
    assert!(world.body["prompt"].is_null(), "body : {}", world.body);
}

#[given(expr = "{string} désigne {string}")]
#[when(expr = "{string} désigne {string}")]
async fn when_respond_one(world: &mut GameWorld, pseudo: String, target: String) {
    let uri = format!("/api/games/{}/night/prompt/respond", world.game_id());
    let payload = serde_json::json!({ "target_id": world.player_id(&target) });
    world.send("POST", &uri, Some(&pseudo), Some(payload)).await;
}

#[when(expr = "{string} désigne {string} et {string}")]
async fn when_respond_two(world: &mut GameWorld, pseudo: String, first: String, second: String) {
    let uri = format!("/api/games/{}/night/prompt/respond", world.game_id());
    let payload = serde_json::json!({
        "target_id": world.player_id(&first),
        "second_target_id": world.player_id(&second),
    });
    world.send("POST", &uri, Some(&pseudo), Some(payload)).await;
}

#[when(expr = "le conteur envoie le message {string} à {string}")]
async fn when_send_message(world: &mut GameWorld, content: String, pseudo: String) {
    let uri = format!(
        "/api/games/{}/players/{}/messages",
        world.game_id(),
        world.player_id(&pseudo)
    );
    let payload = serde_json::json!({ "kind": "Text", "content": content });
    world
        .send("POST", &uri, Some("Conteur"), Some(payload))
        .await;
}

#[when(expr = "{string} lit ses messages")]
async fn when_get_messages(world: &mut GameWorld, pseudo: String) {
    let uri = format!("/api/games/{}/messages", world.game_id());
    world.send("GET", &uri, Some(&pseudo), None).await;
}

#[then(regex = r"^la réponse contient (\d+) messages?$")]
async fn then_message_count(world: &mut GameWorld, expected: usize) {
    let items = world
        .body
        .as_array()
        .expect("la réponse n'est pas une liste");
    assert_eq!(items.len(), expected, "body : {}", world.body);
}

#[when("le conteur termine la nuit sans mort")]
async fn when_end_night_no_death(world: &mut GameWorld) {
    let uri = format!("/api/games/{}/night/end", world.game_id());
    let payload = serde_json::json!({ "deaths": [] });
    world
        .send("POST", &uri, Some("Conteur"), Some(payload))
        .await;
}

#[given(expr = "le conteur termine la nuit avec la mort de {string}")]
#[when(expr = "le conteur termine la nuit avec la mort de {string}")]
async fn when_end_night_with_death(world: &mut GameWorld, pseudo: String) {
    let uri = format!("/api/games/{}/night/end", world.game_id());
    let payload = serde_json::json!({ "deaths": [world.player_id(&pseudo)] });
    world
        .send("POST", &uri, Some("Conteur"), Some(payload))
        .await;
}

#[when("le conteur fait tomber la nuit")]
async fn when_start_night(world: &mut GameWorld) {
    let uri = format!("/api/games/{}/night/start", world.game_id());
    world.send("POST", &uri, Some("Conteur"), None).await;
}

#[then(expr = "{string} est mort")]
async fn then_player_dead(world: &mut GameWorld, pseudo: String) {
    let uri = format!("/api/games/{}/players", world.game_id());
    world.send("GET", &uri, Some("Conteur"), None).await;
    let player = world
        .body
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["pseudo"] == pseudo.as_str())
        .expect("joueur introuvable")
        .clone();
    assert_eq!(player["is_alive"], false, "joueur : {player}");
}

#[then(expr = "la partie est à la manche {int}")]
async fn then_round(world: &mut GameWorld, expected: i64) {
    let uri = format!("/api/games/{}", world.game_id());
    world.send("GET", &uri, Some("Conteur"), None).await;
    assert_eq!(
        world.body["current_round"], expected,
        "body : {}",
        world.body
    );
}
