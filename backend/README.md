# BCES Dispatch - Backend

[![FastAPI](https://img.shields.io/badge/FastAPI-API-009688?logo=fastapi&logoColor=white)](https://fastapi.tiangolo.com/)
[![Python](https://img.shields.io/badge/Python-3.11+-3776AB?logo=python&logoColor=white)](https://www.python.org/)
[![SQLAlchemy](https://img.shields.io/badge/SQLAlchemy-async-D71F00?logo=sqlalchemy&logoColor=white)](https://www.sqlalchemy.org/)

API asynchrone FastAPI pour BCES Dispatch : authentification Discord OAuth2, gestion des opérations, sessions et mises à jour temps réel via WebSocket.

## Prérequis

- Python 3.11 ou supérieur
- Base configurée via `DATABASE_URL` (SQLite ou PostgreSQL)

## Installation et démarrage

Depuis `backend/` :

```bash
python -m venv .venv
# Windows PowerShell
.venv\Scripts\Activate.ps1
# Linux / macOS : source .venv/bin/activate
pip install -r requirements.txt
```

Créez `.env` à partir de [`.env.example`](.env.example), configurez au minimum Discord OAuth2 et la base, puis lancez :

```bash
uvicorn main:app --reload
```

L’API est disponible sur <http://localhost:8000>, sa documentation interactive sur <http://localhost:8000/docs> et son état de santé sur `/health`.

## Configuration

Les paramètres sont lus depuis l’environnement ou le fichier `.env`. Principales variables :

| Variable | Rôle |
| --- | --- |
| `DATABASE_URL` | URL de connexion SQLAlchemy async |
| `DISCORD_CLIENT_ID`, `DISCORD_CLIENT_SECRET` | Identifiants OAuth2 |
| `DISCORD_REDIRECT_URI` | URL de retour OAuth, correspondant à celle déclarée sur Discord |
| `REQUIRED_DISCORD_GUILD_ID` | Serveur Discord requis |
| `SESSION_SECRET` | Clé de signature des sessions ; générez une valeur aléatoire en production |
| `FRONTEND_BASE_URL`, `CORS_ALLOW_ORIGINS` | URL du frontend et origines autorisées |
| `S3_ENDPOINT`, `S3_BUCKET`, `S3_ACCESS_KEY`, `S3_SECRET_KEY` | Stockage S3 compatible pour images et identifiants Google chiffrés |
| `GOOGLE_SA_ENCRYPTION_KEY` | Clé Fernet pour chiffrer les identifiants Google stockés sur S3 |
| `REDIS_URL` | Optionnel. Redis pour le temps réel : cache de l'état du Dispatch et diffusion WebSocket entre processus. Vide : tout reste en mémoire |

Les valeurs et options supplémentaires sont documentées dans [`.env.example`](.env.example). En production, activez les cookies sécurisés derrière HTTPS et limitez CORS aux origines du frontend.

## Déploiement

Le conteneur est défini dans [`Dockerfile`](Dockerfile). À la racine, [`docker-compose.yml`](../docker-compose.yml) orchestre l’API et le frontend.
