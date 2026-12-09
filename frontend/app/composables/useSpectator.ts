/**
 * Compte spectateur (rôle « Spectateur ») : il ne voit que le Dispatch et
 * l'Hôpital (et « En service » sur petit écran), sans aucune action. Posé par le middleware d'accès à chaque
 * navigation, d'après `/api/me` ; le backend refuse de toute façon ses écritures.
 */
export const SPECTATOR_PAGES = new Set(["dispatch", "hospital", "crisis", "on-duty"]);

export function useSpectator() {
  return useState<boolean>("spectator", () => false);
}

/**
 * « Prendre en charge les blessés » : dans la Crise, modifier les lignes de
 * blessés ; à l'Hôpital, affecter, modifier et libérer le patient d'un lit. Seule
 * permission qui passe le mode spectateur (les autres comptes ont ces actions
 * de toute façon).
 */
export const ADMIT_PERMISSION = "patients.admit";

export function useCanAdmitPatients() {
  return useState<boolean>("can-admit-patients", () => true);
}
