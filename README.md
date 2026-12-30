# BCES Dispatch

[![Frontend](https://img.shields.io/badge/frontend-Nuxt_4-00DC82?logo=nuxt.js&logoColor=white)](frontend/)
[![Backend](https://img.shields.io/badge/backend-Rust_%2F_Axum-000000?logo=rust&logoColor=white)](backend/)
[![Launcher](https://img.shields.io/badge/launcher-Rust-000000?logo=rust&logoColor=white)](launcher/)
[![License](https://img.shields.io/badge/license-source--available-blue)](LICENCE.md)

Plateforme web de dispatch opérationnel du BCES : interventions, équipes, ressources et suivi en temps réel. Connexion via Discord OAuth2.

## Démarrer en local

Prérequis : Rust stable (avec [cargo-watch](https://crates.io/crates/cargo-watch) pour le rechargement automatique), Node.js et npm, et une base PostgreSQL. Depuis la racine du dépôt, lancez :

```sh
cd launcher
cargo run -- start
```

Au premier lancement, le launcher prépare les dépendances et crée `backend/.env` depuis [le fichier d’exemple](backend/.env.example), s’il n’existe pas. Ajoutez vos identifiants Discord dans `backend/.env`, puis relancez le launcher.

Le launcher demande s’il faut lancer le projet dans Docker, puis, si oui, s’il faut aussi PostgreSQL et RustFS en local. Dans ce mode, ni Node.js ni PostgreSQL ne sont à installer et la configuration est dans `launcher/docker/.env` : voir [le mode Docker](launcher/README.md#mode-docker).

Une fois les services démarrés, ouvrez :

- **Interface BCES Dispatch** : [http://localhost:3000](http://localhost:3000)
- **Documentation interactive (Swagger)** : [http://localhost:8000/docs](http://localhost:8000/docs)
- **État de santé de l’API** : [http://localhost:8000/health](http://localhost:8000/health)

Gardez le terminal du launcher ouvert pendant l’utilisation. Dans un second terminal, depuis `launcher/`, vous pouvez consulter l’état ou arrêter les services :

```sh
cargo run -- status
cargo run -- stop
```

## Accès en production

- [Application BCES Dispatch](https://bces.axioneer.com/)
- [Documentation interactive (Swagger)](https://api.bces.axioneer.com/docs)

## Composants

- [Launcher Rust](launcher/README.md) - démarrage local multiplateforme.
- [Frontend Nuxt](frontend/README.md) - interface Vue et configuration npm.
- [Backend Rust](backend/README.md) - API Axum, base de données et configuration.

## Déploiement

Le dépôt inclut un [`docker-compose.yml`](docker-compose.yml) pour le déploiement. Renseignez les variables d’environnement requises dans votre plateforme, dont `DATABASE_URL`, les clés Discord et les paramètres S3. Voir [`backend/.env.example`](backend/.env.example) pour la configuration de l’API.

Pour un serveur qui ne compile rien, utilisez [`docker-compose.prod.yml`](docker-compose.prod.yml) : GitHub construit les images à chaque release publiée. La variable `IMAGE_TAG` choisit la version (`latest` par défaut).

## Licence

Voir [LICENCE.md](LICENCE.md) - Axioneer Studio Source-Available License (AS-SAL) v1.3.
