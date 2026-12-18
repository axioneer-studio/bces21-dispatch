import type { Tutorial } from './types'

const NO_GRADE =
  'Aucun grade n’est configuré : ajoutez-en un avec « **Ajouter un grade** ».'
const NO_RADIO =
  'Aucune radio n’est enregistrée : ajoutez-en une avec son **numéro de série**.'

export const DIRECTION_TUTORIALS: Tutorial[] = [
  {
    id: 'direction-grades',
    page: 'direction',
    title: 'Créer et régler un grade',
    description:
      'Le niveau, la couleur, les cases d’un grade et ses permissions dans le Dispatch.',
    icon: 'lucide:shield',
    steps: [
      {
        route: '/direction#grades',
        target: 'direction-tabs',
        title: 'La page Direction',
        text: [
          '**Grades**, **radios**, **fréquences** et, pour la **Direction** et les super-admins, les **super-admins**.',
          'On y accède avec la page **Direction** cochée dans un rôle (**Administration › Rôles**), ou avec les droits **super-admin**. Tout ce qui s’y trouve est alors permis, sauf l’onglet **Super-admins**.',
        ],
      },
      {
        route: '/direction#grades',
        target: 'direction-grade',
        title: 'Un grade',
        text: [
          'Son **niveau** (1 est le plus haut, la liste les range dans cet ordre), sa **couleur**, celle des tuiles de ses employés, et le nombre d’employés qui l’ont.',
          'Les badges disent s’il fait partie de la **Direction**, s’il est **En formation** ou en **Période d’essai**.',
        ],
        missing: NO_GRADE,
      },
      {
        route: '/direction#grades',
        target: 'direction-add-grade',
        title: 'Ajouter un grade',
        text: [
          'Le bouton ouvre la fenêtre du grade : un **nom** (unique), un **niveau** (nombre entier, au moins 1) et une **couleur**.',
        ],
      },
      {
        route: '/direction#grades',
        title: 'Les cases du grade',
        text: [
          '**Fait partie de la Direction** : ses employés sont **super-admins** par leur grade, peuvent recevoir une radio **Direction** et ont le droit « **Ressources humaines** ».',
          '**Déclencher le texte Google Sheets** : le texte automatique ne s’écrit que si **tous les grades** présents dans le **Dispatch** ont cette case.',
          '**En formation** ou **Période d’essai** (l’un ou l’autre) : place ses employés à l’étape de formation complémentaire ou initiale de la **page Formation**.',
        ],
      },
      {
        route: '/direction#grades',
        target: 'direction-grade-permissions',
        title: 'Ce que le grade peut gérer',
        text: [
          'Les actions réservées que le grade débloque, rangées par page. **Dispatch** : **gérer les interventions** (ZIP et statut compris), **déplacer les tuiles**, **affecter les radios**, le **statut de l’hôpital**, les **fréquences radio**, la **prise de note centrale** et les **tuiles temporaires**. **Agenda** : **gérer les événements**.',
          'Sans le droit, la zone reste visible mais en **lecture seule** : par exemple, sans « **Déplacer les tuiles** », les tuiles **ne se glissent plus**.',
          'Dans la fiche du grade, chaque droit est une **carte** : cliquez dessus pour l’activer ou le retirer.',
        ],
        missing: NO_GRADE,
      },
      {
        route: '/direction#grades',
        target: 'direction-grade-actions',
        title: 'Modifier ou supprimer',
        text: [
          '**Modifier** rouvre la fenêtre du grade. **Supprimer** est refusé tant que des employés ont ce grade : changez-le d’abord sur leur fiche.',
        ],
        missing: NO_GRADE,
      },
      {
        route: '/ressources-humaines',
        target: 'hr-employee-edit',
        requires: 'human-resources',
        title: 'Donner le grade à un employé',
        text: [
          'Le grade d’un employé se choisit dans sa fiche, page **Ressources humaines**, champ **Grade**.',
        ],
        missing: 'Aucun employé n’est affiché pour le moment.',
      },
    ],
  },
  {
    id: 'direction-radios',
    page: 'direction',
    title: 'Le parc de radios',
    description:
      'Enregistrer les radios du service, corriger un numéro de série et lire leur état.',
    icon: 'lucide:radio',
    steps: [
      {
        route: '/direction#radios',
        target: 'direction-radio-create',
        title: 'Ajouter une radio',
        text: [
          'Saisissez son **numéro de série** (16 caractères au plus), puis **Ajouter la radio**. Deux radios ne peuvent pas avoir le même numéro.',
        ],
      },
      {
        route: '/direction#radios',
        target: 'direction-radio',
        title: 'Une radio',
        text: [
          'Le numéro complet n’est visible qu’ici : le **Dispatch** n’en montre que les **deux premiers caractères**.',
          'Pour le corriger, modifiez-le **dans la ligne** : il s’enregistre avec **Entrée** ou en cliquant ailleurs, **Échap** annule.',
        ],
        missing: NO_RADIO,
      },
      {
        route: '/direction#radios',
        target: 'direction-radio-status',
        title: 'Porteur et état',
        text: [
          'Le **porteur** et l’**état** (**ON**, **OFF** ou **Indisponible**) se lisent ici mais se gèrent dans le **Dispatch**, par les grades qui ont « **Modifier les radios et leurs affectations** ».',
          'Une radio portée par un membre de la **Direction** est marquée **Direction**.',
        ],
        missing: NO_RADIO,
      },
      {
        route: '/direction#radios',
        target: 'direction-radio-delete',
        title: 'Supprimer une radio',
        text: ['La **corbeille** retire la radio du parc, après confirmation.'],
        missing: NO_RADIO,
      },
    ],
  },
  {
    id: 'direction-frequencies',
    page: 'direction',
    title: 'Les fréquences radio',
    description: 'Fixer la plage de la fréquence BCES et de la fréquence commune.',
    icon: 'lucide:audio-lines',
    steps: [
      {
        route: '/direction#frequencies',
        target: 'direction-frequency',
        title: 'Les bornes d’une fréquence',
        text: [
          'Chaque fréquence (**Radio BCES** et **Radio Commune**, partagée avec les autres services) a une **borne basse** et une **borne haute**, en chiffres.',
          'Les deux bornes sont obligatoires et la basse ne doit pas dépasser la haute.',
        ],
        missing: 'Aucune fréquence n’est configurée.',
      },
      {
        route: '/direction#frequencies',
        target: 'direction-frequency',
        title: 'Enregistrer',
        text: [
          'Il n’y a pas de bouton : la plage s’enregistre **quand vous quittez la ligne** (ou avec **Entrée**).',
        ],
        missing: 'Aucune fréquence n’est configurée.',
      },
      {
        route: '/direction#frequencies',
        title: 'Dans le Dispatch',
        text: [
          'Un **double-clic** sur une fréquence du **Dispatch** permet de la saisir ou d’en **tirer une au hasard** dans cette plage.',
          'Il faut un grade qui a « **Modifier l’état et les fréquences du service** ».',
        ],
      },
    ],
  },
  {
    id: 'direction-super-admins',
    page: 'direction',
    title: 'Les super-admins',
    description:
      'Donner ou retirer le statut super-admin à un compte, et ce qu’il permet.',
    icon: 'lucide:shield-check',
    steps: [
      {
        route: '/direction#super-admins',
        target: 'direction-tab-super-admins',
        title: 'L’onglet Super-admins',
        text: [
          'Un super-admin a **tous les droits**, sur toutes les pages.',
          'Cet onglet n’apparaît qu’à la **Direction** (grade « **Fait partie de la Direction** ») et aux super-admins.',
        ],
        missing:
          'Cet onglet n’apparaît qu’à la **Direction** (grade « **Fait partie de la Direction** ») et aux super-admins.',
      },
      {
        route: '/direction#super-admins',
        target: 'direction-account',
        title: 'Les comptes',
        text: [
          'Chaque compte validé, avec sa tuile et son grade. **Direction** : super-admin par son grade. **Dev** et **Staff 21** : super-admins automatiques, réglés dans la configuration du serveur.',
        ],
        missing:
          'La liste n’apparaît qu’à la **Direction** et aux super-admins, quand il y a des comptes validés.',
      },
      {
        route: '/direction#super-admins',
        target: 'direction-account-toggle',
        title: 'Donner ou retirer le statut',
        text: [
          'Cochez **Super-admin** : c’est **enregistré aussitôt**. Le compte garde ce statut quel que soit son grade, même s’il quitte la **Direction**.',
          'Votre propre statut ne se change pas ici.',
        ],
        missing:
          'La case n’apparaît qu’à la **Direction** et aux super-admins, sur un autre compte que le vôtre.',
      },
      {
        route: '/direction#super-admins',
        title: 'Couper ses propres droits',
        text: [
          'Un super-admin (ou un membre de la **Direction**) peut couper ses droits avec le bouton **Superadmin** de la **barre latérale** : il n’a plus que les accès de ses **rôles**, jusqu’à ce qu’il le rallume.',
        ],
      },
    ],
  },
]
