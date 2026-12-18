import { SPECTATOR_PAGES } from '~/composables/useSpectator'

/** Droits du compte (`/api/me`) qui décident des pages qu'il voit. */
export interface PageAccessUser {
  is_super_admin: boolean
  /** Rôle « Spectateur » : seulement les pages de SPECTATOR_PAGES. */
  is_spectator?: boolean
  page_access: string[]
  training_permissions: string[]
  /** Permissions des rôles (« Gérer l'hôpital » : `hospital.manage`). */
  app_permissions?: string[]
}

/** Pages ouvertes à tout compte validé, même sans rôle : elles n'ont pas de case à cocher dans les rôles. */
const PUBLIC_PAGES = new Set([
  'dispatch',
  'crisis',
  'hospital',
  'agenda',
  'documents',
  'stock',
  'training',
])

/** Formation : réservée aux formateurs (droit donné par une formation de Pôles & Spé). */
const TRAINER_PERMISSION = 'training.validate'

/** Logs : réservés à « Gérer l'hôpital » (et aux super-admins). */
export const LOGS_PERMISSION = 'hospital.manage'

/** Le compte voit-il cette page (clé de NAV_ITEMS) dans la barre latérale ? */
export function canSeePage(user: PageAccessUser | null | undefined, page: string) {
  if (!user) return false
  if (user.is_spectator) return SPECTATOR_PAGES.has(page)
  if (PUBLIC_PAGES.has(page)) return true
  if (user.is_super_admin) return true
  if (page === 'trainer') return user.training_permissions.includes(TRAINER_PERMISSION)
  if (page === 'logs') return Boolean(user.app_permissions?.includes(LOGS_PERMISSION))
  return user.page_access.includes(page)
}
