# CLAUDE.md — BotC-back

Backend Rust d'une PWA compagnon pour **Blood on the Clocktower** (jeu de déduction sociale en présentiel).
Le jeu reste en face à face ; l'application gère l'état de la partie et **toutes les interactions de nuit**.
Le front est en React (repo séparé). Le conteur a une interface différente des joueurs et un contrôle total.

**Lire avant de coder une fonctionnalité de jeu : `docs/PRODUCT.md`** (parcours de partie, règles métier, décisions, questions ouvertes).

## État actuel (important)
- Le repo est parti d'un template d'API REST (`rust-api-template`) : auth, users, health sont fonctionnels.
- Le module `games` est un **squelette non fonctionnel** (TODO partout). Il y a des incohérences connues :
  - migration `create_games` : colonne `user_id`, mais l'index et `schema.rs` utilisent `storyteller_id` ;
  - `modules/game/service.rs::create` construit un `NewGame { id, user_id }` qui ne correspond pas à la struct `NewGame`.
- Il n'y a **pas encore** : joueurs, rôles, scripts, actions de nuit, votes, temps réel (WebSocket).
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
cargo run --bin server          # API sur http://localhost:8080
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo test -- --test-threads=1  # obligatoire : tests e2e partagent la DB de test (DATABASE_TEST_URL)
```
Coverage (PowerShell) : `.\script\cov.ps1`. Le dev se fait sous Windows (PowerShell) avec l'éditeur Zed.

## Règles de travail
- Avant de modifier le schéma : écrire une migration (`up.sql` ET `down.sql`) puis régénérer `schema.rs`.
- Ne jamais renvoyer à un joueur l'information d'un autre joueur (rôle, statut caché). **Le serveur filtre**, le client n'est pas de confiance.
- Ne pas inventer de règles du jeu : voir PRODUCT.md, sinon demander. Les données de rôles/scripts vivent dans des données, pas dans du code éparpillé.
- Ajouter ou mettre à jour un test Cucumber pour tout nouveau comportement d'API.
- Faire des changements petits et vérifiables (compile + clippy + tests) avant de passer à l'étape suivante.
