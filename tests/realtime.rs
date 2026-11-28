//! WebSocket temps réel, de bout en bout : vrai serveur TCP + client `tokio-tungstenite`.
//!
//! Requiert `DATABASE_TEST_URL`. Les comptes ont des pseudos uniques : aucun nettoyage de la base.

#[allow(dead_code)] // seuls quelques helpers de `common` sont utilisés ici
mod common;

use std::net::SocketAddr;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};
use tower::ServiceExt;

type Client = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Le même router sert les appels REST (`oneshot`) et le WebSocket (TCP) : un seul hub.
async fn start() -> (Router, SocketAddr) {
    start_with(common::test_state().await).await
}

async fn start_with(state: botc::common::state::AppState) -> (Router, SocketAddr) {
    let app = botc::app::build_app(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let served = app.clone();
    tokio::spawn(async move {
        axum::serve(
            listener,
            served.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .unwrap();
    });
    (app, addr)
}

async fn call(app: &Router, method: Method, uri: &str, token: Option<&str>, body: Value) -> Value {
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
    if let Some(token) = token {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    assert!(status.is_success(), "{uri} : {status} {value}");
    value
}

/// Inscrit et connecte un compte au pseudo unique ; renvoie son token d'accès.
async fn account(app: &Router, prefix: &str) -> String {
    let pseudo = format!(
        "{prefix}{}",
        &uuid::Uuid::new_v4().simple().to_string()[..8]
    );
    let credentials = json!({ "pseudo": pseudo, "password": "securepass" });
    call(
        app,
        Method::POST,
        "/api/auth/register",
        None,
        credentials.clone(),
    )
    .await;
    let login = call(app, Method::POST, "/api/auth/login", None, credentials).await;
    login["access_token"].as_str().unwrap().to_string()
}

/// Partie créée par `storyteller` : (id, code).
async fn game(app: &Router, storyteller: &str) -> (String, String) {
    let body = json!({ "script_id": "trouble_brewing", "player_count": 5 });
    let game = call(app, Method::POST, "/api/games", Some(storyteller), body).await;
    (
        game["id"].as_str().unwrap().to_string(),
        game["room_code"].as_str().unwrap().to_string(),
    )
}

async fn connect(addr: SocketAddr, token: &str, game_id: &str) -> Client {
    let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/api/ws"))
        .await
        .unwrap();
    let hello = json!({ "type": "hello", "token": token, "game_id": game_id });
    ws.send(Message::text(hello.to_string())).await.unwrap();
    ws
}

/// Prochain message JSON du serveur (pings ignorés), en 5 secondes au plus.
async fn next(ws: &mut Client) -> Value {
    loop {
        let message = tokio::time::timeout(Duration::from_secs(5), ws.next())
            .await
            .expect("aucun message du serveur")
            .expect("connexion fermée")
            .unwrap();
        if let Message::Text(text) = message {
            return serde_json::from_str(text.as_str()).unwrap();
        }
    }
}

/// Vérifie qu'aucun signal n'arrive pendant un court instant.
async fn assert_silent(ws: &mut Client) {
    let waited = tokio::time::timeout(Duration::from_millis(300), ws.next()).await;
    assert!(waited.is_err(), "message inattendu : {waited:?}");
}

#[tokio::test]
async fn members_are_told_when_the_game_changes() {
    let (app, addr) = start().await;
    let storyteller = account(&app, "conteur").await;
    let (game_id, room_code) = game(&app, &storyteller).await;

    let mut ws = connect(addr, &storyteller, &game_id).await;
    assert_eq!(
        next(&mut ws).await,
        json!({ "type": "subscribed", "game_id": game_id })
    );

    // Rejoindre : route sans id de partie, publiée par son handler
    let player = account(&app, "joueur").await;
    let join = json!({ "room_code": room_code });
    call(&app, Method::POST, "/api/games/join", Some(&player), join).await;
    assert_eq!(
        next(&mut ws).await,
        json!({ "type": "game_changed", "game_id": game_id })
    );

    // Une lecture ne change rien
    call(
        &app,
        Method::GET,
        &format!("/api/games/{game_id}/players"),
        Some(&storyteller),
        Value::Null,
    )
    .await;
    assert_silent(&mut ws).await;

    // Quitter : publiée par la couche HTTP (id dans le chemin)
    call(
        &app,
        Method::POST,
        &format!("/api/games/{game_id}/leave"),
        Some(&player),
        Value::Null,
    )
    .await;
    assert_eq!(
        next(&mut ws).await,
        json!({ "type": "game_changed", "game_id": game_id })
    );
}

#[tokio::test]
async fn other_games_stay_silent() {
    let (app, addr) = start().await;
    let storyteller = account(&app, "conteur").await;
    let (watched, _) = game(&app, &storyteller).await;
    let (_, other_code) = game(&app, &storyteller).await;

    let mut ws = connect(addr, &storyteller, &watched).await;
    next(&mut ws).await;

    let player = account(&app, "joueur").await;
    let join = json!({ "room_code": other_code });
    call(&app, Method::POST, "/api/games/join", Some(&player), join).await;
    assert_silent(&mut ws).await;
}

#[tokio::test]
async fn a_bad_token_is_refused() {
    let (app, addr) = start().await;
    let storyteller = account(&app, "conteur").await;
    let (game_id, _) = game(&app, &storyteller).await;

    let mut ws = connect(addr, "pas-un-token", &game_id).await;
    assert_eq!(
        next(&mut ws).await,
        json!({ "type": "error", "code": "INVALID_TOKEN" })
    );
}

#[tokio::test]
async fn a_stranger_cannot_follow_the_game() {
    let (app, addr) = start().await;
    let storyteller = account(&app, "conteur").await;
    let (game_id, _) = game(&app, &storyteller).await;
    let stranger = account(&app, "intrus").await;

    let mut ws = connect(addr, &stranger, &game_id).await;
    assert_eq!(
        next(&mut ws).await,
        json!({ "type": "error", "code": "GAME_NOT_FOUND" })
    );
}

#[tokio::test]
async fn the_request_timeout_does_not_cut_an_open_connection() {
    // Le WebSocket est servi avec un délai de requête très court, qui ne doit concerner que la
    // poignée de main ; les appels REST passent par un router au délai normal, sur le même hub
    let state = common::test_state().await;
    let mut short = state.clone();
    let mut config = (*state.config).clone();
    config.http.request_timeout = Duration::from_millis(300);
    short.config = std::sync::Arc::new(config);
    let (_, addr) = start_with(short).await;
    let app = botc::app::build_app(state);

    let storyteller = account(&app, "conteur").await;
    let (game_id, room_code) = game(&app, &storyteller).await;
    let player = account(&app, "joueur").await;

    let mut ws = connect(addr, &storyteller, &game_id).await;
    next(&mut ws).await;
    tokio::time::sleep(Duration::from_secs(1)).await;

    let join = json!({ "room_code": room_code });
    call(&app, Method::POST, "/api/games/join", Some(&player), join).await;
    assert_eq!(
        next(&mut ws).await,
        json!({ "type": "game_changed", "game_id": game_id })
    );
}

#[tokio::test]
async fn the_table_sees_when_the_storyteller_connects_and_leaves() {
    let (app, addr) = start().await;
    let storyteller = account(&app, "conteur").await;
    let (game_id, room_code) = game(&app, &storyteller).await;
    let player = account(&app, "joueur").await;
    let join = json!({ "room_code": room_code });
    call(&app, Method::POST, "/api/games/join", Some(&player), join).await;
    let game_uri = format!("/api/games/{game_id}");
    let changed = json!({ "type": "game_changed", "game_id": game_id });

    let mut player_ws = connect(addr, &player, &game_id).await;
    next(&mut player_ws).await;
    let seen = call(&app, Method::GET, &game_uri, Some(&player), Value::Null).await;
    assert_eq!(seen["storyteller_online"], false);

    // Le conteur ouvre son écran : la table est prévenue
    let mut storyteller_ws = connect(addr, &storyteller, &game_id).await;
    assert_eq!(next(&mut storyteller_ws).await["type"], "subscribed");
    assert_eq!(next(&mut player_ws).await, changed);
    let seen = call(&app, Method::GET, &game_uri, Some(&player), Value::Null).await;
    assert_eq!(seen["storyteller_online"], true);

    // Le conteur ne reçoit pas son propre signal de présence
    assert_silent(&mut storyteller_ws).await;

    // Il ferme son écran : la table est prévenue
    storyteller_ws.close(None).await.unwrap();
    assert_eq!(next(&mut player_ws).await, changed);
    let seen = call(&app, Method::GET, &game_uri, Some(&player), Value::Null).await;
    assert_eq!(seen["storyteller_online"], false);
}

/// Le serveur a fermé la connexion sans message d'erreur (le client se reconnecte de lui-même).
async fn assert_closed_quietly(ws: &mut Client) {
    loop {
        match tokio::time::timeout(Duration::from_secs(5), ws.next())
            .await
            .expect("la connexion reste ouverte")
        {
            None | Some(Ok(Message::Close(_))) | Some(Err(_)) => return,
            Some(Ok(Message::Text(text))) => panic!("message inattendu : {text}"),
            Some(Ok(_)) => {}
        }
    }
}

/// Partie de `storyteller` rejointe par `player` : (id de la partie, id du joueur).
async fn joined(app: &Router, storyteller: &str, player: &str) -> (String, String) {
    let (game_id, room_code) = game(app, storyteller).await;
    let join = json!({ "room_code": room_code });
    let joined = call(app, Method::POST, "/api/games/join", Some(player), join).await;
    (game_id, joined["player_id"].as_str().unwrap().to_string())
}

#[tokio::test]
async fn a_players_presence_is_only_shown_to_the_storyteller() {
    let (app, addr) = start().await;
    let storyteller = account(&app, "conteur").await;
    let (alice, bruno) = (account(&app, "alice").await, account(&app, "bruno").await);
    let (game_id, _) = joined(&app, &storyteller, &alice).await;
    let room_code = call(
        &app,
        Method::GET,
        &format!("/api/games/{game_id}"),
        Some(&storyteller),
        Value::Null,
    )
    .await["room_code"]
        .clone();
    let join = json!({ "room_code": room_code });
    call(&app, Method::POST, "/api/games/join", Some(&bruno), join).await;

    let mut storyteller_ws = connect(addr, &storyteller, &game_id).await;
    next(&mut storyteller_ws).await;
    let mut alice_ws = connect(addr, &alice, &game_id).await;
    next(&mut alice_ws).await;
    // Alice en ligne : le conteur le voit
    assert_eq!(next(&mut storyteller_ws).await["type"], "game_changed");

    // Bruno allume son téléphone : seul le conteur est prévenu, pas Alice
    let mut bruno_ws = connect(addr, &bruno, &game_id).await;
    next(&mut bruno_ws).await;
    assert_eq!(next(&mut storyteller_ws).await["type"], "game_changed");
    assert_silent(&mut alice_ws).await;
}

#[tokio::test]
async fn a_removed_player_loses_the_connection() {
    let (app, addr) = start().await;
    let storyteller = account(&app, "conteur").await;
    let player = account(&app, "joueur").await;
    let (game_id, player_id) = joined(&app, &storyteller, &player).await;

    let mut ws = connect(addr, &player, &game_id).await;
    next(&mut ws).await;

    let kick = format!("/api/games/{game_id}/players/{player_id}");
    call(&app, Method::DELETE, &kick, Some(&storyteller), Value::Null).await;
    assert_eq!(
        next(&mut ws).await,
        json!({ "type": "error", "code": "GAME_NOT_FOUND" })
    );
}

#[tokio::test]
async fn handing_over_the_table_closes_the_old_storytellers_screens() {
    let (app, addr) = start().await;
    let storyteller = account(&app, "conteur").await;
    let player = account(&app, "joueur").await;
    let (game_id, player_id) = joined(&app, &storyteller, &player).await;

    let mut storyteller_ws = connect(addr, &storyteller, &game_id).await;
    next(&mut storyteller_ws).await;
    let mut player_ws = connect(addr, &player, &game_id).await;
    next(&mut player_ws).await;
    next(&mut storyteller_ws).await; // présence du joueur

    let handover = json!({ "player_id": player_id });
    let uri = format!("/api/games/{game_id}/storyteller");
    call(&app, Method::POST, &uri, Some(&storyteller), handover).await;

    // L'ancien conteur perd l'accès ; le nouveau se reconnecte pour suivre la partie en conteur
    assert_eq!(
        next(&mut storyteller_ws).await,
        json!({ "type": "error", "code": "GAME_NOT_FOUND" })
    );
    assert_closed_quietly(&mut player_ws).await;
    let mut new_storyteller_ws = connect(addr, &player, &game_id).await;
    assert_eq!(next(&mut new_storyteller_ws).await["type"], "subscribed");
}

#[tokio::test]
async fn the_connection_closes_when_the_token_expires() {
    let state = common::test_state().await;
    let mut short = state.clone();
    let mut config = (*state.config).clone();
    config.jwt.expiration = 2;
    short.config = std::sync::Arc::new(config);
    let (app, addr) = start_with(short).await;

    let storyteller = account(&app, "conteur").await;
    let (game_id, _) = game(&app, &storyteller).await;
    let mut ws = connect(addr, &storyteller, &game_id).await;
    assert_eq!(next(&mut ws).await["type"], "subscribed");
    assert_eq!(
        next(&mut ws).await,
        json!({ "type": "error", "code": "TOKEN_EXPIRED" })
    );
}
