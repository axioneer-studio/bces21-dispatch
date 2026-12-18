# BCES Dev Launcher

[![Rust](https://img.shields.io/badge/Rust-2024_edition-000000?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Version](https://img.shields.io/badge/version-2.2.0-blue)](Cargo.toml)

`bces-dev` est un utilitaire Rust qui prépare l’environnement local, puis lance ou arrête le backend Rust (Axum) et le frontend Nuxt, directement sur la machine ou dans Docker. Il ne dépend pas de Python.

## Prérequis

- Rust stable (rustup, édition 2024) : compile le launcher et le backend
- [cargo-watch](https://crates.io/crates/cargo-watch) pour le rechargement automatique du backend (recommandé)
- Node.js avec npm pour le frontend
- Une base PostgreSQL et les identifiants Discord configurés dans `backend/.env`

En [mode Docker](#mode-docker), seuls Rust (pour compiler le launcher) et Docker avec Compose sont nécessaires.

Installez les outils dans l’environnement où vous lancez `bces-dev` : sous Windows avec PowerShell, ou sous Linux/WSL2. Ne partagez pas `backend/target` ni `frontend/node_modules` entre Windows et WSL : chaque système compile et installe pour lui-même.

```bash
cargo install cargo-watch --locked
```

## Compilation

Depuis la racine du dépôt :

```bash
cargo build --release --manifest-path launcher/Cargo.toml
```

L’exécutable se trouve dans `launcher/target/release/` (`bces-dev.exe` sous Windows).

## Commandes

Le launcher trouve le dépôt depuis le répertoire courant : il fonctionne depuis la racine comme depuis `launcher/`.

```bash
bces-dev start      # commande par défaut
bces-dev stop
bces-dev status
```

Pour désigner explicitement le dépôt (chemins Windows, UNC et Linux acceptés) :

```powershell
bces-dev --root "A:\chemin\vers\bces21-dispatch" start
```

Options de `start` :

| Option | Effet |
|---|---|
| `--docker` / `--no-docker` | Répond à « Lancer en Docker ? ». |
| `--local` / `--no-local` | Avec `--docker` : répond à « Lancer PostgreSQL et RustFS en local ? ». |
| `--no-watch` | Lance le binaire compilé (`backend/target/debug/bces-dispatch-api`) au lieu de `cargo watch -x run`, sans rechargement. |
| `--inline` | Lance les deux services dans le terminal courant, journaux préfixés `[BACKEND]` et `[FRONTEND]`. |

Sans `cargo` dans le `PATH`, utilisez `cargo run --manifest-path launcher/Cargo.toml -- start`.

## Choix du mode

`start` pose ses questions dans le terminal (réponses `y`/`n`, ou `o`/`oui`/`non`) :

1. **Lancer en Docker ?** Non : les services tournent sur la machine ([ci-dessous](#ce-que-fait-start-sans-docker)).
2. **Lancer PostgreSQL et RustFS en local ?** (si Docker) Oui : `docker-compose.dev.yml` + `docker-compose.local.yml`. Non : `docker-compose.dev.yml` seul, avec la base et le S3 de `launcher/docker/.env`.

Les options de `start` évitent les questions ; `--no-watch` et `--inline` impliquent le mode sans Docker. Hors d’un terminal (script, CI), la réponse par défaut est non.

## Mode Docker

| Fichier de `launcher/docker/` | Rôle |
|---|---|
| `.env` | Configuration du backend, créée depuis `.env.example` au premier lancement (jamais commitée). `backend/.env` n’est pas lu. |
| `docker-compose.dev.yml` | Backend (`cargo watch`), frontend (`npm run dev`) et Redis |
| `docker-compose.local.yml` | PostgreSQL et RustFS ; remplace `DATABASE_URL` et les variables `S3_*` |
| `backend.Dockerfile` | Image du backend : Rust, cargo-watch, Tesseract |

- Le code du dépôt est monté dans les conteneurs : les modifications du backend et du frontend sont prises en compte à la sauvegarde. Relancez `start` après un changement de `.env` ou de `package-lock.json`.
- Le frontend ne démarre qu’une fois que `/health` du backend répond. Le premier démarrage compile tout le backend et peut prendre plusieurs minutes ; les suivants réutilisent les volumes.
- Sans base locale, `localhost` dans `.env` désigne le conteneur : pour une base installée sur le PC, utilisez `host.docker.internal`.
- En local : PostgreSQL sur `localhost:5432` (`postgres` / `postgres`, base `bces_dispatch`), console RustFS sur http://localhost:9001 (`bcesdev` / `bcesdevsecret`).
- `Ctrl+C` ou `bces-dev stop` supprime les conteneurs et garde les données. Pour repartir de zéro (base, fichiers et compilations effacés) : `docker compose -p bces-dispatch-dev down --volumes`.

## Ce que fait `start` sans Docker

1. Refuse de démarrer si une instance tourne déjà ; l’état laissé par un launcher arrêté brutalement (PID morts) est nettoyé. Vérifie que les ports 8000 et 3000 sont libres.
2. **Backend** : vérifie Cargo, crée `backend/.env` depuis `.env.example` au premier lancement, puis lance `cargo build` si `Cargo.toml` ou `Cargo.lock` a changé depuis le dernier build réussi (ou si le binaire manque). Une erreur de compilation arrête le launcher avant tout démarrage.
3. **Frontend** : vérifie Node.js et npm, puis lance `npm install` si `node_modules` manque ou si `package.json` / `package-lock.json` a changé.
4. Démarre les services :
   - backend : `cargo watch -x run` ; sans cargo-watch, `cargo run` (sans rechargement) avec la commande d’installation affichée ;
   - frontend : `npm run dev -- --port 3000`.
5. Affiche les adresses :
   - API : http://localhost:8000
   - Swagger : http://localhost:8000/docs
   - Interface : http://localhost:3000

Les empreintes des dépendances et l’état des processus sont rangés dans le cache de l’utilisateur (`bces-dev/<identifiant du dépôt>/`), jamais dans le dépôt. Le launcher ne télécharge ni Rust, ni Node.js, ni les paquets système.

## Terminaux et arrêt

| Système | Affichage |
|---|---|
| Windows 10/11 | Une console PowerShell par service ; elle reste ouverte après une erreur pour la lire. |
| Linux avec session graphique | Un terminal par service (`$TERMINAL`, GNOME Terminal, Konsole, XFCE, Kitty, Alacritty, XTerm…) ; il attend Entrée avant de se fermer. |
| WSL2 sans affichage, macOS, `--inline` | Le terminal courant, journaux préfixés. |

Quand un service s’arrête (plantage, erreur de compilation au démarrage, fenêtre fermée), le launcher arrête l’autre. `Ctrl+C` dans le launcher ou `bces-dev stop` arrêtent les deux services **et leurs processus enfants** (`taskkill /T` sous Windows, arbre de processus et groupe sous Linux/macOS) : aucun backend ou Nuxt ne reste en arrière-plan.

## Développement

```bash
cd launcher
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
cargo build --release
```

Modules :

| Fichier | Rôle |
|---|---|
| `src/main.rs` | Commandes `start`, `stop`, `status` et cycle de vie des services |
| `src/project.rs` | Racine du dépôt, chemins, empreintes des dépendances |
| `src/docker.rs` | Questions de démarrage et mode Docker |
| `src/backend.rs` | Backend Rust : Cargo, build, cargo-watch ou repli |
| `src/frontend.rs` | Frontend Nuxt : Node.js, npm |
| `src/terminal.rs` | Consoles PowerShell, terminaux Linux ou mode intégré |
| `src/process.rs` | État des PID, instance unique, arrêt des arbres de processus |
| `src/tools.rs` | Lignes de commande et disponibilité des outils |
