import type { Tutorial } from './types'

/** Ouvre en lecture le détail de la première tuile d'employé du Dispatch. */
function openFirstTileDetail() {
  const tile = document.querySelector<HTMLElement>('[data-tour="agent-tile"]')
  tile?.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }))
}

function closeTileDetail() {
  useTileDetail().close()
}

export const DISPATCH_TUTORIALS: Tutorial[] = [
  {
    id: 'dispatch-interventions',
    page: 'dispatch',
    title: 'Créer et suivre une intervention',
    description:
      'Créer une intervention, quoi y renseigner, qui la prend, et les informations propres à la Centrale.',
    icon: 'lucide:siren',
    steps: [
      {
        route: '/dispatch',
        target: 'dispatch-interventions',
        title: 'La colonne Intervention',
        text: [
          'Chaque carte est une intervention en cours, visible en direct par tout le service.',
          'Une carte sans personne dessus affiche **À PRENDRE** : quelqu’un doit s’en charger.',
        ],
      },
      {
        route: '/dispatch',
        target: 'dispatch-create-intervention',
        title: 'Créer une intervention',
        text: [
          'Le bouton **+** (ou « **Créer** » au bout de la liste) ajoute une carte vide, aussitôt visible de tous.',
          'Seuls les grades qui ont le droit « **Créer, modifier et supprimer les postes Dispatch** » peuvent créer une intervention.',
        ],
      },
      {
        route: '/dispatch',
        target: 'intervention-status',
        title: 'Le statut',
        text: [
          'Choisissez ce qu’est l’intervention : un **statut** (**Patrouille**, **Inter**…), un **rendez-vous**, une **formation**, une **consultation** ou un **lieu**.',
          'Le statut colore la carte et change son titre (**Inter.**, **RDV.**, **Forma.**, **Consult.**). Un statut « **Primo Inter** » relie l’intervention à la **page Crise**.',
        ],
        missing:
          'Aucune intervention en cours : créez-en une avec **+** pour voir sa carte.',
      },
      {
        route: '/dispatch',
        target: 'intervention-place',
        title: 'Où se passe l’intervention',
        text: [
          'Renseignez le **ZIP** de l’intervention.',
          'Pour une **consultation**, le **ZIP** laisse la place à la **salle** de **consultation** de l’hôpital.',
        ],
        missing:
          'Aucune intervention en cours : créez-en une avec **+** pour voir sa carte.',
      },
      {
        route: '/dispatch',
        target: 'intervention-drop',
        title: 'Qui est dessus',
        text: [
          '**Glissez votre tuile** sur la carte pour prendre l’intervention : elle quitte alors sa colonne (**Hôpital**, **Hors service**…).',
          'Pour en sortir, **glissez la tuile ailleurs**. Une carte peut accueillir plusieurs tuiles.',
        ],
        missing:
          'Aucune intervention en cours : créez-en une avec **+** pour voir sa carte.',
      },
      {
        route: '/dispatch',
        target: 'intervention-delete',
        title: 'Clôturer',
        text: [
          'Une fois l’intervention terminée, la croix **×** supprime la carte pour tout le monde.',
        ],
        missing:
          'Aucune intervention en cours : créez-en une avec **+** pour voir sa carte.',
      },
      {
        route: '/dispatch',
        target: 'dispatch-centrale',
        title: 'La Centrale a ses propres informations',
        text: [
          'La **Centrale** est une carte à part, toujours présente : elle a **son propre statut** et **son propre ZIP** (ou sa **salle**), par exemple quand l’opérateur part lui-même sur une intervention.',
          'Son **statut** et son **ZIP** (ou la **salle de consultation**) s’affichent aussi sur la page **En service** du téléphone.',
          'La **gomme** vide ces informations, pour les grades qui gèrent les postes du **Dispatch**.',
        ],
      },
    ],
  },
  {
    id: 'dispatch-tiles',
    page: 'dispatch',
    title: 'Les tuiles des employés',
    description:
      'Lire une tuile, prendre son service par l’astreinte, déplacer sa tuile et ouvrir son détail.',
    icon: 'lucide:id-card',
    steps: [
      {
        route: '/dispatch',
        target: 'agent-tile',
        title: 'Une tuile, un employé',
        text: [
          'La couleur est celle de son **grade**. La tuile montre son **nom**, son **téléphone** et les emojis de ses **compétences** (formations validées).',
        ],
        missing: 'Aucune tuile d’employé n’est affichée pour le moment.',
      },
      {
        route: '/dispatch',
        target: 'dispatch-pool',
        title: 'Où se trouve la tuile',
        text: [
          'La colonne dit ce que fait l’employé. **Hors service BCES** : il n’est pas en service.',
          'Une fois en service, **glissez votre tuile** sur une intervention quand vous la prenez, ou vers **Hôpital**, **Congés**, **IPT**, **Pause**…',
          'Le nombre en haut de la colonne compte les employés hors service, sans les tuiles temporaires (**LSES**).',
        ],
      },
      {
        route: '/dispatch',
        target: 'dispatch-temporary-add',
        title: 'Ajouter un renfort (LSES)',
        text: [
          'Le **+** de **Hors service BCES** crée une **tuile temporaire** pour un renfort extérieur : un nom, un téléphone et des emojis, sans fiche RH ni formation.',
          'Elle n’existe que sur le **Dispatch** (et la page **En service** du téléphone) : elle se glisse sur une intervention, à l’hôpital ou sur une radio comme les autres tuiles.',
        ],
        missing:
          'Le **+** n’apparaît qu’aux grades qui ont le droit « **Affecter et retirer des employés des postes** ».',
      },
      {
        route: '/dispatch',
        target: 'agent-tile-temporary',
        title: 'Une tuile temporaire',
        text: [
          'Elle est **bleue** avec le badge **LSES** en pointillés, pour la distinguer des employés du service.',
          'Un **double-clic** rouvre son formulaire pour changer son nom, son téléphone ou ses emojis, ou la **supprimer** quand le renfort repart.',
        ],
        missing:
          'Aucune tuile temporaire pour le moment : créez-en une avec le **+** de **Hors service BCES** pour la voir ici.',
      },
      {
        route: '/dispatch',
        target: 'dispatch-astreinte',
        title: 'Prendre son service : l’astreinte',
        text: [
          'Pour prendre votre service, glissez d’abord votre tuile de **Hors service BCES** vers **Astreinte**, le temps de vous rendre à l’hôpital.',
          'Votre tuile porte alors une **pastille jaune**. Passé le délai d’alerte (15 minutes par défaut), elle devient **rouge** et **clignote** : vous n’êtes toujours pas arrivé.',
        ],
      },
      {
        route: '/dispatch',
        target: 'dispatch-centrale',
        title: 'La Centrale valide l’astreinte',
        text: [
          'À votre arrivée, la personne en **Centrale** double-clique sur votre tuile et clique sur le bouclier **Valider l’astreinte** dans son détail : la pastille disparaît et vous restez en **Astreinte**.',
          'Seul un employé placé sur la carte **Centrale** peut valider une astreinte.',
        ],
      },
      {
        route: '/dispatch',
        target: 'dispatch-lower',
        title: 'Les autres colonnes',
        text: [
          '**Congés**, **IPT**, **Astreinte fin de service** et **Pause** rangent les employés qui ne sont ni sur une intervention ni à l’hôpital.',
          'En **Astreinte fin de service**, la tuile porte une **pastille lune**, qui passe au **rouge** après son propre délai (45 minutes par défaut, 15 si l’employé venait de l’**Astreinte**).',
        ],
      },
      {
        route: '/dispatch',
        target: 'tile-detail',
        title: 'Le détail d’une tuile',
        text: [
          'Un **double-clic** sur une tuile ouvre son détail : **grade**, **compétences**, **téléphone**, **date de naissance**, **description** et **formations**.',
        ],
        missing: 'Aucune tuile d’employé n’est affichée pour le moment.',
        enter: openFirstTileDetail,
        leave: closeTileDetail,
      },
      {
        route: '/dispatch',
        target: 'tile-detail-trainings',
        title: 'Ses formations',
        text: [
          'Ses pôles et spécialités, avec son rôle dans chacun : **Responsable**, **Second**, **Validé** ou **En cours**. Ils se gèrent dans **Pôles & Spé**.',
        ],
        missing: 'Aucune tuile d’employé n’est affichée pour le moment.',
        enter: openFirstTileDetail,
        leave: closeTileDetail,
      },
      {
        route: '/dispatch',
        target: 'account-menu',
        title: 'Votre propre tuile',
        text: [
          'Votre **photo**, votre **surnom**, vos **emojis** et votre **description** se changent dans le menu du compte, **Ma tuile** (si une tuile est liée à votre compte).',
        ],
      },
      {
        route: '/dispatch',
        title: 'Sur téléphone : la page En service',
        text: [
          'Sur un petit écran, le **Dispatch** laisse la place à la page **En service** : qui est en service et où, avec le **statut** et le **ZIP** (ou la **salle**) de la **Centrale** et des interventions, à jour en direct. Les renforts y portent le badge **LSES**. L’**Agenda** s’ouvre avec les onglets du bas.',
          'Ajoutez-la à l’écran d’accueil pour l’ouvrir comme une application : **iPhone (Safari)**, bouton **Partager** puis « **Sur l’écran d’accueil** » ; **Android (Chrome)**, menu **⋮** puis « **Ajouter à l’écran d’accueil** ».',
        ],
      },
      {
        route: '/administration#settings',
        target: 'admin-astreinte',
        requires: 'administration',
        title: 'Régler les délais d’alerte',
        text: [
          'Vous avez accès à ce réglage : le délai avant que la pastille passe au **rouge**, pour l’**Astreinte** et pour l’**Astreinte fin de service**. Chaque alerte peut aussi être **désactivée**.',
        ],
      },
    ],
  },
  {
    id: 'dispatch-storm',
    page: 'dispatch',
    title: 'La Tempête',
    description: 'Remettre le Dispatch à zéro, à la main ou automatiquement chaque jour.',
    icon: 'lucide:tornado',
    steps: [
      {
        route: '/dispatch',
        target: 'dispatch-storm',
        title: 'Remettre le Dispatch à zéro',
        text: [
          'La **Tempête** retire toutes les affectations (chacun repasse **Hors service**), éteint les radios et ferme l’hôpital.',
          'Une case permet en plus de **supprimer les interventions** et de **vider la Centrale**.',
        ],
        missing:
          'Le bouton **Tempête** n’apparaît qu’aux grades qui ont le droit « **Affecter et retirer des employés des postes** ».',
      },
      {
        route: '/dispatch',
        title: 'La Tempête automatique',
        text: [
          'La **Tempête** peut aussi passer **toute seule chaque jour**, à une heure donnée (3 h par défaut). Elle ne supprime alors pas les interventions.',
          'L’heure se règle, ou la **Tempête automatique** se désactive, dans **Administration › Paramètres généraux**, par un compte qui a accès à la **page Administration**.',
        ],
      },
      {
        route: '/administration#settings',
        target: 'admin-storm',
        requires: 'administration',
        title: 'Régler la Tempête automatique',
        text: [
          'Vous avez accès à ce réglage : cochez ou décochez la **Tempête automatique**, choisissez son **heure**, puis **enregistrez**.',
        ],
      },
    ],
  },
]
