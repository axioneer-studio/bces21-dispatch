/**
 * Téléphone, tablette à la verticale ou fenêtre étroite : seules les pages de
 * SMALL_SCREEN_PAGES y sont utilisables (même règle CSS que app.vue,
 * SmallScreenNotice et MobileTabBar).
 */
export const SMALL_SCREEN_QUERY =
  '(max-width: 1023px), (orientation: portrait) and (pointer: coarse)'

/** Page ouverte d'office sur petit écran, une fois connecté. */
export const SMALL_SCREEN_HOME = '/en-service'

/** Pages de l'application faites aussi pour le téléphone (barre d'onglets en bas). */
export const SMALL_SCREEN_PAGES: readonly string[] = [SMALL_SCREEN_HOME, '/agenda']

export function isSmallScreen() {
  return import.meta.client && window.matchMedia(SMALL_SCREEN_QUERY).matches
}

/** Côté serveur, la taille de l'écran est inconnue : on reconnaît le téléphone à son navigateur. */
export function isPhoneUserAgent(userAgent: string | undefined) {
  return /iPhone|iPod|Android.+Mobile/i.test(userAgent ?? '')
}
