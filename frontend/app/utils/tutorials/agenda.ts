import type { Tutorial } from './types'

const EVENT_RIGHT =
  'il faut un grade qui a le droit « **Créer, modifier et supprimer les événements de l’agenda** » (donné dans **Direction › Grades**), ou être super-admin'

const NO_EVENT =
  'Aucun événement affiché sur cette période (ou l’affichage **Année** est choisi) : passez sur un mois qui en a.'

function visibleEvent() {
  return [...document.querySelectorAll<HTMLElement>('[data-tour="agenda-event"]')].find(
    (element) => element.getClientRects().length > 0,
  )
}

/** Ouvre en lecture le détail du premier événement affiché (les événements peuvent arriver après la page). */
async function openFirstEventDetail() {
  const until = Date.now() + 2500
  let event = visibleEvent()
  while (!event && Date.now() < until) {
    await new Promise((resolve) => setTimeout(resolve, 100))
    event = visibleEvent()
  }
  event?.click()
}

function closeEventDetail() {
  document
    .querySelector<HTMLElement>(
      '[data-tour="agenda-event-detail"] button[aria-label="Fermer"]',
    )
    ?.click()
}

export const AGENDA_TUTORIALS: Tutorial[] = [
  {
    id: 'agenda-browse',
    page: 'agenda',
    title: 'Consulter l’agenda',
    description:
      'Changer de période et d’affichage, choisir les agendas visibles et lire un événement.',
    icon: 'lucide:calendar-days',
    steps: [
      {
        route: '/agenda',
        target: 'agenda-navigation',
        title: 'Changer de période',
        text: [
          'Les **flèches** passent à la période précédente ou suivante, **Aujourd’hui** revient à la date du jour.',
        ],
      },
      {
        route: '/agenda',
        target: 'agenda-views',
        title: 'Choisir l’affichage',
        text: [
          '**Jour**, **Semaine**, **Mois** (par défaut), **Année**, ou **À venir** : la liste des prochains événements, jour par jour.',
          'Dans l’affichage **Année**, un clic sur un mois l’ouvre.',
        ],
      },
      {
        route: '/agenda',
        target: 'agenda-mini-calendar',
        title: 'Le petit calendrier',
        text: [
          'Un **point** sous un jour signale des événements. Un clic sur un jour l’ouvre dans l’affichage **Jour**.',
        ],
        missing: 'Le petit calendrier n’est pas affiché sur cet écran.',
      },
      {
        route: '/agenda',
        target: 'agenda-calendars',
        title: 'Les agendas',
        text: [
          'Cochez ou décochez chaque agenda (**Événements**, **Congés**…) pour l’afficher ou le masquer ; ce choix reste dans ce navigateur. Les **Anniversaires** sont ajoutés automatiquement d’après la date de naissance des employés actifs. Avec le droit « **Gérer l’hôpital** », le **+** ajoute un agenda, et au survol d’un agenda on peut le renommer, changer sa couleur ou le supprimer.',
          'Ce choix ne change que **votre affichage**.',
        ],
        missing: 'Ces cases ne sont pas affichées sur cet écran.',
      },
      {
        route: '/agenda',
        target: 'agenda-event-detail',
        title: 'Le détail d’un événement',
        text: [
          'Un clic sur un événement ouvre son détail : **date et heure**, **lieu** et **description**.',
        ],
        missing: NO_EVENT,
        enter: openFirstEventDetail,
        leave: closeEventDetail,
      },
    ],
  },
  {
    id: 'agenda-manage',
    page: 'agenda',
    title: 'Créer et modifier un événement',
    description:
      'Ajouter un événement à l’agenda partagé, quoi y renseigner, et qui en a le droit.',
    icon: 'lucide:calendar-plus',
    steps: [
      {
        route: '/agenda',
        target: 'agenda-create',
        title: 'Créer un événement',
        text: [
          '**Créer un événement** ouvre le formulaire, visible ensuite de tout le service.',
          `Pour créer, modifier ou supprimer un événement, ${EVENT_RIGHT}.`,
        ],
        missing: `Ce bouton n’apparaît qu’à qui peut gérer l’agenda : ${EVENT_RIGHT}.`,
      },
      {
        route: '/agenda',
        target: 'agenda-day-add',
        title: 'Depuis un jour du mois',
        text: [
          'Dans l’affichage **Mois**, le **+** à côté du numéro d’un jour crée un événement ce jour-là. Dans les affichages **Jour** et **Semaine**, cliquez sur une **heure libre** de la grille pour créer un événement à cette heure-là.',
        ],
        missing: `Le **+** n’apparaît que dans l’affichage **Mois**, et qu’à qui peut gérer l’agenda : ${EVENT_RIGHT}.`,
      },
      {
        route: '/agenda',
        title: 'Quoi renseigner',
        text: [
          'Obligatoires : un **titre** et un **début**. La **fin**, facultative, doit être après le **début**.',
          '**Toute la journée** retire les heures. Ajoutez au besoin un **lieu**, une **description** et une **couleur**.',
        ],
      },
      {
        route: '/agenda',
        target: 'agenda-event-actions',
        title: 'Modifier ou supprimer',
        text: [
          'Dans le détail d’un événement, **Modifier** rouvre le formulaire et **Supprimer** l’efface après confirmation (c’est **définitif**).',
          'Les **anniversaires**, ajoutés automatiquement, ne se modifient pas.',
        ],
        missing: NO_EVENT,
        enter: openFirstEventDetail,
        leave: closeEventDetail,
      },
      {
        route: '/direction#grades',
        target: 'direction-grade-permissions',
        requires: 'direction',
        title: 'Donner le droit de gérer l’agenda',
        text: [
          'Vous avez accès à la **Direction** : modifiez un grade et cochez **Créer, modifier et supprimer les événements de l’agenda**. Les comptes liés aux employés de ce grade pourront gérer l’agenda.',
        ],
      },
    ],
  },
]
