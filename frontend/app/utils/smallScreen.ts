/**
 * Téléphone, tablette à la verticale ou fenêtre étroite : l'application n'y est
 * pas utilisable (même règle CSS que app.vue et SmallScreenNotice).
 */
export const SMALL_SCREEN_QUERY =
  "(max-width: 1023px), (orientation: portrait) and (pointer: coarse)";

/** Page ouverte d'office sur petit écran, une fois connecté. */
export const SMALL_SCREEN_HOME = "/en-service";

export function isSmallScreen() {
  return import.meta.client && window.matchMedia(SMALL_SCREEN_QUERY).matches;
}
