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
