import type { Ref } from 'vue'
import type { CardCategory, ConsultationRoom, InterventionStatus } from '~/utils/statuses'
import { CARD_CATEGORIES, cardCategory } from '~/utils/statuses'

export type DispatchKind = 'centrale' | 'hopital' | 'intervention' | 'consultation'

export interface DispatchSlot {
  id: number
  kind: DispatchKind
  title: string | null
  status: string | null
  zip_code: string | null
  /** Salle d'une consultation (« room:<id> » ou « bed:<id> »), à la place du ZIP. */
  consultation_room?: string | null
  location: string | null
  type_label: string | null
  order: number
  assignments: DispatchAssignment[]
  created_at: string
  updated_at: string
}

export interface DispatchAssignment {
  id: number
  slot_id: number
  employee_id: number
  order: number
  created_at: string
  astreinte_fin_from_astreinte: boolean
}

export interface DispatchRadio {
  id: number
  /** Masqué par le serveur : 2 premiers caractères puis des X (0Va4ZeS → 0VXXXXX). */
  serial: string
  employee_id: number | null
  is_on: boolean
  /** État « Indisponible » : en service mais indisponible à la radio. */
  is_loading: boolean
  is_direction: boolean
  order: number
  updated_at: string
}

export interface DispatchState {
  hospital_status: 'ouvert' | 'ferme' | 'nuit'
  lses_status: string
  /** Centrale du LSES lue dans le Sheet (vide si inconnue). */
  lses_central: string
  safd_status: string
  /** Fréquence BCES actuelle ; `null` tant qu'elle n'a pas été réglée ou tirée. */
  freq_bces: string | null
  /** Fréquence commune actuelle, partagée avec les autres services ; `null` si non réglée. */
  freq_shared: string | null
  radio_codes: string
  /** Dernière « répa flotte » (flotte vidée) ; `null` si jamais faite. */
  fleet_repaired_at: string | null
  /** Entreprise de la dernière répa flotte. */
  fleet_repaired_company: string | null
  updated_at: string
}

export interface FleetEntry {
  id: number
  vehicle_id: number | null
  location: string
  note: string
  order: number
}

export interface Vehicle {
  id: number
  name: string
  plate: string | null
  model: string | null
}

export interface ParkingSpot {
  id: number
  name: string
}

/** « radio » : fréquence BCES ; « shared » : fréquence commune, partagée avec les autres services. */
export type FrequencyKind = 'radio' | 'shared'

/** Bornes incluses, `null` tant qu'elles ne sont pas réglées dans Administration → Paramètres. */
export interface FrequencyBounds {
  min: number | null
  max: number | null
}

/** Lien important, géré dans Administration › Liens. */
export interface DispatchLink {
  id: number
  title: string
  url: string
  /** `null` : aucun logo trouvé sur le site. */
  logo_url: string | null
  /** Logo des thèmes clairs ; `null` : le même. */
  logo_light_url: string | null
}

export interface DispatchSnapshot {
  slots: DispatchSlot[]
  radios: DispatchRadio[]
  state: DispatchState
  note: string
  fleet: FleetEntry[]
  vehicles: Vehicle[]
  parking_spots: ParkingSpot[]
  links?: DispatchLink[]
  /** Statuts d'intervention, gérés dans Administration. */
  statuses: InterventionStatus[]
  /** Ordre des cartes d'intervention par catégorie, réglé dans Administration. */
  card_order?: CardCategory[]
  /** Salles des consultations : chambres et lits cochés « Lieu de consultation ». */
  consultation_rooms?: ConsultationRoom[]
  frequency_bounds: Partial<Record<FrequencyKind, FrequencyBounds>>
  astreinte_alert_delay_minutes: number
  astreinte_fin_alert_delay_minutes: number
  astreinte_to_fin_alert_delay_minutes: number
  astreinte_fin_alert_enabled: boolean
  astreinte_to_fin_alert_enabled: boolean
  astreinte_alert_enabled: boolean
}

interface PendingEmployeeMove {
  slotId: number | null
  assignment: DispatchAssignment | null
  previousSlotId: number | null
  previousAssignment: DispatchAssignment | null
  /** Le serveur a confirmé le déplacement (réponse REST) à cet instant. */
  confirmedAt?: number
}

