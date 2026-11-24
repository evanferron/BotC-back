use axum::extract::State;
use axum::extract::ws::WebSocketUpgrade;
use axum::response::Response;

use crate::common::state::AppState;
use crate::modules::realtime::session;

/// Taille maximale d'un message du client : il n'envoie que son `hello`.
const MAX_CLIENT_MESSAGE: usize = 8 * 1024;

/// Connexion temps réel d'un écran de partie.
///
/// Après la poignée de main, le client envoie `{"type":"hello","token":"<accès>","game_id":"…"}`
/// dans les 10 secondes. Le serveur répond `subscribed`, puis `game_changed` à chaque changement de
/// la partie ; en cas de refus, `error` (`TOKEN_EXPIRED`, `INVALID_TOKEN`, `NOT_FOUND`…) puis
/// fermeture. Le token voyage dans un message et non dans l'URL, qui finit dans les logs.
#[utoipa::path(
    get, path = "/ws", tag = "realtime",
    responses(
        (status = 101, description = "Connexion WebSocket établie"),
        (status = 400, description = "Requête qui n'est pas une demande de WebSocket"),
    )
)]
pub async fn connect(State(state): State<AppState>, ws: WebSocketUpgrade) -> Response {
    ws.max_message_size(MAX_CLIENT_MESSAGE)
        .on_upgrade(move |socket| session::run(socket, state))
}
