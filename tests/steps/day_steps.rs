//! Steps de `day.feature` : conseil, nominations, votes et fin du jour.

use cucumber::{given, then, when};
use diesel_async::RunQueryDsl;

use super::world::ApiWorld;
use crate::common::test_pool;

impl ApiWorld {
    fn nomination_id(&self) -> String {
        self.nomination_id
            .clone()
            .expect("aucune nomination suivie")
    }

    async fn day(&mut self) -> serde_json::Value {
        let uri = format!("/api/games/{}/day", self.game_id());
        self.send_as("GET", &uri, Some("Conteur"), None).await;
        assert_eq!(self.status, 200, "body : {}", self.body);
        self.body.clone()
    }

    pub(super) async fn player(&mut self, pseudo: &str) -> serde_json::Value {
        let uri = format!("/api/games/{}/players", self.game_id());
        self.send_as("GET", &uri, Some("Conteur"), None).await;
        self.body
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["pseudo"] == pseudo)
            .expect("joueur introuvable")
            .clone()
    }

    async fn nominate(&mut self, actor: &str, nominee: &str, nominator: &str, suppress: bool) {
        let uri = format!("/api/games/{}/nominations", self.game_id());
        let payload = serde_json::json!({
            "nominee_id": self.player_id(nominee),
            "nominator_id": self.player_id(nominator),
            "suppress_abilities": suppress,
        });
        self.send_as("POST", &uri, Some(actor), Some(payload)).await;
        if self.status == 201 {
            self.nomination_id = self.body["nomination"]["id"].as_str().map(str::to_string);
        }
    }

    async fn vote(&mut self, pseudo: &str, is_yes: bool) {
        let uri = format!(
            "/api/games/{}/nominations/{}/vote",
            self.game_id(),
            self.nomination_id()
        );
        let payload = serde_json::json!({ "is_yes": is_yes });
        self.send_as("POST", &uri, Some(pseudo), Some(payload))
            .await;
    }

    /// Modifie directement la base (mise en place d'un scénario, sans passer par l'API).
    pub(super) async fn sql(&self, query: String) {
        let pool = test_pool().await;
        let mut conn = pool.get().await.expect("connexion de test");
        diesel::sql_query(query)
            .execute(&mut conn)
            .await
            .expect("requête de mise en place");
    }
}

// ---------------------------------------------------------------------------
// Mise en place
// ---------------------------------------------------------------------------

/// Donne un rôle réel au joueur (et l'équipe de ce rôle), quelle que soit la carte tirée.
#[given(expr = "{string} a le rôle {string}")]
async fn given_role(world: &mut ApiWorld, pseudo: String, role_id: String) {
    let player_id = world.player_id(&pseudo);
    world
        .sql(format!(
            "UPDATE game_players SET role_id = '{role_id}', shown_role_id = NULL, \
             current_alignment = (SELECT default_alignment FROM roles WHERE id = '{role_id}') \
             WHERE id = '{player_id}'"
        ))
        .await;
}

#[given(expr = "{string} est mort pendant la nuit")]
async fn given_dead(world: &mut ApiWorld, pseudo: String) {
    let player_id = world.player_id(&pseudo);
    world
        .sql(format!(
            "UPDATE game_players SET is_alive = FALSE WHERE id = '{player_id}'"
        ))
        .await;
}

// ---------------------------------------------------------------------------
// Actions
// ---------------------------------------------------------------------------

#[given(expr = "le conteur enregistre la nomination de {string} par {string}")]
#[when(expr = "le conteur enregistre la nomination de {string} par {string}")]
async fn when_nominate(world: &mut ApiWorld, nominee: String, nominator: String) {
    world.nominate("Conteur", &nominee, &nominator, false).await;
}

#[when(
    expr = "le conteur enregistre la nomination de {string} par {string} en neutralisant les capacités"
)]
async fn when_nominate_suppressed(world: &mut ApiWorld, nominee: String, nominator: String) {
    world.nominate("Conteur", &nominee, &nominator, true).await;
}

#[when(expr = "{string} enregistre la nomination de {string} par {string}")]
async fn when_player_nominates(
    world: &mut ApiWorld,
    actor: String,
    nominee: String,
    nominator: String,
) {
    world.nominate(&actor, &nominee, &nominator, false).await;
}

#[given("le conteur ouvre le vote")]
#[when("le conteur ouvre le vote")]
async fn when_open_vote(world: &mut ApiWorld) {
    let uri = format!(
        "/api/games/{}/nominations/{}/open-vote",
        world.game_id(),
        world.nomination_id()
    );
    world.send_as("POST", &uri, Some("Conteur"), None).await;
    assert_eq!(world.status, 204, "body : {}", world.body);
}

#[given("le conteur clôt le vote")]
#[when("le conteur clôt le vote")]
async fn when_close_vote(world: &mut ApiWorld) {
    let uri = format!(
        "/api/games/{}/nominations/{}/close-vote",
        world.game_id(),
        world.nomination_id()
    );
    world.send_as("POST", &uri, Some("Conteur"), None).await;
}

#[when("le conteur annule la nomination")]
async fn when_cancel(world: &mut ApiWorld) {
    let uri = format!(
        "/api/games/{}/nominations/{}",
        world.game_id(),
        world.nomination_id()
    );
    world.send_as("DELETE", &uri, Some("Conteur"), None).await;
}

#[given(expr = "{string} vote pour")]
#[when(expr = "{string} vote pour")]
async fn when_vote_yes(world: &mut ApiWorld, pseudo: String) {
    world.vote(&pseudo, true).await;
}

