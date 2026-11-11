# CLAUDE.md — BotC-back

Backend Rust d'une PWA compagnon pour **Blood on the Clocktower** (jeu de déduction sociale en présentiel).
Le jeu reste en face à face ; l'application gère l'état de la partie et **toutes les interactions de nuit**.
Le front est en React (repo séparé). Le conteur a une interface différente des joueurs et un contrôle total.

**Lire avant de coder une fonctionnalité de jeu : `docs/PRODUCT.md`** (parcours de partie, règles métier, décisions, questions ouvertes).

## État actuel (important)
- Le repo est parti d'un template d'API REST (`rust-api-template`) : auth, users, health sont fonctionnels.
- **Tout le monde a un compte** (pseudo + mot de passe), conteur comme joueurs. Il n'y a pas de joueur invité ;
  `game_players.user_id` est obligatoire. Les utilisateurs n'ont ni email, ni prénom, ni nom.
- Le schéma de jeu est en place (migrations + modèles + repositories dans `src/db/`), la logique métier reste à écrire :
  - référentiel : `scripts`, `roles` (avec ordre de nuit et gabarit d'action), `composition_templates` ;
    scripts et rôles sont remplis par le seeder (`src/seed/`) depuis `data/scripts/*.json` ;
  - partie : `games` (phase, nombre de joueurs, vainqueur), `game_players`, `game_cards` (composition et pioche) ;
  - nuit : `night_actions` (une ligne par étape de nuit), `player_messages`, `demon_bluffs`, `player_tokens` ;
  - jour : `nominations`, `votes`, `day_actions` ;
  - journal : `game_events`.
- Le module `games` gère la création (CRUD) et le lobby : rejoindre par code, liste des joueurs, quitter, exclure
  (étape 3 du plan, adaptée : pas d'invité ni de `player_token`). Une partie n'est visible que de ses membres.
  Il n'y a **pas encore** de temps réel (WebSocket).
- Tests Cucumber : entre deux scénarios qui touchent aux enums Postgres, vider les tables (`clean_db`) plutôt que
  rejouer les migrations (`reset_db`), sinon le pool de test garde d'anciens OID de types en cache.
- `docs/PLAN.md` décrit le plan d'implémentation. Sa section « Mise à jour du 11/11/2026 » prévaut sur le reste du plan.
- `docs/IA_CONTEXT.md` et `.github/copilot-instructions.md` décrivent le template et sont en partie périmés
  (modules `post`, config à plat…). **En cas de doute, le code fait foi.**

## Stack
Rust edition 2024 · Axum 0.8 (routes `/{id}`, pas `/:id`) · Diesel 2 + diesel-async + bb8 · PostgreSQL 16 ·
JWT HS256 (access dans la réponse, refresh en cookie HttpOnly) · validator · utoipa + Swagger UI (`/swagger-ui`) ·
tracing · governor/dashmap (rate limit par IP et par user) · tests Cucumber.

## Architecture
```
src/core/     erreurs (ApiError), validator (ValidatedJson/Path/Query), middlewares, repository générique + macros
src/db/       schema.rs (généré Diesel), un dossier par entité : model.rs + repository.rs
src/infra/    Config (imbriquée : server/database/jwt), AppState (pool + config + rate_limit)
src/launch/   Server::run (CORS, trace, timeout 30s, body 1MB), router.rs, swagger.rs
src/modules/  un dossier par domaine : dto.rs, handler.rs, service.rs, params.rs, mod.rs (routes)
src/bin/generate.rs   scaffold d'un module : `cargo run --bin generate -- generate <nom>`
tests/        Cucumber (features/*.feature + steps/*.rs)
```
Routes montées sous `/api`. CORS : `FRONTEND_URL` (défaut `http://localhost:5173`), méthodes GET/POST/PUT/DELETE
(à étendre si besoin, ex. PATCH).

## Conventions du projet
- Services = **fonctions libres** (pas de struct `XxxService`) ; repositories = structs vides avec méthodes statiques async.
- `AppState` reste minimal. Si le temps réel l'exige, y ajouter un état de parties en mémoire (voir PRODUCT.md), pas des services.
- Handlers : extracteurs `ValidatedJson/Path/Query`, `Extension<Claims>` pour l'utilisateur, `Result<_, ApiError>`.
- Chaque endpoint a son `#[utoipa::path]` et est enregistré dans `launch/swagger.rs`.
- Erreurs métier via `ApiError` (NotFound, Conflict, Authentication, Authorization, Validation, Internal).
- DTO de requête : `#[serde(deny_unknown_fields)]` + `Validate`.
- Nouveau domaine : préférer `generate` puis adapter, plutôt que d'écrire à la main.
- Commentaires et docs en **français**, identifiants de code en anglais.

## Commandes
```bash
docker-compose up -d            # PostgreSQL (dev + test)
diesel migration run            # migrations (appliquées aussi au démarrage du serveur)
cargo run --bin seed            # scripts et rôles (data/scripts/*.json), idempotent — aussi fait au démarrage du serveur ; `-- --dev-users` pour les comptes de test
cargo run --bin server          # API sur http://localhost:8080
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo test --lib --bins -- --test-threads=1   # tests unitaires
cargo test --test cucumber                      # scénarios e2e (DB de test : DATABASE_TEST_URL)
# `cargo test -- --test-threads=1` échoue : le runner Cucumber (harness = false) refuse cette option.
```
Coverage (PowerShell) : `.\script\cov.ps1`. Le dev se fait sous Windows (PowerShell) avec l'éditeur Zed.

## Règles de travail
- Avant de modifier le schéma : écrire une migration (`up.sql` ET `down.sql`) puis régénérer `schema.rs`
  (`diesel print-schema > src/db/schema.rs`, la config est dans `diesel.toml`).
- Les enums Postgres sont en MAJUSCULES : chaque enum Rust `DbEnum` porte `#[DbValueStyle = "SCREAMING_SNAKE_CASE"]`.
- Ne jamais renvoyer à un joueur l'information d'un autre joueur (rôle, statut caché). **Le serveur filtre**, le client n'est pas de confiance.
- Ne pas inventer de règles du jeu : voir PRODUCT.md, sinon demander. Les données de rôles/scripts vivent dans des données, pas dans du code éparpillé.
- Ajouter ou mettre à jour un test Cucumber pour tout nouveau comportement d'API.
- Faire des changements petits et vérifiables (compile + clippy + tests) avant de passer à l'étape suivante.
