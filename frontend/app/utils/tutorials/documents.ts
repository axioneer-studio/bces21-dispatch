import type { Tutorial } from './types'

const MANAGE_RIGHT =
  'il faut le droit « **Gérer l’hôpital** » (permission d’un rôle, dans **Administration › Rôles**), faire partie de la **Direction** ou être super-admin'

const NO_ITEM = 'Ce dossier est vide : ouvrez un autre dossier dans l’**arborescence**.'

export const DOCUMENTS_TUTORIALS: Tutorial[] = [
  {
    id: 'documents-browse',
    page: 'documents',
    title: 'Parcourir et ouvrir les documents',
    description:
      'Se déplacer dans les dossiers, choisir l’affichage, ouvrir, télécharger et sélectionner des fichiers.',
    icon: 'lucide:folder-open',
    steps: [
      {
        route: '/documents',
        target: 'documents-tree',
        title: 'Les dossiers',
        text: [
          'L’**arborescence** montre tous les dossiers, avec leur nombre de fichiers. Un clic ouvre un dossier, la **flèche** le déplie.',
          'Un **cadenas** signale un dossier réservé à certains grades, rôles ou pôles : vous ne voyez que les dossiers ouverts à votre grade, à vos rôles ou à vos pôles.',
        ],
        missing: 'L’**arborescence** n’est pas affichée sur cet écran.',
      },
      {
        route: '/documents',
        target: 'documents-breadcrumb',
        title: 'Où vous êtes',
        text: [
          'Le **chemin** du dossier ouvert. Un clic sur un de ses dossiers y revient.',
        ],
      },
      {
        route: '/documents',
        target: 'documents-views',
        title: 'L’affichage',
        text: [
          '**Liste**, **Icônes**, **Grandes icônes** (avec la première page des PDF en aperçu) ou **Colonnes**, comme dans un explorateur de fichiers. Votre choix est retenu sur ce navigateur.',
          'En **Liste**, les en-têtes **Nom**, **Taille** et **Modifié** trient le dossier, dossiers d’abord.',
        ],
      },
      {
        route: '/documents',
        target: 'documents-item',
        title: 'Ouvrir un fichier',
        text: [
          'Un clic ouvre un dossier, ou l’**aperçu** d’un fichier.',
          'La **case à cocher** sélectionne. **Maj** sélectionne une plage, **Ctrl** ajoute ou retire. On peut aussi tracer un **rectangle de sélection** sur le fond. Plusieurs éléments sélectionnés se téléchargent d’un coup, en ZIP.',
        ],
        missing: NO_ITEM,
      },
      {
        route: '/documents',
        target: 'documents-item-menu',
        title: 'Plus d’actions',
        text: [
          'Le bouton **…** (ou un **clic droit**) ouvre le menu : **Aperçu**, **Ouvrir dans un onglet**, **Télécharger** (un dossier se télécharge en ZIP) et **Sélectionner**.',
          'Les gestionnaires des documents y trouvent en plus de quoi les modifier.',
        ],
        missing:
          'Ce dossier est vide, ou l’affichage **Colonnes** est choisi : le menu s’ouvre alors d’un **clic droit** sur un élément.',
      },
    ],
  },
  {
    id: 'documents-search',
    page: 'documents',
    title: 'Rechercher un document',
    description:
      'Trouver un document par son nom ou par son contenu, et le retrouver dans son dossier.',
    icon: 'lucide:search',
    steps: [
      {
        route: '/documents',
        target: 'documents-search',
        title: 'La recherche',
        text: [
          'Elle cherche dans les noms, les dossiers et le **contenu** des documents (PDF, Word, Excel…). **Ctrl K** ou **/** y place le curseur.',
        ],
      },
      {
        route: '/documents',
        target: 'documents-search-hint',
        title: 'Comment chercher',
        text: [
          'Pas besoin d’accents ni de majuscules, et une faute de frappe est tolérée.',
          'Entre guillemets, **"expression exacte"** cherche ces mots à la suite. **type:pdf** (ou **ext:docx**…) ne garde qu’un format.',
        ],
      },
      {
        route: '/documents',
        title: 'Les résultats',
        text: [
          'Chaque résultat montre son chemin et un extrait où les mots trouvés sont surlignés. Un clic l’ouvre, ses boutons le **téléchargent** ou l’**affichent dans son dossier**.',
          'Un fichier marqué **nom seul** (image, archive, fichier protégé…) n’est trouvé que par son nom. **lecture…** : le texte d’une image ou d’un scan est en cours de lecture.',
        ],
      },
    ],
  },
  {
    id: 'documents-manage',
    page: 'documents',
    title: 'Ajouter et ranger des documents',
    description:
      'Créer des dossiers, envoyer des fichiers, les renommer, déplacer, remplacer, supprimer, et réserver un dossier à des grades, rôles ou pôles.',
    icon: 'lucide:folder-plus',
    steps: [
      {
        route: '/documents',
        target: 'documents-manage',
        title: 'Nouveau dossier, nouveaux fichiers',
        text: [
          '**Nouveau dossier** le crée dans le dossier ouvert. **Ajouter des fichiers** y envoie des fichiers de tout format, 50 Mo au plus chacun. On peut aussi **glisser** des fichiers, ou des dossiers entiers, depuis l’ordinateur sur la page.',
          `Pour modifier les documents, ${MANAGE_RIGHT}. Les autres comptes les **lisent seulement**.`,
        ],
        missing: `Ces boutons n’apparaissent qu’à qui peut modifier les documents : ${MANAGE_RIGHT}.`,
      },
      {
        route: '/documents',
        target: 'documents-item-menu',
        title: 'Modifier un élément',
        text: [
          'Le menu **…** propose aussi : **Remplacer par une nouvelle version** (un fichier), **Renommer**, **Déplacer**, **Accès** (un dossier) et **Supprimer**.',
          '**Supprimer** est **définitif** : un dossier part avec tout son contenu, sous-dossiers compris.',
        ],
        missing:
          'Ce dossier est vide, ou l’affichage **Colonnes** est choisi : le menu s’ouvre alors d’un **clic droit** sur un élément.',
      },
      {
        route: '/documents',
        target: 'documents-tree',
        title: 'Déplacer en glissant',
        text: [
          '**Glissez** un élément, ou une sélection, sur un dossier : dans le contenu, dans l’**arborescence** ou dans le **chemin**. Il y est déplacé.',
        ],
        missing: 'L’**arborescence** n’est pas affichée sur cet écran.',
      },
      {
        route: '/documents',
        title: 'Réserver un dossier',
        text: [
          '**Accès** : cochez des **grades**, des **rôles** ou des **pôles**. Aucune case cochée : dossier **ouvert à tous**. Sinon, visible par ceux qui ont un des grades, un des rôles ou un des pôles cochés, sous-dossiers et fichiers compris. Les gestionnaires des documents voient toujours tout.',
          'Un dossier rangé dans un dossier déjà réservé doit passer les deux limites. Les grades se créent dans **Direction › Grades**, les rôles dans **Administration** et les pôles dans **Pôles et spécialités**.',
        ],
      },
      {
        route: '/administration#roles',
        target: 'admin-role-permissions',
        requires: 'administration',
        title: 'Donner le droit de modifier les documents',
        text: [
          'Vous avez accès à l’**Administration** : dans **Rôles**, cochez la permission applicative **Gérer l’hôpital** sur un rôle, puis donnez ce rôle aux comptes concernés.',
          'Ce droit sert aussi à gérer les **chambres** de l’**Hôpital**.',
        ],
      },
    ],
  },
]
