# BCES Dispatch

Application de dispatch du BCES : tableau de bord temps réel des agents, des interventions et des radios, avec authentification Discord OAuth2.

- **Frontend** : Nuxt 4 (Vue 3) + Tailwind CSS 4 + `@nuxt/ui`
- **Backend** : FastAPI (Python 3.11+) + SQLAlchemy 2 async + SQLite
- **Temps réel** : WebSocket (`/ws/dispatch`)

---

## Démarrage rapide

Trois méthodes sont disponibles :

### 1. Launcher Rust (`bces-dev`) - recommandé

Le launcher gère automatiquement le venv Python, les dépendances, le `.env` et lance les deux services dans des consoles séparées (`Windows/Linux/WSL`).

Depuis le dossier `launcher/` :

**Compilation puis exécution (mode release, recommandé) :**
```powershell
# Windows
cd .\launcher
cargo build --release
.\target\release\bces-dev.exe start
.\target\release\bces-dev.exe status
.\target\release\bces-dev.exe stop
```

```bash
# Linux / WSL
cd ./launcher
cargo build --release
./target/release/bces-dev start
./target/release/bces-dev status
./target/release/bces-dev stop
```

**Ou compilation et exécution en une seule commande (mode debug) :**
```powershell
# Windows
cd .\launcher
cargo run
cargo run -- status
cargo run -- stop
```

```bash
# Linux / WSL
cd ./launcher
cargo run
cargo run -- status
cargo run -- stop
```

Détails complets : [launcher/README.md](launcher/README.md)

### 2. Scripts `dev.ps1` / `dev.sh`

**Windows** (PowerShell) :
```powershell
.\dev.ps1
```

**Linux / WSL** :
```bash
chmod +x dev.sh
./dev.sh
```

Ces scripts vérifient automatiquement `.env`, le venv Python, les dépendances npm et lancent backend + frontend. `Ctrl+C` arrête les deux services.

### 3. Manuel

**Backend**
```bash
cd backend
python -m venv .venv
.venv\Scripts\activate
pip install -r requirements.txt
copy .env.example .env
# renseigner DISCORD_CLIENT_ID, DISCORD_CLIENT_SECRET, SESSION_SECRET
uvicorn main:app --reload
```

**Frontend**
```bash
cd frontend
npm install
npm run dev
```

Le proxy `/api/**` pointe automatiquement sur `http://localhost:8000`.

---

- Application : <http://localhost:3000>
- API : <http://localhost:8000>
- Documentation interactive : <http://localhost:8000/docs>

---

## Docker (Coolify)

Le dépôt inclut un `docker-compose.yml` et un Dockerfile par application. Créez une ressource **Docker Compose** depuis le dépôt dans Coolify et renseignez :

- `DATABASE_URL` (ex. `sqlite+aiosqlite:////app/data/BCES.db`)
- `DISCORD_CLIENT_ID` et `DISCORD_CLIENT_SECRET`
- Ajoutez `https://<domaine-frontend>/auth/discord/callback` aux Redirect URI de l'application Discord

`SESSION_SECRET` est généré automatiquement par Coolify.

---

## Configuration

### Backend (`backend/.env`)

| Variable | Défaut | Description |
|---|---|---|
| `DATABASE_URL` | `sqlite+aiosqlite:///./BCES.db` | URL SQLAlchemy async |
| `DISCORD_CLIENT_ID` | - | Identifiant de l'application Discord |
| `DISCORD_CLIENT_SECRET` | - | Secret de l'application Discord |
| `SESSION_SECRET` | `change-me-in-production` | Clé de signature des JWT (**à changer en prod**) |
| `FRONTEND_BASE_URL` | `http://localhost:3000` | Base des redirections OAuth |
| `CORS_ALLOW_ORIGINS` | `http://localhost:3000` | Origines autorisées |
| `APP_TIMEZONE` | `Europe/Paris` | Fuseau serveur |
| `SESSION_TTL_SECONDS` | `1209600` | Durée de vie de la session (14 j) |

Générer un secret de session : `openssl rand -hex 32`

### Frontend (`frontend/.env` ou `runtimeConfig.public`)

