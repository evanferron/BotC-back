# PRODUCT — BotC (Blood on the Clocktower, compagnon PWA)

Document de référence produit pour le backend. Les sections marquées **[À VALIDER]** sont des propositions, pas des décisions.

## 1. Principe
- Le jeu se joue en **face à face**. L'app remplace uniquement les **interactions de nuit** (le conteur ne réveille plus les joueurs un par un) et tient l'état de la partie.
- **Conteur** = le joueur qui crée la partie dans l'app. Il est aussi sur téléphone, a une interface différente et un **accès total** à l'état (il peut tout corriger : bug, mauvais clic).
- **Joueurs** : tout le monde a un compte (pseudo + mot de passe). Pas de joueur invité.
- Script de départ : **Trouble Brewing** (un seul script au début).
- Mobile uniquement. Maquettes via Claude Design (front React).

## 2. Acteurs et identité
| Acteur | Authentification | Remarques |
|---|---|---|
| Conteur | compte (JWT existant) | crée la partie, reçoit un code |
| Joueur | compte (JWT existant) | rejoint avec le code ; son pseudo est celui du compte |

Un compte se compose uniquement d'un pseudo unique et d'un mot de passe (ni email, ni prénom, ni nom).

## 3. Phases de partie (enum `game_status`)
`LOBBY → DISTRIBUTION → FIRST_NIGHT → DAY ⇄ COUNCIL → VOTING → … → NIGHT → DAY … → ENDED`

| Phase | Signification |
|---|---|
| `LOBBY` | les joueurs rejoignent avec le code |
| `DISTRIBUTION` | chaque joueur choisit une carte face cachée, à tour de rôle |
| `FIRST_NIGHT` | première nuit |
| `DAY` | jour, discussion libre |
| `COUNCIL` | le conteur a convoqué le conseil (nominations) |
| `VOTING` | un vote est ouvert sur une nomination |
| `NIGHT` | nuits suivantes |
| `ENDED` | partie terminée |

## 4. Parcours de partie
1. **Création** : le conteur initialise la partie avec le script, le **nombre de joueurs** et la **composition des rôles**
   (templates de composition fournis, modifiables). Cohérence : nombre de rôles = nombre de joueurs.
2. Un **code de partie** est généré (`room_code`, unique, max 10 car.). Partie en **LOBBY**.
3. Les joueurs rejoignent avec le code.
4. Quand le nombre de joueurs de la composition est atteint, le conteur peut **lancer** la partie.
5. **Distribution** : dans un **ordre aléatoire**, chaque joueur choisit une carte (rôle face cachée) parmi celles restantes.
   Le serveur tire l'ordre de passage et garantit l'unicité du choix (concurrence !).
6. Quand tout le monde a choisi → **première nuit** (FIRST_NIGHT).
7. **Nuit** : l'app donne au conteur les **étapes à suivre** (ordre de nuit des rôles). Le conteur peut **parler** (envoyer un message/info)
   à n'importe quel joueur via l'app. Certains rôles ont des écrans/fonctionnalités **custom** (choisir un joueur à tuer, appliquer un effet…).
   Les écrans d'attente de nuit sont **identiques pour tous** (ne pas révéler qui agit) → à garantir aussi côté API/événements.
8. Le conteur décide de la **fin de la nuit**. Première nuit : pas d'annonce de mort. Nuits suivantes : le conteur annonce le mort éventuel à voix haute.
9. **Jour** (DAY) : les joueurs discutent entre eux.
10. Le conteur peut **convoquer le conseil**. Si un joueur est **nommé**, c'est le conteur qui l'active dans l'app.
11. Le conteur ouvre la **phase de vote** : les joueurs votent dans l'app **et** en levant le bras en vrai.
12. Fin du vote : le joueur nommé est exécuté (mort) ou non. Retour à une **nuit**.
13. Fin de partie (ENDED) quand les conditions de victoire sont réunies ; **le conteur décide/valide** la fin.

## 5. Règles métier à respecter
- Le **conteur est souverain** : toute action de jeu peut être corrigée par lui. L'API doit avoir des endpoints/événements de correction d'état.
- **Confidentialité** : un joueur ne reçoit que ses propres informations (son rôle, ce que le conteur lui envoie, son action de nuit).
  Jamais le rôle ou le statut caché d'un autre. Le filtrage se fait côté serveur.