#[given(expr = "{string} vote contre")]
#[when(expr = "{string} vote contre")]
async fn when_vote_no(world: &mut ApiWorld, pseudo: String) {
    world.vote(&pseudo, false).await;
}

/// Rôle de façade (l'Espion, le Reclus…), posé directement en base pour la mise en place.
#[given(expr = "{string} passe pour le rôle {string}")]
async fn given_registered_as(world: &mut ApiWorld, pseudo: String, role_id: String) {
    let player_id = world.player_id(&pseudo);
    world
        .sql(format!(
            "UPDATE game_players SET registered_role_id = '{role_id}' WHERE id = '{player_id}'"
        ))
        .await;
}

/// `"Alice", "Bruno" votent pour`
#[given(regex = r"^(.+) votent pour$")]
async fn given_votes_yes(world: &mut ApiWorld, pseudos: String) {
    for pseudo in pseudos.split(',').map(|p| p.trim().trim_matches('"')) {
        world.vote(pseudo, true).await;
        assert_eq!(world.status, 204, "vote de {pseudo} : {}", world.body);
    }
}

#[given("le conteur termine le jour")]
#[when("le conteur termine le jour")]
async fn when_end_day(world: &mut ApiWorld) {
    let uri = format!("/api/games/{}/day/end", world.game_id());
    world
        .send_as("POST", &uri, Some("Conteur"), Some(serde_json::json!({})))
        .await;
}

#[when("le conteur termine le jour sans exécuter")]
async fn when_end_day_without_execution(world: &mut ApiWorld) {
    let uri = format!("/api/games/{}/day/end", world.game_id());
    let payload = serde_json::json!({ "execute": false });
    world
        .send_as("POST", &uri, Some("Conteur"), Some(payload))
        .await;
}

// ---------------------------------------------------------------------------
// Vérifications
// ---------------------------------------------------------------------------

#[then(expr = "le vote est clos avec {int} voix pour")]
async fn then_vote_closed(world: &mut ApiWorld, expected: i64) {
    let id = world.nomination_id();
    let day = world.day().await;
    let nomination = day["nominations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == id.as_str())
        .expect("nomination introuvable")
        .clone();
    assert_eq!(nomination["status"], "Closed", "nomination : {nomination}");
    assert_eq!(
        nomination["yes_count"], expected,
        "nomination : {nomination}"
    );
}

#[then(expr = "{string} est sur l'échafaud")]
async fn then_on_the_block(world: &mut ApiWorld, pseudo: String) {
    let expected = world.player_id(&pseudo);
    let day = world.day().await;
    assert_eq!(day["on_the_block"], expected.as_str(), "jour : {day}");
}

#[then(expr = "le seuil d'exécution est de {int} voix")]
async fn then_threshold(world: &mut ApiWorld, threshold: i64) {
    let day = world.day().await;
    assert_eq!(day["threshold"], threshold, "jour : {day}");
}

#[then("personne n'est sur l'échafaud")]
async fn then_nobody_on_the_block(world: &mut ApiWorld) {
    let day = world.day().await;
    assert!(day["on_the_block"].is_null(), "jour : {day}");
}

#[then(expr = "{string} n'a plus de vote fantôme")]
async fn then_no_ghost_vote(world: &mut ApiWorld, pseudo: String) {
    let player = world.player(&pseudo).await;
    assert_eq!(player["has_ghost_vote"], false, "joueur : {player}");
}

#[then(expr = "{string} a encore son vote fantôme")]
async fn then_ghost_vote(world: &mut ApiWorld, pseudo: String) {
    let player = world.player(&pseudo).await;
    assert_eq!(player["has_ghost_vote"], true, "joueur : {player}");
}

#[then(expr = "{string} est vivant")]
async fn then_alive(world: &mut ApiWorld, pseudo: String) {
    let player = world.player(&pseudo).await;
    assert_eq!(player["is_alive"], true, "joueur : {player}");
}

#[then(expr = "la Vierge a exécuté {string}")]
async fn then_virgin(world: &mut ApiWorld, pseudo: String) {
    let expected = world.player_id(&pseudo);
    assert_eq!(
        world.body["virgin"]["executed_player_id"],
        expected.as_str(),
        "body : {}",
        world.body
    );
}

#[then(expr = "le camp {string} a gagné")]
async fn then_winner(world: &mut ApiWorld, winner: String) {
    let uri = format!("/api/games/{}", world.game_id());
    world.send_as("GET", &uri, Some("Conteur"), None).await;
    assert_eq!(
        world.body["winner"],
        winner.as_str(),
        "body : {}",
        world.body
    );
}

#[given(expr = "le conteur note que {string} pourfend {string}")]
#[when(expr = "le conteur note que {string} pourfend {string}")]
async fn when_slay(world: &mut ApiWorld, shooter: String, target: String) {
    let uri = format!("/api/games/{}/day/slay", world.game_id());
    let payload = serde_json::json!({
        "shooter_id": world.player_id(&shooter),
        "target_id": world.player_id(&target),
    });
    world
        .send_as("POST", &uri, Some("Conteur"), Some(payload))
        .await;
}

#[then(expr = "le tir {word}")]
async fn then_slay_result(world: &mut ApiWorld, result: String) {
    let expected = match result.as_str() {
        "tue" => true,
        "échoue" => false,
        other => panic!("résultat inconnu : {other}"),
    };
    assert_eq!(world.body["target_died"], expected, "body : {}", world.body);
}
