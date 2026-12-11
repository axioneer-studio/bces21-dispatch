# BCES Dev Launcher

[![Rust](https://img.shields.io/badge/Rust-2024_edition-000000?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Version](https://img.shields.io/badge/version-2.0.0-blue)](Cargo.toml)

`bces-dev` est un utilitaire Rust qui prépare l’environnement local, puis lance ou arrête le backend Rust (Axum) et le frontend Nuxt. Il ne dépend pas de Python.

## Prérequis

- Rust stable (rustup, édition 2024) : compile le launcher et le backend
- [cargo-watch](https://crates.io/crates/cargo-watch) pour le rechargement automatique du backend (recommandé)
- Node.js avec npm pour le frontend
- Une base PostgreSQL et les identifiants Discord configurés dans `backend/.env`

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
| `--no-watch` | Lance le binaire compilé (`backend/target/debug/bces-dispatch-api`) au lieu de `cargo watch -x run`, sans rechargement. |
| `--inline` | Lance les deux services dans le terminal courant, journaux préfixés `[BACKEND]` et `[FRONTEND]`. |

Sans `cargo` dans le `PATH`, utilisez `cargo run --manifest-path launcher/Cargo.toml -- start`.

## Ce que fait `start`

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
| `src/backend.rs` | Backend Rust : Cargo, build, cargo-watch ou repli |
| `src/frontend.rs` | Frontend Nuxt : Node.js, npm |
| `src/terminal.rs` | Consoles PowerShell, terminaux Linux ou mode intégré |
| `src/process.rs` | État des PID, instance unique, arrêt des arbres de processus |
| `src/tools.rs` | Lignes de commande et disponibilité des outils |
