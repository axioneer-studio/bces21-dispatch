# BCES Dispatch

[![Frontend](https://img.shields.io/badge/frontend-Nuxt_4-00DC82?logo=nuxt.js&logoColor=white)](frontend/)
[![Backend](https://img.shields.io/badge/backend-FastAPI-009688?logo=fastapi&logoColor=white)](backend/)
[![Launcher](https://img.shields.io/badge/launcher-Rust-000000?logo=rust&logoColor=white)](launcher/)
[![License](https://img.shields.io/badge/license-source--available-blue)](LICENCE.md)

Plateforme web de dispatch opérationnel du BCES : interventions, équipes, ressources et suivi en temps réel. Connexion via Discord OAuth2.

## Démarrage rapide

Prérequis : Rust stable, Python 3.11+, Node.js et npm. Lancez le launcher depuis son dossier :

```sh
cd launcher
cargo run -- start
```

Le launcher prépare les dépendances et démarre les deux services. Configurez d’abord `backend/.env` à partir de [`backend/.env.example`](backend/.env.example), notamment les identifiants Discord. 

* En local, l’application est disponible sur <http://localhost:3000> et l’API sur <http://localhost:8000/docs>.
* En ligne : [application BCES Dispatch](https://bces.axioneer.com/) · [documentation interactive de l’API](https://api.bces.axioneer.com/docs).

Pour arrêter ou consulter les services :

```sh
cargo run -- status
cargo run -- stop
```

## Composants

- [Launcher Rust](launcher/README.md) - démarrage local multiplateforme.
- [Frontend Nuxt](frontend/README.md) - interface Vue et configuration npm.
- [Backend FastAPI](backend/README.md) - API, base de données et configuration.

## Déploiement

Le dépôt inclut un [`docker-compose.yml`](docker-compose.yml) pour le déploiement. Renseignez les variables d’environnement requises dans votre plateforme, dont `DATABASE_URL`, les clés Discord et les paramètres S3. Voir [`backend/.env.example`](backend/.env.example) pour la configuration de l’API.

## Licence

Voir [LICENCE.md](LICENCE.md) - Axioneer Studio Source-Available License (AS-SAL) v1.3.
