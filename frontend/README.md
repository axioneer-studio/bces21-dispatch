# BCES Dispatch - Frontend

[![Nuxt](https://img.shields.io/badge/Nuxt-4-00DC82?logo=nuxt.js&logoColor=white)](https://nuxt.com/)
[![Vue](https://img.shields.io/badge/Vue-3-4FC08D?logo=vue.js&logoColor=white)](https://vuejs.org/)
[![Node.js](https://img.shields.io/badge/Node.js-22+-339933?logo=node.js&logoColor=white)](https://nodejs.org/)

Interface web BCES Dispatch construite avec Nuxt 4, Vue 3, Tailwind CSS 4 et Nuxt UI.

## Prérequis

- Node.js 22 ou supérieur et npm
- API backend disponible sur `http://localhost:8000` (valeur par défaut)

## Installation et développement

Depuis `frontend/` :

```bash
npm ci
npm run dev
```

L’application démarre sur <http://localhost:3000>. Le proxy Nuxt transmet `/api/**` et `/ws/**` au backend. Pour changer la cible en développement, définissez `API_INTERNAL_BASE`.

## Configuration

| Variable                       | Défaut                  | Usage                             |
| ------------------------------ | ----------------------- | --------------------------------- |
| `NUXT_PUBLIC_API_BASE`         | `http://localhost:8000` | URL publique de l’API             |
| `NUXT_PUBLIC_DISCORD_AUTH_URL` | `/api/auth/discord/url` | Démarrage de la connexion Discord |
| `NUXT_PUBLIC_TIMEZONE`         | Fuseau du navigateur    | Fuseau de repli pour l’affichage  |
| `API_INTERNAL_BASE`            | `http://localhost:8000` | Cible serveur du proxy Nuxt       |

## Production

```bash
npm run build
npm run preview
```

Le conteneur de production est défini dans [`Dockerfile`](Dockerfile). Consultez la [documentation Nuxt](https://nuxt.com/docs/getting-started/deployment) pour les autres modes de déploiement.
