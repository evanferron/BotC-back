//! Destinataires des signaux d'une requête, réunis pendant son traitement.
//!
//! Par défaut, toute action réussie sur une partie est signalée à tous ses membres. Les services
//! peuvent restreindre ce signal ou fermer des écrans, sans accès au hub : ils le déclarent ici, et
//! la couche de publication ([`super::publish`]) applique le tout une fois la réponse connue
//! (rien n'est envoyé si l'action échoue, sa transaction étant annulée).
//!
//! Le relevé vit le temps de la requête (`task_local`). Hors requête HTTP (tests de service, seed),
//! les déclarations sont simplement ignorées.

use std::cell::RefCell;
use std::future::Future;

use uuid::Uuid;

use crate::db::game_event::model::EventAudience;
use crate::modules::realtime::hub::Audience;

tokio::task_local! {
    static PENDING: RefCell<Pending>;
}

/// Ce qu'une requête a déclaré.
#[derive(Debug, Default)]
pub struct Pending {
    /// Compte qui agit, quand l'action ne doit être signalée qu'aux personnes concernées.
    concerned_only: Option<Uuid>,
    /// Un événement public a été journalisé : toute la table doit relire.
    public_event: bool,
    /// Joueurs destinataires d'un événement privé (message, demande de nuit…).
    players: Vec<Uuid>,
    /// Écrans à fermer : (partie, compte) qui n'y a plus accès.
    revoked: Vec<(Uuid, Uuid)>,
    /// Écrans à reconnecter : (partie, compte) dont la place a changé.
    reconnect: Vec<(Uuid, Uuid)>,
}

impl Pending {
    /// Destinataires du signal « la partie a changé ».
    pub fn audience(&self) -> Audience {
        match self.concerned_only {
            Some(actor) if !self.public_event => Audience::Concerned {
                users: vec![actor],
                players: self.players.clone(),
            },
            _ => Audience::Everyone,
        }
    }

    /// Écrans à fermer. Un compte qui doit aussi se reconnecter garde ses écrans : il a changé de
    /// place sans perdre l'accès (le joueur qui devient conteur quitte d'abord la table).
    pub fn revoked(&self) -> Vec<(Uuid, Uuid)> {
        self.revoked
            .iter()
            .copied()
            .filter(|entry| !self.reconnect.contains(entry))
            .collect()
    }

    pub fn reconnect(&self) -> &[(Uuid, Uuid)] {
        &self.reconnect
    }
}

/// Exécute `future` en relevant ce que ses services déclarent.
pub async fn collect<F: Future>(future: F) -> (F::Output, Pending) {
    PENDING
        .scope(RefCell::new(Pending::default()), async {
            let output = future.await;
            let pending = PENDING.with(|pending| std::mem::take(&mut *pending.borrow_mut()));
            (output, pending)
        })
        .await
}

fn declare(change: impl FnOnce(&mut Pending)) {
    // Hors requête HTTP : rien à signaler
    let _ = PENDING.try_with(|pending| change(&mut pending.borrow_mut()));
}

/// Un événement vient d'être journalisé (appelé par `log_event`).
pub(crate) fn event_logged(audience: EventAudience, player_id: Option<Uuid>) {
    declare(|pending| match audience {
        EventAudience::Public => pending.public_event = true,
        EventAudience::Player => pending.players.extend(player_id),
        EventAudience::Storyteller => {}
    });
}

/// L'action d'un joueur ne regarde que lui, le conteur et les joueurs qu'elle touche (événements
/// qui leur sont adressés) : la nuit, signaler toute la table révélerait qui agit et quand. Un
/// événement public journalisé par la même action rétablit le signal pour tous.
pub(crate) fn concerned_only(actor_user_id: Uuid) {
    declare(|pending| pending.concerned_only = Some(actor_user_id));
}

/// Le compte n'a plus accès à la partie : ses écrans ouverts se ferment.
pub(crate) fn revoke(game_id: Uuid, user_id: Uuid) {
    declare(|pending| pending.revoked.push((game_id, user_id)));
}

/// La place du compte dans la partie a changé : ses écrans se reconnectent.
pub(crate) fn reconnect(game_id: Uuid, user_id: Uuid) {
    declare(|pending| pending.reconnect.push((game_id, user_id)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn an_action_is_signalled_to_everyone_by_default() {
        let ((), pending) = collect(async {
            event_logged(EventAudience::Storyteller, None);
        })
        .await;
        assert_eq!(pending.audience(), Audience::Everyone);
    }

    #[tokio::test]
    async fn a_concerned_only_action_reaches_the_actor_and_the_recipients() {
        let (actor, recipient) = (Uuid::new_v4(), Uuid::new_v4());
        let ((), pending) = collect(async {
            concerned_only(actor);
            event_logged(EventAudience::Storyteller, None);
            event_logged(EventAudience::Player, Some(recipient));
        })
        .await;
        assert_eq!(
            pending.audience(),
            Audience::Concerned {
                users: vec![actor],
                players: vec![recipient],
            }
        );
    }

    #[tokio::test]
    async fn a_public_event_reaches_everyone_again() {
        let ((), pending) = collect(async {
            concerned_only(Uuid::new_v4());
            event_logged(EventAudience::Public, None);
        })
        .await;
        assert_eq!(pending.audience(), Audience::Everyone);
    }

    #[tokio::test]
    async fn revocations_are_collected() {
        let (game, user) = (Uuid::new_v4(), Uuid::new_v4());
        let ((), pending) = collect(async {
            revoke(game, user);
        })
        .await;
        assert_eq!(pending.revoked(), vec![(game, user)]);
    }

    #[tokio::test]
    async fn an_account_that_changes_place_is_reconnected_not_revoked() {
        let (game, user) = (Uuid::new_v4(), Uuid::new_v4());
        let ((), pending) = collect(async {
            revoke(game, user);
            reconnect(game, user);
        })
        .await;
        assert!(pending.revoked().is_empty());
        assert_eq!(pending.reconnect(), &[(game, user)]);
    }

    #[test]
    fn declarations_outside_a_request_are_ignored() {
        concerned_only(Uuid::new_v4());
        revoke(Uuid::new_v4(), Uuid::new_v4());
    }
}
