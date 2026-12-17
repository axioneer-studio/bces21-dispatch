import type { Tutorial } from './types'

const MANAGE_RIGHT =
  'Il faut le droit « **Gérer l’hôpital** » (permission d’un rôle, dans **Administration › Rôles**), faire partie de la **Direction** ou être super-admin.'

const NO_ENTRY = 'Aucun défunt à la morgue pour le moment.'

export const HOSPITAL_TUTORIALS: Tutorial[] = [
  {
    id: 'hospital-beds',
    page: 'hospital',
    title: 'Affecter un patient à un lit',
    description:
      'Installer un patient dans un lit libre, suivre ses soins et libérer le lit à sa sortie.',
    icon: 'lucide:bed-double',
    steps: [
      {
        route: '/hopital#rooms',
        target: 'hospital-tabs',
        title: 'Chambres et morgue',
        text: [
          'La **page Hôpital** a deux onglets : **Chambres**, pour les patients hospitalisés, et **Morgue**, pour les défunts.',
          'Tout le monde y voit la même chose, mise à jour en direct.',
        ],
      },
      {
        route: '/hopital#rooms',
        target: 'hospital-rooms-counts',
        title: 'L’occupation en un coup d’œil',
        text: [
          'Le nombre de **chambres** et le nombre de **lits occupés** sur le total.',
        ],
      },
      {
        route: '/hopital#rooms',
        target: 'hospital-room',
        title: 'Une chambre et ses lits',
        text: [
          'Chaque chambre liste ses lits, **Libre** ou occupés, avec son nombre de **lits occupés**.',
        ],
        missing:
          'Aucune chambre n’est encore configurée. Pour en créer, il faut le droit « **Gérer l’hôpital** » : voyez la visite « **Configurer les chambres et les lits** ».',
      },
      {
        route: '/hopital#rooms',
        target: 'hospital-bed-assign',
        title: 'Affecter un patient',
        text: [
          'Sur un lit libre, **Affecter un patient** ouvre sa fiche. Obligatoires : le **nom et prénom** du patient et la **date d’arrivée** (aujourd’hui par défaut).',
          'Choisissez le ou les **médecins** qui l’ont affecté dans la liste (cherchez par nom ; rangés par grade, le plus haut en premier), ou **LSES** pour un renfort extérieur.',
          'Renseignez aussi l’**accident**, la **raison de la présence** (dans la liste, ou « **Autre…** » pour la saisir), et si les **forces de l’ordre** sont à prévenir à son réveil.',
          'Tout le monde peut affecter un patient, sauf un compte **spectateur** qui n’a pas la permission « **Prendre en charge les blessés** ».',
        ],
        missing: 'Aucun lit libre pour le moment.',
      },
      {
        route: '/hopital#rooms',
        target: 'hospital-bed-occupied',
        title: 'Un lit occupé',
        text: [
          'Le lit montre le patient, sa **raison** (une couleur par raison), ses **médecins**, l’**accident** et sa **date d’arrivée**.',
          'Un blessé installé depuis la page **Crise** y apparaît aussi, avec la raison « **En attente d’opération** ».',
        ],
        missing: 'Aucun lit occupé pour le moment.',
      },
      {
        route: '/hopital#rooms',
        target: 'hospital-bed-flags',
        title: 'Soins et forces de l’ordre',
        text: [
          'Un clic sur **Soins** passe de « **Non faits** » à « **Faits** ».',
          'Un clic sur **Forces de l’ordre** passe à l’état suivant : **Non**, **À prévenir**, **Prévenues**.',
        ],
        missing: 'Aucun lit occupé pour le moment.',
      },
      {
        route: '/hopital#rooms',
        target: 'hospital-bed-actions',
        title: 'Modifier ou libérer',
        text: [
          '**Modifier** rouvre la fiche du patient. **Libérer**, après confirmation, **vide le lit** quand le patient sort.',
        ],
        missing: 'Aucun lit occupé pour le moment.',
      },
    ],
  },
  {
    id: 'hospital-rooms-setup',
    page: 'hospital',
    title: 'Configurer les chambres et les lits',
    description:
      'Ajouter des chambres et des lits, en faire des lieux du Dispatch, et gérer les raisons proposées.',
    icon: 'lucide:door-closed',
    steps: [
      {
        route: '/hopital#rooms',
        target: 'hospital-add-room',
        title: 'Ajouter une chambre',
        text: [
          'Donnez-lui un **nom** (unique). Cochez **Lieu d’intervention** pour la proposer dans les lieux des interventions du **Dispatch**, avec une **couleur** si vous voulez, et **Lieu de consultation** pour en faire une salle de consultation.',
          MANAGE_RIGHT,
        ],
        missing: `Ce bouton n’apparaît qu’à qui peut gérer l’hôpital. ${MANAGE_RIGHT}`,
      },
      {
        route: '/hopital#rooms',
        target: 'hospital-room-actions',
        title: 'Les lits d’une chambre',
        text: [
          '**+ Lit** ajoute un lit à la chambre, **Modifier** change son nom et ses lieux, la **corbeille** la supprime avec ses lits.',
          'Une chambre ne se supprime que si **tous ses lits sont libres**.',
        ],
        missing: `Aucune chambre, ou pas le droit de les gérer. ${MANAGE_RIGHT}`,
      },
      {
        route: '/hopital#rooms',
        target: 'hospital-bed-rename',
        title: 'Modifier un lit',
        text: [
          'Le **crayon** à côté du nom du lit le renomme. Un lit peut lui aussi être un **lieu d’intervention** (proposé sous « chambre - lit ») ou un **lieu de consultation**.',
          'Un lit libre se supprime avec sa **corbeille**. Un lit occupé doit d’abord être **libéré**.',
        ],
        missing: `Aucun lit, ou pas le droit de les gérer. ${MANAGE_RIGHT}`,
      },
      {
        route: '/hopital#rooms',
        target: 'hospital-reasons',
        title: 'Les raisons proposées',
        text: [
          '**Raisons** liste les raisons de présence proposées à l’affectation d’un patient : ajoutez-en, retirez-en, choisissez leur **couleur**.',
          'À l’affectation, on peut toujours saisir une autre raison avec « **Autre…** ».',
        ],
        missing: `Ce bouton n’apparaît qu’à qui peut gérer l’hôpital. ${MANAGE_RIGHT}`,
      },
      {
        route: '/administration#roles',
        target: 'admin-role-permissions',
        requires: 'administration',
        title: 'Donner le droit « Gérer l’hôpital »',
        text: [
          'Vous avez accès à l’**Administration** : dans **Rôles**, cochez la permission applicative **Gérer l’hôpital** sur un rôle, puis donnez ce rôle aux comptes concernés.',
          'Ce droit sert aussi à modifier la **page Documents**.',
        ],
      },
    ],
  },
  {
    id: 'hospital-morgue',
    page: 'hospital',
    title: 'La morgue',
    description: 'Enregistrer un défunt, renseigner sa fiche et le retirer de la morgue.',
    icon: 'lucide:snowflake',
    steps: [
      {
        route: '/hopital#morgue',
        target: 'hospital-morgue-counts',
        title: 'Ce que contient la morgue',
        text: [
          'Les **corps en cellule** réfrigérée, les **cercueils** et les **urnes** des défunts incinérés.',
        ],
      },
      {
        route: '/hopital#morgue',
        target: 'hospital-morgue-add',
        title: 'Ajouter un défunt',
        text: [
          'Seule la **date du décès** est obligatoire (aujourd’hui par défaut). Laissez l’**identité** vide si elle est inconnue.',
          'Renseignez l’**appartenance connue** (les groupes d’**Administration** sont proposés avec leur couleur, ou saisissez-la), les **contacts d’urgence** et si les **informations sont communicables**.',
          'Tout le monde peut ajouter un défunt, sauf les comptes **spectateurs**.',
        ],
      },
      {
        route: '/hopital#morgue',
        target: 'hospital-morgue-case',
        title: 'La fiche d’un défunt',
        text: [
          'Elle montre où il se trouve (**cellule**, **cercueil** ou **urne**), la **date du décès**, son **identité** et son **appartenance**, si les informations sont communicables, l’**autopsie**, le **légiste** et les **contacts**.',
          'Les corps en cellule viennent en premier, puis les cercueils, puis les urnes, du décès le plus ancien au plus récent.',
        ],
        missing: NO_ENTRY,
      },
      {
        route: '/hopital#morgue',
        target: 'hospital-morgue-recovery',
        title: 'Récupérable par les proches',
        text: [
          'Un clic passe le défunt de « **Non récupérable** » à « **Récupérable par les proches** », et inversement.',
        ],
        missing: NO_ENTRY,
      },
      {
        route: '/hopital#morgue',
        target: 'hospital-morgue-actions',
        title: 'Modifier ou retirer',
        text: [
          '**Modifier** rouvre la fiche. **Retirer**, après confirmation, sort le corps, le cercueil ou l’urne de la morgue.',
          'Tout le monde peut modifier une fiche ou la retirer, sauf les comptes **spectateurs**.',
        ],
        missing: NO_ENTRY,
      },
    ],
  },
  {
    id: 'hospital-forensic',
    page: 'hospital',
    title: 'Autopsie, incinération et cercueil',
    description:
      'Ce que font les médecins légistes et la Direction à la morgue, et d’où vient le droit « Médecin légiste ».',
    icon: 'lucide:microscope',
    steps: [
      {
        route: '/hopital#morgue',
        target: 'hospital-morgue-autopsy',
        title: 'L’autopsie',
        text: [
          'Sur un corps en cellule, un clic passe l’**autopsie** de « **Non effectuée** » à « **Effectuée** ». Le légiste qui la déclare devient le **légiste** du défunt.',
          'Seuls les **médecins légistes**, la **Direction** et les super-admins peuvent la renseigner, les autres la voient sans pouvoir la changer.',
        ],
        missing: NO_ENTRY,
      },
      {
        route: '/hopital#morgue',
        target: 'hospital-morgue-report',
        title: 'Le rapport d’autopsie',
        text: [
          '**Faire l’autopsie du patient** ouvre le rapport par-dessus la **Morgue** : patient et personnel intervenant, rapport d’intervention avec la capture de la carte (collez-la avec **Ctrl+V**), blessures placées d’un clic sur le **schéma**, examens et bilan.',
          '**Enregistrer le brouillon** garde le rapport pour plus tard, **Aperçu PDF** l’affiche sans rien ranger, **Générer le rapport** crée le PDF dans le dossier « **Rapports d’autopsie** » des **Documents** et marque l’autopsie comme **effectuée**.',
          'Une fois le PDF généré, le bouton devient **Modifier le rapport d’autopsie** et **Ouvrir le PDF** l’affiche. Réservé aux **médecins légistes**, à la **Direction** et aux super-admins.',
        ],
        missing:
          'Ce bouton n’apparaît qu’aux **médecins légistes**, à la **Direction** et aux super-admins.',
      },
      {
        route: '/hopital#morgue',
        target: 'hospital-morgue-examiner',
        title: 'Le légiste',
        text: [
          'Les **médecins légistes** et la **Direction** peuvent aussi choisir le **légiste** du défunt, parmi les employés qui ont le droit « **Médecin légiste** ».',
        ],
        missing: NO_ENTRY,
      },
      {
        route: '/hopital#morgue',
        target: 'hospital-morgue-finalize',
        title: 'Incinérer ou mettre en cercueil',
        text: [
          'Une fois l’autopsie faite, **Incinérer** remplace le corps par une urne, **Cercueil** le met en cercueil. C’est **définitif**.',
          'Ces boutons sont réservés aux **médecins légistes**.',
        ],
        missing:
          'Ces boutons n’apparaissent qu’aux **médecins légistes** (droit « **Médecin légiste** »), sur un corps encore en cellule.',
      },
      {
        route: '/hopital#morgue',
        title: 'D’où vient le droit « Médecin légiste »',
        text: [
          'Il est donné par une formation de **Pôles & Spé** qui porte ce droit : ceux qui l’ont validée, ou qui y sont « **En cours** », le reçoivent sur le compte lié à leur tuile.',
          'Les super-admins ont tous les droits.',
        ],
      },
    ],
  },
]