- Un joueur mort garde un **vote fantôme** (usage unique) — règle standard du jeu, à modéliser.
- Ne pas coder de règles de rôle de mémoire : demander ou lire la source fournie. Les rôles/ordre de nuit sont de la **donnée** (table ou fichier de données), pas du `match` partout.
- Contenu : identité visuelle et textes **originaux** (pas de reprise des illustrations/logo officiels).

## 6. Temps réel **[À VALIDER]**
Le besoin central est de pousser des événements aux téléphones (début de distribution, « c'est ton tour », étape de nuit, message du conteur, ouverture de vote…).
Proposition : **WebSocket Axum** (`axum::extract::ws`) sur `/api/games/{id}/ws`, un message par événement typé (enum serde, champ `type`).
- État vivant d'une partie en mémoire (ex. `DashMap<GameId, GameRoom>` dans `AppState`) + persistance Postgres des changements importants.
- Un canal broadcast par partie ; chaque message sortant est **filtré par destinataire**.
- Reconnexion : à la reconnexion, le client reçoit un **snapshot** de son état (le téléphone se verrouille souvent).
- Auth du WS : jeton en paramètre de requête/sous-protocole (le navigateur ne peut pas mettre d'en-tête `Authorization` sur un WebSocket).
- À ajouter : CORS/proxy compatibles, rate limiting adapté aux messages WS.

## 7. Modèle de données (en place)
| Table | Rôle |
|---|---|
| `users` | compte : pseudo unique, mot de passe |
| `scripts` | scripts de jeu (Trouble Brewing) |
| `roles` | rôles : type, alignement, capacité, ordre de nuit (première et suivantes), gabarit d'action (première nuit, nuits suivantes, jour), consignes au conteur |
| `composition_templates` | répartition par défaut des types de personnage selon le nombre de joueurs (5 à 15), remplie par la migration |
| `games` | partie : code, conteur, script, phase, nombre de joueurs, manche, vainqueur |
| `game_players` | joueur d'une partie : compte, rôle réel, rôle affiché (Ivrogne), alignement, vivant, vote fantôme, place, ordre de pioche |
| `game_cards` | cartes de la composition : rôle réel, rôle affiché, position après mélange, joueur qui l'a prise |
| `night_actions` | étapes de nuit : ordre, rôle, joueur, gabarit, statut, choix (2 joueurs ou 1 rôle), note du conteur |
| `player_messages` | messages privés du conteur vers un joueur (texte, joueurs, rôles, nombre, oui/non, info d'équipe) |
| `demon_bluffs` | rôles bluff montrés au Démon |
| `player_tokens` | marqueurs posés par le conteur (empoisonné, protégé…) |
| `nominations` | nominations du jour : nommé, nominateur, statut, décompte, exécution |
| `votes` | votes par nomination, avec usage du vote fantôme |
| `day_actions` | capacités de jour (ex. le Tueur), validées par le conteur |
| `game_events` | journal de la partie : historique, annulation, ordre des événements temps réel |

## 8. Types d'interactions de nuit à supporter (gabarits d'écran côté front)
1. Choisir **un** joueur · 2. Choisir **deux** joueurs · 3. Choisir un **rôle** · 4. Simple **confirmation / information reçue**.
Le conteur voit chaque choix reçu et peut l'accepter, le modifier ou l'ignorer.

## 9. Feuille de route proposée (backend)
1. Corriger le module `games` (migration/schéma/service) et le faire compiler ; tests verts.
2. Modèle Joueur + rejoindre une partie (code) + lobby.
3. Scripts/rôles/composition (Trouble Brewing) + création de partie avec composition.
4. Lancement + distribution aléatoire des cartes (concurrence).
5. WebSocket + diffusion d'événements filtrés + snapshot de reconnexion.
6. Moteur de nuit : ordre des étapes, actions custom, messages du conteur.
7. Jour : conseil, nomination, vote, exécution, vote fantôme.
8. Fin de partie + endpoints de correction d'état du conteur.

## 10. Questions ouvertes
- Persistance : tout en base à chaque événement, ou état en mémoire + snapshots ?
- Que se passe-t-il si le conteur se déconnecte ? (reprise, délégation ?)
- Plusieurs parties simultanées par conteur ? Reprise d'une partie interrompue ?
- Gestion du Voyageur / autres scripts : hors périmètre initial.
