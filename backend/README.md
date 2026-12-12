# BCES Dispatch - Backend

[![Rust](https://img.shields.io/badge/Rust-2024_edition-000000?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Axum](https://img.shields.io/badge/Axum-0.8-6E4A7E)](https://github.com/tokio-rs/axum)
[![PostgreSQL](https://img.shields.io/badge/PostgreSQL-SQLx-336791?logo=postgresql&logoColor=white)](https://github.com/launchbadge/sqlx)

API REST et WebSocket de BCES Dispatch, écrite en Rust (Axum, Tokio, SQLx) : authentification Discord OAuth2, dispatch, hôpital, crise, formation, stock, documents et mises à jour en temps réel.

## Prérequis

- Rust stable (rustup)
- PostgreSQL (`DATABASE_URL`)
- Optionnels : Redis (temps réel multi-processus), un stockage S3 compatible (images, documents, credentials Google), Tesseract avec les langues `fra` et `eng` (OCR des documents scannés)
- Pour le rechargement automatique : `cargo install cargo-watch --locked`

Le plus simple est de passer par le [launcher](../launcher/README.md), qui prépare et lance le backend et le frontend ensemble.

## Commandes

Depuis `backend/` :

| Action | Commande |
|---|---|
| Installer / télécharger les dépendances | `cargo fetch` |
| Lancer l’API | `cargo run` |
| Lancer avec rechargement automatique | `cargo watch -x run` |
| Vérifier la compilation | `cargo check --all-targets` |
| Tests | `cargo test` |
| Formatage | `cargo fmt` (`cargo fmt --check` en CI) |
| Lint | `cargo clippy --all-targets --all-features -- -D warnings` |
| Binaire de production | `cargo build --release` |

Créez `.env` à partir de [`.env.example`](.env.example) (le launcher le fait au premier lancement), configurez au minimum Discord OAuth2 et la base.

L’API écoute sur <http://localhost:8000> :

- Swagger UI : <http://localhost:8000/docs>
- Spécification OpenAPI : <http://localhost:8000/openapi.json>
- État de santé : <http://localhost:8000/health>
- WebSocket temps réel : `ws://localhost:8000/ws/dispatch`

### Tests

| Suite | Contenu |
|---|---|
| tests unitaires (`src/`) | modèles, services, validation, chiffrement Fernet (dont un jeton produit par l’ancienne API), PDF/OCR, recherche documentaire… |
| `tests/contract.rs` | toutes les routes de l’ancienne API servies ([`fixtures/legacy_routes.txt`](tests/fixtures/legacy_routes.txt)), documentation OpenAPI, CORS, erreurs 401/404/405 |
| `tests/postgres.rs` | migrations idempotentes, session et déconnexion, jeton signé comme l’ancienne API, erreurs de validation, créations, WebSocket |
| `tests/redis.rs` | diffusion temps réel en mémoire et entre processus par Redis |

Les tests PostgreSQL lisent `TEST_DATABASE_URL` : ils créent puis suppriment leur propre base (`bces_test_<uuid>`) sur ce serveur, sans jamais toucher à la base de l’application (le compte doit avoir le droit `CREATEDB`). Le test Redis lit `TEST_REDIS_URL`. Sans ces variables, ces tests sont ignorés.

```bash
TEST_DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres TEST_REDIS_URL=redis://localhost:6379/0 cargo test
```

## Base de données et migrations

Les migrations SQL versionnées sont dans [`migrations/`](migrations) et embarquées dans le binaire. Elles s’appliquent au démarrage et sont **toutes additives et idempotentes** (`CREATE … IF NOT EXISTS`, `ADD COLUMN IF NOT EXISTS`) : sur une base créée par l’ancienne API Python, elles n’ajoutent que ce qui manque, sans supprimer ni réécrire de données. Les identifiants et séquences existants sont conservés.

Ajouter une migration : créer `migrations/<horodatage>_<nom>.sql` (format SQLx). Une migration destructive ne doit jamais être ajoutée sans procédure validée et sauvegarde préalable.

## Architecture

| Dossier | Rôle |
|---|---|
| `config/` | Variables d’environnement et `.env` |
| `database/` | Pool PostgreSQL, migrations, mise à niveau des données au démarrage |
| `models/` | Entités et accès SQL (SQLx), par domaine |
| `views/` | DTO de sortie, sérialisés en JSON et documentés (OpenAPI) |
| `controllers/` | Handlers Axum : extraction, validation, appel des services, réponse |
| `routes/` | Déclaration des routes et de leurs droits, regroupées par domaine |
| `services/` | Logique métier, intégrations (Discord, Google Sheets, S3), tâches de fond |
| `middleware/` | Session, règles d’accès, journalisation des requêtes, sécurité |
| `extractors/` | JSON validé, query, multipart, au format d’erreur de l’API |
| `websocket/` | Connexions temps réel et diffusion via Redis |
| `errors/` | Erreurs typées et réponses d’erreur standardisées |
| `utils/` | Fonctions communes (dates, nombres, URL…) |

Les opérations lourdes (OCR, PDF, images, ZIP) s’exécutent hors du runtime asynchrone (`spawn_blocking`).

Le rapport d’autopsie (morgue) est un PDF composé par [Typst](https://typst.app) utilisé comme bibliothèque (`services/autopsy/pdf.rs`) : modèle `assets/autopsy/report.typ`, polices (Carlito, Kristi, licence SIL OFL), logo, tampon et schémas du corps sont embarqués dans le binaire ; ni paquet Typst, ni réseau, ni disque à l’exécution. Le PDF généré est rangé dans le dossier « Rapports d’autopsie » des Documents.

## Configuration

Les paramètres sont lus depuis l’environnement ou le fichier `.env`. Principales variables :

| Variable | Rôle |
| --- | --- |
| `DATABASE_URL` | URL PostgreSQL (`postgres://…`) |
| `DISCORD_CLIENT_ID`, `DISCORD_CLIENT_SECRET` | Identifiants OAuth2 |
| `DISCORD_REDIRECT_URI` | URL de retour OAuth, correspondant à celle déclarée sur Discord |
| `REQUIRED_DISCORD_GUILD_ID` | Serveur Discord requis |
| `SESSION_SECRET` | Clé de signature des sessions, identique à celle de l’ancienne API pour garder les sessions ouvertes |
| `SESSION_COOKIE_NAME`, `SESSION_COOKIE_SECURE`, `SESSION_COOKIE_DOMAIN`, `SESSION_TTL_SECONDS` | Cookie de session |
| `FRONTEND_BASE_URL`, `CORS_ALLOW_ORIGINS` | URL du frontend et origines autorisées |
| `S3_ENDPOINT`, `S3_REGION`, `S3_BUCKET`, `S3_ACCESS_KEY`, `S3_SECRET_KEY` | Stockage S3 compatible |
| `GOOGLE_SA_ENCRYPTION_KEY` | Clé Fernet des credentials Google stockés sur S3 (la même qu’avant la migration) |
| `REDIS_URL` | Optionnel. Cache de l’état du Dispatch et diffusion WebSocket entre processus. Vide : tout reste en mémoire |
| `HOST`, `PORT` | Adresse d’écoute (`0.0.0.0:8000` par défaut) |
| `LOG_LEVEL` / `RUST_LOG`, `LOG_FORMAT` | Niveau des journaux, format `json` en production |

Les autres options sont documentées dans [`.env.example`](.env.example). En production (`SESSION_COOKIE_SECURE=true`), l’API refuse de démarrer avec un `SESSION_SECRET` vide ou d’exemple.

## Déploiement

L’image est définie dans [`Dockerfile`](Dockerfile) : compilation release en plusieurs étapes, image Debian slim avec Tesseract (`fra`, `eng`), utilisateur non privilégié, healthcheck sur `/health`, arrêt propre sur `SIGTERM`. À la racine, [`docker-compose.yml`](../docker-compose.yml) orchestre l’API, le frontend et Redis (compatible Coolify).