| Variable | Défaut | Description |
|---|---|---|
| `NUXT_PUBLIC_API_BASE` | `http://localhost:8000` | Base de l'API backend |
| `NUXT_PUBLIC_DISCORD_AUTH_URL` | `/api/auth/discord/url` | Endpoint d'initiation OAuth |
| `NUXT_PUBLIC_TIMEZONE` | `Europe/Paris` | Fuseau de repli |

---

## Authentification Discord

1. <https://discord.com/developers/applications> → **New Application**
2. **OAuth2 → Redirects** → ajouter `http://localhost:3000/auth/discord/callback`
3. Copier le **Client ID** et le **Client Secret** dans `backend/.env`
4. Lancer le backend puis ouvrir <http://localhost:3000>

Le premier compte créé est automatiquement validé et reçoit les droits super-admin. Un compte validé accède au Dispatch, à la Crise, à l'Hôpital, à l'Agenda et au Stock, même sans rôle.

La session est un jeton JWT signé par `SESSION_SECRET`, gardé dans le cookie `HttpOnly` `bces_session`. Elle dure `SESSION_TTL_SECONDS` (14 jours) à partir de la connexion Discord, sans prolongation à l'usage : passé ce délai, il faut se reconnecter. La déconnexion (menu du compte en haut à droite du Dispatch, ou barre latérale) efface le cookie et révoque le jeton côté serveur : il est refusé jusqu'à son expiration, y compris pour le WebSocket (table `revoked_sessions`, purgée par le nettoyage périodique).

Le **chef de service** est l'employé du grade le plus élevé (en tête de Direction › Grades, quel que soit son nom, ex. « Directeur »). Ce grade ne se donne qu'à une seule personne active (`409` sinon). Le compte lié à sa tuile a les droits super-admin tant qu'il a ce grade, même sans le statut super-admin du compte : s'il change de grade, il ne les garde que si son compte a ce statut. Le chef de service et les super-admins donnent et retirent ce statut aux autres comptes dans Direction › Super-admins, jamais le leur (`services/service_chief.py`).

---

## Pages principales

| Route | Description |
|---|---|
| `/` | Connexion Discord |
| `/dispatch` | Plateau de dispatch temps réel (agents, interventions, radios) |
| `/crise` | Gestion de crise : équipe et liste des blessés |
| `/hopital` | Chambres/lits et morgue |
| `/agenda` | Agenda partagé |
| `/stock` | Stock du BCES (à venir) |
| `/poles-specialites` | Formations générales, équipes et droits associés |
| `/formation` | Fiches de formation (formateurs uniquement) |
| `/ressources-humaines` | Employés, compétences et lien aux comptes |
| `/direction` | Grades et permissions opérationnelles ; onglet Super-admins pour le chef de service et les super-admins |
| `/administration` | Utilisateurs, rôles, inscriptions, paramètres généraux |
| `/complete-profile` | Prénom RP / nom RP / téléphone (obligatoire, délai 24 h) |

**Header commun** : comme la barre latérale, le header est dans le layout `dispatch` (`components/AppHeader.vue`), donc sur toute page qui l'utilise, y compris une nouvelle. Il affiche le titre de la page (son libellé dans la barre latérale, ou `definePageMeta({ title })`) et le menu du compte. Chaque page y ajoute ses propres informations dans son gabarit avec `<AppHeaderResources>…</AppHeaderResources>`. Elles s'affichent une fois la page chargée dans le navigateur.

**Ma tuile** (menu du compte, si une tuile active est liée au compte) : son titulaire change le nom affiché sur sa tuile (emoji, surnom…) pour tout le monde, sur sa tuile du Dispatch et dans le détail de sa tuile (`GET`/`PATCH /api/me/tile`, champ `employees.display_name`). L'affectation des radios garde le vrai nom : le prénom, plus l'initiale du nom en cas d'homonyme. Un nom remplace le prénom ; des emojis seuls s'ajoutent après lui (« FranFran 🚑 »), et suivent donc un changement de prénom aux RH. 24 caractères au plus. Un nom déjà affiché sur une autre tuile active est refusé (`409`). Vide, la tuile affiche le prénom. Le nom aux Ressources humaines ne change pas. On y choisit aussi son **image de profil**, affichée pour l'instant dans le menu du compte (sinon les initiales) :
- le navigateur la recadre au centre en carré de 256 px ;
- elle est stockée sur le S3, dans le dossier `images/profiles/`, en objet privé ; la base n'en garde que la clé, dans la table `user_avatar_objects` (`PUT`/`DELETE /api/me/avatar`) ;
- la configuration S3 est lue dans `backend/.env` (`S3_*`). Sans elle, la section image reste visible mais l'envoi est refusé (`503`), avec un message d'erreur. En local, un faux S3 suffit, par exemple `moto_server` :
  - `pip install "moto[server]"`, puis `moto_server -p 5055` ;
  - créer le bucket ;
  - pointer `S3_ENDPOINT` sur `http://127.0.0.1:5055`.

  Les images d'un faux S3 en mémoire disparaissent quand il s'arrête ;
