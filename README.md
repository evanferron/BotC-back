# BotC-back

API de la PWA compagnon de **Blood on the Clocktower** (jeu de déduction sociale en présentiel) —
Axum 0.8 · Diesel 2.4 async · PostgreSQL 18 · JWT.

Le jeu reste en face à face : l'application gère l'état de la partie et les interactions de nuit
(le conteur ne réveille plus les joueurs un par un). Le front est une PWA React, dans un dépôt séparé.

> Ce README s'adresse aux développeurs. Les conventions à l'usage des agents IA (recettes, pièges,
> règles du projet) sont dans [`AGENTS.md`](AGENTS.md). Le produit est décrit dans [`docs/PRODUCT.md`](docs/PRODUCT.md)
> et le plan d'implémentation dans [`docs/PLAN.md`](docs/PLAN.md).

---

## Prérequis

- Rust 1.89+ (`rust-version` du `Cargo.toml`)
- Docker (PostgreSQL en local)
- `diesel_cli` **2.4 ou plus** (même version que la crate `diesel`), pour créer des migrations et régénérer
  `src/db/schema.rs`. Une version plus ancienne refuse `diesel.toml` (`generate_rust_enum_definitions` lui est
  inconnu). Le plus simple sous Windows est le binaire précompilé (PowerShell) :
  `irm https://github.com/diesel-rs/diesel/releases/latest/download/diesel_cli-installer.ps1 | iex`.
  Depuis les sources : `cargo install diesel_cli --no-default-features --features postgres-bundled --force`,
  dans PowerShell avec Strawberry Perl (`winget install StrawberryPerl.StrawberryPerl`) : la compilation
  d'OpenSSL échoue avec le Perl de Git Bash

L'API n'a pas besoin de `libpq` : tout passe par `diesel-async` (driver 100 % Rust), migrations comprises.
Seul `diesel_cli` utilise libpq, compilée et embarquée par la feature `postgres-bundled`.

---

## Démarrage rapide

```bash
# 1. Lancer PostgreSQL (dev sur 5432, tests sur 5433)
docker compose up -d

# 2. Configurer l'environnement
cp .env.example .env

# 3. Démarrer le serveur (migrations et données de référence appliquées au démarrage)
cargo run --bin server

# Optionnel : comptes de test (« conteur », « joueur1 » à « joueur15 », mot de passe « motdepasse »)
cargo run --bin seed -- --dev-users
```

Les scripts et rôles (Trouble Brewing) viennent de `data/scripts/*.json`, embarqués dans le binaire et
synchronisés en base à chaque démarrage. `cargo run --bin seed` les resynchronise sans relancer le serveur.

- API : http://localhost:8080/api
- Swagger UI : http://localhost:8080/swagger-ui (spécification : `/api-docs/openapi.json`)

La même spécification est versionnée dans `openapi.json` : le front (`BotC-front`) en génère ses types
TypeScript. Après tout changement de route, de DTO ou de code d'erreur, la régénérer et la commiter
(`tests/openapi.rs` échoue tant qu'elle n'est pas à jour), puis lancer `npm run gen:api` dans le front :

```bash
cargo run --bin openapi    # écrit openapi.json (ni .env ni base de données nécessaires)
```

Tout en conteneur, API comprise : `docker compose --profile app up --build`.

---

## Endpoints fournis

Tous sous `/api`. La documentation complète (paramètres, corps, réponses) est dans le Swagger UI.

