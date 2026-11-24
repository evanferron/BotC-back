# PLAN — Backend BotC v1

Plan d'implémentation de la v1, de l'état actuel du repo à une partie complète jouable.
Référence produit : `docs/PRODUCT.md`. Ce plan précise ou remplace certaines de ses propositions **[À VALIDER]** (voir section 2).

**Objectif v1 :** un conteur et ses joueurs (comptes ou invités) jouent une partie complète de Trouble Brewing, du lobby à la fin, sur téléphone. Une partie complète est jouable à la fin de l'étape 7 ; l'étape 8 la rend fiable.

## Mise à jour du 11/11/2026 — prévaut sur le reste du plan

Le schéma a été créé avant d'implémenter les étapes. Là où le plan ci-dessous diffère, **ce qui suit et le code font foi**.

- **Pas de joueur invité.** Tout le monde a un compte (pseudo + mot de passe). `game_players.user_id` est obligatoire.
  Ignorer tout ce qui concerne les invités : `nickname`, `rejoin-code`, `/games/rejoin`, extracteur de JWT optionnel.
  Le `player_token` de partie reste possible mais n'est plus nécessaire : le JWT du compte + l'`{id}` de la partie suffisent
  à retrouver le joueur.
- **Pas de `first_name` / `last_name`** : le pseudo du compte est le nom affiché en partie.
- **Le catalogue vit en base, pas dans un fichier JSON** : tables `scripts` et `roles`. `roles` porte l'ordre de nuit
  (`first_night_order`, `other_night_order`), le gabarit d'action (`first_night_action`, `other_night_action`,
  `day_action`, enum `action_kind`) et les consignes au conteur. `games.script_id` est une clé étrangère obligatoire.
  Les données de Trouble Brewing sont dans `data/scripts/trouble_brewing.json`, synchronisées au démarrage du serveur (ou via `cargo run --bin seed`)
  (les étapes de nuit sans rôle, comme les infos Sbires et Démon, restent à modéliser).
- **Répartitions** : table `composition_templates` (5 à 15 joueurs), remplie par la migration.
- **Phases : un seul enum `game_status`** avec `DISTRIBUTION`, `COUNCIL` et `VOTING`. Il n'y a pas d'enum `day_phase`.
- **`night_actions` joue le rôle de `night_steps`** : une ligne par étape (`step_order`, `role_id`, `actor_id` nullable,
  `action_kind`, `status` enum `action_status`, cibles `target_id`/`second_target_id`/`target_role_id`, `storyteller_note`).
  Si le conteur modifie un choix, les cibles contiennent la version finale et le choix d'origine va dans `game_events`.
- **Messages du conteur** : table `player_messages` (enum `message_kind`), en plus du journal `game_events`.
- **Statuts cachés** : table `player_tokens` (déjà existante) plutôt qu'une colonne `statuses` JSONB.
- **Votes** : la table `votes` a un `id` UUID (pour les macros de repository) et une contrainte unique `(nomination_id, voter_id)` ;
  colonnes `is_yes` et `used_ghost_vote`. `game_players.has_ghost_vote` remplace `ghost_vote_used`.
- **Capacités de jour** : table `day_actions`.
- Noms de colonnes réels : `is_alive`, `seat_position`, `round_number`, `shown_role_id`, `pick_order`, `picked_by`.
- **Étape 5 faite (sans temps réel)** : `POST /games/{id}/start`, `GET /games/{id}/cards`, `POST /games/{id}/cards/{position}/pick`.
  Tant que l'écran de composition n'existe pas (étape 2), le lancement tire une **composition par défaut** selon
  `composition_templates` (Baron et Ivrogne gérés, voir `modules/game/composition.rs`). Les joueurs sans place
  reçoivent une place dans l'ordre d'arrivée (pas encore de `PUT /seats`).
- **Outil de dev** : `POST /games/{id}/dev/fill` complète la table avec les comptes `joueur1…` (créés au besoin).
  La route n'est pas montée quand `ENVIRONMENT=production`.
- **Étape 6 faite (sans temps réel ni corrections)** : module `modules/night`, table `night_actions` (pas de `night_steps`).
  Écarts avec le plan ci-dessous :
  - **Tous les rôles du script** qui se réveillent cette nuit ont une étape, **même absents** (`actor_id` nul) : la maquette
    C3 (écran 10e) fait « réveiller quand même » pour garder le rythme. L'Ivrogne se réveille comme le rôle qu'il croit avoir.
  - Étapes sans rôle `minion_info` et `demon_info` à la première nuit, à partir de 7 joueurs. Les activer envoie les
    messages `TEAM_INFO` (alliés, Démon, 3 bluffs tirés à la première nuit dans `demon_bluffs`).
  - Statuts : `action_status` (`ACCEPTED` / `MODIFIED` / `IGNORED` au lieu de `DONE`). Le choix d'origine d'un choix
    modifié va dans l'événement `night_choice_modified`.
  - Le conteur peut « choisir à la place » : `resolve` avec `Modified` fonctionne aussi depuis `WAITING_PLAYER`.
  - Routes en plus : `GET /games/{id}/messages`, `POST /games/{id}/messages/{message_id}/read`, `GET /games/{id}/roles`.
  - Restent à faire : `PUT /players/{player_id}/state` et `POST /status` (corrections).
