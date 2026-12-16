import type { Tutorial } from './types'

/** Aucune fiche ouverte : personne dans l'onglet. */
const NO_FICHE =
  'Aucune fiche dans cet onglet : il faut un employé dont le grade est coché « **Période d’essai** » ou « **En formation** » dans **Direction › Hiérarchie des grades**.'

/** Modules, questionnaire, simulations et seuils. */
const MANAGE_RIGHT =
  'Réservé à la **Direction**, aux rôles « **Gérer l’hôpital** » et au **Responsable** d’un pôle qui donne le droit **Formateur** (**Pôles & Spé**). Les super-admins l’ont aussi.'

export const TRAINER_TUTORIALS: Tutorial[] = [
  {
    id: 'trainer-fiches',
    page: 'trainer',
    title: 'Suivre une fiche de formation',
    description:
      'Trouver la fiche d’un employé, ses informations, ses mentors et les notes des formateurs.',
    icon: 'lucide:clipboard-list',
    steps: [
      {
        route: '/formation#trial',
        target: 'trainer-stages',
        title: 'Deux étapes',
        text: [
          'La **page Formation** est réservée aux **formateurs** : ceux qui ont validé (ou sont « **En cours** » dans) un pôle de **Pôles & Spé** qui donne le droit **Formateur**.',
          'Un onglet par étape, nommé d’après les grades cochés dans **Direction** : la **période d’essai** (ex. Interne) puis la **période de formation** (ex. Résident).',
        ],
      },
      {
        route: '/formation#trial',
        target: 'trainer-list',
        title: 'Une fiche par employé',
        text: [
          'Les employés de l’étape, du plus ancien arrivé au plus récent : jours depuis l’arrivée (**J+**), barre de progression et statut (**Progression normale**, **alerte**, **à valider**…).',
          'Cliquez sur un nom pour ouvrir sa fiche.',
        ],
      },
      {
        route: '/formation#trial',
        target: 'trainer-info',
        title: 'Les informations générales',
        text: [
          'La **date d’arrivée** au BCES (celle des **Ressources humaines**, corrigeable ici), les jours depuis l’arrivée, puis une barre par type de module et les notes, avec le **seuil requis** pour le passage.',
        ],
        missing: NO_FICHE,
      },
      {
        route: '/formation#trial',
        target: 'trainer-mentors',
        title: 'Les mentors',
        text: [
          'Ajoutez un ou plusieurs **mentors** avec « **+ Mentor…** », la **croix** en retire un.',
          'Un mentor est un formateur (il a le droit **Formateur**), jamais l’employé lui-même.',
        ],
        missing: NO_FICHE,
      },
      {
        route: '/formation#trial',
        target: 'trainer-notes',
        title: 'Les notes',
        text: [
          'Les observations des formateurs, enregistrées **dès qu’on quitte le champ**.',
        ],
        missing: NO_FICHE,
      },
    ],
  },
  {
    id: 'trainer-modules',
    page: 'trainer',
    title: 'Noter les modules et les épreuves',
    description: 'Niveaux des modules, simulation validante et questionnaire de passage.',
    icon: 'lucide:list-checks',
    steps: [
      {
        route: '/formation#trial',
        target: 'trainer-legend',
        title: 'Les niveaux',
        text: [
          'Période d’essai : **Non observé**, **Observé**, **Pratiqué avec aide**, **Pratiqué en autonomie**. Période de formation : **Non observé**, **Pratiqué**, **Validé**.',
          'Un **astérisque** (*) marque un module **obligatoire** pour le passage, même forcé.',
        ],
        missing: NO_FICHE,
      },
      {
        route: '/formation#trial',
        target: 'trainer-module-level',
        title: 'Noter un module',
        text: [
          'Choisissez le niveau dans la liste du module : la barre de son type avance.',
          'Un module qui a un **emoji** l’ajoute aux **compétences** de l’employé au niveau le plus haut, tant qu’il est à cette étape.',
        ],
        missing: `Aucun module à noter ici. ${NO_FICHE}`,
      },
      {
        route: '/formation#trial',
        target: 'trainer-simulation',
        title: 'La simulation validante',
        text: [
          'Notez chaque ligne de **1** (pas réalisée) à **5** (très bien) : le total est ramené sur 20.',
          'Tant qu’une ligne n’est pas notée, la fiche n’a pas de **note de simulation**.',
        ],
        missing: NO_FICHE,
      },
      {
        route: '/formation#trial/questionnaire',
        target: 'trainer-questionnaire',
        title: 'Le questionnaire',
        text: [
          'Pendant la période d’essai, cochez chaque question **bien répondue** : la note est ramenée sur 20. S’il essaie mais qu’il manque des informations, on **coche quand même**.',
          'La **moyenne** de la période d’essai est celle du questionnaire et de la simulation.',
        ],
        missing: NO_FICHE,
      },
      {
        route: '/formation#training',
        target: 'trainer-fiche-tabs',
        title: 'Les archives',
        text: [
          'En période de formation, la fiche garde en **archive**, en lecture seule, la fiche et le questionnaire de la période d’essai.',
        ],
        missing: NO_FICHE,
      },
    ],
  },
  {
    id: 'trainer-passage',
    page: 'trainer',
    title: 'Passer un grade',
    description:
      'Les conditions du passage, le forçage, la fin de formation et leur annulation.',
    icon: 'lucide:graduation-cap',
    steps: [
      {
        route: '/formation#trial',
        target: 'trainer-pass',
        title: 'Le passage',
        text: [
          'En période d’essai, le bouton fait passer au grade « **En formation** » juste au-dessus. En période de formation, **Fin de formation** fait passer au grade juste au-dessus. Une confirmation est demandée.',
          'Il faut les **modules obligatoires** au plus haut, chaque barre à son seuil et la note de l’étape à son seuil. **Survolez le bouton** pour voir ce qui manque. Tout formateur peut alors lancer le passage.',
        ],
        missing: NO_FICHE,
      },
      {
        route: '/formation#trial',
        target: 'trainer-force',
        title: 'Forcer le passage',
        text: [
          '**Forcer** passe outre les **seuils**, mais les **modules obligatoires** restent exigés.',
          'Seuls la **Direction**, le **Responsable** d’un pôle qui donne le droit **Formateur** et les super-admins peuvent forcer.',
        ],
        missing:
          'La case **Forcer** n’apparaît qu’à la **Direction** et au **Responsable** d’un pôle qui donne le droit **Formateur**, quand le passage n’est pas déjà possible.',
      },
      {
        route: '/formation#training',
        target: 'trainer-revert',
        title: 'Annuler un passage',
        text: [
          'En bas de la fiche, **Annuler le passage** rend à l’employé son grade de période d’essai.',
          'Les emojis de ses modules de période d’essai en autonomie **reviennent**, ceux de ses formations **partent**.',
        ],
        missing: 'Aucun employé en période de formation pour le moment.',
      },
      {
        route: '/formation#training',
        target: 'trainer-completed',
        title: 'Formation terminée',
        text: [
          'Les employés qui ont fini leur formation sont rangés ici, avec leur grade et la date. **Annuler la fin de formation** les remet en période de formation.',
        ],
        missing: 'Aucune formation terminée pour le moment.',
      },
    ],
  },
  {
    id: 'trainer-settings',
    page: 'trainer',
    title: 'Régler la formation',
    description:
      'Modules, questions, lignes de simulation, seuils de passage et délai d’alerte.',
    icon: 'lucide:sliders-horizontal',
    steps: [
      {
        route: '/formation#trial',
        title: 'Qui règle la formation',
        text: [
          'Les formateurs remplissent les fiches. Les modules, le questionnaire, les lignes des simulations, les seuils et le délai d’alerte sont **communs à toutes les fiches**.',
          MANAGE_RIGHT,
        ],
      },
      {
        route: '/formation#trial',
        target: 'trainer-module-add',
        title: 'Ajouter un module',
        text: [
          'Le **+** d’un type ajoute un module : son **nom**, un **emoji** facultatif (ajouté aux compétences au niveau le plus haut) et la case **Obligatoire**.',
          'Le **crayon** et la **corbeille** à côté d’un module le modifient ou le suppriment. Le **+** de la **simulation validante** y ajoute une ligne à noter.',
        ],
        missing: `${MANAGE_RIGHT} Il faut aussi une **fiche ouverte**.`,
      },
      {
        route: '/formation#trial/questionnaire',
        target: 'trainer-question-add',
        title: 'Les questions',
        text: [
          'Ajoutez une **question** et sa **réponse attendue** : la réponse s’affiche sous la question pour le formateur.',
        ],
        missing: `${MANAGE_RIGHT} Il faut aussi une **fiche ouverte**.`,
      },
      {
        route: '/formation#trial',
        target: 'trainer-threshold',
        title: 'Les seuils du passage',
        text: [
          '**requis** : le seuil de chaque barre (en %) et de la note (sur 20) pour passer sans forcer, **commun à toutes les fiches**. Un seuil à **0** n’exige rien.',
        ],
        missing: `Aucun seuil n’est fixé. ${MANAGE_RIGHT}`,
      },
      {
        route: '/formation#trial',
        target: 'trainer-warning-days',
        title: 'Le délai d’alerte',
        text: [
          'Avant ce nombre de jours depuis l’arrivée, le statut reste « **Progression normale** ». Ensuite, des basiques pas encore validés passent en **alerte**.',
        ],
        missing: NO_FICHE,
      },
    ],
  },
]
