//! Diffusion des signaux et présence, partie par partie.
//!
//! Une entrée par partie suivie : son canal `broadcast` et les comptes connectés. Elle est créée à
//! la première connexion et retirée au départ de la dernière. Tout tient en mémoire : avec plusieurs
//! instances du serveur, il faudra relayer les signaux (Postgres `LISTEN/NOTIFY` par exemple).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::sync::{broadcast, watch};
use uuid::Uuid;

/// Signaux en attente par abonné avant qu'il ne décroche (`Lagged`). Un signal ne porte pas de
/// donnée : un abonné en retard recharge simplement la partie.
const CHANNEL_CAPACITY: usize = 16;

/// Écrans ouverts au plus par compte sur une partie : borne la mémoire qu'un seul compte peut
/// occuper (onglets oubliés, client défectueux qui se reconnecte en boucle).
pub const MAX_CONNECTIONS_PER_USER: usize = 8;

#[derive(Clone)]
pub struct RealtimeHub {
    inner: Arc<Inner>,
}

struct Inner {
    games: Mutex<HashMap<Uuid, GameChannel>>,
    /// Passe à `true` à l'arrêt du serveur : les connexions se ferment d'elles-mêmes.
    closing: watch::Sender<bool>,
}

struct GameChannel {
    sender: broadcast::Sender<()>,
    /// Connexions ouvertes par compte (un compte peut avoir plusieurs onglets).
    connections: HashMap<Uuid, usize>,
}

impl Default for RealtimeHub {
    fn default() -> Self {
        Self {
            inner: Arc::new(Inner {
                games: Mutex::default(),
                closing: watch::Sender::new(false),
            }),
        }
    }
}

/// Connexion d'un compte à une partie, rendue par [`RealtimeHub::connect`].
pub struct Connection {
    pub signals: broadcast::Receiver<()>,
    /// Premier écran ouvert par ce compte sur cette partie : il vient d'apparaître en ligne.
    pub came_online: bool,
}

impl RealtimeHub {
    /// Ouvre une connexion d'un compte à une partie : abonnement aux signaux et présence. `None`
    /// si le compte a déjà [`MAX_CONNECTIONS_PER_USER`] écrans ouverts sur cette partie.
    pub fn connect(&self, game_id: Uuid, user_id: Uuid) -> Option<Connection> {
        let mut games = self.games();
        let channel = games.entry(game_id).or_insert_with(|| GameChannel {
            sender: broadcast::channel(CHANNEL_CAPACITY).0,
            connections: HashMap::new(),
        });
        let count = channel.connections.entry(user_id).or_insert(0);
        if *count >= MAX_CONNECTIONS_PER_USER {
            return None;
        }
        *count += 1;
        Some(Connection {
            signals: channel.sender.subscribe(),
            came_online: *count == 1,
        })
    }

    /// Ferme une connexion (son `Receiver` déjà détruit). Renvoie `true` si le compte n'a plus
    /// aucun écran ouvert sur la partie : il vient de passer hors ligne.
    pub fn disconnect(&self, game_id: Uuid, user_id: Uuid) -> bool {
        let mut games = self.games();
        let Some(channel) = games.get_mut(&game_id) else {
            return false;
        };
        let went_offline = match channel.connections.get_mut(&user_id) {
            Some(count) if *count > 1 => {
                *count -= 1;
                false
            }
            Some(_) => {
                channel.connections.remove(&user_id);
                true
            }
            None => false,
        };
        if channel.connections.is_empty() {
            games.remove(&game_id);
        }
        went_offline
    }

    /// Signale que la partie a changé. Sans abonné, ne fait rien.
    pub fn publish(&self, game_id: Uuid) {
        if let Some(channel) = self.games().get(&game_id) {
            // Erreur = aucun abonné : rien à faire
            let _ = channel.sender.send(());
        }
    }

    /// Le compte a-t-il au moins un écran ouvert sur la partie ?
    pub fn is_online(&self, game_id: Uuid, user_id: Uuid) -> bool {
        self.games()
            .get(&game_id)
            .is_some_and(|channel| channel.connections.contains_key(&user_id))
    }

    /// Demande la fermeture de toutes les connexions (arrêt du serveur).
    pub fn close_all(&self) {
        self.inner.closing.send_replace(true);
    }

    /// Se termine quand le serveur s'arrête.
    pub fn closing(&self) -> watch::Receiver<bool> {
        self.inner.closing.subscribe()
    }

    fn games(&self) -> MutexGuard<'_, HashMap<Uuid, GameChannel>> {
        // Aucun code ne panique en tenant le verrou : un empoisonnement ne laisse pas d'état bancal
        self.inner
            .games
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn publish_reaches_every_connection_of_the_game_only() {
        let hub = RealtimeHub::default();
        let (game, other) = (Uuid::new_v4(), Uuid::new_v4());
        let mut a = hub.connect(game, Uuid::new_v4()).unwrap().signals;
        let mut b = hub.connect(game, Uuid::new_v4()).unwrap().signals;
        let mut c = hub.connect(other, Uuid::new_v4()).unwrap().signals;

        hub.publish(game);

        assert!(a.try_recv().is_ok());
        assert!(b.try_recv().is_ok());
        assert!(c.try_recv().is_err());
    }

    #[test]
    fn presence_follows_the_first_and_last_screen_of_an_account() {
        let hub = RealtimeHub::default();
        let (game, user) = (Uuid::new_v4(), Uuid::new_v4());

        let first = hub.connect(game, user).unwrap();
        assert!(first.came_online);
        let second = hub.connect(game, user).unwrap();
        assert!(!second.came_online);
        assert!(hub.is_online(game, user));

        drop(first);
        assert!(!hub.disconnect(game, user));
        assert!(hub.is_online(game, user));

        drop(second);
        assert!(hub.disconnect(game, user));
        assert!(!hub.is_online(game, user));
    }

    #[test]
    fn an_account_cannot_open_too_many_screens() {
        let hub = RealtimeHub::default();
        let (game, user) = (Uuid::new_v4(), Uuid::new_v4());
        let open: Vec<_> = (0..MAX_CONNECTIONS_PER_USER)
            .map(|_| hub.connect(game, user).unwrap())
            .collect();
        assert!(hub.connect(game, user).is_none());
        // Un autre compte n'est pas concerné
        assert!(hub.connect(game, Uuid::new_v4()).is_some());

        drop(open);
        hub.disconnect(game, user);
        assert!(hub.connect(game, user).is_some());
    }

    #[test]
    fn the_game_is_freed_with_its_last_connection() {
        let hub = RealtimeHub::default();
        let game = Uuid::new_v4();
        let (a, b) = (Uuid::new_v4(), Uuid::new_v4());
        drop(hub.connect(game, a).unwrap());
        drop(hub.connect(game, b).unwrap());

        hub.disconnect(game, a);
        assert!(!hub.games().is_empty());
        hub.disconnect(game, b);
        assert!(hub.games().is_empty());
    }
}