- **Étape 4 faite (24/11/2026), en plus simple que prévu** : module `modules/realtime`. Le WebSocket ne pousse que des
  **signaux sans donnée** (`game_changed`) ; le client recharge alors ses vues par les GET REST existants, qui filtrent
  déjà selon le lecteur. Écarts avec le plan ci-dessous :
  - Pas d'événements typés, de `snapshot`, de `GET /state` ni de file par destinataire : rien de caché ne transite par le
    WebSocket, donc aucun filtre à oublier. Le « snapshot » à la reconnexion = le client recharge tout à l'abonnement.
  - Un canal `broadcast` par partie (`RealtimeHub`), en mémoire. Signal en retard (`Lagged`) = un seul `game_changed`.
  - Publication par une couche HTTP (`realtime::publish`) après toute requête `POST/PUT/PATCH/DELETE` réussie sous
    `/api/games/{id}/…` ; seul `POST /games/join` publie lui-même (pas d'id dans le chemin).
  - Pas de ticket : `GET /api/ws`, puis premier message `{"type":"hello","token","game_id"}` dans les 10 s (le token ne
    passe jamais dans l'URL). Pas de vérification d'`Origin` : l'authentification ne repose sur aucun cookie, une page
    tierce ne peut donc pas se faire passer pour le joueur.
  - Ping toutes les 25 s ; l'arrêt du serveur ferme les WebSockets ; `tests/realtime.rs` vérifie sur un vrai serveur
    qu'une connexion survit au `TimeoutLayer`.
  - Limite connue : le moment des signaux révèle qu'*une* action vient d'avoir lieu (jamais laquelle ni par qui), visible
    seulement en inspectant le réseau.

## Migration vers le nouveau template (20/11/2026)

Le code suit maintenant la nouvelle version du template (voir `AGENTS.md`). Dans la suite du plan, lire :
`core/`, `infra/`, `launch/` → `app/`, `common/`, `config.rs`, `db/repository.rs` ; `Extension<Claims>` → `AuthUser` ;
`ApiError::Conflict(...)` & co → `ErrorCode` (codes dédiés dans `error_codes!`) ; erreurs de validation → 422
`VALIDATION_FAILED` ; `tests/common` → helpers async (`reset_db` une fois, `clean_db` par scénario) ; `night` est
un sous-module de `game` (`modules/game/night`). Les dates sont en `TIMESTAMPTZ` / `DateTime<Utc>`.

## Sommaire

1. [Vue d'ensemble](#1-vue-densemble)
2. [Décisions d'architecture](#2-décisions-darchitecture)
3. [À préparer avant de coder](#3-à-préparer-avant-de-coder)
4. [Règles valables à chaque étape](#4-règles-valables-à-chaque-étape)
5. [Étapes 0 à 8](#étape-0--assainir-la-base)
6. [Récapitulatif des endpoints](#récapitulatif-des-endpoints)
7. [Hors périmètre v1](#hors-périmètre-v1)

---

## 1. Vue d'ensemble

| # | Feature | Terminé quand |
|---|---|---|
| 0 | Assainir la base | Un scénario en échec fait échouer la CI |
| 1 | Rôles et scripts | Le catalogue Trouble Brewing est chargé, validé et exposé |
| 2 | Création de partie | Une composition incohérente est refusée |
| 3 | Rejoindre et lobby | Un invité et un compte rejoignent, le joueur en trop est refusé |
| 4 | Temps réel | Un téléphone verrouillé puis rouvert retrouve son état |
| 5 | Lancement et distribution | Deux choix simultanés de la même carte donnent un seul gagnant |
| 6 | Moteur de nuit | Une nuit complète se joue sans révéler qui agit |
| 7 | Jour et fin de partie | Une partie complète va du lobby à `ENDED` |
| 8 | Durcissement | Une partie survit à un redémarrage du serveur |

**Différences avec la feuille de route de `PRODUCT.md` :**

- **La composition passe avant les joueurs**, car refuser un joueur quand la partie est pleine demande de connaître le nombre prévu.
- **Le temps réel passe avant la distribution**, car « c'est ton tour » a besoin du push.
- **Les corrections du conteur arrivent à chaque étape**, pas à la fin, sinon un état faux bloque les tests.

---

## 2. Décisions d'architecture

Ces choix sont des recommandations, à modifier avant de commencer si l'un d'eux ne te convient pas.

### Postgres est la source de vérité

Chaque action est écrite en base. Seules les connexions WebSocket vivent en mémoire.

- Le volume est faible, le snapshot se lit directement en base et un redémarrage ne perd rien.
- Conséquence : une seule instance de serveur en v1, ce qui suffit.
- Cela remplace le `DashMap<GameId, GameRoom>` d'état vivant proposé dans `PRODUCT.md`.

### Écritures en REST, WebSocket en lecture seule

Toutes les actions passent par des endpoints REST. Le WebSocket ne fait que pousser des événements du serveur vers le client.

- On réutilise les extracteurs, les erreurs, Swagger, le rate limiting et Cucumber.
- Il n'y a pas de protocole de commandes WS à écrire ni de rate limiting par message.

### Des signaux, pas des données

Le WebSocket ne transporte que « la partie X a changé ». Chaque écran recharge ses données par l'API REST, qui filtre selon le lecteur : aucun rôle ni information de nuit ne passe par le WebSocket, donc aucun filtre à oublier. (Remplace la file `mpsc` par destinataire initialement prévue.)

### Une vue par type de lecteur

Les modèles Diesel ne sont jamais sérialisés directement vers un client. Trois DTO distincts :

| DTO | Contenu |
|---|---|
| `PublicPlayerView` | id, pseudo, siège, vivant ou mort, vote fantôme utilisé |
| `SelfPlayerView` | public + rôle **affiché** + ses messages et son action de nuit |
| `StorytellerPlayerView` | tout : rôle réel, rôle affiché, statuts cachés |

### Un jeton de joueur unique pour invités et comptes

Rejoindre une partie renvoie toujours un `player_token`, y compris pour un compte. Le code de jeu n'a donc qu'un seul chemin pour identifier un joueur.

- JWT avec `sub = player_id`, `game_id`, `exp` ; secret dédié `PLAYER_TOKEN_SECRET`.
- Il doit durer toute la partie (48 h par exemple), contrairement au « jeton court » de `PRODUCT.md`, sinon la reconnexion casse.
- Le joueur est relu en base à chaque requête : l'exclure de la partie suffit à invalider son jeton.

### Le moteur de nuit ne calcule aucun effet de rôle

L'app présente l'étape, recueille le choix, et le conteur décide. Pas de `match role` dans le code : un rôle se résume à des données (ordre de nuit, gabarit d'action). Le poison, l'ivresse et les morts restent la responsabilité du conteur.

### Le journal `game_events` dès l'étape 2

Une ligne par action, avec son destinataire. Il sert à la fois à ordonner les événements avec un `seq` interne, à restituer les messages reçus et à déboguer une partie.

### Concurrence : verrou sur la partie

Toute action qui change l'état ouvre une transaction et commence par `SELECT ... FOR UPDATE` sur la ligne `games`. Les actions d'une même partie sont donc sérialisées, sans gêner les autres parties. Les événements sont publiés **après** le commit.

### Autres choix

- **Catalogue dans un fichier** `data/scripts/trouble_brewing.json`, embarqué avec `include_str!`. Pas de table `scripts` ou `roles`. `games.script_id` reste un `VARCHAR` sans clé étrangère.
- **Table `game_cards` au lieu de `composition` en JSONB :** chaque carte est une ligne, ce qui rend le choix atomique. La composition se déduit des cartes.
- **`night_steps` remplace `night_actions` :** une étape contient à la fois la consigne, le choix du joueur et la décision du conteur.
- **Déconnexion du conteur :** la partie attend son retour, sans délégation.
- **Plusieurs parties par conteur :** autorisées, rien n'impose de limiter.

---

## 3. À préparer avant de coder

### Avant l'étape 1 : la source des règles

`PRODUCT.md` interdit de coder les règles de mémoire. Réunis :

- [ ] La liste des rôles de Trouble Brewing avec leur type
- [ ] L'ordre de la première nuit et des nuits suivantes, y compris les étapes sans rôle s'il y en a (informations données aux Sbires et au Démon, par exemple)
- [ ] Le gabarit d'action de chaque rôle (section 8 de `PRODUCT.md`)
- [ ] La répartition des types de rôles selon le nombre de joueurs, et le nombre minimum et maximum de joueurs
- [ ] Des textes de rôles écrits par toi, pas de reprise de contenu officiel

### Avant l'étape 2 : les rôles particuliers

À vérifier dans ta source, car ces points influencent le schéma :

- [ ] **Ivrogne :** de mémoire, il croit avoir un autre rôle. Le plan prévoit donc un rôle réel et un rôle affiché par carte.
- [ ] **Changement de rôle en cours de partie** (le Démon qui passe à un Sbire, par exemple) : le plan garde le rôle modifiable par le conteur.
- [ ] **Baron :** il modifie la répartition, donc une composition qui s'écarte du template doit rester acceptée. Le plan renvoie un avertissement, pas une erreur.

### Avant l'étape 7 : le vote

- [ ] Peut-on changer son vote tant que le vote est ouvert ? Le plan dit oui.
- [ ] Quand le vote fantôme est-il consommé ? Le plan dit à la clôture du vote, s'il a voté oui.
- [ ] Les votes individuels sont-ils publics ? Le plan publie le détail à la clôture, puisque les mains se lèvent en vrai.
- [ ] Qui tranche quand l'app et les mains levées diffèrent ? Le plan dit le conteur : l'app affiche le décompte et il décide de l'exécution.
- [ ] Faut-il révéler tous les rôles à la fin de la partie ? Le plan dit oui.

---

## 4. Règles valables à chaque étape

Une étape n'est finie que si :

- [ ] `cargo fmt --check` et `cargo clippy --all-targets -- -D warnings` passent
- [ ] Les scénarios Cucumber du nouveau comportement passent, y compris les cas de refus
- [ ] Chaque endpoint a son `#[utoipa::path]` (chemin sans `/api`) et est déclaré par `routes!(...)` dans le `mod.rs` du module
- [ ] Chaque migration a un `down.sql` complet, vérifié par `reset_db()`
- [ ] Un scénario vérifie qu'un joueur ne reçoit pas les informations d'un autre, si l'étape expose des données de jeu

**Conventions d'erreurs pour le jeu :**

| Cas | Variante `ApiError` | HTTP |
|---|---|---|
| Action impossible dans l'état actuel (mauvaise phase, carte déjà prise, partie pleine) | `Conflict` | 409 |
| Acteur non autorisé (pas le conteur, pas ton tour) | `Authorization` | 403 |
| Jeton absent, invalide ou joueur exclu | `Authentication` | 401 |
| Donnée invalide (mauvais nombre de rôles, rôle inconnu) | `BadRequest` | 400 |
| Ressource introuvable, ou partie à laquelle l'acteur n'appartient pas | `NotFound` | 404 |

---

## Étape 0 : Assainir la base

**But :** partir d'une base saine où un test cassé se voit.

- [ ] Committer le travail en cours sur une branche, avant toute nouvelle feature
- [ ] `tests/cucumber.rs` : remplacer `.run(...)` par `.run_and_exit(...)` ; aujourd'hui un scénario en échec renvoie quand même le code 0
- [ ] `.github/workflows/build.yml` : ajouter des étapes `cargo fmt --check` et `cargo clippy`
- [ ] `.github/workflows/build.yml` : le chemin Sonar contient encore `rust-api-template`, à adapter au nom réel du repo ; idem dans `sonar-project.properties`
- [x] OpenAPI : routes et schémas collectés par `utoipa-axum`, tags `games` et `night` dans `src/app/openapi.rs`
- [ ] `CLAUDE.md` : retirer la section qui décrit `games` comme cassé, et remplacer `Validation`/`Internal` par `BadRequest`/`InternalServer`
- [ ] `README.md` et `docs/IA_CONTEXT.md` : les mettre à jour, ou supprimer ce qui décrit le template

**Fini quand :** un scénario volontairement cassé fait échouer `cargo test --test cucumber` avec un code non nul.

---

## Étape 1 : Rôles et scripts

**But :** avoir les données du jeu, sans logique de rôle dans le code.

**Fichier `data/scripts/trouble_brewing.json` :**

```json
{
  "id": "trouble_brewing",
  "name": "Trouble Brewing",
  "min_players": 0,
  "max_players": 0,
  "distribution": [
    { "players": 0, "townsfolk": 0, "outsider": 0, "minion": 0, "demon": 0 }
  ],
  "roles": [
    {
      "id": "role_id",
      "name": "Nom",
      "team": "townsfolk",
      "ability": "Texte original",
      "first_night_order": null,
      "other_nights_order": null,
      "first_night_action": "choose_one_player",
      "other_nights_action": "choose_one_player"
    }
  ],
  "first_night_extra_steps": [],
  "other_nights_extra_steps": []
}
```

Les valeurs sont à remplir depuis ta source.

**À coder :**

- [ ] Module `src/core/catalog.rs` (ou `src/modules/script/`) avec les structs `Script`, `Role`, `Team`, `NightActionKind`
- [ ] `NightActionKind` reprend les gabarits de `PRODUCT.md` : `ChooseOnePlayer`, `ChooseTwoPlayers`, `ChooseRole`, `Confirm`, et `None`
- [ ] `Catalog::load()` parse le JSON embarqué et valide : ids uniques, ordres de nuit uniques, répartition couvrant `min_players..=max_players`
- [ ] Ajouter `catalog: Arc<Catalog>` à `AppState`, et le construire aussi dans `tests/common/mod.rs`
- [ ] Le serveur refuse de démarrer si le catalogue est invalide

**Endpoints :**

| Méthode | Route | Accès | Effet |
|---|---|---|---|
| GET | `/api/scripts` | Connecté | Liste des scripts |
| GET | `/api/scripts/{id}` | Connecté ou joueur | Rôles (textes publics, sans ordre de nuit) et répartitions |

**Tests :** unitaires sur la validation (id en double, ordre en double, répartition manquante) et sur le chargement du vrai fichier.

**Fini quand :** le catalogue se charge au démarrage et un fichier invalide empêche de démarrer.

---

## Étape 2 : Création de partie

**But :** remplacer le CRUD généré par une vraie création.

**Dépendances :** `rand`, feature `serde_json` de `diesel` (pour JSONB).

**Modifier directement la migration `create_games` :** Postgres ne sait pas retirer une valeur d'un enum, donc un `down.sql` propre serait impossible avec `ALTER TYPE`. Rien n'étant déployé, c'est sans risque : fais `diesel migration revert` avant de modifier, puis `diesel migration run`.

```sql
-- up.sql
CREATE TYPE game_status AS ENUM ('LOBBY', 'DISTRIBUTION', 'FIRST_NIGHT', 'DAY', 'NIGHT', 'ENDED');
CREATE TYPE day_phase AS ENUM ('DISCUSSION', 'COUNCIL', 'VOTING');

-- Dans CREATE TABLE games : script_id devient NOT NULL, et on ajoute
    player_count INT NOT NULL,
    day_phase    day_phase,
    winner       VARCHAR(20),

-- down.sql : ajouter
DROP TYPE IF EXISTS day_phase;
```

Ajouter aussi `Distribution` à l'enum Rust `GameStatus` et créer l'enum `DayPhase`.

**Migration — `game_cards` :**

```sql
CREATE TABLE game_cards (
    id            UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    game_id       UUID NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    position      INT,          -- attribuée au lancement, après mélange
    role_id       VARCHAR(50) NOT NULL,  -- rôle réel
    shown_role_id VARCHAR(50) NOT NULL,  -- rôle vu par le joueur
    UNIQUE (game_id, position)
);
```

**Migration — `game_events` :**

```sql
CREATE TABLE game_events (
    id         BIGSERIAL PRIMARY KEY,
    game_id    UUID NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    seq        BIGINT NOT NULL,
    kind       VARCHAR(50) NOT NULL,
    audience   VARCHAR(20) NOT NULL,   -- public | storyteller | player
    player_id  UUID,                   -- clé étrangère ajoutée à l'étape 3
    payload    JSONB NOT NULL,
    created_at TIMESTAMP NOT NULL DEFAULT NOW(),
    UNIQUE (game_id, seq)
);
```

**À coder :**

- [ ] `game::rules` : fonction pure `can_transition(from, to) -> bool`, testée unitairement ; c'est le seul endroit qui connaît les transitions normales
- [ ] `room_code` : 6 caractères avec `rand`, dans un alphabet sans caractères ambigus (ni `0/O`, ni `1/I`), avec quelques nouveaux essais en cas de collision
- [ ] `events::record(conn, game_id, audience, kind, payload)` : écrit dans `game_events` avec le `seq` suivant, dans la transaction appelante
- [ ] `create` : dans une transaction, créer la partie, ses cartes et l'événement `game_created`
- [ ] Validation : `player_count` dans les limites du script, autant de rôles que de joueurs, rôles connus du script, rôle affiché fourni
- [ ] Si la répartition s'écarte du template : accepter, et renvoyer `warnings` dans la réponse
- [ ] Vue conteur (`GameDetailResponse`) séparée de la vue publique (`GameResponse`) qui ne contient pas la composition
- [ ] **Retirer `status` de `UpdateGameRequest`** et supprimer le `PUT` libre : les transitions passent par des endpoints dédiés

**Endpoints :**

| Méthode | Route | Accès | Effet |
|---|---|---|---|
| POST | `/api/games` | Compte | Crée la partie, renvoie aussi `warnings` |
| GET | `/api/games` | Compte | Ses parties de conteur |
| GET | `/api/scripts/{id}/compositions/{players}` | Compte | Répartition par défaut pour ce nombre de joueurs |
| PUT | `/api/games/{id}/composition` | Conteur, en `LOBBY` | Remplace la composition |
| DELETE | `/api/games/{id}` | Conteur | Supprime la partie |

**Corps de `POST /api/games` :**

```json
{
  "script_id": "trouble_brewing",
  "player_count": 8,
  "cards": [{ "role_id": "a", "shown_role_id": null }]
}
```

`shown_role_id` nul signifie « identique à `role_id` ».

**Scénarios Cucumber :** création valide ; mauvais nombre de rôles ; rôle inconnu ; `player_count` hors limites ; script inconnu ; composition atypique avec avertissement ; suppression refusée à un autre utilisateur ; `room_code` présent et bien formé.

**Fini quand :** une composition incohérente est refusée, et le statut ne se change plus librement.

---

## Étape 3 : Rejoindre et lobby

**But :** des joueurs dans une partie, avec une identité unique.

**Migration — `game_players` :**

```sql
CREATE TABLE game_players (
    id              UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    game_id         UUID NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    user_id         UUID REFERENCES users(id) ON DELETE SET NULL,
    nickname        VARCHAR(30) NOT NULL,
    seat            INT,
    pick_order      INT,
    role_id         VARCHAR(50),
    shown_role_id   VARCHAR(50),
    alive           BOOLEAN NOT NULL DEFAULT TRUE,
    ghost_vote_used BOOLEAN NOT NULL DEFAULT FALSE,
    statuses        JSONB NOT NULL DEFAULT '[]',
    created_at      TIMESTAMP NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMP NOT NULL DEFAULT NOW(),
    UNIQUE (game_id, seat),
    UNIQUE (game_id, pick_order)
);

CREATE UNIQUE INDEX idx_players_nickname ON game_players (game_id, LOWER(nickname));
CREATE UNIQUE INDEX idx_players_user ON game_players (game_id, user_id) WHERE user_id IS NOT NULL;
```

Ajouter aussi la clé étrangère de `game_events.player_id` et, sur `game_cards`, la colonne `picked_by UUID REFERENCES game_players(id)` avec `UNIQUE (game_id, picked_by)`. Le `trigger_set_updated_at` est à poser comme sur les autres tables.

**À coder :**

- [ ] `create_player_token` et `verify_player_token` dans un module dédié, avec `PLAYER_TOKEN_SECRET` ajouté à la config, à `.env.example` et à la CI
- [ ] Extracteur `GameActor` : à partir du `Bearer` et de l'`{id}` de la route, renvoie `Storyteller { user_id }` ou `Player { player_id }` ; un JWT de compte n'est valide que pour le conteur de cette partie
- [ ] Pour rejoindre, un JWT de compte est lu s'il est présent mais n'est pas obligatoire (nouvel extracteur optionnel, `require_auth` ne convient pas ici)
- [ ] Rejoindre : en transaction avec verrou sur la partie ; statut `LOBBY` ; partie non pleine ; pseudo libre
- [ ] Un compte qui rejoint à nouveau retrouve son joueur et reçoit un nouveau jeton (idempotent)
- [ ] Un conteur ne peut pas être joueur de sa propre partie
- [ ] Pseudo : retirer les espaces autour, de 1 à 30 caractères ; pour un compte, `first_name` par défaut (`users` n'a pas de pseudo)
- [ ] `GET /api/games/{id}` : réservé aux membres, avec la vue selon l'acteur ; `NotFound` pour les autres
- [ ] **Attention au rate limit par IP :** à 10 requêtes par minute, un groupe sur le même Wi-Fi le dépasse vite. Créer un limiteur dédié pour `join`, nettement plus haut (par exemple 60 par minute), et relever celui de `login`/`register`

**Endpoints :**

| Méthode | Route | Accès | Effet |
|---|---|---|---|
| POST | `/api/games/join` | Public (JWT optionnel) | `{ room_code, nickname? }` → `{ game_id, player_id, player_token }` |
| GET | `/api/games/{id}` | Membre | Partie selon l'acteur |
| GET | `/api/games/{id}/players` | Membre | Joueurs selon l'acteur |
| POST | `/api/games/{id}/leave` | Joueur, en `LOBBY` | Quitte la partie |
| DELETE | `/api/games/{id}/players/{player_id}` | Conteur, en `LOBBY` | Exclut un joueur |
| PUT | `/api/games/{id}/seats` | Conteur | `[{ player_id, seat }]`, ordre autour de la table |
| POST | `/api/games/{id}/players/{player_id}/rejoin-code` | Conteur | Code à usage unique pour un invité qui a perdu son jeton |
| POST | `/api/games/rejoin` | Public | `{ room_code, code }` → nouveau `player_token` |

Pour le code de reprise, ajouter à `game_players` les colonnes `rejoin_code VARCHAR(6)` et `rejoin_code_expires_at TIMESTAMP`.

**Scénarios Cucumber :** invité avec pseudo ; invité sans pseudo refusé ; compte ; pseudo en double, quelle que soit la casse ; partie pleine ; code inconnu ; partie déjà lancée ; conteur qui tente de rejoindre ; joueur exclu dont le jeton renvoie 401 ; jeton d'une partie utilisé sur une autre ; non-membre qui lit une partie (404) ; compte qui rejoint deux fois.

**Fini quand :** un invité et un compte sont dans la même partie, et le joueur en trop est refusé.

---

## Étape 4 : Temps réel

**But :** pousser les événements aux téléphones et permettre la reconnexion.

**Dépendances :** feature `ws` d'`axum` ; en `dev-dependencies`, `tokio-tungstenite`.

**Refactor préalable :**

- [ ] Extraire de `Server::run` une fonction `build_app(state) -> Router` avec toutes les couches, pour que les tests utilisent la même application que la production
- [ ] Faire démarrer les tests WS sur un vrai serveur, sur un port éphémère (`127.0.0.1:0`), dans `tests/common/mod.rs`

**Le hub :**

```rust
pub enum Recipient { Storyteller, Player(Uuid) }

pub struct GameHub {
    rooms: DashMap<Uuid, DashMap<Recipient, ConnectionHandle>>,
}
```

- [ ] `GameHub` dans `AppState`, avec `send_to(game_id, recipient, event)` et `send_public(game_id, event)`
- [ ] Une seule connexion active par destinataire : la nouvelle remplace l'ancienne
- [ ] File `mpsc` bornée (64 par exemple) : si elle est pleine, fermer la connexion ; le client se reconnecte et reçoit un snapshot
- [ ] Ping toutes les 30 secondes, et fermeture si la connexion ne répond plus
- [ ] Ne jamais garder une connexion Postgres pendant la durée d'un WebSocket

**Événements :**

```rust
#[derive(Serialize, ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum GameEvent { /* ... */ }
```

Chaque message contient `type` et ses données. Événements de cette étape : `snapshot`, `player_joined`, `player_left`, `seats_updated`, `game_deleted`. Enregistrer `GameEvent` dans Swagger, qui ne décrit pas les WebSockets : ce schéma documente le format pour le front.

**Authentification :**

- [ ] Ticket à usage unique, valable 30 secondes, stocké en mémoire dans le hub, pour ne pas mettre de jeton durable dans l'URL
- [ ] Vérifier l'en-tête `Origin` à l'ouverture, car CORS ne s'applique pas aux WebSockets

**Ordre à la connexion, pour ne perdre aucun événement :**

1. Valider le ticket et enregistrer la file dans le hub
2. Lire le snapshot en base, avec son `last_seq`
3. Envoyer le snapshot
4. Vider la file en ignorant les événements dont `seq <= last_seq`

Ce tri se fait **côté serveur**, dans la tâche d'envoi du WebSocket. `seq` reste interne et n'est jamais envoyé aux clients : ses sauts révéleraient qu'il se passe quelque chose pendant la nuit. Le client demande simplement un nouveau snapshot à chaque reconnexion.

**Le snapshot selon l'acteur :**

- Tous : partie, phase, joueurs en vue publique
- Joueur : sa vue, son action de nuit en attente, ses messages reçus
- Conteur : tous les joueurs en vue conteur, cartes, étapes de nuit, vote en cours

**Endpoints :**

| Méthode | Route | Accès | Effet |
|---|---|---|---|
| POST | `/api/games/{id}/ws-ticket` | Membre | Renvoie un ticket |
| GET | `/api/games/{id}/ws?ticket=...` | Ticket | Ouvre le WebSocket |
| GET | `/api/games/{id}/state` | Membre | Snapshot selon l'acteur |

**À brancher :** publier les événements depuis les services de l'étape 3, après le commit.

**Tests :** scénarios sur vrai serveur, indépendants du World HTTP.

- [ ] Un joueur qui rejoint est annoncé aux autres
- [ ] Ticket réutilisé, expiré ou d'une autre partie : refusé
- [ ] La reconnexion renvoie un snapshot correct
- [ ] **Une connexion reste ouverte plus de 30 secondes**, pour vérifier que le `TimeoutLayer` global ne la coupe pas (test `#[ignore]` si trop lent)
- [ ] Le snapshot d'un joueur ne contient aucune information cachée d'un autre

**Fini quand :** un client se déconnecte, se reconnecte et retrouve son état.

---

## Étape 5 : Lancement et distribution

**But :** chaque joueur choisit une carte à son tour, sans doublon possible.

**À coder :**

- [ ] `start` : verrou sur la partie ; `LOBBY` ; `joueurs == player_count` ; tous les sièges attribués ; passage en `DISTRIBUTION`
- [ ] Mélanger les cartes et écrire leur `position` : sinon la position révélerait le rôle
- [ ] Tirer `pick_order` au hasard pour chaque joueur
- [ ] `pick_card` : en transaction, avec verrou sur la partie
  1. Vérifier le statut `DISTRIBUTION`
  2. Le joueur courant est celui au plus petit `pick_order` sans carte ; sinon 403
  3. `UPDATE game_cards SET picked_by = ? WHERE game_id = ? AND position = ? AND picked_by IS NULL` ; 0 ligne modifiée → 409
  4. Copier `role_id` et `shown_role_id` sur le joueur
  5. Si toutes les cartes sont prises : passer en `FIRST_NIGHT` et mettre `current_round` à 1
- [ ] La réponse de `pick_card` et les événements privés contiennent **uniquement `shown_role_id`**
- [ ] Le conteur peut passer le tour d'un joueur absent en choisissant une carte à sa place

**Événements :**

| Événement | Destinataire | Données |
|---|---|---|
| `distribution_started` | Tous | Nombre de cartes |
| `your_turn_to_pick` | Le joueur | Positions disponibles |
| `pick_turn_changed` | Tous | `player_id` courant |
| `card_picked` | Tous | Position prise, `player_id`, sans rôle |
| `your_role` | Le joueur | Rôle affiché et son texte |
| `role_assigned` | Conteur | Joueur, rôle réel, rôle affiché |
| `night_started` | Tous | Numéro de nuit, message identique pour tous |

**Endpoints :**

| Méthode | Route | Accès | Effet |
|---|---|---|---|
| POST | `/api/games/{id}/start` | Conteur | Lance la distribution |
| GET | `/api/games/{id}/cards` | Membre | Positions et disponibilité, sans rôle ; rôles inclus pour le conteur |
| POST | `/api/games/{id}/cards/{position}/pick` | Joueur à son tour, ou conteur avec `player_id` | Choisit la carte |

**Scénarios Cucumber :** lancement incomplet refusé ; pas ton tour ; carte prise ; deuxième carte refusée ; la dernière carte lance la nuit ; un joueur ne voit jamais le rôle d'un autre ; l'Ivrogne (selon ta source) voit son rôle affiché, le conteur le réel.

**Test de concurrence :** un test Rust, car Cucumber sert mal à ça. Avec `tokio::join!`, deux requêtes simultanées sur la même carte, en vérifiant un seul succès. Lancer aussi le cas du même joueur prenant deux cartes.

**Fini quand :** le test de concurrence passe de façon stable sur plusieurs exécutions.

---

## Étape 6 : Moteur de nuit

**But :** le conteur déroule la nuit depuis son téléphone, sans réveiller personne.

**Migration — `night_steps` :**

```sql
CREATE TYPE night_step_status AS ENUM ('PENDING', 'WAITING_PLAYER', 'RECEIVED', 'DONE', 'SKIPPED');

CREATE TABLE night_steps (
    id              UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    game_id         UUID NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    round           INT NOT NULL,
    position        INT NOT NULL,
    role_id         VARCHAR(50),           -- NULL pour une étape sans rôle
    player_id       UUID REFERENCES game_players(id) ON DELETE SET NULL,
    action_kind     VARCHAR(30) NOT NULL,
    instruction     TEXT NOT NULL,         -- consigne pour le conteur
    prompt          TEXT,                  -- texte montré au joueur
    status          night_step_status NOT NULL DEFAULT 'PENDING',
    player_choice   JSONB,
    final_choice    JSONB,
    resolution_note TEXT,
    created_at      TIMESTAMP NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMP NOT NULL DEFAULT NOW(),
    UNIQUE (game_id, round, position)
);
```

**À coder :**

- [ ] `generate_night_steps(game, round)` : à l'entrée d'une nuit, parcourir l'ordre du catalogue et créer une étape par rôle présent, plus les étapes sans rôle
- [ ] Chercher le joueur par son `role_id` **réel**, pour le conteur ; garder un rôle présent même si son joueur est mort, le conteur le passera : ne pas coder de règle ici
- [ ] Le conteur peut activer les étapes dans n'importe quel ordre, en passer, en ajouter
- [ ] `activate` : si l'étape attend un joueur, passer en `WAITING_PLAYER` et envoyer `night_prompt` à ce joueur seul
- [ ] `respond` : vérifier que le joueur est le bon, que l'étape l'attend, et le format selon `action_kind` (nombre de joueurs, joueurs de la partie, rôle connu) ; passer en `RECEIVED` et notifier uniquement le conteur
- [ ] `resolve` : `accepted`, `modified` ou `ignored`, avec `final_choice` et une note facultative
- [ ] `end_night` : le conteur fournit la liste des morts, éventuellement vide
  - Il peut clore la nuit même s'il reste des étapes, car il est souverain ; répondre avec la liste des étapes non traitées
  - Première nuit : pas d'annonce de mort, mais le conteur peut corriger un état si besoin
  - Passer en `DAY`, `day_phase = DISCUSSION` ; publier `day_started` et un événement `player_died` par mort
- [ ] **Messages du conteur :** enregistrés dans `game_events` avec `audience = player`, et restitués dans le snapshot du joueur

**Confidentialité :**

- [ ] `night_started` et le message d'attente sont strictement identiques pour tous les joueurs
- [ ] Aucun événement public n'est émis pendant la nuit tant que le conteur ne clôt pas
- [ ] `GET /night/prompt` renvoie la même forme pour tous, avec `prompt: null` si rien n'est attendu
- [ ] Vérifier qu'aucune réponse ni aucun événement joueur n'expose `seq`, un compteur d'étapes ou l'id d'une étape qui ne le concerne pas
- [ ] Le front devra garder le même écran pour tous : à noter dans le contrat d'API

**Événements :**

| Événement | Destinataire | Données |
|---|---|---|
| `night_prompt` | Le joueur | Id d'étape, `action_kind`, texte |
| `night_prompt_closed` | Le joueur | Id d'étape |
| `night_choice_received` | Conteur | Étape et choix |
| `storyteller_message` | Le joueur | Texte, ou rôle et joueurs à montrer |
| `day_started` | Tous | Numéro du jour |
| `player_died` | Tous | `player_id` |

**Endpoints :**

| Méthode | Route | Accès | Effet |
|---|---|---|---|
| GET | `/api/games/{id}/night` | Conteur | Étapes de la nuit |
| POST | `/api/games/{id}/night/steps` | Conteur | Ajoute une étape |
| POST | `/api/games/{id}/night/steps/{step_id}/activate` | Conteur | Envoie la demande au joueur |
| POST | `/api/games/{id}/night/steps/{step_id}/resolve` | Conteur | Accepte, modifie ou ignore |
| POST | `/api/games/{id}/night/steps/{step_id}/skip` | Conteur | Passe l'étape |
| GET | `/api/games/{id}/night/prompt` | Joueur | Sa demande en cours, ou `null` |
| POST | `/api/games/{id}/night/prompt/respond` | Joueur | Envoie son choix |
| POST | `/api/games/{id}/players/{player_id}/messages` | Conteur | Message privé |
| POST | `/api/games/{id}/night/end` | Conteur | `{ deaths: [] }`, passe au jour |
| POST | `/api/games/{id}/night/start` | Conteur | Depuis `DAY`, nouvelle nuit et étapes |

**Corrections du conteur, à ajouter ici :**

| Méthode | Route | Effet |
|---|---|---|
| PUT | `/api/games/{id}/players/{player_id}/state` | Modifie `alive`, `role_id`, `shown_role_id`, `ghost_vote_used`, `statuses` |
| POST | `/api/games/{id}/status` | Force un statut, hors `can_transition`, avec une raison obligatoire |

Chaque correction écrit un événement `correction` visible par le conteur. Si elle change une information publique (mort) ou le rôle affiché d'un joueur, l'événement correspondant part aux bons destinataires.

**Scénarios Cucumber :** génération et ordre des étapes depuis le catalogue ; rôle absent sans étape ; mauvais joueur qui répond ; mauvais format pour chaque gabarit ; réponse à une étape non active ; conteur qui modifie un choix ; message reçu par le seul destinataire ; nuit close avec étapes restantes ; un joueur n'obtient aucune étape via `/night`.

**Fini quand :** une première nuit et une nuit suivante se jouent de bout en bout, et aucun événement ne révèle qui agit.

---

## Étape 7 : Jour et fin de partie

**But :** boucler la partie.

**Migration — `nominations` et `votes` :**

```sql
CREATE TYPE nomination_status AS ENUM ('NOMINATED', 'VOTING', 'CLOSED', 'CANCELLED');

CREATE TABLE nominations (
    id           UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    game_id      UUID NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    round        INT NOT NULL,
    nominee_id   UUID NOT NULL REFERENCES game_players(id) ON DELETE CASCADE,
    nominator_id UUID REFERENCES game_players(id) ON DELETE SET NULL,
    status       nomination_status NOT NULL DEFAULT 'NOMINATED',
    yes_count    INT,
    executed     BOOLEAN,
    created_at   TIMESTAMP NOT NULL DEFAULT NOW(),
    updated_at   TIMESTAMP NOT NULL DEFAULT NOW()
);

-- Un seul vote ouvert à la fois par partie
CREATE UNIQUE INDEX idx_one_open_vote ON nominations (game_id) WHERE status = 'VOTING';

CREATE TABLE votes (
    nomination_id UUID NOT NULL REFERENCES nominations(id) ON DELETE CASCADE,
    player_id     UUID NOT NULL REFERENCES game_players(id) ON DELETE CASCADE,
    value         BOOLEAN NOT NULL,
    used_ghost    BOOLEAN NOT NULL DEFAULT FALSE,
    updated_at    TIMESTAMP NOT NULL DEFAULT NOW(),
    PRIMARY KEY (nomination_id, player_id)
);
```

**À coder :**

- [ ] `council` : le conteur passe de `DISCUSSION` à `COUNCIL` et peut revenir à la discussion
- [ ] `nominate` : **saisie par le conteur**, comme le prévoit `PRODUCT.md`, avec le nommé et le nominateur facultatif
- [ ] `open_vote` : passe la nomination à `VOTING` et `day_phase = VOTING`
- [ ] `vote` : en transaction ; vote ouvert ; un joueur mort qui a déjà utilisé son vote fantôme ne peut voter que non (selon ta source) ; `value` modifiable tant que c'est ouvert
- [ ] `close_vote` : compter les oui, marquer `used_ghost` et `ghost_vote_used` pour les morts ayant voté oui, publier le résultat
- [ ] `decide` : le conteur saisit `executed: true/false` ; si oui, le nommé meurt et `player_died` part à tous
- [ ] **Aucun calcul de seuil ou de majorité imposé :** l'app affiche le décompte, le conteur décide
- [ ] Le passage à la nuit reste une action séparée du conteur (`/night/start`), qui gère ainsi le cas sans exécution et l'incrémentation de `current_round`
- [ ] `end_game` : `{ winner, reason }`, passage à `ENDED`, événement public avec tous les rôles si la révélation est confirmée
- [ ] Une partie `ENDED` refuse toute action de jeu (409), sauf `POST /status` du conteur ; retirer la room du hub

**Événements :**

| Événement | Destinataire | Données |
|---|---|---|
| `council_opened`, `council_closed` | Tous | |
| `player_nominated` | Tous | Nommé, nominateur |
| `vote_opened` | Tous | Nomination |
| `vote_progress` | Conteur | Votes reçus |
| `vote_closed` | Tous | Décompte et détail selon ta décision |
| `execution_decided` | Tous | Nommé, résultat |
| `game_ended` | Tous | Camp gagnant, rôles révélés |

**Endpoints :**

| Méthode | Route | Accès | Effet |
|---|---|---|---|
| POST | `/api/games/{id}/day/council` | Conteur | `{ open: bool }` |
| POST | `/api/games/{id}/nominations` | Conteur | Crée une nomination |
| GET | `/api/games/{id}/nominations` | Membre | Nominations du jour |
| DELETE | `/api/games/{id}/nominations/{nomination_id}` | Conteur | Annule une nomination |
| POST | `/api/games/{id}/nominations/{nomination_id}/open-vote` | Conteur | Ouvre le vote |
| POST | `/api/games/{id}/nominations/{nomination_id}/vote` | Joueur | `{ value: bool }` |
| POST | `/api/games/{id}/nominations/{nomination_id}/close-vote` | Conteur | Clôt et compte |
| POST | `/api/games/{id}/nominations/{nomination_id}/decide` | Conteur | `{ executed: bool }` |
| POST | `/api/games/{id}/end` | Conteur | Termine la partie |

**Scénarios Cucumber :** vote hors phase ; deux votes ouverts simultanément ; vote modifié avant clôture ; vote après clôture ; un mort vote oui et consomme son vote fantôme ; un mort sans vote fantôme ne peut plus voter oui ; pas d'exécution ; exécution puis mort publique ; corrections après un mauvais clic ; action sur partie terminée.

**Test de bout en bout :** un scénario complet avec la composition minimale : création, lobby, distribution, première nuit, jour, vote, exécution, seconde nuit, fin.

**Fini quand :** le scénario de bout en bout passe.

---

## Étape 8 : Durcissement

**But :** tenir une vraie soirée de jeu.

**Fiabilité :**

- [ ] Test : redémarrer le serveur en pleine partie, puis vérifier que les clients se reconnectent et retrouvent leur état
- [ ] Les tickets WS perdus au redémarrage sont sans gravité : le client en redemande un
- [ ] Arrêt propre du serveur (`with_graceful_shutdown`), qui ferme les WebSockets
- [ ] Limiter le nombre de connexions WS par IP ou par partie

**Sécurité :**

- [ ] Relecture de tous les DTO et événements : aucun rôle, statut caché ou jeton ne fuit
- [ ] Vérifier les logs : aucun rôle, jeton ou ticket (`TraceLayer` n'enregistre que le chemin, à confirmer)
- [ ] **`GET /api/users` et `/api/users/{id}` :** n'importe quel compte peut aujourd'hui lire les emails des autres. Restreindre ces routes
- [ ] Revoir tous les limiteurs avec un groupe réel sur le même Wi-Fi

**Maintenance :**

- [ ] Tâche périodique qui supprime les parties terminées ou abandonnées depuis X jours, comme celle qui nettoie déjà le rate limiting
- [ ] Index sur `game_events (game_id, audience, player_id)`, `night_steps (game_id, round)` et `nominations (game_id, round)`
- [ ] Relire le pool (`DATABASE_MAX_CONNECTIONS=10`) : suffisant pour plusieurs tables, à vérifier

**Déploiement** (tu as retiré `cd.yml` et `render.yaml`) :

- [ ] Choisir un hébergeur qui accepte les WebSockets longue durée et garde une instance active ; un hébergeur qui endort le service couperait les parties
- [ ] Vérifier le `Dockerfile`, notamment la version de Rust et le catalogue s'il n'est pas embarqué
- [ ] Remettre un pipeline de déploiement
- [ ] Configurer `CORS_ALLOWED_ORIGINS`, `ENVIRONMENT=production` et les secrets, dont `PLAYER_TOKEN_SECRET`

**Validation :**

- [ ] Une vraie partie sur de vrais téléphones, verrouillages d'écran compris
- [ ] Mettre `PRODUCT.md` et `CLAUDE.md` à jour avec les décisions finales

**Fini quand :** une vraie partie s'est terminée sans intervention technique.

---

## Récapitulatif des endpoints

Toutes les routes sont préfixées par `/api`.

| Domaine | Routes |
|---|---|
| Scripts | `GET /scripts`, `GET /scripts/{id}`, `GET /scripts/{id}/compositions/{players}` |
| Partie | `POST /games`, `GET /games`, `GET /games/{id}`, `DELETE /games/{id}`, `PUT /games/{id}/composition` |
| Lobby | `POST /games/join`, `POST /games/rejoin`, `GET /games/{id}/players`, `POST /games/{id}/leave`, `DELETE /games/{id}/players/{player_id}`, `PUT /games/{id}/seats`, `POST /games/{id}/players/{player_id}/rejoin-code` |
| Temps réel | `POST /games/{id}/ws-ticket`, `GET /games/{id}/ws`, `GET /games/{id}/state` |
| Distribution | `POST /games/{id}/start`, `GET /games/{id}/cards`, `POST /games/{id}/cards/{position}/pick` |
| Nuit | `GET /games/{id}/night`, `POST /games/{id}/night/start`, `POST /games/{id}/night/end`, `POST /games/{id}/night/steps`, `POST /games/{id}/night/steps/{step_id}/activate`, `.../resolve`, `.../skip`, `GET /games/{id}/night/prompt`, `POST /games/{id}/night/prompt/respond` |
| Messages | `POST /games/{id}/players/{player_id}/messages` |
| Jour | `POST /games/{id}/day/council`, `POST /games/{id}/nominations`, `GET /games/{id}/nominations`, `DELETE /games/{id}/nominations/{nomination_id}`, `.../open-vote`, `.../vote`, `.../close-vote`, `.../decide` |
| Corrections | `PUT /games/{id}/players/{player_id}/state`, `POST /games/{id}/status` |
| Fin | `POST /games/{id}/end` |

---

## Hors périmètre v1

- Autres scripts que Trouble Brewing et scripts personnalisés
- Voyageurs (Travelers)
- Calcul automatique des effets de rôle, des conditions de victoire et des seuils d'exécution
- Plusieurs instances du serveur, Redis
- Délégation du rôle de conteur
- Historique et statistiques de parties
- Réinitialisation de mot de passe et vérification d'email