/**
 * Après la confirmation du serveur, un état complet envoyé juste avant (déjà
 * en route par WebSocket) peut encore arriver et montrer l'agent à son ancienne
 * place. Le déplacement reste donc affiché jusqu'à ce qu'un état le confirme,
 * ou au plus ce délai (si quelqu'un d'autre l'a déplacé entre-temps).
 */
const CONFIRMED_MOVE_GRACE_MS = 3000

const emptyState = (): DispatchState => ({
  hospital_status: 'ouvert',
  lses_status: 'ferme',
  lses_central: '',
  safd_status: 'disponible',
  freq_bces: null,
  freq_shared: null,
  radio_codes: '',
  fleet_repaired_at: null,
  fleet_repaired_company: null,
  updated_at: new Date().toISOString(),
})

export const useDispatchStore = () => {
  const snapshot = useState<DispatchSnapshot>('dispatch-snapshot', () => ({
    slots: [],
    radios: [],
    state: emptyState(),
    note: '',
    fleet: [],
    vehicles: [],
    parking_spots: [],
    statuses: [],
    consultation_rooms: [],
    frequency_bounds: {},
    astreinte_alert_delay_minutes: 15,
    astreinte_fin_alert_delay_minutes: 45,
    astreinte_to_fin_alert_delay_minutes: 15,
    astreinte_fin_alert_enabled: true,
    astreinte_to_fin_alert_enabled: true,
    astreinte_alert_enabled: true,
  }))
  const pendingMoves = useState<Record<string, PendingEmployeeMove>>(
    'dispatch-pending-moves',
    () => ({}),
  )

  const connected = useState<boolean>('dispatch-connected', () => false)
  const snapshotRef: Ref<DispatchSnapshot | null> = snapshot

  async function validateAstretien(employeeId: number) {
    return await $fetch(`/api/employees/${employeeId}/astreinte-validate`, {
      method: 'PATCH',
      credentials: 'include',
    })
  }

  function applyPendingMoves(
    data: DispatchSnapshot,
    acknowledge = true,
  ): DispatchSnapshot {
    const pending = { ...pendingMoves.value }
    if (acknowledge) {
      for (const [employeeId, move] of Object.entries(pending)) {
        const actualSlotId =
          data.slots.find((slot) =>
            slot.assignments.some(
              (assignment) => assignment.employee_id === Number(employeeId),
            ),
          )?.id ?? null
        const expired =
          move.confirmedAt !== undefined &&
          Date.now() - move.confirmedAt > CONFIRMED_MOVE_GRACE_MS
        if (actualSlotId === move.slotId || expired) delete pending[employeeId]
      }
      pendingMoves.value = pending
    }

    return {
      ...data,
      slots: data.slots
        .map((slot) => ({
          ...slot,
          assignments: slot.assignments.filter(
            (assignment) => !pending[assignment.employee_id],
          ),
        }))
        .map((slot) => {
          const additions = Object.entries(pending).flatMap(([, move]) =>
            move.slotId === slot.id && move.assignment ? [move.assignment] : [],
          )
          return additions.length
            ? { ...slot, assignments: [...slot.assignments, ...additions] }
            : slot
        }),
    }
  }

  function applySnapshot(data: DispatchSnapshot) {
    snapshot.value = applyPendingMoves(data)
  }

  function applyResetSnapshot(data: DispatchSnapshot) {
    pendingMoves.value = {}
    snapshot.value = data
  }

  function beginEmployeeMove(employeeId: number, slotId: number | null) {
    const source = snapshot.value.slots.find((slot) =>
      slot.assignments.some((assignment) => assignment.employee_id === employeeId),
    )
    const existing = source?.assignments.find(
      (assignment) => assignment.employee_id === employeeId,
    )
    let assignment: DispatchAssignment | null = null
    if (slotId !== null) {
      const target = snapshot.value.slots.find((slot) => slot.id === slotId)
      if (!target) return
      assignment = {
        id: existing?.id ?? -employeeId,
        slot_id: slotId,
        employee_id: employeeId,
        order: target.assignments.filter((item) => item.employee_id !== employeeId)
          .length,
        created_at: existing?.created_at ?? new Date().toISOString(),
      }
    }
    pendingMoves.value = {
      ...pendingMoves.value,
      [employeeId]: {
        slotId,
        assignment,
        previousSlotId: source?.id ?? null,
        previousAssignment: existing ?? null,
      },
    }
    snapshot.value = applyPendingMoves(snapshot.value)
  }

  function completeEmployeeMove(employeeId: number, slot: DispatchSlot) {
    const pending = { ...pendingMoves.value }
    const move = pending[employeeId]
    // A WebSocket snapshot may confirm the move before the REST response
    // returns. In that case the full, newer snapshot already won; don't let
    // this one-slot response overwrite it.
    if (!move) return

    // On garde le déplacement jusqu'à ce qu'un état WebSocket le confirme :
    // l'effacer ici laissait un état plus ancien, encore en route, remettre
    // l'agent dans sa case une fraction de seconde (cf. CONFIRMED_MOVE_GRACE_MS).
    const serverAssignment =
      move.slotId === null
        ? null
        : slot.assignments.find((assignment) => assignment.employee_id === employeeId)
    pending[employeeId] = {
      ...move,
      assignment: serverAssignment ?? move.assignment,
      confirmedAt: Date.now(),
    }
    pendingMoves.value = pending
    const slots = snapshot.value.slots.map((current) =>
      current.id === slot.id ? slot : current,
    )
    snapshot.value = applyPendingMoves({ ...snapshot.value, slots }, false)
  }

  function cancelEmployeeMove(employeeId: number) {
    const pending = { ...pendingMoves.value }
    const move = pending[employeeId]
    delete pending[employeeId]
    pendingMoves.value = pending
    const previousSlotId = move?.previousSlotId
    const previousAssignment = move?.previousAssignment
    if (previousSlotId !== null && previousSlotId !== undefined && previousAssignment) {
      const slots = snapshot.value.slots.map((slot) =>
        slot.id === previousSlotId
          ? {
              ...slot,
              assignments: [
                ...slot.assignments.filter(
                  (assignment) => assignment.employee_id !== employeeId,
                ),
                previousAssignment,
              ],
            }
          : {
              ...slot,
              assignments: slot.assignments.filter(
                (assignment) => assignment.employee_id !== employeeId,
              ),
            },
      )
      snapshot.value = { ...snapshot.value, slots }
    } else {
      snapshot.value = {
        ...snapshot.value,
        slots: snapshot.value.slots.map((slot) => ({
          ...slot,
          assignments: slot.assignments.filter(
            (assignment) => assignment.employee_id !== employeeId,
          ),
        })),
      }
    }
  }

  function setConnected(v: boolean) {
    connected.value = v
  }

  const slots = computed(() => snapshot.value.slots)
  const radios = computed(() => snapshot.value.radios)
  const state = computed(() => snapshot.value.state)
  const centrale = computed(() => slots.value.find((s) => s.kind === 'centrale') ?? null)
  const hopital = computed(() => slots.value.find((s) => s.kind === 'hopital') ?? null)
  /** Catégories des cartes dans l'ordre d'Administration (Inter, Consult, RDV, Forma par défaut). */
  const cardOrder = computed<CardCategory[]>(
    () => snapshot.value.card_order ?? CARD_CATEGORIES.map((category) => category.value),
  )
  const cardRank = (slot: DispatchSlot) => {
    const rank = cardOrder.value.indexOf(cardCategory(cardKind(slot)))
    return rank === -1 ? cardOrder.value.length : rank
  }
  const cardKind = (slot: DispatchSlot) =>
    snapshot.value.statuses.find((status) => status.key === slot.status)?.kind
  const interventions = computed(() =>
    slots.value
      .filter((s) => s.kind === 'intervention' || s.kind === 'consultation')
      .sort((a, b) => cardRank(a) - cardRank(b) || a.order - b.order),
  )
  /** Numéro de chaque carte dans sa catégorie : Inter 1, Inter 2, Consult 1, RDV 1… */
  const interventionNumbers = computed(() => {
    const counts = new Map<number, number>()
    const numbers = new Map<number, number>()
    for (const slot of interventions.value) {
      const rank = cardRank(slot)
      const next = (counts.get(rank) ?? 0) + 1
      counts.set(rank, next)
      numbers.set(slot.id, next)
    }
    return numbers
  })

  return {
    snapshot,
    snapshotRef,
    slots,
    radios,
    state,
    centrale,
    hopital,
    interventions,
    interventionNumbers,
    connected,
    applySnapshot,
    applyResetSnapshot,
    beginEmployeeMove,
    completeEmployeeMove,
    cancelEmployeeMove,
    setConnected,
    validateAstretien,
  }
}
