import type { Tutorial } from './types'

const NO_VICTIM =
  'Aucun blessé pour l’instant : **Ajouter un blessé** crée la première ligne.'

export const CRISIS_TUTORIALS: Tutorial[] = [
  {
    id: 'crisis-team',
    page: 'crisis',
    title: 'Lancer une crise et son équipe',
    description:
      'Le ZIP, le Primo intervenant, les agents en assistance, le lien avec le Dispatch et la Tempête de fin de crise.',
    icon: 'lucide:siren',
    steps: [
      {
        route: '/crise',
        target: 'crisis-summary',
        title: 'La crise en cours',
        text: [
          'Le nombre de **blessés**, de **blessés graves**, d’**arrivés** à l’hôpital et de **soignés**, et l’heure de la première ligne saisie.',
          'Tout le monde peut remplir la **page Crise**, et chacun la voit en direct. Un compte **spectateur** la consulte seulement, ou modifie les blessés s’il a la permission « **Prendre en charge les blessés** ».',
        ],
      },
      {
        route: '/crise',
        target: 'crisis-zip',
        title: 'Le ZIP',
        text: [
          'Le **ZIP** de la crise est celui de son intervention « **Primo** » sur le **Dispatch** : il se modifie d’un côté ou de l’autre.',
        ],
      },
      {
        route: '/crise',
        target: 'crisis-primo',
        title: 'Le Primo intervenant',
        text: [
          'Choisissez le **premier intervenant** sur place. Il est aussitôt affecté à l’intervention « **Primo** » du **Dispatch**, créée au besoin avec le **ZIP** de la crise et le premier statut coché « **Primo Inter** ».',
        ],
      },
      {
        route: '/crise',
        target: 'crisis-helpers',
        title: 'Les agents en assistance',
        text: [
          '**+ Ajouter un agent** ajoute un employé à l’équipe, la **croix** l’en retire.',
          'L’équipe suit aussi l’intervention « **Primo** » du **Dispatch** : qui la rejoint entre dans l’équipe, qui la quitte en sort, et si c’était le **Primo**, le suivant prend sa place.',
        ],
      },
      {
        route: '/dispatch',
        target: 'dispatch-interventions',
        title: 'Depuis le Dispatch',
        text: [
          'Une intervention passée à un statut « **Primo Inter** » devient celle de la crise, si la crise n’en a pas encore.',
          'Les statuts « **Primo Inter** » se cochent dans **Administration › Statuts d’inter**.',
        ],
      },
      {
        route: '/crise',
        target: 'crisis-storm',
        title: 'Clôturer la crise',
        text: [
          'La **Tempête**, après confirmation, vide la liste des blessés, l’équipe et le **ZIP**, libère les lits occupés par la crise et supprime l’intervention « **Primo** » du **Dispatch** (une carte fixe comme la **Centrale** est seulement vidée).',
          'Le **Primo** repasse à l’**Hôpital** sur le **Dispatch**. Les agents de l’intervention supprimée repassent **Hors service BCES**.',
        ],
      },
    ],
  },
  {
    id: 'crisis-victims',
    page: 'crisis',
    title: 'Suivre les blessés',
    description:
      'Ajouter un blessé, le décrire, l’installer dans un lit et suivre son arrivée et ses soins.',
    icon: 'lucide:user-plus',
    steps: [
      {
        route: '/crise',
        target: 'crisis-add-victim',
        title: 'Ajouter un blessé',
        text: [
          'Ajoute une **ligne vide** au tableau, prête à saisir son nom. Chaque case **s’enregistre dès qu’on la quitte**.',
        ],
      },
      {
        route: '/crise',
        target: 'crisis-victim',
        title: 'Une ligne, un blessé',
        text: [
          'Renseignez son **nom et prénom** (vide : **Inconnu**), son **appartenance**, s’il est dans le **coma**, **grave** ou **inconscient**, l’**analyse des blessures** et les **médecins**.',
          'Les blessés sont regroupés par **appartenance**. La ligne mise en évidence est celle du blessé arrivé **depuis le plus longtemps** sans **médecin soignant** : à prendre en charge **en premier**.',
        ],
        missing: NO_VICTIM,
      },
      {
        route: '/crise',
        target: 'crisis-victim-arrived',
        title: 'Arrivé à l’hôpital',
        text: [
          'Cochez **Arrivé** quand le blessé arrive : l’**heure** s’enregistre, et si le **médecin qui rapatrie** est vide, c’est vous.',
        ],
        missing: NO_VICTIM,
      },
      {
        route: '/crise',
        target: 'crisis-victim-bed',
        title: 'L’installer dans un lit',
        text: [
          'La colonne **Chambre** propose les **lits libres** de l’onglet **Chambres** de l’**Hôpital**. Le blessé y est installé, avec la raison « **En attente d’opération** ».',
        ],
        missing: NO_VICTIM,
      },
      {
        route: '/crise',
        target: 'crisis-victim-cared',
        title: 'Soigné',
        text: [
          'Cochez **Soigné** une fois les soins finis : si le **médecin soignant** est vide, c’est vous, et le blessé **quitte son lit**, qui redevient libre.',
        ],
        missing: NO_VICTIM,
      },
      {
        route: '/crise',
        target: 'crisis-victim-channel',
        title: 'Ajouté au canal',
        text: [
          'La case **Canal** n’est disponible que lorsque le patient est **soigné**. La cocher **grise la ligne**.',
          'Décocher **Soigné** décoche également **Canal**.',
        ],
        missing: NO_VICTIM,
      },
      {
        route: '/crise',
        target: 'crisis-victim-delete',
        title: 'Retirer un blessé',
        text: [
          'La **corbeille** retire le blessé de la liste, après confirmation, et **libère son lit** s’il en avait un.',
        ],
        missing: NO_VICTIM,
      },
    ],
  },
]
