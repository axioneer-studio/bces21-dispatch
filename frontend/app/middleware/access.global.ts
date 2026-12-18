const protectedPages: Record<string, string> = {
  '/dispatch': 'dispatch',
  '/crise': 'crisis',
  '/hopital': 'hospital',
  '/stock': 'stock',
  '/agenda': 'agenda',
  '/documents': 'documents',
  '/poles-specialites': 'training',
  '/formation': 'trainer',
  '/ressources-humaines': 'human-resources',
  '/direction': 'direction',
  '/administration': 'administration',
  '/en-service': 'on-duty',
  '/logs': 'logs',
}

/**
 * Pages ouvertes à tout compte validé, même sans rôle : elles n'ont pas de case à
 * cocher dans les rôles. Un compte en attente ou désactivé reçoit un 403 sur
 * /api/me et repart vers la connexion.
 */
const publicPages = new Set([
  'dispatch',
  'crisis',
  'hospital',
  'agenda',
  'documents',
  'stock',
  'training',
  'on-duty',
])

/** Formation : réservée aux formateurs (droit donné par une formation de Pôles & Spé). */
const TRAINER_PERMISSION = 'training.validate'

interface AccessUser {
  /** Nom et prénom RP manquants (Staff 21 dispensé, Dev compris). */
  needs_rp_name?: boolean
  is_super_admin: boolean
  is_spectator?: boolean
  app_permissions?: string[]
  page_access: string[]
  training_permissions: string[]
  grade_permissions?: string[]
}

export default defineNuxtRouteMiddleware(async (to) => {
  const page = protectedPages[to.path]
  if (!page && to.path !== '/') return
  if (!page && (to.query.error !== undefined || to.query.status === 'pending')) return

  const headers = import.meta.server ? useRequestHeaders(['cookie']) : undefined
  let user: AccessUser | null
  try {
    user = await $fetch<AccessUser>('/api/me', {
      credentials: 'include',
      headers,
    })
  } catch {
    if (page) return navigateTo('/')
    return
  }
  if (!user) {
    if (page) return navigateTo('/')
    return
  }

  // Pas d'application sans nom et prénom RP, même avec une session déjà ouverte.
  if (user.needs_rp_name) return navigateTo('/complete-profile', { replace: true })

  useSpectator().value = Boolean(user.is_spectator)
  setGradeRights(user)
  useCanAdmitPatients().value =
    !user.is_spectator || Boolean(user.app_permissions?.includes(ADMIT_PERMISSION))

  // Petit écran : seule « En service » est utilisable, on l'ouvre. Elle ne sert
  // qu'aux petits écrans : en grand écran, on repart sur le Dispatch.
  if (import.meta.client && (page === 'on-duty') !== isSmallScreen())
    return navigateTo(isSmallScreen() ? SMALL_SCREEN_HOME : '/dispatch', {
      replace: true,
    })

  if (!page) return navigateTo('/dispatch', { replace: true })

  if (user.is_spectator) {
    if (SPECTATOR_PAGES.has(page)) return
    return navigateTo('/dispatch')
  }
  if (publicPages.has(page)) return
  if (page === 'trainer') {
    if (user.is_super_admin || user.training_permissions.includes(TRAINER_PERMISSION))
      return
    return navigateTo('/dispatch')
  }
  if (page === 'logs') {
    if (user.is_super_admin || user.app_permissions?.includes(LOGS_PERMISSION)) return
    return navigateTo('/dispatch')
  }
  if (user.is_super_admin || user.page_access.includes(page)) return

  return navigateTo('/dispatch')
})