- elle est servie à tout compte connecté par `GET /api/users/{id}/avatar`, avec une adresse versionnée ;
- le serveur n'accepte que du PNG, du JPEG ou du WebP, reconnus à leurs premiers octets, 512 Ko au plus. Le SVG est refusé.

**Détail d'une tuile** : un double-clic sur une tuile ouvre une fenêtre « Détail » qui reprend le style d'une carte de profil Discord (`TileDetailDialog`, une seule dans le layout, ouverte par `useTileDetail`). Elle affiche :
- l'image de profil du compte lié, sinon les initiales ;
- le nom affiché, le prénom, le nom, le grade et les emojis de compétences ;
- le téléphone, la date de naissance et l'âge ;
- la description du compte lié, s'il en a une : 255 caractères au plus, retours à la ligne permis. Elle est choisie dans Ma tuile, gardée dans `users.profile_message` et modifiée par `PUT /api/me/profile-message` ;
- les formations de Pôles & Spé avec leur rôle (Responsable, Second, Validé, En cours), y compris celles sans emoji.

Tout compte validé la voit (`GET /api/employees/{id}/profile`). Une tuile désactivée reste réservée au droit RH.

**Retrait du surnom et de la photo** : dans la page Ressources humaines, la fenêtre de modification d'un employé a un bloc « Personnalisation de la tuile ». La Direction (tuile active d'un grade « Direction ») et les super-admins y retirent le surnom ou la photo de profil de n'importe qui (`DELETE /api/employees/{id}/display-name` et `/avatar`, `services/profile_moderation.py`). Le reste du droit RH ne le permet pas. L'employé peut ensuite en choisir d'autres.

**Chambres et lits comme lieux** : dans la page Hôpital, la fenêtre « Modifier » d'une chambre ou d'un lit a deux cases (`is_place`, `is_consultation`).
- **« Lieu d'intervention »** : l'élément est proposé dans les lieux des interventions du Dispatch, après ceux d'Administration. La chambre y figure sous son nom, le lit sous « chambre - lit », précédés de 🛏️. Ils suivent les renommages, en direct (`services/hospital_places.py`, clés `room:<id>` et `bed:<id>`). Comme pour un lieu d'Administration, on ne peut ni décocher ni supprimer une chambre ou un lit qu'une intervention affiche (`409`).
- **« Lieu de consultation »** : l'élément est proposé comme salle des interventions en consultation (voir ci-dessous), sous le même nom. Une chambre ou un lit qu'une intervention a pour salle ne peut être ni décoché ni supprimé (`409`).

Modifier ou supprimer une chambre ou un lit demande « Gérer l'hôpital », comme les créer.

**Ce qu'un compte « Gérer l'hôpital » ne peut pas faire dans Administration** : un compte qui tient cette permission d'un de ses rôles, hors super-admin, a des verrous (`services/role_locks.py`, refus en `403`) :
- dans Rôles, il ne peut ni ajouter ni retirer « Gérer l'hôpital » ou la page Direction à un rôle, y compris au sien, ni à la création d'un rôle. Il ne peut pas non plus supprimer un rôle qui les donne. Le reste du rôle (nom, autres pages) se modifie ;
- dans Utilisateurs, il ne peut ni donner ni retirer à un compte un rôle qui donne la page Direction ;
- il ne peut pas changer ses propres rôles.

Dans la page, les cases verrouillées sont masquées : ce que le rôle ou le compte a déjà s'affiche sans case, et le bouton « Supprimer le rôle » est masqué sur un rôle verrouillé. Sur sa propre ligne, il voit ses rôles sans menu. `GET /api/admin/role-locks` renvoie les verrous du compte. Les super-admins n'en ont aucun. La Direction n'a « Gérer l'hôpital » que par son grade, pas par un rôle : elle n'est pas concernée.