| Module | Routes | Authentification |
|--------|--------|------------------|
| health | `GET /health/live` · `GET /health/ready` | non |
| auth | `POST /auth/register` · `POST /auth/login` · `POST /auth/refresh` · `POST /auth/logout` | non (limite stricte par IP sur register / login / refresh) |
| users | `GET /users` (paginé) · `GET /users/{id}` · `PUT /users/{id}` · `DELETE /users/{id}` | Bearer JWT ; modification et suppression de son propre compte uniquement |
| games | `GET /games` (paginé, ses parties) · `POST /games` · `POST /games/join` · `GET /games/{id}` · `DELETE /games/{id}` · `GET /games/{id}/players` · `DELETE /games/{id}/players/{player_id}` · `POST /games/{id}/leave` · `POST /games/{id}/start` · `GET /games/{id}/cards` · `POST /games/{id}/cards/{position}/pick` · `POST /games/{id}/dev/fill` (hors production) | Bearer JWT ; réservé aux membres de la partie (404 pour les autres), actions du conteur réservées au conteur |
| night | `GET /games/{id}/night` · `POST /games/{id}/night/steps` · `POST …/steps/{step_id}/activate` · `…/resolve` · `…/skip` · `POST /games/{id}/night/end` · `POST /games/{id}/night/start` · `GET /games/{id}/night/prompt` · `POST /games/{id}/night/prompt/respond` · `POST /games/{id}/players/{player_id}/messages` · `GET /games/{id}/messages` · `POST /games/{id}/messages/{message_id}/read` | Bearer JWT ; étapes réservées au conteur, invites et messages au joueur concerné |
| day | `GET /games/{id}/day` · `POST /games/{id}/day/council` · `POST /games/{id}/day/end` · `POST /games/{id}/nominations` · `DELETE /games/{id}/nominations/{nomination_id}` · `POST …/{nomination_id}/open-vote` · `POST …/{nomination_id}/vote` · `POST …/{nomination_id}/close-vote` | Bearer JWT ; lecture pour tous les membres, actions réservées au conteur sauf le vote (joueur) |
| composition | `GET /games/{id}/composition` · `PUT /games/{id}/composition` · `GET /games/{id}/composition/suggestions` · `POST /games/{id}/composition/draw` | Bearer JWT ; conteur uniquement. Modifiable pendant le lobby ; liste vide = tirage au hasard au lancement |
| grimoire | `GET /games/{id}/grimoire` · `PUT /games/{id}/players/{player_id}/state` · `PUT /games/{id}/seats` | Bearer JWT ; conteur uniquement. Correction journalisée (`player_corrected`, visible du seul conteur) ; nouvel ordre de table public (`seats_reordered`) ; statuts (`tokens`) dans la correction |
| end | `POST /games/{id}/end` · `GET /games/{id}/summary` | Bearer JWT ; fin déclarée par le conteur (rejouable pour changer le camp), récapitulatif pour les membres une fois la partie terminée seulement |
| scripts | `GET /scripts` · `GET /scripts/{id}` | Bearer JWT ; catalogue public (rôles sans ordre de nuit ni consignes au conteur) |

Un compte = un pseudo unique, sans tenir compte de la casse (« Evan » = « evan »), + un mot de passe (conteur comme joueurs).
Un joueur ne reçoit jamais le rôle ou le statut caché d'un autre : le serveur filtre.

**Authentification** : `login` renvoie un access token (en-tête `Authorization: Bearer <token>`) et pose le
refresh token dans un cookie HttpOnly limité à `/api/auth/refresh`.

**Pagination** : `?page=1&per_page=20` (max 100) → `{ data, total, page, per_page, total_pages }`.

**Erreurs** : format RFC 9457 (`application/problem+json`) avec un `code` stable, par exemple :

```json
{ "type": "about:blank", "title": "Not Found", "status": 404,
  "code": "GAME_NOT_FOUND", "detail": "Game not found", "request_id": "4f1c…" }
```

Les erreurs de validation (422 `VALIDATION_FAILED`) détaillent les champs dans `errors`.
Le catalogue des codes est dans `src/common/error.rs` (macro `error_codes!`) et dans le schéma `ErrorCode` du Swagger.

---

## Configuration

Toutes les variables sont documentées dans [`.env.example`](.env.example) avec leur valeur par défaut.
Seules trois sont obligatoires :

```env
DATABASE_URL=postgres://postgres:password@localhost:5432/app_db
JWT_SECRET=<générer avec openssl rand -base64 64>
JWT_REFRESH_SECRET=<générer avec openssl rand -base64 64>
```

Les tests utilisent en plus `DATABASE_TEST_URL` (base sur le port 5433).

Au démarrage, la configuration est validée en une fois : variable obligatoire absente, valeur invalide
(`SERVER_PORT=abc`) ou ancien nom de variable (`JWT_EXPIRATION` → `JWT_EXPIRATION_SECS`) arrêtent le serveur
avec la liste de toutes les erreurs.

---

## Exploitation

