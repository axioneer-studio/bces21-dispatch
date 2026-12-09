# BCES Dev Launcher

[![Rust](https://img.shields.io/badge/Rust-2024_edition-000000?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Version](https://img.shields.io/badge/version-1.7.3-blue)](Cargo.toml)

`bces-dev` est un utilitaire Rust qui prépare l’environnement local et lance ou arrête le backend FastAPI et le frontend Nuxt.

## Prérequis

- Rust stable (édition 2024) pour compiler le launcher
- Python 3.11+ et Node.js avec npm pour exécuter les applications
- Identifiants Discord configurés dans `backend/.env`

Utilisez les runtimes du même environnement que le launcher : Python et Node sous Windows avec PowerShell, ou tous deux sous Linux/WSL. Ne partagez pas un virtualenv Windows avec WSL.

## Compilation

Depuis la racine du dépôt :

```bash
cargo build --release --manifest-path launcher/Cargo.toml
```

L’exécutable se trouve dans `launcher/target/release/` (`bces-dev.exe` sous Windows).

## Commandes

Le launcher cherche le dépôt depuis le répertoire courant et fonctionne depuis la racine ou `launcher/` :

```bash
cargo run --manifest-path launcher/Cargo.toml start
cargo run --manifest-path launcher/Cargo.toml status
cargo run --manifest-path launcher/Cargo.toml stop
```

`start` est aussi la commande par défaut. Les services utilisent les ports 8000 (API) et 3000 (interface). `Ctrl+C` arrête les processus lancés.

Pour sélectionner explicitement le dépôt :

```powershell
cargo run --manifest-path launcher/Cargo.toml -- --root "A:\chemin\vers\bces21-dispatch" start
```

Le launcher crée `backend/.env` depuis `backend/.env.example` si besoin, prépare le virtualenv et synchronise les dépendances Python et npm lorsque nécessaire. Il ne télécharge pas Python, Node.js, Rust ni les paquets système.

## Développement

```bash
cd launcher
cargo test
cargo fmt --check
```
