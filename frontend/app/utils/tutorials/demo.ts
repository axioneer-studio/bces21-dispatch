/**
 * Données fictives des visites guidées : affichées seulement dans ce navigateur,
 * le temps d'une visite, quand la page n'a pas déjà de quoi illustrer l'étape.
 * Elles ne sont jamais envoyées au serveur (identifiants négatifs, et la visite
 * bloque les clics sur la page).
 */
import type { Agent } from "~/utils/agent";
import type { DispatchSlot } from "~/composables/useDispatchStore";
import type { InterventionStatus } from "~/utils/statuses";
import type { StockOrder } from "~/utils/stock";

/** Identifiants des éléments fictifs : négatifs, jamais ceux d'un vrai élément. */
export const DEMO_ID = -1;

/** Une visite est-elle en cours ? Les pages y ajoutent alors leurs exemples. */
export function useTutorialDemo() {
  const { run } = useTutorial();
  return computed(() => Boolean(run.value));
}

export function isDemoId(id: number | null | undefined) {
  return typeof id === "number" && id < 0;
}

const now = () => new Date().toISOString();
const today = () => new Date().toISOString().slice(0, 10);

/** Intervention d'exemple, avec le premier statut d'intervention configuré. */
export function demoIntervention(statuses: InterventionStatus[]): DispatchSlot {
  const status = statuses.find((item) => item.kind === "status") ?? statuses[0];
  return {
    id: DEMO_ID,
    kind: "intervention",
    title: null,
    status: status?.key ?? null,
    zip_code: "1000",
    consultation_room: null,
    location: null,
    type_label: null,
    order: Number.MAX_SAFE_INTEGER,
    assignments: [],
    created_at: now(),
    updated_at: now(),
  };
}

/** Tuile temporaire d'exemple (renfort LSES). */
export function demoTemporaryAgent(): Agent {
  return {
    // -1 à -3 : employés d'exemple de demo-api.
    id: -9,
    first_name: "Renfort",
    last_name: "Exemple",
    display_name: "Renfort",
    phone: "555-0000",
    email: null,
    arrival_date: null,
    gender: null,
    birth_date: null,
    diploma: false,
    boat_license: false,
    boat_license_date: null,
    helicopter_license: false,
    helicopter_license_date: null,
    competencies: ["💉"],
    is_active: true,
    is_temporary: true,
    account_user_id: null,
    account_username: null,
    grade_id: null,
    grade_name: null,
    grade_level: null,
    grade_color: null,
    grade_permissions: [],
    astreinte_validated: false,
  };
}

/** Commande d'exemple, en attente de livraison. */
export function demoOrder(): StockOrder {
  return {
    id: DEMO_ID,
    company_id: null,
    company_name: "Entreprise d’exemple",
    ordered_by: "Visite guidée",
    status: "pending",
    lines: [
      {
        item_id: null,
        name: "Article d’exemple",
        image_url: "",
        quantity: 10,
        unit_price: 25,
        unit_weight: 0.5,
      },
    ],
    total_price: 250,
    total_weight: 5,
    created_at: now(),
  };
}

/** Chambre d'exemple : un lit occupé et un lit libre (forme des lits de RoomsPanel). */
export function demoRoom() {
  const bed = {
    room_id: DEMO_ID,
    is_place: false,
    is_consultation: false,
    color: null,
    accident: "",
    arrival_date: null,
    care_done: false,
    police_status: "none" as const,
    reason: "",
    patient_name: null,
    assigned_by: null,
  };
  return {
    id: DEMO_ID,
    name: "Chambre d’exemple",
    is_place: false,
    is_consultation: false,
    color: null,
    beds: [
      {
        ...bed,
        id: DEMO_ID,
        label: "Lit 1",
        patient_name: "Patient Exemple",
        assigned_by: "Dr Exemple",
        accident: "Chute à moto",
        arrival_date: today(),
        police_status: "to_notify" as const,
        reason: "En observation",
      },
      { ...bed, id: DEMO_ID - 1, label: "Lit 2" },
    ],
  };
}

/** Blessés d'exemple de la page Crise : un en attente de soins, un soigné, un grave pas encore arrivé. */
export function demoVictims() {
  const minutesAgo = (minutes: number) => new Date(Date.now() - minutes * 60_000).toISOString();
  const victim = {
    affiliation: "Civil",
    coma: false,
    severe: false,
    unconscious: false,
    injuries: "",
    repatriating_doctor: "",
    treating_doctor: "",
    arrived_at: null as string | null,
    care_done: false,
    channel_added: false,
    bed_id: null as number | null,
  };
  return [
    {
      ...victim,
      id: DEMO_ID,
      full_name: "Blessé Exemple",
      injuries: "Fracture du bras",
      repatriating_doctor: "Dr Exemple",
      arrived_at: minutesAgo(20),
      created_at: minutesAgo(30),
    },
    {
      ...victim,
      id: DEMO_ID - 1,
      full_name: "Soigné Exemple",
      injuries: "Coupure à la main",
      repatriating_doctor: "Dr Exemple",
      treating_doctor: "Dr Exemple",
      arrived_at: minutesAgo(25),
      care_done: true,
      channel_added: true,
      created_at: minutesAgo(29),
    },
    {
      ...victim,
      id: DEMO_ID - 2,
      full_name: "Grave Exemple",
      affiliation: "LSPD",
      severe: true,
      unconscious: true,
      injuries: "Blessure par balle",
      created_at: minutesAgo(28),
    },
  ];
}

/** Demande d'inscription d'exemple (onglet Inscriptions d'Administration). */
export function demoRegistration() {
  return {
    id: DEMO_ID,
    discord_username: "exemple.discord",
    discord_avatar: null,
    prenom_rp: "Prénom",
    nom_rp: "Exemple",
    phone: "555-0000",
    created_at: now(),
  };
}
