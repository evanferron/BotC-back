# AGENTS.md

Instructions pour les agents IA qui travaillent sur ce dépôt. Le `README.md` s'adresse aux développeurs
(démarrage, endpoints, exploitation, CI) ; ce fichier contient les règles et recettes pour modifier le code
correctement du premier coup. En cas de doute, le code fait foi.

## Projet : BotC-back

API de la PWA compagnon de **Blood on the Clocktower** (jeu de déduction sociale en présentiel, 5 à 15 joueurs).
Le jeu reste en face à face ; l'application gère l'état de la partie et **toutes les interactions de nuit**.
Le front est une PWA React (dépôt séparé). Le conteur a une interface différente des joueurs et un contrôle total.

**À lire avant de coder une fonctionnalité de jeu** : `docs/PRODUCT.md` (parcours de partie, règles métier,
questions ouvertes) et `docs/PLAN.md` (plan d'implémentation ; sa section « Mise à jour » prévaut sur le reste).

### État
- **Tout le monde a un compte** (pseudo unique sans tenir compte de la casse + mot de passe), conteur comme joueurs : pas d'invité, ni email,
  ni prénom, ni nom. `game_players.user_id` est obligatoire.
- Schéma de jeu en place (`src/db/`) : référentiel (`scripts`, `roles` avec ordre de nuit et gabarit d'action,
  `composition_templates`), partie (`games`, `game_players`, `game_cards`), nuit (`night_actions` = une ligne par
  étape, `player_messages`, `demon_bluffs`, `player_tokens`), jour (`nominations`, `votes`, `day_actions`),
  journal (`game_events`), annulation (`game_snapshots`), exclusions du lobby (`game_kicks`).
- `modules/game` : `lobby.rs` (création, rejoindre par code, joueurs, quitter, exclure), `distribution.rs`
  (lancement et distribution des cartes), `dev.rs` (table complétée par des comptes de test), `access.rs` (accès
  à une partie, verrous, pause), `roles.rs` (identifiants des rôles appliqués par le moteur), `journal/log.rs`
  (écriture du journal). Sous-module `modules/game/night` : `steps.rs` (conteur), `prompt.rs` (joueur),
  `messages.rs`, `choice.rs` (validation d'un choix), `plan.rs` (liste des réveils).
  Nuit automatique (`night/autopilot/`, rôles d'information dans `infos.rs`, attaque du Démon dans `demon.rs`) : à la tombée de la nuit, tous les rôles qui choisissent reçoivent leur
  demande en même temps ; à chaque réponse, les étapes sont traitées dans l'ordre du script jusqu'à la première
  qui attend un joueur (poison et protection posés, Diable qui tue sauf Moine/Soldat, Diable qui se tue → un Sbire
  hérite, informations calculées dans `night/info.rs` et envoyées, fausses si la capacité ne fonctionne pas).
  Morts proposés (`night_death_proposed`), nuit résolue (`night_resolved`) ; le conteur lève le jour. Les étapes
  `custom` restent manuelles. Fausse piste de la Diseuse tirée à la première nuit (`night/effects.rs`).
  Sous-module `modules/game/day` (`service.rs` : lecture, conseil, fin du jour ; `votes.rs` ; `slay.rs`) : conseil, nominations, votes publics et définitifs (clôture automatique quand
  tous ceux qui peuvent voter ont répondu ; un joueur parti ne vote plus et ne compte plus dans le seuil, le
  conteur ne vote jamais), échafaud (seuil = moitié des vivants encore à table arrondie au-dessus, égalité =
  personne), fin du jour (exécution puis nuit). Règles pures dans `day/rules.rs`, testées unitairement.
  Sous-module `modules/game/composition` : composition choisie par le conteur pendant le lobby (`GET`/`PUT
  …/composition`, liste vide = tirage au hasard au lancement). Seul l'injouable est refusé (`INVALID_COMPOSITION` :
  nombre de cartes, rôle hors script ou en double, pas de Démon, rôle affiché de l'Ivrogne invalide) ; une
  répartition inhabituelle reste le choix du conteur. Règles pures dans `composition/rules.rs`, tirage dans `draw.rs`.
  Propositions non enregistrées : tirage (`POST …/composition/draw`) et compositions conseillées
  (`GET …/composition/suggestions`), définies dans `data/scripts/` (`presets`) comme des listes de rôles par ordre
  de préférence et tronquées selon la répartition conseillée (`presets.rs`) : une même composition vaut de 5 à
  15 joueurs.
  Sous-module `modules/game/grimoire` : état complet des joueurs pour le conteur et correction
  (`PUT …/players/{player_id}/state`) : vie, vote fantôme, rôle réel, rôle affiché, rôle de façade
  (`registered_role_id`, utilisé par la Vierge), équipe, note ; ordre de la table (`PUT …/seats`, liste complète
  des joueurs dans le sens horaire, de la distribution à la fin). Les listes de joueurs suivent toujours cet
  ordre (`seat_position`, puis arrivée). Le changement de phase libre (`PUT /games/{id}`)
  n'existe plus : chaque transition passe par une action dédiée.
  Statuts du conteur (`modules/game/tokens.rs`, table `player_tokens`) : empoisonné, ivre, protégé, fausse piste,
  marqué ; posés via le champ `tokens` de la correction, visibles du seul conteur. Empoisonné et ivre neutralisent la
  Vierge et le Maire ; le poison et la protection tombent à l'entrée de la nuit suivante (`tokens_expired`).
  Sous-module `modules/game/end` : fin déclarée par le conteur (`POST /end`, `winner` + `reason`, rejouable sur
  une partie terminée pour changer le camp) et récapitulatif (`GET /summary`, refusé avant la fin : aucun rôle ne
  doit fuiter en cours de partie). Une partie `ENDED` refuse toute action de jeu, sauf ce changement de camp.
- `modules/script` : catalogue en lecture seule (`GET /scripts`, `GET /scripts/{id}`), sans lien avec une partie :
  il ne peut donc pas révéler une composition. Le front s'en sert pour la liste des rôles, hors partie comme en partie
  (il n'y a pas de route des rôles par partie).
- `modules/realtime` : WebSocket par partie (signal « la partie a changé », le front relit).
- Scripts et rôles : `data/scripts/*.json`, embarqués (`include_str!`) et synchronisés en base par `src/seed/`
  au démarrage du serveur (`app/server.rs`), par `cargo run --bin seed` et au début des tests.

### Règles du projet
- **Informations cachées** : un joueur ne reçoit jamais le rôle, l'alignement ou un statut caché d'un autre joueur.
  Le serveur filtre (DTO distincts selon le lecteur), le client n'est pas de confiance. Une partie n'est visible
  que de ses membres : `GAME_NOT_FOUND` pour les autres, comme pour une partie inexistante.
- **Enums Postgres** en MAJUSCULES : chaque enum Rust `DbEnum` porte `#[DbValueStyle = "SCREAMING_SNAKE_CASE"]`
  et garde `Serialize, Deserialize, ToSchema` (ce sont des valeurs partagées avec les DTO).
- **Règles du jeu** : ne pas les inventer (voir `docs/PRODUCT.md`, sinon demander). Les données de rôles vivent
  dans `data/scripts/` (ordres et gabarits de nuit, place des informations d'équipe, contraintes de cible,
  compositions conseillées), pas dans le code. Les capacités appliquées automatiquement (nuit automatique, Vierge
  et Maire dans `day/rules.rs`) désignent les rôles par les constantes de `modules/game/roles.rs`, jamais par une
  chaîne littérale. Le conteur peut neutraliser une capacité (`suppress_abilities`, rôle empoisonné).
- **Les phases sont des sous-modules de `game`** (`modules/game/<phase>/`) : elles partagent l'accès à la partie
  (`game::access`) et le journal (`game::journal::log::log_event`).
- **Signatures de service** : `(conn, user_id, game_id, …)`. Une action qui modifie une partie ouvre une
  transaction et verrouille la ligne `games` avant toute lecture, via `game::access` : `lock_as_storyteller`
  (refusé pendant la pause), `load_as_player(…, true)` (idem, pour un joueur), `lock_as_storyteller_during_pause`
  pour les seules actions qui gèrent la table (pause, passation, fermeture, fin, annulation, grimoire, messages,
  exclusion). Une nouvelle action est donc bloquée par défaut pendant la pause. Lecture : `load_as_storyteller`,
  `load_game_for_member`.
- **`seed`** (`src/seed/`) dépend de `common` et `db` ; il est utilisé par `app`, `bin/seed`, les tests et la route
  de développement `POST /games/{id}/dev/fill` (comptes de test). Aucune autre dépendance des modules vers `seed`.
- **Temps réel** : toute action réussie sur `/games/{id}/…` est signalée à tous les membres, sauf si le
  service en décide autrement via `modules/realtime/notify` : `concerned_only(user_id)` pour l'action d'un
  joueur qui ne doit pas faire vibrer toute la table (réponse de nuit, lecture d'un message ; seuls le conteur,
  l'acteur et les joueurs visés par un événement `PLAYER` sont prévenus, un événement `PUBLIC` rétablit le
  signal pour tous), `revoke` pour fermer les écrans d'un compte qui perd l'accès, `reconnect` pour un compte
  qui change de place. `log_event` déclare lui-même le public de chaque événement.
- **Contraintes de rôle dans les données** : `can_choose_self` (défaut `true`, le Moine `false`) est vérifié
  par `validate_choice` et exposé au front (`PromptResponse`, `NightStepResponse`). Une nouvelle contrainte de
  cible suit le même chemin : champ dans `data/scripts/`, colonne `roles`, vérification, exposition.
- Codes d'erreur du projet : section « Métier » de `error_codes!` (`GAME_NOT_FOUND`, `WRONG_PHASE`,
  `NOT_YOUR_TURN`, `INVALID_STEP_STATE`…). Le front teste le `code`, jamais le message.

### Commandes en plus
```bash
cargo run --bin seed                  # resynchronise scripts et rôles (idempotent)
cargo run --bin seed -- --dev-users   # + comptes de test « conteur », « joueur1 » à « joueur15 » (refusé en production)
cargo run --bin openapi               # régénère openapi.json (types du front) : après tout changement de route, DTO ou code d'erreur
.\script\cov.ps1                     # couverture (PowerShell)
```
Développement sous Windows (PowerShell) avec l'éditeur Zed.

---

API REST Rust : **Axum 0.8 · Diesel 2.4 + diesel-async (PostgreSQL 18) · utoipa (OpenAPI) · JWT**.
Edition 2024, MSRV `rust-version = "1.89"` (`Cargo.toml`).

## Commandes

```bash
docker compose up -d                       # PostgreSQL dev (5432) + test (5433)
cp .env.example .env                       # une seule fois
cargo run                                  # API sur :8080, Swagger sur /swagger-ui, migrations appliquées au démarrage

cargo fmt --check                          # ┐
cargo clippy --all-targets -- -D warnings  # │ ce que vérifie la CI (bloquant)
cargo test                                 # ┘ unitaires + tests/*.rs + Cucumber (base de test requise)
cargo audit                                # vulnérabilités (non bloquant en CI)

diesel migration generate create_<table>s  # nouvelle migration (diesel_cli --features postgres-bundled)
diesel migration run                       # applique et régénère src/db/schema.rs
```

**Une tâche est terminée quand** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` et
`cargo test` passent, et que le comportement ajouté est couvert par un test.

## Architecture

```
src/
├── main.rs  lib.rs  config.rs   config.rs : toute la configuration (variables d'env)
├── app/      assemblage et démarrage : router (mod.rs), server.rs, openapi.rs, telemetry.rs
├── common/   partagé : error.rs, extract.rs, jwt.rs, password.rs, pagination.rs, state.rs,
│             middlewares/{rate_limit,request_id}.rs
├── db/       pool + migrations (mod.rs), repository.rs (générique), schema.rs, <table>/{model,repository}.rs
└── modules/  fonctionnalités HTTP : <module>/{mod.rs, handler.rs, service.rs, dto.rs}
```

### Règles de dépendance (à respecter strictement)

- `app → modules → (common, db)` · `db → common` · `common → config`.
- **Rien n'importe `app`** (sauf `main.rs` et les tests).
- **`common` n'importe jamais un module.** Si du code de module devient partagé, il descend dans `common`.
- **`db` ignore le HTTP** (pas d'axum, pas de DTO). Une table peut exister sans module, et inversement.
- **Un module n'importe jamais un autre module** (aucune exception). Ce dont deux modules ont besoin
  descend dans `common` (ex. `common/password.rs`, utilisé par `auth` et `user`) ou dans `db`.

### Rôle de chaque couche dans un module

| Fichier | Contient | Ne contient pas |
|---------|----------|-----------------|
| `mod.rs` | `pub fn routes() -> OpenApiRouter<AppState>` | logique |
| `handler.rs` | extraction (State, AuthUser, Validated*), appel du service, code HTTP | SQL, règles métier |
| `service.rs` | règles métier, vérification de propriété, conversion modèle → DTO | types axum |
| `dto.rs` | structs requête (`Deserialize + Validate + ToSchema`) et réponse (`Serialize + ToSchema`, `From<Model>`) | modèles Diesel |

Les modèles Diesel (`db/<table>/model.rs`) ne dérivent pas `Serialize` : une réponse passe toujours par un DTO.

Module de référence à copier : **`modules/user`** (+ `db/user`) pour un CRUD simple (pagination,
authentification, vérification du propriétaire avec `ensure_self`) ; **`modules/game`** pour un module de jeu
(transactions, verrou sur la partie, journal, DTO filtrés selon le lecteur).
Les exemples ci-dessous parlent de `posts` / `comments` : ils illustrent le format, ces tables n'existent pas ici.

## Recettes

### Ajouter un endpoint ou un module

1. `src/modules/<module>/` avec `mod.rs`, `handler.rs`, `service.rs`, `dto.rs` (même format que `user`).
2. `pub mod <module>;` dans `src/modules/mod.rs`.
3. `.merge(<module>::routes())` dans `api_router()` (`src/app/mod.rs`).
4. Si le module introduit un nouveau `tag` OpenAPI, ajouter sa description dans `tags(...)` (`src/app/openapi.rs`).

Le chemin, la méthode **et** la doc OpenAPI viennent de `#[utoipa::path]` ; il n'y a rien à déclarer ailleurs.

```rust
// handler.rs — chemin SANS le préfixe /api (ajouté par app/mod.rs)
#[utoipa::path(
    post, path = "/posts", tag = "posts",
    security(("bearer_auth" = [])),
    request_body = CreatePostRequest,
    responses(
        (status = 201, body = PostResponse),
        (status = 401, body = ErrorResponse),
        (status = 422, description = "Données invalides (VALIDATION_FAILED)", body = ErrorResponse),
    )
)]
pub async fn create(
    State(state): State<AppState>,
    user: AuthUser,                                   // route protégée
    ValidatedJson(payload): ValidatedJson<CreatePostRequest>, // corps : toujours en dernier
) -> Result<(StatusCode, Json<PostResponse>), ApiError> {
    let mut conn = state.pool.get().await?;
    let post = service::create(&mut conn, user.id, payload).await?;
    Ok((StatusCode::CREATED, Json(post)))
}

// mod.rs — un routes!(...) par chemin (les handlers d'un même chemin sont groupés)
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(handler::get_all, handler::create))                    // /posts
        .routes(routes!(handler::get_by_id, handler::update, handler::delete)) // /posts/{id}
}
```

Ordre des paramètres d'un handler : `_: AuthRateLimit` (routes d'authentification sensibles uniquement),
`State`, `AuthUser`, `ValidatedPath`, `ValidatedQuery`, `CookieJar`, puis le corps (`ValidatedJson`)
**en dernier** (contrainte d'axum : le corps consomme la requête).

### Ajouter une table

1. `diesel migration generate create_<table>s`, puis écrire `up.sql` / `down.sql` (une migration par table, voir
   « Migrations » plus bas) :

   ```sql
   CREATE TABLE comments (
       id         UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
       post_id    UUID        NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
       content    TEXT        NOT NULL,
       created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
       updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
   );
   CREATE INDEX idx_comments_post_id_created_at ON comments (post_id, created_at DESC);
   SELECT diesel_manage_updated_at('comments'); -- met à jour updated_at à chaque UPDATE
   ```
   ```sql
   DROP TABLE IF EXISTS comments;
   ```
   Conventions : UUID, `TIMESTAMPTZ` (jamais `TIMESTAMP`), `diesel_manage_updated_at` sur chaque table
   ayant `updated_at`, index sur les clés étrangères. `id`, `created_at` et `updated_at` sont générés par
   la base : ils n'apparaissent pas dans la struct `New<Model>` d'insertion.
2. `diesel migration run` → `src/db/schema.rs` est régénéré (ne pas l'éditer à la main).
3. `src/db/<table>/` avec `mod.rs`, `model.rs`, `repository.rs` (copier `db/user`), puis `pub mod <table>;`
   dans `src/db/mod.rs`. Dates : `chrono::DateTime<Utc>`.

### Migrations

Une migration par table (`create_<table>`), qui crée la table dans sa forme finale (colonnes, index,
contraintes, trigger) : pas d'`ALTER TABLE`. Tant qu'aucune base n'a de données à conserver, une évolution du
schéma modifie la migration de la table concernée et impose de recréer la base
(`docker compose down -v && docker compose up -d`, base de test comprise). Dès qu'une base doit être conservée
(production), on revient à des migrations additives : une nouvelle migration par changement.

`diesel.toml` désactive les enums Rust de `print-schema` (`generate_rust_enum_definitions = false`) : les enums
viennent de `diesel-derive-enum` dans `src/db/<table>/model.rs`. L'ordre des colonnes d'une table compte : les
modèles `Queryable` lisent les colonnes dans l'ordre de `schema.rs`, donc dans l'ordre de la table.

### Repository : méthodes génériques

Chaque capacité est un trait implémenté par une macro. N'implémenter que ce qui est utilisé.

```rust
pub struct CommentRepository;
crate::impl_find_by_id!(CommentRepository, Comment, crate::db::schema::comments, Uuid);
crate::impl_delete!(CommentRepository, crate::db::schema::comments, Uuid);
crate::impl_paginate!(CommentRepository, Comment, crate::db::schema::comments, created_at);
// impl_base_repository! = find_all + find_by_id + delete ; aussi impl_exists!, impl_count!, impl_soft_delete!
```

- Pour **appeler** ces méthodes : `use crate::db::repository::prelude::*;` (sinon erreur « method not found »).
- Méthodes spécifiques (insert, update, recherche par email, jointures) : bloc `impl` classique dans le même fichier.
- Pagination filtrée : `Repo::find_paginated_by(conn, params, || Box::new(comments::post_id.eq(id)))`.

### Erreurs

Toutes les erreurs passent par `ApiError` (`src/common/error.rs`) et sont renvoyées au format
RFC 9457 avec un `code` stable. **Ajouter un code = une ligne** dans `error_codes!` :

```rust
CommentNotFound => (NOT_FOUND, "Comment not found"),
```

```rust
let post = Repo::find_by_id(conn, id).await?.ok_or(ErrorCode::PostNotFound)?;              // code seul
return Err(ApiError::new(ErrorCode::Forbidden).with_detail("You can only edit your own posts"));
let file = std::fs::read(path).map_err(ApiError::internal)?; // 500 : cause loggée, jamais envoyée au client
```

- Les erreurs Diesel, du pool et de `validator` se convertissent avec `?`.
- Ne jamais mettre d'information interne (SQL, chemin, message d'une lib) dans `with_detail`.
- Pas de `unwrap()` / `expect()` hors tests et démarrage.
- Codes HTTP : validation → 422 `VALIDATION_FAILED`, JSON mal formé → 400, ressource absente → 404 `<X>_NOT_FOUND`.

### Authentification, propriété, validation, pagination

- **Route protégée** : ajouter `user: AuthUser` au handler (`user.id` = UUID de l'utilisateur).
- **Signature des services** : `(conn, <utilisateur authentifié>, <id de la ressource>, payload)`,
  ex. `service::update(&mut conn, user.id, params.id, payload)`.
- **Propriété** : vérifier dans le service (jamais dans le handler) et renvoyer `ErrorCode::Forbidden` :
  `ensure_self` dans `user/service.rs`, `require_storyteller` dans `game/access.rs`.
- **Mots de passe** : `common::password::{hash_password, verify_password}` (bcrypt hors du runtime async,
  coût réduit en debug). Ne pas appeler `bcrypt` directement.
- **Rate limit strict** : ajouter `_: AuthRateLimit` en premier paramètre d'un handler sensible (limite par IP,
  `RATE_LIMIT_AUTH_RPM`) ; la limite globale (`RATE_LIMIT_RPM`) s'applique déjà à toute l'API.
- **Validation** : DTO avec `#[derive(Validate)]` + `#[serde(deny_unknown_fields)]`, extrait via
  `ValidatedJson` / `ValidatedQuery` / `ValidatedPath` (`UuidParam` pour `{id}`). Messages de validation en anglais.
- **Pagination** : `ValidatedQuery<PaginationQuery>` → `PaginationParams::from(...)` → repository
  `find_paginated` / `find_paginated_by` → `PaginatedResponse<T>` (`.map(Dto::from)` pour convertir).
  Dans `#[utoipa::path]` : `params(PaginationQuery)` et `body = PaginatedResponse<XxxResponse>`
  (voir `user/handler.rs::get_all` ou `game/handler.rs::get_all`).
- **Réponses d'auth** : `register` → `RegisterResponse` ; `login` / `refresh` → `TokenResponse`
  (access token dans le corps, refresh token en cookie HttpOnly).
- **Ne jamais exposer** un modèle Diesel directement : passer par un DTO de réponse (`impl From<Model> for Dto`).

### Configuration

Ajouter une variable : champ dans la struct concernée de `src/config.rs` (`ServerConfig`, `HttpConfig`,
`RateLimitConfig`, `DatabaseConfig`, `JwtConfig`), lecture via `env.or("NOM", défaut)`, `env.required("NOM")`
ou `env.seconds("NOM_SECS", défaut)` pour une durée, documentation dans `.env.example`, test dans `config.rs`.
Ne jamais lire `std::env::var` ailleurs que dans `config.rs`.

- Toute durée est en secondes et son nom finit par `_SECS`.
- Renommer une variable : ajouter `(ancien, nouveau)` à `RENAMED_VARS` ; l'ancien nom fait alors échouer le
  démarrage avec un message indiquant le nouveau, au lieu d'être ignoré silencieusement.

## Tests

| Type | Où | Base de données |
|------|----|-----------------|
| Unitaires | `#[cfg(test)] mod tests` dans le fichier | non |
| Santé | `tests/health.rs` | router complet via `common::test_state()` |

| E2E | `tests/features/*.feature` + `tests/steps/*_steps.rs` (Cucumber) | vidée à chaque scénario (`clean_db`) |

Helpers partagés : `tests/common/mod.rs` (`get_test_app`, `test_state`, `test_pool`, `test_config`, `test_db_url`,
`reset_db`, `clean_db`). Un fichier de `tests/` qui n'en utilise qu'une partie déclare `#[allow(dead_code)] mod common;`.

**Base de test** : `reset_db` (migrations rejouées + données de référence) n'est appelé **qu'une fois**, au lancement
de Cucumber. Entre les scénarios, `clean_db` vide comptes et parties (`TRUNCATE users, games CASCADE`) : rejouer
les migrations recréerait les enums Postgres avec de nouveaux OID, que le pool de test garde en cache (erreurs 500).

Ajouter des scénarios E2E pour un module :

1. `tests/features/<module>.feature` (étapes en français, `Background: Given la base de données est réinitialisée`).
2. `tests/steps/<module>_steps.rs`, déclaré dans le bloc `mod steps` de `tests/cucumber.rs`.
3. Utiliser `ApiWorld` (`tests/steps/world.rs`) : `send`, `send_as_current`, `login_as`, `user_id_of`,
   `table_json(step)`. Les comptes sont identifiés par leur pseudo. L'état d'une partie (`game_id`, `room_code`,
   `player_ids`, `step_id`) et les helpers `send_as` / `join_with_code` sont dans `ApiWorld` / `game_steps.rs`.
4. Steps communs déjà disponibles (`common_steps.rs`) : connexion (`je suis connecté en tant que …`),
   `le statut de la réponse est {int}`, `la réponse contient:` (table champ/valeur, ex. `| code | GAME_NOT_FOUND |`),
   `la réponse contient un champ …`, `le champ … de la réponse vaut …`, `la réponse signale une erreur sur le champ …`.

Un step sans implémentation fait échouer le run (`fail_on_skipped`).

## Pièges connus

- **Chemins utoipa** : sans `/api` (`path = "/posts"`), le préfixe est ajouté par `nest("/api", …)`.
- **Crates 0.x** (diesel-async, utoipa-axum…) : une montée « mineure » (0.10 → 0.11) peut être cassante.
  Dependabot les range dans la PR groupée « minor/patch » : c'est la CI qui détecte la casse.
- **MSRV 1.89** : pas d'API de la std plus récente (clippy `incompatible_msrv` le signale).
- **`schema.rs`** est généré : toute modification passe par une migration.
- **libpq n'est pas nécessaire** pour l'API ni les tests (diesel-async) ; seul `diesel_cli` l'embarque (`postgres-bundled`).
- **Logs** : `tracing` uniquement (`tracing::info!`…), jamais `println!`. Les 5xx sont déjà loggées par `ApiError`.
- **Méthodes de repository introuvables** : importer `crate::db::repository::prelude::*`.
- **Documentation** : une convention qui change se reporte ici et, si elle concerne les développeurs, dans le
  `README.md` ; les deux ne doivent jamais se contredire.

## Conventions

- Code et identifiants en anglais ; commentaires et doc (`///`, `//!`) en français ; messages d'erreur et de
  validation de l'API en anglais.
- Commits : anglais, minuscules, impératif, un sujet par commit (ex. `add comment module`).
- Pas de nouvelle dépendance sans nécessité ; vérifier sa compatibilité MSRV.
