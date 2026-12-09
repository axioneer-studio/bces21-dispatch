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
   * Statut (Patrouille, Inter…), rendez-vous, formation, consultation ou lieu
   * (BCES, Zombie…), proposés
   * dans cet ordre. Une intervention en consultation remplace son ZIP par une salle.
   */
  kind: InterventionStatusKind;
}

export type InterventionStatusKind =
  | "status"
  | "appointment"
  | "training"
  | "place"
  | "consultation";

export const STATUS_KINDS: {
  value: InterventionStatusKind;
  /** Titre du groupe (pluriel). */
  label: string;
  /** Nom du type (singulier), dans les menus d'Administration. */
  singular: string;
  /** Titre de la carte d'intervention (« Inter », « RDV »…). */
  short: string;
}[] = [
  { value: "status", label: "Statuts", singular: "Statut", short: "Inter." },
  {
    value: "appointment",
    label: "Rendez-vous",
    singular: "Rendez-vous",
    short: "RDV.",
  },
  {
    value: "training",
    label: "Formations",
    singular: "Formation",
    short: "Forma.",
  },
  {
    value: "consultation",
    label: "Consultations",
    singular: "Consultation",
    short: "Consult.",
  },
  { value: "place", label: "Lieux", singular: "Lieu", short: "Inter." },
];

/**
 * Catégorie d'une carte d'intervention sur le Dispatch : les lieux et les cartes
 * sans statut comptent comme des Inter (« status »).
 */
export type CardCategory = Exclude<InterventionStatusKind, "place">;

/** Catégories des cartes, dans l'ordre par défaut du Dispatch. */
export const CARD_CATEGORIES: {
  value: CardCategory;
  label: string;
  /** Titre court des cartes (« Inter. », « RDV. »…). */
  short: string;
  /** Ce que la catégorie regroupe, dans Administration. */
  hint: string;
}[] = [
  {
    value: "status",
    label: "Interventions",
    short: "Inter.",
    hint: "Sans statut, statuts et lieux",
  },
  {
    value: "consultation",
    label: "Consultations",
    short: "Consult.",
    hint: "Statuts de type Consultation",
  },
  {
    value: "appointment",
    label: "Rendez-vous",
    short: "RDV.",
    hint: "Statuts de type Rendez-vous",
  },
  {
    value: "training",
    label: "Formations",
    short: "Forma.",
    hint: "Statuts de type Formation",
  },
];

export function cardCategory(
  kind: InterventionStatusKind | null | undefined,
): CardCategory {
  return !kind || kind === "place" ? "status" : kind;
}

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
