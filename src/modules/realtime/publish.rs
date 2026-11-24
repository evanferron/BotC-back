//! Couche HTTP : après chaque action réussie sur une partie (`POST`, `PUT`, `PATCH`, `DELETE`
//! sous `/api/games/{id}/…`), signale la partie à ses abonnés.
//!
//! Un seul point de publication plutôt qu'un appel dans chaque service : aucune action ne peut
//! l'oublier. Seules exceptions, les routes sans id de partie dans le chemin (rejoindre une partie
//! par son code) : elles publient elles-mêmes.
//!
//! Le signal va à tous les membres, sauf si les services en ont décidé autrement pendant la requête
//! ([`super::notify`]) : action d'un joueur qui ne regarde que les personnes concernées, écrans à
//! fermer (joueur exclu) ou à reconnecter (nouveau conteur).

use axum::extract::{Request, State};
use axum::http::Method;
use axum::middleware::Next;
use axum::response::Response;
use uuid::Uuid;

use crate::common::state::AppState;
use crate::modules::realtime::notify;

pub async fn publish_game_changes(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let game_id = if is_mutation(request.method()) {
        game_id_in_path(request.uri().path())
    } else {
        None
    };
    let (response, pending) = notify::collect(next.run(request)).await;
    if !response.status().is_success() {
        return response;
    }
    for (game, user) in pending.revoked() {
        state.realtime.revoke(game, user);
    }
    for &(game, user) in pending.reconnect() {
        state.realtime.reconnect(game, user);
    }
    if let Some(game_id) = game_id {
        state.realtime.publish_to(game_id, pending.audience());
    }
    response
}

fn is_mutation(method: &Method) -> bool {
    matches!(
        *method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    )
}

/// `/api/games/{id}/…` → `id`.
fn game_id_in_path(path: &str) -> Option<Uuid> {
    let mut segments = path.split('/').filter(|s| !s.is_empty());
    segments.find(|s| *s == "games")?;
    segments.next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_game_id_after_games() {
        let id = Uuid::new_v4();
        assert_eq!(
            game_id_in_path(&format!("/api/games/{id}/night/end")),
            Some(id)
        );
        assert_eq!(game_id_in_path(&format!("/api/games/{id}")), Some(id));
    }

    #[test]
    fn ignores_paths_without_game_id() {
        assert_eq!(game_id_in_path("/api/games"), None);
        assert_eq!(game_id_in_path("/api/games/join"), None);
        assert_eq!(game_id_in_path("/api/users/me"), None);
    }

    #[test]
    fn only_mutations_publish() {
        assert!(is_mutation(&Method::POST));
        assert!(is_mutation(&Method::DELETE));
        assert!(!is_mutation(&Method::GET));
        assert!(!is_mutation(&Method::OPTIONS));
    }
}