| Sujet | Comportement |
|-------|--------------|
| Sondes | `GET /api/health/live` : le process répond · `GET /api/health/ready` : base joignable (503 si injoignable ou pendant l'arrêt) |
| Arrêt | `SIGTERM` / Ctrl+C : plus de nouvelles connexions, requêtes en cours terminées (au plus `SHUTDOWN_TIMEOUT_SECS`) |
| Logs | `ENVIRONMENT=production` → JSON, une ligne par requête · `development` → texte lisible · niveau via `RUST_LOG` |
| Traçabilité | `x-request-id` repris s'il est fourni, sinon généré ; présent dans les logs, l'en-tête de réponse et les erreurs |
| Rate limiting | `RATE_LIMIT_RPM` par utilisateur (ou IP si anonyme) sur toute l'API · `RATE_LIMIT_AUTH_RPM` par IP sur register / login / refresh · 429 avec `Retry-After` |
| Reverse proxy | `TRUST_PROXY=true` pour lire l'IP client dans `X-Forwarded-For` (uniquement si l'API n'est joignable que via le proxy) |
| Docker | image multi-stage, utilisateur non root, `HEALTHCHECK` sur `/api/health/live`, migrations embarquées dans le binaire |

---

## Stack

| Composant | Technologie |
|-----------|-------------|
| Framework | Axum 0.8 |
| ORM | Diesel 2.4 + diesel-async 0.10 (pool bb8) |
| Base de données | PostgreSQL 18 |
| Auth | JWT HS256 + refresh token (cookie HttpOnly), bcrypt |
| Validation | validator 0.21 |
| Doc API | utoipa 6 + utoipa-axum + Swagger UI |
| Rate limiting | governor (par utilisateur ou IP + limite stricte sur l'authentification) |
| Logs | tracing (texte en dev, JSON en prod) |

---

## Architecture

```
src/
├── main.rs        point d'entrée : charge la config, lance le serveur
├── lib.rs
├── config.rs      configuration (variables d'environnement)
├── app/           assemblage et démarrage : router, couches HTTP, OpenAPI, logs, serveur
├── common/        partagé : erreurs, état, extracteurs, JWT, mots de passe, pagination, middlewares
├── db/            pool, migrations, schéma, repository générique, model + repository par table
├── modules/       fonctionnalités HTTP (auth, user, game, game/night) : mod.rs (routes), handler, service, dto
├── seed/          données de référence (data/scripts/*.json) et comptes de test
├── bin/seed.rs    seeder en ligne de commande
└── bin/openapi.rs écrit openapi.json, source des types du front
data/scripts/      scripts et rôles (Trouble Brewing), embarqués dans le binaire
```

Sens des dépendances : `app → modules → (common, db)`, `db → common`, `common → config`.
Rien n'importe `app` (sauf `main.rs` et les tests), et **aucun module n'importe un autre module**.

```mermaid
flowchart TD
    %% ───────────── Points d'entrée ─────────────
    main["<b>main.rs</b><br/>charge .env + Config<br/>lance botc::app::server::run"]
    tests["<b>tests/</b><br/>Cucumber · repository · health<br/>utilisent build_app et db"]

    %% ───────────── Racine ─────────────
    config["<b>config.rs</b><br/>Config : Server · Http · RateLimit · Database · Jwt<br/>ConfigError : toutes les erreurs d'un coup"]

    %% ───────────── app/ ─────────────
    subgraph APP["app/ — assemblage et démarrage (importé seulement par main et tests)"]
        direction TB
        server["<b>server.rs</b><br/>logs → migrations → pool<br/>→ AppState → écoute HTTP<br/>arrêt propre (SIGTERM / Ctrl+C)"]
        appmod["<b>mod.rs</b><br/>api_router : merge des modules sous /api<br/>build_app : couches, fallbacks, Swagger"]
        openapi["<b>openapi.rs</b><br/>infos générales, tags, schéma Bearer"]
        telemetry["<b>telemetry.rs</b><br/>logs texte en dev, JSON en prod"]
        server --> appmod
        server --> telemetry
        appmod --> openapi
    end

    %% ───────────── modules/ ─────────────
    subgraph MODULES["modules/ — fonctionnalités HTTP (même format, aucun import entre modules)"]
        direction LR
        health["<b>health</b>"]
        auth["<b>auth</b>"]
        user["<b>user</b>"]
        game["<b>game</b><br/>+ sous-module night"]
        fmt["chaque module :<br/>mod.rs = routes() via utoipa-axum<br/>handler → service → dto"]
    end

    %% ───────────── common/ ─────────────
    subgraph COMMON["common/ — briques partagées (n'importe ni app ni modules)"]
        direction TB
        error["<b>error.rs</b><br/>ApiError · ErrorCode (error_codes!)<br/>réponses RFC 9457"]
        extract["<b>extract.rs</b><br/>AuthUser · ValidatedJson/Query/Path · UuidParam"]
        jwt["<b>jwt.rs</b><br/>Claims · create/verify token · bearer_token"]
        password["<b>password.rs</b><br/>hash_password · verify_password (bcrypt)"]
        pagination["<b>pagination.rs</b><br/>PaginationQuery · PaginationParams · PaginatedResponse"]
        state["<b>state.rs</b><br/>AppState : pool, config,<br/>rate limiters, shutting_down"]
        mw["<b>middlewares/</b><br/>rate_limit (global + AuthRateLimit) · request_id"]
        extract --> jwt
        extract --> state
        mw --> jwt
        mw --> state
        extract --> error
        mw --> error
        jwt --> error
        password --> error
    end

    %% ───────────── db/ ─────────────
    subgraph DB["db/ — données (indépendant des modules : une table peut n'avoir aucun module)"]
        direction TB
        dbmod["<b>mod.rs</b><br/>pool bb8 · migrations embarquées<br/>diesel-async, sans libpq"]
        repo["<b>repository.rs</b><br/>traits FindAll, FindById, Delete, Paginate…<br/>macros impl_*!"]
        schema["<b>schema.rs</b><br/>généré par diesel_cli"]
        entities["<b>user/ · game/ · game_player/ · night_action/…</b><br/>model.rs + repository.rs"]
        entities --> repo
        entities --> schema
    end

    %% ───────────── Dépendances entre couches ─────────────
    main --> config
    main --> server
    tests --> appmod
    tests --> dbmod

    appmod --> MODULES
    appmod --> COMMON
    server --> dbmod
    server --> state

    MODULES --> COMMON
    MODULES --> entities

    repo --> error
    repo --> pagination
    dbmod --> config
    state --> config

    %% ───────────── Style ─────────────
    %% Couleurs explicites partout : fonds clairs + texte foncé, traits gris moyen,
    %% lisible avec le thème clair comme avec le thème sombre de GitHub.
    classDef entry   fill:#fde68a,stroke:#b45309,stroke-width:2px,color:#1c1917
    classDef root    fill:#c7d2fe,stroke:#4338ca,stroke-width:2px,color:#1e1b4b
    classDef app     fill:#bfdbfe,stroke:#1d4ed8,color:#0f172a
    classDef modules fill:#bbf7d0,stroke:#15803d,color:#052e16
    classDef note    fill:#f0fdf4,stroke:#15803d,stroke-dasharray:4 3,color:#052e16
    classDef common  fill:#fbcfe8,stroke:#be185d,color:#500724
    classDef db      fill:#fed7aa,stroke:#c2410c,color:#431407

    class main,tests entry
    class config root
    class server,appmod,openapi,telemetry app
    class health,auth,user,game modules
    class fmt note
    class error,extract,jwt,password,pagination,state,mw common
    class dbmod,repo,schema,entities db

    style APP     fill:#eff6ff,stroke:#1d4ed8,stroke-width:2px,color:#1e3a8a
    style MODULES fill:#f0fdf4,stroke:#15803d,stroke-width:2px,color:#14532d
    style COMMON  fill:#fdf2f8,stroke:#be185d,stroke-width:2px,color:#831843
    style DB      fill:#fff7ed,stroke:#c2410c,stroke-width:2px,color:#7c2d12

    linkStyle default stroke:#64748b,stroke-width:1.5px
```

- Les flèches vont toujours vers le bas : rien ne pointe vers `app` ni vers un module.
- `app/` câble l'application, sans logique métier.
- `common/` est le vocabulaire partagé des modules (erreurs, authentification, validation, pagination).
- `db/` ignore tout du HTTP.

---

## Développer

### Ajouter un module

Le module `user` (`src/modules/user/` + `src/db/user/`) sert de modèle simple (CRUD, pagination, propriétaire) ;
`game` montre un module plus riche (transactions, verrous, journal, sous-module `night`).

1. Si le module a une table : `diesel migration generate create_<table>s`, écrire `up.sql` / `down.sql`, puis
   `diesel migration run` (régénère `src/db/schema.rs`) ; créer `src/db/<table>/` (`model.rs`, `repository.rs`)
   et le déclarer dans `src/db/mod.rs`.
2. Créer `src/modules/<module>/` (`mod.rs`, `handler.rs`, `service.rs`, `dto.rs`) et le déclarer dans `src/modules/mod.rs`.
3. Ajouter `.merge(<module>::routes())` dans `api_router()` (`src/app/mod.rs`).
4. Si le module introduit un nouveau tag OpenAPI, ajouter sa description dans `src/app/openapi.rs`.

Le chemin, la méthode et la documentation OpenAPI d'une route viennent tous de `#[utoipa::path]` sur le handler,
enregistré par `routes!(...)` dans le `mod.rs` du module. Les conventions de code (rôle de chaque fichier,
erreurs, validation, pagination, migrations) sont détaillées dans [`AGENTS.md`](AGENTS.md).

### Ajouter un code d'erreur

Une ligne dans `error_codes!` (`src/common/error.rs`) : `CommentNotFound => (NOT_FOUND, "Comment not found"),`.
Le nom JSON (`COMMENT_NOT_FOUND`), le statut et le schéma OpenAPI en découlent.

### Migrations

Une migration par table (`create_<table>`), qui crée la table dans sa forme finale (colonnes, index,
contraintes, trigger) : pas d'`ALTER TABLE`. Tant qu'aucune base n'a de données à conserver, une évolution du
schéma modifie la migration de la table concernée et impose de recréer la base
(`docker compose down -v && docker compose up -d`, base de test comprise). Dès qu'une base doit être conservée
(production), on revient à des migrations additives : une nouvelle migration par changement.

---

## Tests

```bash
docker compose up -d postgres_test   # base de test sur le port 5433 (DATABASE_TEST_URL)

cargo test                           # unitaires + intégration + Cucumber
cargo llvm-cov --html                # idem avec rapport de couverture (ou .\script\cov.ps1)
```

| Type | Emplacement |
|------|-------------|
| Unitaires | `#[cfg(test)] mod tests` dans chaque fichier |
| Repository générique | `tests/repository.rs` (transactions annulées : aucune donnée persistée) |
| Sondes de santé | `tests/health.rs` |
| E2E | `tests/features/*.feature` (Gherkin, en français) + `tests/steps/` (Cucumber), base réinitialisée à chaque scénario |

Les tests appliquent eux-mêmes les migrations et utilisent le même router que la production (`build_app`).

---

## CI

| Workflow | Déclencheur | Contrôle | Bloquant |
|----------|-------------|----------|----------|
| `ci.yml` — Format & Clippy | push sur `main` · PR | `cargo fmt --check` · `cargo clippy --all-targets -- -D warnings` | oui |
| `ci.yml` — Tests & Coverage | push sur `main` · PR | tous les tests sur PostgreSQL 18 + couverture (`cargo llvm-cov`) → SonarCloud | oui |
| `ci.yml` — MSRV | push sur `main` · PR | `cargo check` avec la version minimale de Rust (`rust-version` du `Cargo.toml`) | oui |
| `ci.yml` — Docker build | push sur `main` · PR | construction de l'image (sans push) | oui |
| `security-audit.yml` | quotidien · modification de `Cargo.toml` / `Cargo.lock` (push sur `main`, PR) · manuel | `cargo audit` (base RustSec) | non |

La CI tourne sur chaque pull request et sur `main` : une branche avec une PR ouverte n'est testée qu'une fois.

L'audit est séparé de la CI pour qu'une vulnérabilité découverte dans une dépendance n'empêche pas de livrer
un hotfix : le workflow passe au rouge (notification GitHub) et la correction arrive par une PR Dependabot.
Ne pas le déclarer comme *required status check*.

Reproduire la CI en local :

```bash
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && cargo audit
```

Le scan SonarCloud ne s'exécute que si le secret `SONAR_TOKEN` est configuré : renseigner alors
`sonar.projectKey` et `sonar.organization` dans `sonar-project.properties`.

### Dependabot

`.github/dependabot.yml` ouvre chaque lundi des PR de mise à jour :

- **crates** : mineures et correctifs regroupés dans une PR, montées majeures séparées ;
- **actions GitHub** : regroupées dans une PR ;
- **images Docker** (`rust`, `debian`) du `Dockerfile`.

À activer une fois dans *Settings → Code security* : **Dependabot alerts** et **Dependabot security updates**
(PR immédiates pour les dépendances vulnérables).

---

## Assistance IA

[`AGENTS.md`](AGENTS.md) décrit, pour les agents IA, l'architecture, les règles de dépendance, les recettes
(module, table, code d'erreur, tests…) et les pièges du projet. Il est lu automatiquement par la plupart des
agents (Codex, Cursor, Zed…) ; `CLAUDE.md` l'importe pour Claude Code. À mettre à jour quand une convention change.

---

## Documentation Rust

```bash
cargo doc --no-deps --document-private-items --open
```

Le fonctionnement du repository générique est documenté dans le module `db::repository`.
