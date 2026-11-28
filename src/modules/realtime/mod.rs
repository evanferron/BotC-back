//! Temps réel : un WebSocket par écran de partie, qui prévient le client quand la partie change.
//!
//! Le serveur n'envoie que des **signaux** (« la partie X a changé »), jamais de données : le client
//! recharge alors ce qu'il affiche par l'API REST, qui filtre déjà ce que chacun a le droit de voir.
//! Aucun rôle ni information de nuit ne transite donc par le WebSocket.
//!
//! - [`hub`] : un canal de diffusion par partie, en mémoire (une seule instance du serveur), dont
//!   chaque signal porte ses destinataires ;
//! - [`notify`] : ce que les services déclarent pendant une requête (destinataires, écrans à fermer) ;
//! - [`publish`] : couche HTTP qui signale la partie après chaque action réussie ;
//! - [`session`] : déroulé d'une connexion (authentification, abonnement, relais des signaux).

pub mod dto;
mod handler;
pub mod hub;
pub mod notify;
pub mod publish;
mod session;

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::common::state::AppState;

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(handler::connect)) // /ws
}
