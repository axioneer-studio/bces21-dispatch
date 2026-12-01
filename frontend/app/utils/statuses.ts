/**
 * Statut d'intervention, géré dans Administration et reçu avec le snapshot du
 * Dispatch. `key` est la valeur enregistrée sur l'intervention.
 */
export interface InterventionStatus {
  id: number;
  key: string;
  label: string;
  emoji: string;
  /** Couleur « #rrggbb » de l'intervention, ou aucune. */
  color: string | null;
  /** Statut « Primo Inter » : l'intervention est liée à la page Crise. */
  is_primo: boolean;
  /**
   * Statut (Patrouille, Inter…), consultation ou lieu (BCES, Zombie…), proposés
   * dans cet ordre. Une intervention en consultation remplace son ZIP par une salle.
   */
  kind: InterventionStatusKind;
}

export type InterventionStatusKind = "status" | "place" | "consultation";

export const STATUS_KINDS: {
  value: InterventionStatusKind;
  /** Titre du groupe (pluriel). */
  label: string;
  /** Nom du type (singulier), dans les menus d'Administration. */
  singular: string;
}[] = [
  { value: "status", label: "Statuts", singular: "Statut" },
  { value: "consultation", label: "Consultations", singular: "Consultation" },
  { value: "place", label: "Lieux", singular: "Lieu" },
];

/** Salle proposée à une intervention en consultation (chambre ou lit « Lieu de consultation »). */
export interface ConsultationRoom {
  key: string;
  label: string;
}

export function findStatus(
  statuses: InterventionStatus[],
  key: string | null | undefined,
): InterventionStatus | null {
  if (!key) return null;
  return statuses.find((status) => status.key === key) ?? null;
}
