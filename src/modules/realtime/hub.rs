//! Diffusion des signaux, partie par partie.
//!
//! Un canal `broadcast` par partie suivie, créé au premier abonné et retiré au départ du dernier.
//! Tout tient en mémoire : avec plusieurs instances du serveur, il faudra relayer les signaux
//! (Postgres `LISTEN/NOTIFY` par exemple).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::{broadcast, watch};
use uuid::Uuid;

/// Signaux en attente par abonné avant qu'il ne décroche (`Lagged`). Un signal ne porte pas de
/// donnée : un abonné en retard recharge simplement la partie.
const CHANNEL_CAPACITY: usize = 16;

#[derive(Clone)]
pub struct RealtimeHub {
    inner: Arc<Inner>,
}

struct Inner {
    games: Mutex<HashMap<Uuid, broadcast::Sender<()>>>,
    /// Passe à `true` à l'arrêt du serveur : les connexions se ferment d'elles-mêmes.
    closing: watch::Sender<bool>,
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

impl RealtimeHub {
    /// S'abonne aux signaux d'une partie.
    pub fn subscribe(&self, game_id: Uuid) -> broadcast::Receiver<()> {
        self.games()
            .entry(game_id)
            .or_insert_with(|| broadcast::channel(CHANNEL_CAPACITY).0)
            .subscribe()
    }

    /// Signale que la partie a changé. Sans abonné, ne fait rien.
    pub fn publish(&self, game_id: Uuid) {
        let mut games = self.games();
        if let Some(sender) = games.get(&game_id)
            && sender.send(()).is_err()
        {
            // Plus aucun abonné
            games.remove(&game_id);
        }
    }

    /// À appeler quand un abonné part (son `Receiver` déjà détruit) : libère le canal s'il était
    /// le dernier.
    pub fn release(&self, game_id: Uuid) {
        let mut games = self.games();
        if games
            .get(&game_id)
            .is_some_and(|sender| sender.receiver_count() == 0)
        {
            games.remove(&game_id);
        }
    }

    /// Nombre d'abonnés d'une partie.
    pub fn subscribers(&self, game_id: Uuid) -> usize {
        self.games()
            .get(&game_id)
            .map_or(0, broadcast::Sender::receiver_count)
    }

    /// Demande la fermeture de toutes les connexions (arrêt du serveur).
    pub fn close_all(&self) {
        self.inner.closing.send_replace(true);
    }

    /// Se termine quand le serveur s'arrête.
    pub fn closing(&self) -> watch::Receiver<bool> {
        self.inner.closing.subscribe()
    }

    fn games(&self) -> std::sync::MutexGuard<'_, HashMap<Uuid, broadcast::Sender<()>>> {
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
    async fn publish_reaches_every_subscriber_of_the_game_only() {
        let hub = RealtimeHub::default();
        let (game, other) = (Uuid::new_v4(), Uuid::new_v4());
        let mut a = hub.subscribe(game);
        let mut b = hub.subscribe(game);
        let mut c = hub.subscribe(other);

        hub.publish(game);

        assert!(a.try_recv().is_ok());
        assert!(b.try_recv().is_ok());
        assert!(c.try_recv().is_err());
    }

    #[test]
    fn channel_is_freed_with_its_last_subscriber() {
        let hub = RealtimeHub::default();
        let game = Uuid::new_v4();
        let a = hub.subscribe(game);
        let b = hub.subscribe(game);
        assert_eq!(hub.subscribers(game), 2);

        drop(a);
        hub.release(game);
        assert_eq!(hub.subscribers(game), 1);

        drop(b);
        hub.release(game);
        assert!(hub.games().is_empty());
    }

    #[test]
    fn publish_without_subscriber_does_nothing() {
        let hub = RealtimeHub::default();
        let game = Uuid::new_v4();
        drop(hub.subscribe(game));
        hub.publish(game);
        assert!(hub.games().is_empty());
    }
}
