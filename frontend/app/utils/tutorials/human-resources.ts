import type { Tutorial } from './types'

const NO_EMPLOYEE =
  'Aucun employé n’est affiché : ajoutez-en un, ou cochez « **Afficher les inactifs** ».'
const HR_RIGHT_NEEDED =
  'Ce bouton n’apparaît qu’avec le droit « **Ressources humaines** » : il vient d’une formation de **Pôles & Spé** qui le donne, ou d’un grade de la **Direction**.'

export const HUMAN_RESOURCES_TUTORIALS: Tutorial[] = [
  {
    id: 'human-resources-overview',
    page: 'human-resources',
    title: 'Lire l’effectif',
    description:
      'Les chiffres de l’effectif, la répartition par grade et la fiche de chaque employé.',
    icon: 'lucide:users-round',
    steps: [
      {
        route: '/ressources-humaines',
        target: 'hr-stats',
        title: 'L’effectif en chiffres',
        text: [
          'Le **total** des employés, leur répartition par sexe et leur **âge moyen**.',
          'L’**âge moyen** n’est calculé que sur les employés dont la **date de naissance** est renseignée.',
          'La page est réservée au droit « **Ressources humaines** » : il vient d’une formation de **Pôles & Spé** qui le donne, ou d’un grade de la **Direction**.',
        ],
      },
      {
        route: '/ressources-humaines',
        target: 'hr-grades',
        title: 'La répartition par grade',
        text: [
          'La **barre** montre la part de chaque grade dans l’effectif, dans sa couleur. Les grades se créent et se colorent dans **Direction › Grades**.',
        ],
      },
      {
        route: '/ressources-humaines',
        target: 'hr-search',
        title: 'Retrouver un employé',
        text: [
          'La **recherche** porte sur le nom, le téléphone, l’e-mail, le compte lié, le grade et les compétences.',
        ],
      },
      {
        route: '/ressources-humaines',
        target: 'hr-inactive',
        title: 'Les employés inactifs',
        text: [
          'Un employé désactivé **disparaît** de la liste et du **Dispatch**. Cochez **Afficher les inactifs** pour le retrouver.',
        ],
      },
      {
        route: '/ressources-humaines',
        target: 'hr-employee',
        title: 'La fiche d’un employé',
        text: [
          'Téléphone, e-mail, grade, date d’arrivée et ancienneté, sexe, âge, diplôme, licences bateau et hélicoptère, et le **compte** lié.',
          'L’e-mail est **flouté** : **survolez-le** pour le lire, **cliquez dessus** pour le copier.',
        ],
        missing: NO_EMPLOYEE,
      },
    ],
  },
  {
    id: 'human-resources-add-employee',
    page: 'human-resources',
    title: 'Ajouter un employé',
    description:
      'Créer la fiche d’un employé : quoi renseigner, et d’où viennent son grade et ses compétences.',
    icon: 'lucide:user-round-plus',
    steps: [
      {
        route: '/ressources-humaines',
        target: 'hr-employees',
        title: 'Une fiche, une tuile',
        text: [
          'Chaque employé actif a sa **tuile** dans le **Dispatch**.',
          'Un employé peut être ajouté **avant d’avoir un compte** : le compte se lie plus tard.',
        ],
      },
      {
        route: '/ressources-humaines',
        target: 'hr-add',
        title: 'Ajouter un employé',
        text: [
          'Le bouton **Ajouter un employé** ouvre la fiche à remplir. Seul le **prénom** est obligatoire.',
          'Ajouter, modifier, désactiver et supprimer demandent le droit « **Ressources humaines** » (formation de **Pôles & Spé** qui le donne, ou grade de la **Direction**).',
        ],
        missing: HR_RIGHT_NEEDED,
      },
      {
        route: '/ressources-humaines',
        title: 'Ce qu’on renseigne',
        text: [
          '**Informations personnelles** : nom, téléphone, e-mail, sexe, date de naissance.',
          '**Qualifications** : diplôme, licence bateau, licence hélicoptère, chacune avec sa date d’obtention.',
          '**Ancienneté et affectation** : date d’arrivée et grade.',
        ],
      },
      {
        route: '/direction#grades',
        target: 'direction-grade',
        requires: 'direction',
        title: 'Les grades',
        text: [
          'La liste des grades proposés vient de **Direction › Grades**. Le grade donne la **couleur** de la tuile et ses **permissions** dans le **Dispatch**.',
        ],
        missing:
          'Aucun grade n’est configuré : ajoutez-en un avec « **Ajouter un grade** ».',
      },
      {
        route: '/ressources-humaines',
        target: 'hr-employee',
        title: 'Les compétences',
        text: [
          'Les compétences (les **emojis** de la tuile) ne se saisissent pas ici : elles viennent des pôles, spécialités et formations validés dans **Pôles & Spé**, et des **modules** de la **page Formation** pour un employé en formation.',
        ],
        missing: NO_EMPLOYEE,
      },
    ],
  },
  {
    id: 'human-resources-link-account',
    page: 'human-resources',
    title: 'Lier un compte à une tuile',
    description:
      'Relier le compte d’une personne inscrite à sa fiche d’employé, et ce que cela lui donne.',
    icon: 'lucide:link',
    steps: [
      {
        route: '/ressources-humaines',
        title: 'D’abord, un compte validé',
        text: [
          'La personne se connecte avec Discord et renseigne son **prénom** et son **nom** : son compte part **en attente**.',
          'Il doit être validé dans **Administration › Inscriptions** avant de pouvoir être lié.',
        ],
      },
      {
        route: '/administration#registrations',
        target: 'admin-registration',
        requires: 'administration',
        title: 'Valider l’inscription',
        text: ['Vous avez accès à l’**Administration** : **Valider** active le compte.'],
        missing: 'Aucune demande d’inscription en attente pour le moment.',
      },
      {
        route: '/ressources-humaines',
        target: 'hr-employee-edit',
        title: 'Modifier la fiche',
        text: [
          'Le **crayon** ouvre la fiche de l’employé. Le champ **Compte associé** n’existe qu’en modification, pas à l’ajout.',
          'Il propose les **comptes actifs**. Un compte ne peut être lié qu’à **un seul employé**.',
        ],
        missing:
          'Le **crayon** n’apparaît qu’avec le droit « **Ressources humaines** » (formation de **Pôles & Spé** qui le donne, ou grade de la **Direction**), et s’il y a au moins un employé.',
      },
      {
        route: '/ressources-humaines',
        target: 'hr-employee-account',
        title: 'Ce que le lien donne',
        text: [
          'La fiche affiche **Compte : …**. Le compte reçoit alors les droits des **formations** de sa tuile, et ceux de la **Direction** si son grade en fait partie.',
          'La personne peut aussi personnaliser sa tuile dans le **menu du compte**, **Ma tuile** (surnom, emojis, photo, description).',
        ],
        missing: NO_EMPLOYEE,
      },
      {
        route: '/ressources-humaines',
        target: 'hr-employee-edit',
        title: 'Changer un surnom ou retirer une photo',
        text: [
          'Dans la fiche d’un employé, la partie **Personnalisation de la tuile** permet de changer son surnom et ses emojis, et de retirer sa photo ou sa description.',
          'Elle est réservée à la **Direction** et aux super-admins, pas à tout le droit « **Ressources humaines** ».',
        ],
        missing:
          'Le **crayon** n’apparaît qu’avec le droit « **Ressources humaines** », et s’il y a au moins un employé.',
      },
    ],
  },
  {
    id: 'human-resources-deactivate',
    page: 'human-resources',
    title: 'Désactiver ou supprimer un employé',
    description:
      'Retirer un employé du Dispatch sans perdre sa fiche, ou la supprimer pour de bon.',
    icon: 'lucide:user-round-x',
    steps: [
      {
        route: '/ressources-humaines',
        target: 'hr-employee-toggle',
        title: 'Désactiver',
        text: [
          'Ce bouton désactive l’employé : sa fiche est **gardée**, mais sa tuile quitte le **Dispatch**.',
          'Retirez-le d’abord des **postes** et des **radios** du **Dispatch**, sinon la désactivation est **refusée**.',
        ],
        missing: HR_RIGHT_NEEDED,
      },
      {
        route: '/ressources-humaines',
        target: 'hr-inactive',
        title: 'Réactiver',
        text: [
          'Cochez **Afficher les inactifs** pour retrouver l’employé, puis le **même bouton** le réactive.',
          'La réactivation est refusée si son compte lié est encore **en attente** de validation.',
        ],
      },
      {
        route: '/ressources-humaines',
        target: 'hr-employee-delete',
        title: 'Supprimer',
        text: [
          'La **corbeille** supprime la fiche **définitivement**, après confirmation.',
          'Elle n’apparaît que pour un employé **sans compte lié**, et l’employé doit avoir quitté les **postes** et les **radios** du **Dispatch**.',
        ],
        missing:
          'La **corbeille** n’apparaît qu’avec le droit « **Ressources humaines** », et seulement sur un employé **sans compte lié**.',
      },
    ],
  },
]
