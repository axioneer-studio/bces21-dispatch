/** Pages de l'application : la barre latérale les liste, le header y prend le titre de la page. */
/** Section de la barre latérale. */
export type NavGroup = 'Opérations' | 'Organisation' | 'Équipe' | 'Gestion'

export interface NavItem {
  to: string
  label: string
  icon: string
  page: string
  group: NavGroup
}

export const NAV_ITEMS: readonly NavItem[] = [
  {
    to: '/dispatch',
    label: 'Dispatch',
    icon: 'lucide:radio-tower',
    page: 'dispatch',
    group: 'Opérations',
  },
  {
    to: '/hopital',
    label: 'Hôpital',
    icon: 'lucide:hospital',
    page: 'hospital',
    group: 'Opérations',
  },
  {
    to: '/crise',
    label: 'Crise',
    icon: 'lucide:siren',
    page: 'crisis',
    group: 'Opérations',
  },
  {
    to: '/agenda',
    label: 'Agenda',
    icon: 'lucide:calendar-days',
    page: 'agenda',
    group: 'Organisation',
  },
  {
    to: '/documents',
    label: 'Documents',
    icon: 'lucide:folder-open',
    page: 'documents',
    group: 'Organisation',
  },
  {
    to: '/stock',
    label: 'Stock',
    icon: 'lucide:boxes',
    page: 'stock',
    group: 'Organisation',
  },
  {
    to: '/poles-specialites',
    label: 'Pôles & Spé',
    icon: 'lucide:badge-check',
    page: 'training',
    group: 'Équipe',
  },
  {
    to: '/formation',
    label: 'Formation',
    icon: 'lucide:graduation-cap',
    page: 'trainer',
    group: 'Équipe',
  },
  {
    to: '/ressources-humaines',
    label: 'Ressources humaines',
    icon: 'lucide:users-round',
    page: 'human-resources',
    group: 'Équipe',
  },
  {
    to: '/direction',
    label: 'Direction',
    icon: 'lucide:landmark',
    page: 'direction',
    group: 'Gestion',
  },
  {
    to: '/administration',
    label: 'Administration',
    icon: 'lucide:settings',
    page: 'administration',
    group: 'Gestion',
  },
  {
    to: '/logs',
    label: 'Logs',
    icon: 'lucide:scroll-text',
    page: 'logs',
    group: 'Gestion',
  },
]
