import type { Tutorial } from './types'

/** Qui gère l'équipe d'une formation, rappelé quand l'élément manque. */
const ROSTER_RIGHT =
  'L’équipe d’une formation se gère par la **Direction**, un rôle « **Gérer l’hôpital** » (**Administration › Rôles**), et le **Responsable** ou un **Second** de la formation.'

/** Créer, modifier et supprimer une formation. */
const MANAGE_RIGHT =
  'Réservé à la **Direction** (grade de la **Direction**), aux rôles « **Gérer l’hôpital** » (**Administration › Rôles**) et aux super-admins.'

export const TRAINING_TUTORIALS: Tutorial[] = [
  {
    id: 'training-overview',
    page: 'training',
    title: 'Lire les pôles et spécialités',
    description:
      'Ce qu’est une formation, son équipe, son emoji et les droits qu’elle donne.',
    icon: 'lucide:badge-check',
    steps: [
      {
        route: '/poles-specialites',
        target: 'training-section',
        title: 'Spécialités et pôles',
        text: [
          'Les formations du service sont rangées en **spécialités** (ex. **Médecin légiste**) et en **pôles** (ex. **Pilote Medicopter**, **Stock**, **Formateur**).',
          'Le titre d’une section la replie ou la déplie, et votre navigateur s’en souvient.',
        ],
      },
      {
        route: '/poles-specialites',
        target: 'training-card',
        title: 'Une carte, une formation',
        text: [
          'Son **emoji**, son nom et le nombre d’employés qui l’ont validée.',
          'Valider une formation ajoute son emoji aux **compétences** de l’employé : on le retrouve sur sa tuile du **Dispatch** et dans les **Ressources humaines**. Sans emoji, la validation ne se voit que dans l’**équipe**.',
        ],
        missing: 'Aucune formation pour le moment.',
      },
      {
        route: '/poles-specialites',
        target: 'training-right',
        title: 'Les droits donnés',
        text: [
          'Une formation peut donner des droits au compte lié à la tuile de ceux qui l’ont validée : **Formateur** (**page Formation**), **Médecin légiste** (**morgue**), **Ressources humaines** et **Stock**.',
          'Les droits restent tant que la validation reste.',
        ],
        missing: 'Aucune formation ne donne de droit pour le moment.',
      },
      {
        route: '/poles-specialites',
        target: 'training-roster',
        title: 'L’équipe',
        text: [
          'Chacun y a un rôle : **Responsable**, **Second**, **Validé** ou **En cours**.',
          'Les trois premiers ont l’**emoji** de la formation. **En cours** n’a pas encore l’emoji, mais a **déjà les droits** de la formation.',
        ],
        missing: 'Personne n’a encore rejoint de formation.',
      },
    ],
  },
  {
    id: 'training-team',
    page: 'training',
    title: 'Gérer l’équipe d’une formation',
    description:
      'Ajouter un employé, changer son rôle ou le retirer, et qui peut le faire.',
    icon: 'lucide:users-round',
    steps: [
      {
        route: '/poles-specialites',
        title: 'Qui gère l’équipe',
        text: [
          'La **Direction** et les rôles « **Gérer l’hôpital** » gèrent toute l’équipe : eux seuls nomment ou retirent le **Responsable**.',
          'Le **Responsable** donne ou retire les rôles **Second**, **Validé** et **En cours**. Un **Second** donne ou retire seulement **Validé** et **En cours**.',
        ],
      },
      {
        route: '/poles-specialites',
        target: 'training-add-member',
        title: 'Ajouter un employé',
        text: [
          'Choisissez d’abord le **rôle** à donner, puis l’**employé** dans la liste : il rejoint aussitôt l’équipe.',
          'Un employé en période d’essai ou en formation ne rejoint ni pôle ni spécialité : il est suivi dans la **page Formation**.',
        ],
        missing: ROSTER_RIGHT,
      },
      {
        route: '/poles-specialites',
        target: 'training-member-status',
        title: 'Changer un rôle',
        text: [
          'La liste devant le nom change son rôle. Passer en **En cours** retire l’emoji de ses compétences, sans lui ôter les droits.',
        ],
        missing: `Aucun membre dont vous pouvez changer le rôle. ${ROSTER_RIGHT}`,
      },
      {
        route: '/poles-specialites',
        target: 'training-member-remove',
        title: 'Retirer de la formation',
        text: [
          'La **croix** retire l’employé de la formation : l’**emoji** quitte ses **compétences** et il perd son rôle et les droits de la formation.',
        ],
        missing: `Aucun membre que vous pouvez retirer. ${ROSTER_RIGHT}`,
      },
    ],
  },
  {
    id: 'training-manage',
    page: 'training',
    title: 'Créer une formation',
    description:
      'Ajouter un pôle ou une spécialité, choisir son emoji et ses droits (Direction et « Gérer l’hôpital »).',
    icon: 'lucide:circle-plus',
    steps: [
      {
        route: '/poles-specialites',
        target: 'training-add-training',
        title: 'Ajouter',
        text: [
          '**Ajouter** crée une formation dans la section où se trouve le bouton : spécialité ou pôle.',
        ],
        missing: MANAGE_RIGHT,
      },
      {
        route: '/poles-specialites',
        title: 'Quoi renseigner',
        text: [
          'Un **nom**, un **emoji** facultatif (deux formations n’ont jamais le même) et les **droits** donnés à ceux qui l’ont validée : **Formateur**, **Médecin légiste**, **Ressources humaines**, **Stock**.',
          'Le droit **Formateur** ouvre la **page Formation**, le droit **Stock** la gestion du **Stock**.',
        ],
      },
      {
        route: '/poles-specialites',
        target: 'training-card-actions',
        title: 'Modifier ou supprimer',
        text: [
          'Le **crayon** rouvre la formation : un **nouvel emoji** remplace l’ancien chez tous ceux qui l’ont validée.',
          'La **corbeille** supprime la formation : son **emoji** quitte les **compétences** de ceux qui l’avaient, et ils perdent ses droits.',
        ],
        missing: MANAGE_RIGHT,
      },
    ],
  },
]