**Tempête de la Crise** : le bouton « Tempête » de la page Crise vide la liste des blessés, l'équipe et le code postal de la crise, et libère les lits occupés par ses blessés. Il supprime aussi du Dispatch l'intervention « Primo » de la crise si elle existe encore ; ses agents repartent dans la liste des disponibles. Si c'est une case fixe, comme la Centrale, elle n'est pas supprimée : elle perd son statut, son lieu, son code postal et sa salle, et garde ses agents (`controllers/crisis.py`, `reset_crisis`). Les autres interventions au statut « Primo Inter » restent.

**Consultations** : Administration › Statuts d'intervention a un troisième type, « Consultation », à côté de « Statut » et « Lieu ». Le Dispatch les liste entre les statuts et les lieux. Sur une intervention dont le statut est une consultation, le champ « ZIP » devient « Salle » : on y choisit une chambre ou un lit coché « Lieu de consultation » (`snapshot.consultation_rooms`, gardé dans `dispatch_slots.consultation_room`, toute autre valeur refusée en `422`). La salle est retirée dès que l'intervention passe à un statut qui n'est pas une consultation, ou que le statut change de type dans Administration ; le ZIP, lui, est gardé.

**Apparence** (menu du compte, en haut à droite) : chacun active ou crée des presets de couleurs pour lui seul. Ils sont gardés dans le navigateur, rangés par compte, et ne changent rien pour les autres utilisateurs. Un preset fixe l'accent, le fond, les panneaux, le texte et les bordures ; les nuances en sont calculées (`utils/appearance.ts`). Les presets fournis : « BCES » (l'apparence d'origine), « Clair » (panneaux bleu glacier sur fond bleu-vert pétrole : froid et contrasté, sans blanc éclatant), « Rouge-vert » et « Bleu-jaune » pour les daltoniens, qui changent aussi les couleurs d'état, et « Contraste élevé ». Toute couleur d'interface doit passer par les variables `--dp-*` de `assets/css/dispatch.css` (ou un `color-mix()` / `oklch(from …)` de ces variables) pour suivre les presets. Un preset est clair quand son texte est plus foncé que ses panneaux (`presetColorScheme`). Pour qu'une couleur marche aussi sur un preset clair :
- un survol, un reflet ou un texte éclairci se mélange à `--dp-lift` (blanc sur fond sombre, encre foncée sur fond clair), jamais à `white` ;
- un champ ou une zone creusée prend `--dp-sink` (noir sur fond sombre, blanc sur fond clair) ;
- un texte sur l'accent prend `--dp-on-accent` (noir ou blanc, le plus contrasté) ;
- une teinte à luminosité fixe (`oklch(from … 0.84 …)`, `hsl(… 72%)`) a sa variante foncée dans un bloc `<style>` non scoped, sous `:root[data-scheme="light"]`. Pas de `light-dark()` : Lightning CSS la réécrit au build d'après le `color-scheme` du CSS, et ignore celui que pose le preset.

---

## Stack technique

| Couche | Technologies |
|---|---|
| Frontend | Nuxt 4, Vue 3, Tailwind CSS 4, `@nuxt/ui`, `@nuxt/icon` (Lucide, local) |
| Backend | FastAPI, Uvicorn, Pydantic v2, SQLAlchemy 2 (async), aiosqlite, PyJWT |
| Auth | Discord OAuth2 + JWT HS256 en cookie `HttpOnly` |
| Temps réel | WebSocket natif FastAPI |
| Base | SQLite (fichier `backend/BCES.db`) |

---

## Sécurité (avant production)

- Remplacer `SESSION_SECRET` par une valeur aléatoire (`openssl rand -hex 32`)
- Passer `SESSION_COOKIE_SECURE=true` derrière HTTPS
- Ne jamais versionner le `.env` (ignoré par git) ; tourner les identifiants Discord en cas de fuite
- CORS avec une liste d'origines explicite (jamais `*`)
- L'API doit tourner avec un seul worker (l'état OAuth `state` est stocké en mémoire)

---

## Licence

Voir [LICENCE.md](LICENCE.md) - Axioneer Studio Source-Available License (AS-SAL) v1.3.
