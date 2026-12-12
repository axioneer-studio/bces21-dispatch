<script setup lang="ts">
import ConfirmDialog from '~/components/ConfirmDialog.vue'
import { demoRoom, useTutorialDemo } from '~/utils/tutorials/demo'

interface HospitalBed {
  id: number
  room_id: number
  label: string
  /** Proposé dans les lieux des interventions du Dispatch, sous « chambre - lit ». */
  is_place: boolean
  /** Lieu de consultation (fonctionnalité de consultation à venir). */
  is_consultation: boolean
  /** Couleur du lieu d'intervention, comme pour un statut d'intervention. */
  color: string | null
  patient_name: string | null
  assigned_by: string | null
  accident: string
  arrival_date: string | null
  care_done: boolean
  police_status: PoliceStatus
  reason: string
}

/** Forces de l'ordre : non concernées, à prévenir, ou prévenues. */
type PoliceStatus = 'none' | 'to_notify' | 'notified'

const POLICE_STATUSES: {
  value: PoliceStatus
  label: string
  icon: string
  tone: string
}[] = [
  { value: 'none', label: 'Non', icon: 'lucide:bell-off', tone: 'is-muted' },
  {
    value: 'to_notify',
    label: 'À prévenir',
    icon: 'lucide:bell-ring',
    tone: 'is-warn',
  },
  {
    value: 'notified',
    label: 'Prévenues',
    icon: 'lucide:circle-check',
    tone: 'is-ok',
  },
]

function policeStatus(value: PoliceStatus) {
  return POLICE_STATUSES.find((status) => status.value === value) ?? POLICE_STATUSES[0]!
}

/** Valeur du menu des raisons qui ouvre la saisie libre. */
const OTHER_REASON = '__other__'

interface HospitalRoom {
  id: number
  name: string
  /** Proposée dans les lieux des interventions du Dispatch. */
  is_place: boolean
  /** Lieu de consultation (fonctionnalité de consultation à venir). */
  is_consultation: boolean
  /** Couleur du lieu d'intervention, comme pour un statut d'intervention. */
  color: string | null
  beds: HospitalBed[]
}

interface BedReason {
  id: number
  name: string
  color: string | null
}

interface HospitalEmployee {
  id: number
  first_name: string
  last_name: string
  arrival_date: string | null
  grade_level: number | null
  grade_name: string | null
  grade_color: string | null
  is_active: boolean
  is_temporary?: boolean
}

interface RoomsData {
  rooms: HospitalRoom[]
  reasons: BedReason[]
  can_manage: boolean
}

const props = defineProps<{ active: boolean }>()

const toast = useAppToast()

const rooms = ref<HospitalRoom[]>([])
const reasons = ref<BedReason[]>([])
const employees = ref<HospitalEmployee[]>([])
const selectedDoctors = ref<string[]>([])
const reasonColors = ref<Record<string, string>>({})
/** Rôles « Gérer l'hôpital » : ajout et suppression des chambres, des lits et des raisons. */
const canManage = ref(false)
/** Compte spectateur : il voit les chambres sans aucune action. */
const spectator = useSpectator()
/** « Prendre en charge les blessés » (toujours vrai hors spectateur) : affecter,
 * modifier et libérer un patient, Soins et Forces de l'ordre. */
const canAdmit = useCanAdmitPatients()
/**
 * Visite guidée : une chambre d'exemple (un lit occupé, un lit libre) s'il manque
 * l'un ou l'autre, affichée dans ce navigateur seulement.
 */
const tutorialDemo = useTutorialDemo()
const shownRooms = computed<HospitalRoom[]>(() => {
  if (!tutorialDemo.value) return rooms.value
  const beds = rooms.value.flatMap((room) => room.beds)
  const hasFree = beds.some((bed) => !bed.patient_name)
  const hasOccupied = beds.some((bed) => bed.patient_name)
  return hasFree && hasOccupied ? rooms.value : [...rooms.value, demoRoom()]
})
const loaded = ref(false)
const loadError = ref('')
/** Une seule action à la fois, pour éviter les doubles clics. */
const busy = ref(false)

const roomDialogVisible = ref(false)
/** Chambre renommée, ou `null` pour une nouvelle chambre. */
const editingRoom = ref<HospitalRoom | null>(null)
const roomName = ref('')
const roomIsPlace = ref(false)
const roomIsConsultation = ref(false)
const roomColor = ref<string | null>(null)
const roomError = ref('')

const bedDialogVisible = ref(false)
const renamedBed = ref<HospitalBed | null>(null)
const bedLabel = ref('')
const bedIsPlace = ref(false)
const bedIsConsultation = ref(false)
const bedColor = ref<string | null>(null)
const bedError = ref('')
/** Nom de la chambre du lit modifié : son lieu s'appelle « chambre - lit ». */
const renamedBedRoomName = computed(
  () => rooms.value.find((room) => room.id === renamedBed.value?.room_id)?.name ?? '',
)
const editingBedRoomName = computed(
  () => rooms.value.find((room) => room.id === editingBed.value?.room_id)?.name ?? '',
)

const patientDialogVisible = ref(false)
const editingBed = ref<HospitalBed | null>(null)
const saving = ref(false)
const formError = ref('')
const form = reactive({
  patient_name: '',
  assigned_by: '',
  accident: '',
  arrival_date: '',
  police_status: 'none' as PoliceStatus,
})
/** Raison choisie dans la liste, vide, ou `OTHER_REASON` pour une raison saisie à la main. */
const reasonChoice = ref('')
const otherReason = ref('')

const reasonsDialogVisible = ref(false)
const newReasonName = ref('')
const reasonError = ref('')
/** Popup de confirmation (remplace window.confirm). */
const confirmVisible = ref(false)
const confirmMessage = ref('')
let confirmResolve: ((value: boolean) => void) | null = null

async function confirm(message: string): Promise<boolean> {
  confirmMessage.value = message
  return new Promise((resolve) => {
    confirmResolve = resolve
    confirmVisible.value = true
  })
}

function onConfirm() {
  confirmVisible.value = false
  confirmResolve?.(true)
  confirmResolve = null
}

function onCancel() {
  confirmVisible.value = false
  confirmResolve?.(false)
  confirmResolve = null
}

const bedCount = computed(() =>
  rooms.value.reduce((total, room) => total + room.beds.length, 0),
)
const occupiedCount = computed(() =>
  rooms.value.reduce(
    (total, room) => total + room.beds.filter((bed) => bed.patient_name).length,
    0,
  ),
)

function messageFromError(cause: unknown, fallback: string) {
  if (typeof cause === 'object' && cause !== null && 'data' in cause) {
    const data = cause.data
    if (
      typeof data === 'object' &&
      data !== null &&
      'detail' in data &&
      typeof data.detail === 'string'
    ) {
      return data.detail
    }
  }
  return fallback
}

function formatDate(value: string) {
  const [year, month, day] = value.split('-')
  return `${day}/${month}/${year}`
}

function today() {
  const now = new Date()
  const pad = (value: number) => String(value).padStart(2, '0')
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`
}

/** Couleur stable par raison, pour la reconnaître d'un coup d'œil. */
function reasonHue(name: string) {
  let hash = 0
  for (const char of name.toLowerCase()) hash = (hash * 31 + char.charCodeAt(0)) % 360
  return hash
}

function employeeLabel(employee: HospitalEmployee) {
  return [employee.first_name, employee.last_name].filter(Boolean).join(' ') || 'Employé'
}

function employeeFirstName(employee: HospitalEmployee) {
  return employee.first_name || employeeLabel(employee)
}

function assignedDoctorsLabel(assignedBy: string) {
  return assignedBy
    .split(/\s*,\s*/)
    .filter(Boolean)
    .map((selected) => {
      const employee = employees.value.find(
        (candidate) => employeeLabel(candidate) === selected,
      )
      return employee ? employeeFirstName(employee) : selected.split(/\s+/)[0]
    })
    .join(', ')
}

/** Médecins : grade (le plus haut d'abord, sans grade en dernier), date
 * d'arrivée, puis ordre alphabétique. Ni employés désactivés ni tuiles
 * temporaires (le LSES a sa propre ligne). */
const sortedEmployees = computed(() =>
  employees.value
    .filter((employee) => employee.is_active && !employee.is_temporary)
    .sort((left, right) => {
      const leftGrade = left.grade_level ?? Number.MAX_SAFE_INTEGER
      const rightGrade = right.grade_level ?? Number.MAX_SAFE_INTEGER
      if (leftGrade !== rightGrade) return leftGrade - rightGrade

      const leftArrival = left.arrival_date || '9999-12-31'
      const rightArrival = right.arrival_date || '9999-12-31'
      if (leftArrival !== rightArrival) return leftArrival.localeCompare(rightArrival)

      return employeeLabel(left).localeCompare(employeeLabel(right), 'fr', {
        sensitivity: 'base',
      })
    }),
)

// --- Liste à choix multiple des médecins (même modèle que les accès des dossiers) ---

const LSES = 'LSES'
const doctorSelect = ref<HTMLElement | null>(null)
const doctorSearchInput = ref<HTMLInputElement | null>(null)
const doctorSelectOpen = ref(false)
const doctorSearch = ref('')

/** Médecins puis le LSES, toujours proposé en dernier. */
const doctorOptions = computed(() => [
  ...sortedEmployees.value.map((employee) => ({
    value: employeeLabel(employee),
    label: employeeLabel(employee),
    grade: employee.grade_name,
    color: employee.grade_color,
  })),
  { value: LSES, label: LSES, grade: null, color: null },
])
const filteredDoctors = computed(() => {
  const query = doctorSearch.value.trim().toLocaleLowerCase('fr')
  if (!query) return doctorOptions.value
  return doctorOptions.value.filter((option) =>
    `${option.label} ${option.grade ?? ''}`.toLocaleLowerCase('fr').includes(query),
  )
})

function doctorChipLabel(value: string) {
  const employee = employees.value.find((candidate) => employeeLabel(candidate) === value)
  return employee ? employeeFirstName(employee) : value.split(/\s+/)[0]
}

function openDoctorSelect() {
  doctorSelectOpen.value = true
  doctorSearch.value = ''
  nextTick(() => doctorSearchInput.value?.focus())
}

function toggleDoctorSelect() {
  if (doctorSelectOpen.value) doctorSelectOpen.value = false
  else openDoctorSelect()
}

function toggleDoctor(value: string) {
  selectedDoctors.value = selectedDoctors.value.includes(value)
    ? selectedDoctors.value.filter((item) => item !== value)
    : [...selectedDoctors.value, value]
}

/** Clic hors de la liste : elle se referme. */
function onDoctorSelectOutside(event: PointerEvent) {
  if (doctorSelectOpen.value && !doctorSelect.value?.contains(event.target as Node)) {
    doctorSelectOpen.value = false
  }
}
onMounted(() => document.addEventListener('pointerdown', onDoctorSelectOutside, true))
onBeforeUnmount(() =>
  document.removeEventListener('pointerdown', onDoctorSelectOutside, true),
)

function reasonColor(name: string) {
  const reason = reasons.value.find((candidate) => candidate.name === name)
  return reason?.color ?? reasonColors.value[name] ?? `hsl(${reasonHue(name)} 70% 58%)`
}

async function setReasonColor(reason: BedReason, color: string) {
  const previous = reason.color
  reason.color = color
  try {
    await $fetch(`/api/hospital/bed-reasons/${reason.id}`, {
      method: 'PATCH',
      credentials: 'include',
      body: { color },
    })
  } catch (cause) {
    reason.color = previous
    toast.error(messageFromError(cause, 'Impossible d’enregistrer la couleur.'))
  }
}

function occupied(room: HospitalRoom) {
  return room.beds.filter((bed) => bed.patient_name).length
}

async function load() {
  try {
    const [data, employeeData] = await Promise.all([
      $fetch<RoomsData>('/api/hospital/rooms', { credentials: 'include' }),
      $fetch<HospitalEmployee[]>('/api/employees', { credentials: 'include' }),
    ])
    rooms.value = data.rooms
    reasons.value = data.reasons
    employees.value = employeeData
    canManage.value = data.can_manage
    loadError.value = ''
  } catch (cause) {
    loadError.value = messageFromError(cause, 'Impossible de charger les chambres.')
  } finally {
    loaded.value = true
  }
}

/** Rafraîchissement en arrière-plan, sans toucher à une saisie en cours. */
function refresh() {
  if (!props.active || busy.value || saving.value) return
  if (
    patientDialogVisible.value ||
    reasonsDialogVisible.value ||
    roomDialogVisible.value ||
    bedDialogVisible.value
  )
    return
  void load()
}

useLiveRefresh(refresh, {
  onFocus: false,
  paths: [
    '/api/hospital',
    '/api/crisis',
    '/api/employee',
    '/api/direction',
    '/api/admin/users',
  ],
})
onMounted(() => {
  window.addEventListener('focus', refresh)
  refresh()
})
onBeforeUnmount(() => {
  window.removeEventListener('focus', refresh)
})
watch(
  () => props.active,
  (active) => {
    if (active) refresh()
  },
)

/** Lance une action, puis recharge les chambres pour rester à jour. */
async function run(action: () => Promise<unknown>, success: string, failure: string) {
  if (busy.value) return false
  busy.value = true
  try {
    await action()
    await load()
    toast.success(success)
    return true
  } catch (cause) {
    toast.error(messageFromError(cause, failure))
    return false
  } finally {
    busy.value = false
  }
}

// --- Chambres et lits ---

function openRoomDialog(room?: HospitalRoom) {
  editingRoom.value = room ?? null
  roomName.value = room?.name ?? ''
  roomIsPlace.value = room?.is_place ?? false
  roomIsConsultation.value = room?.is_consultation ?? false
  roomColor.value = room?.is_place ? room.color : null
  roomError.value = ''
  roomDialogVisible.value = true
}

function toggleRoomColor(event: Event) {
  roomColor.value = (event.target as HTMLInputElement).checked
    ? (roomColor.value ?? '#46996d')
    : null
}

async function saveRoom() {
  const name = roomName.value.trim()
  if (!name) {
    roomError.value = 'Le nom de la chambre est obligatoire.'
    return
  }
  const room = editingRoom.value
  if (
    room &&
    name === room.name &&
    roomIsPlace.value === room.is_place &&
    roomIsConsultation.value === room.is_consultation &&
    (roomIsPlace.value ? roomColor.value : null) === room.color
  ) {
    roomDialogVisible.value = false
    return
  }
  if (busy.value) return
  busy.value = true
  roomError.value = ''
  try {
    await $fetch(room ? `/api/hospital/rooms/${room.id}` : '/api/hospital/rooms', {
      method: room ? 'PATCH' : 'POST',
      credentials: 'include',
      body: {
        name,
        is_place: roomIsPlace.value,
        is_consultation: roomIsConsultation.value,
        color: roomIsPlace.value ? roomColor.value : null,
      },
    })
    roomDialogVisible.value = false
    await load()
    toast.success(room ? 'Chambre modifiée.' : `Chambre « ${name} » ajoutée.`)
  } catch (cause) {
    roomError.value = messageFromError(
      cause,
      room ? 'Impossible de modifier la chambre.' : 'Impossible d’ajouter la chambre.',
    )
  } finally {
    busy.value = false
  }
}

async function deleteRoom(room: HospitalRoom) {
  if (
    !(await confirm(
      `Supprimer la chambre « ${room.name} » et ses ${room.beds.length} lit(s) ?`,
    ))
  )
    return
  void run(
    () =>
      $fetch(`/api/hospital/rooms/${room.id}`, {
        method: 'DELETE',
        credentials: 'include',
      }),
    'Chambre supprimée.',
    'Impossible de supprimer la chambre.',
  )
}

function addBed(room: HospitalRoom) {
  void run(
    () =>
      $fetch(`/api/hospital/rooms/${room.id}/beds`, {
        method: 'POST',
        credentials: 'include',
      }),
    `Lit ajouté à « ${room.name} ».`,
    'Impossible d’ajouter le lit.',
  )
}

function openBedDialog(bed: HospitalBed) {
  renamedBed.value = bed
  bedLabel.value = bed.label
  bedIsPlace.value = bed.is_place
  bedIsConsultation.value = bed.is_consultation
  bedColor.value = bed.is_place ? bed.color : null
  bedError.value = ''
  bedDialogVisible.value = true
}

function toggleBedColor(event: Event) {
  bedColor.value = (event.target as HTMLInputElement).checked
    ? (bedColor.value ?? '#46996d')
    : null
}

async function saveBedLabel() {
  const bed = renamedBed.value
  const label = bedLabel.value.trim()
  if (!bed) return
  if (!label) {
    bedError.value = 'Le nom du lit est obligatoire.'
    return
  }
  if (
    label === bed.label &&
    bedIsPlace.value === bed.is_place &&
    bedIsConsultation.value === bed.is_consultation &&
    (bedIsPlace.value ? bedColor.value : null) === bed.color
  ) {
    bedDialogVisible.value = false
    return
  }
  if (busy.value) return
  busy.value = true
  bedError.value = ''
  try {
    await $fetch(`/api/hospital/beds/${bed.id}`, {
      method: 'PATCH',
      credentials: 'include',
      body: {
        label,
        is_place: bedIsPlace.value,
        is_consultation: bedIsConsultation.value,
        color: bedIsPlace.value ? bedColor.value : null,
      },
    })
    bedDialogVisible.value = false
    await load()
    toast.success('Lit modifié.')
  } catch (cause) {
    bedError.value = messageFromError(cause, 'Impossible de modifier le lit.')
  } finally {
    busy.value = false
  }
}

async function deleteBed(room: HospitalRoom, bed: HospitalBed) {
  if (!(await confirm(`Supprimer le ${bed.label} de « ${room.name} » ?`))) return
  void run(
    () =>
      $fetch(`/api/hospital/beds/${bed.id}`, {
        method: 'DELETE',
        credentials: 'include',
      }),
    'Lit supprimé.',
    'Impossible de supprimer le lit.',
  )
}

// --- Patients ---

function openPatientDialog(bed: HospitalBed) {
  editingBed.value = bed
  formError.value = ''
  form.patient_name = bed.patient_name ?? ''
  form.assigned_by = bed.assigned_by ?? ''
  selectedDoctors.value = bed.assigned_by
    ? bed.assigned_by.split(/\s*,\s*/).filter(Boolean)
    : []
  form.accident = bed.accident
  form.arrival_date = bed.arrival_date ?? today()
  form.police_status = bed.police_status
  const known = !bed.reason || reasons.value.some((reason) => reason.name === bed.reason)
  reasonChoice.value = known ? bed.reason : OTHER_REASON
  otherReason.value = known ? '' : bed.reason
  patientDialogVisible.value = true
}

function closePatientDialog() {
  if (saving.value) return
  patientDialogVisible.value = false
}

async function savePatient() {
  const bed = editingBed.value
  if (!bed || saving.value) return
  form.assigned_by = selectedDoctors.value.join(', ')
  if (!form.patient_name.trim()) {
    formError.value = 'Le nom du patient est obligatoire.'
    return
  }
  if (!form.arrival_date) {
    formError.value = 'La date d’arrivée est obligatoire.'
    return
  }
  const reason =
    reasonChoice.value === OTHER_REASON ? otherReason.value.trim() : reasonChoice.value
  if (reasonChoice.value === OTHER_REASON && !reason) {
    formError.value = 'Saisissez la raison, ou choisissez-en une dans la liste.'
    return
  }
  saving.value = true
  formError.value = ''
  const wasFree = !bed.patient_name
  try {
    await $fetch(`/api/hospital/beds/${bed.id}/patient`, {
      method: 'PUT',
      credentials: 'include',
      body: { ...form, reason },
    })
    patientDialogVisible.value = false
    await load()
    toast.success(wasFree ? 'Patient affecté au lit.' : 'Fiche du patient mise à jour.')
  } catch (cause) {
    formError.value = messageFromError(cause, 'Impossible d’enregistrer ce patient.')
  } finally {
    saving.value = false
  }
}

/** Soins : faits ou non. Forces de l'ordre : passe à l'état suivant (Non → À prévenir → Prévenues). */
function toggleFlag(bed: HospitalBed, field: 'care_done' | 'police_status') {
  const index = POLICE_STATUSES.findIndex((status) => status.value === bed.police_status)
  const body =
    field === 'care_done'
      ? { care_done: !bed.care_done }
      : {
          police_status: POLICE_STATUSES[(index + 1) % POLICE_STATUSES.length]!.value,
        }
  void run(
    () =>
      $fetch(`/api/hospital/beds/${bed.id}/flags`, {
        method: 'PATCH',
        credentials: 'include',
        body,
      }),
    'Lit mis à jour.',
    'Impossible de mettre à jour ce lit.',
  )
}

async function releaseBed(bed: HospitalBed) {
  if (!(await confirm(`Libérer le ${bed.label} occupé par « ${bed.patient_name} » ?`)))
    return
  void run(
    () =>
      $fetch(`/api/hospital/beds/${bed.id}/patient`, {
        method: 'DELETE',
        credentials: 'include',
      }),
    'Lit libéré.',
    'Impossible de libérer ce lit.',
  )
}

// --- Raisons proposées ---

async function addReason() {
  const name = newReasonName.value.trim()
  if (!name) {
    reasonError.value = 'Saisissez une raison.'
    return
  }
  reasonError.value = ''
  const done = await run(
    () =>
      $fetch('/api/hospital/bed-reasons', {
        method: 'POST',
        credentials: 'include',
        body: { name },
      }),
    `Raison « ${name} » ajoutée.`,
    'Impossible d’ajouter la raison.',
  )
  if (done) newReasonName.value = ''
}

function deleteReason(reason: BedReason) {
  void run(
    () =>
      $fetch(`/api/hospital/bed-reasons/${reason.id}`, {
        method: 'DELETE',
        credentials: 'include',
      }),
    'Raison supprimée.',
    'Impossible de supprimer la raison.',
  )
}
</script>

<template>
  <div class="rooms">
    <!-- Compteurs dans le header commun, seulement quand l'onglet Chambres est ouvert. -->
    <AppHeaderResources v-if="active">
      <div
        class="hospital-header"
        data-tour="hospital-rooms-counts"
        aria-label="Résumé des chambres"
      >
        <span class="hospital-header__chip"
          ><Icon name="lucide:door-closed" size="12" /><strong>{{ rooms.length }}</strong>
          chambre{{ rooms.length > 1 ? 's' : '' }}</span
        >
        <span class="hospital-header__chip"
          ><Icon name="lucide:bed-double" size="12" /><strong>{{ occupiedCount }}</strong
          >/ {{ bedCount }} lit{{ bedCount > 1 ? 's' : '' }} occupé{{
            occupiedCount > 1 ? 's' : ''
          }}</span
        >
      </div>
    </AppHeaderResources>

    <div class="rooms__toolbar">
      <p class="rooms__intro">Occupation des chambres de l’hôpital, en direct.</p>
      <div v-if="canManage && !spectator" class="rooms__manage">
        <button
          type="button"
          class="rooms-button"
          data-tour="hospital-reasons"
          @click="
            () => {
              reasonError = ''
              reasonsDialogVisible = true
            }
          "
        >
          <Icon name="lucide:list" size="14" /> Raisons
        </button>
        <button
          type="button"
          class="rooms-button rooms-button--primary"
          data-tour="hospital-add-room"
          @click="openRoomDialog()"
        >
          <Icon name="lucide:plus" size="15" /> Ajouter une chambre
        </button>
      </div>
    </div>

    <div v-if="loadError" class="rooms__error" role="alert">
      <Icon name="lucide:circle-alert" size="16" /><span>{{ loadError }}</span>
    </div>

    <section
      v-for="room in shownRooms"
      :key="room.id"
      class="room"
      data-tour="hospital-room"
      :aria-labelledby="`room-title-${room.id}`"
    >
      <header class="room__head">
        <h3 :id="`room-title-${room.id}`">
          <Icon name="lucide:door-closed" size="16" /> {{ room.name }}
        </h3>
        <span class="room__occupancy"
          >{{ occupied(room) }} / {{ room.beds.length }} occupé{{
            occupied(room) > 1 ? 's' : ''
          }}</span
        >
        <div
          v-if="canManage && !spectator"
          class="room__actions"
          data-tour="hospital-room-actions"
        >
          <button
            type="button"
            class="rooms-button"
            :disabled="busy"
            @click="addBed(room)"
          >
            <Icon name="lucide:plus" size="13" /> Lit
          </button>
          <button
            type="button"
            class="rooms-button"
            :disabled="busy"
            @click="openRoomDialog(room)"
          >
            <Icon name="lucide:pencil" size="13" /> Modifier
          </button>
          <button
            type="button"
            class="rooms-button rooms-button--danger"
            :disabled="busy"
            aria-label="Supprimer la chambre"
            title="Supprimer la chambre"
            @click="deleteRoom(room)"
          >
            <Icon name="lucide:trash-2" size="13" />
          </button>
        </div>
      </header>

      <div v-if="room.beds.length" class="room__beds">
        <article
          v-for="bed in room.beds"
          :key="bed.id"
          class="bed"
          :class="bed.patient_name ? 'bed--occupied' : 'bed--free'"
          :data-tour="bed.patient_name ? 'hospital-bed-occupied' : undefined"
        >
          <header class="bed__head">
            <span class="bed__label">
              <Icon name="lucide:bed-single" size="13" /> {{ bed.label }}
              <button
                v-if="canManage && !spectator"
                type="button"
                class="bed__rename"
                data-tour="hospital-bed-rename"
                :disabled="busy"
                :aria-label="`Modifier le ${bed.label}`"
                title="Modifier le lit"
                @click="openBedDialog(bed)"
              >
                <Icon name="lucide:pencil" size="11" />
              </button>
            </span>
            <time
              v-if="bed.arrival_date"
              :datetime="bed.arrival_date"
              title="Date d’arrivée"
              >{{ formatDate(bed.arrival_date) }}</time
            >
            <span v-else class="bed__free">Libre</span>
          </header>

          <template v-if="bed.patient_name">
            <h4 class="bed__patient">{{ bed.patient_name }}</h4>
            <span
              v-if="bed.reason"
              class="bed__reason"
              :style="{ '--reason-color': reasonColor(bed.reason) }"
              >{{ bed.reason }}</span
            >
            <span v-else class="bed__reason bed__reason--none">Raison non précisée</span>
            <span v-if="bed.assigned_by" class="bed__doctors">
              <Icon name="lucide:stethoscope" size="12" />
              Médecin(s) : {{ assignedDoctorsLabel(bed.assigned_by) }}
            </span>

            <dl class="bed__rows" data-tour="hospital-bed-flags">
              <dt><Icon name="lucide:siren" size="12" /> Accident</dt>
              <dd class="bed__text">{{ bed.accident || '—' }}</dd>

              <dt><Icon name="lucide:heart-pulse" size="12" /> Soins</dt>
              <dd>
                <button
                  v-if="canAdmit"
                  type="button"
                  class="bed__badge bed__toggle"
                  :class="bed.care_done ? 'is-ok' : 'is-ko'"
                  :aria-pressed="bed.care_done"
                  :disabled="busy"
                  title="Cliquer pour changer"
                  @click="toggleFlag(bed, 'care_done')"
                >
                  <Icon
                    :name="bed.care_done ? 'lucide:circle-check' : 'lucide:circle-dashed'"
                    size="12"
                  />
                  {{ bed.care_done ? 'Faits' : 'Non faits' }}
                </button>
                <span
                  v-else
                  class="bed__badge"
                  :class="bed.care_done ? 'is-ok' : 'is-ko'"
                >
                  <Icon
                    :name="bed.care_done ? 'lucide:circle-check' : 'lucide:circle-dashed'"
                    size="12"
                  />
                  {{ bed.care_done ? 'Faits' : 'Non faits' }}
                </span>
              </dd>

              <dt><Icon name="lucide:shield-alert" size="12" /> Forces de l’ordre</dt>
              <dd>
                <button
                  v-if="canAdmit"
                  type="button"
                  class="bed__badge bed__toggle"
                  :class="policeStatus(bed.police_status).tone"
                  :disabled="busy"
                  title="Cliquer pour passer à l’état suivant : Non, À prévenir, Prévenues"
                  @click="toggleFlag(bed, 'police_status')"
                >
                  <Icon :name="policeStatus(bed.police_status).icon" size="12" />
                  {{ policeStatus(bed.police_status).label }}
                </button>
                <span
                  v-else
                  class="bed__badge"
                  :class="policeStatus(bed.police_status).tone"
                >
                  <Icon :name="policeStatus(bed.police_status).icon" size="12" />
                  {{ policeStatus(bed.police_status).label }}
                </span>
              </dd>
            </dl>

            <footer v-if="canAdmit" class="bed__actions" data-tour="hospital-bed-actions">
              <button
                type="button"
                class="rooms-button"
                :disabled="busy"
                @click="openPatientDialog(bed)"
              >
                <Icon name="lucide:pencil" size="13" /> Modifier
              </button>
              <button
                type="button"
                class="rooms-button rooms-button--danger"
                :disabled="busy"
                @click="releaseBed(bed)"
              >
                <Icon name="lucide:log-out" size="13" /> Libérer
              </button>
            </footer>
          </template>

          <template v-else>
            <p class="bed__empty">Aucun patient</p>
            <footer v-if="canAdmit" class="bed__actions">
              <button
                type="button"
                class="rooms-button rooms-button--primary"
                data-tour="hospital-bed-assign"
                :disabled="busy"
                @click="openPatientDialog(bed)"
              >
                <Icon name="lucide:user-plus" size="14" /> Affecter un patient
              </button>
              <button
                v-if="canManage"
                type="button"
                class="rooms-button rooms-button--danger bed__delete"
                :disabled="busy"
                aria-label="Supprimer le lit"
                title="Supprimer le lit"
                @click="deleteBed(room, bed)"
              >
                <Icon name="lucide:trash-2" size="13" />
              </button>
            </footer>
          </template>
        </article>
      </div>
      <p v-else class="room__empty">Aucun lit dans cette chambre.</p>
    </section>

    <div v-if="loaded && !loadError && !rooms.length" class="rooms__empty">
      <Icon name="lucide:bed-double" size="21" />
      <p>
        {{
          canManage && !spectator
            ? 'Aucune chambre. Ajoutez la première chambre ci-dessus.'
            : 'Aucune chambre n’est encore configurée.'
        }}
      </p>
    </div>

    <ConfirmDialog
      v-model:visible="patientDialogVisible"
      :title="editingBed?.patient_name ? 'Modifier le patient' : 'Affecter un patient'"
      :message="
        editingBed
          ? `${editingBedRoomName} - ${editingBed.label}`
          : 'Informations du patient'
      "
      :icon="editingBed?.patient_name ? 'lucide:pencil' : 'lucide:user-plus'"
      :busy="saving"
      :close-on-confirm="false"
      :confirm-label="editingBed?.patient_name ? 'Enregistrer' : 'Affecter'"
      cancel-label="Annuler"
      @confirm="savePatient"
    >
      <template #content>
        <!-- patient dialog content -->
        <div class="rooms-form">
          <label>
            <span class="rooms-form__label">Patient <i aria-hidden="true">*</i></span>
            <input
              v-model="form.patient_name"
              type="text"
              maxlength="120"
              placeholder="Nom et prénom"
              required
            />
          </label>
          <label>
            <span class="rooms-form__label"
              >Date d’arrivée <i aria-hidden="true">*</i></span
            >
            <input v-model="form.arrival_date" type="date" required />
          </label>
          <div
            ref="doctorSelect"
            class="rooms-form__wide doctor-select"
            :class="{ 'is-open': doctorSelectOpen }"
          >
            <span class="doctor-select__label">Médecin(s) ayant affecté le patient</span>
            <div
              class="doctor-select__control"
              role="combobox"
              tabindex="0"
              aria-haspopup="listbox"
              :aria-expanded="doctorSelectOpen"
              @click="toggleDoctorSelect"
              @keydown.enter.prevent="toggleDoctorSelect"
              @keydown.space.prevent="toggleDoctorSelect"
              @keydown.down.prevent="openDoctorSelect"
            >
              <span v-if="!selectedDoctors.length" class="doctor-select__placeholder">
                Sélectionner un ou plusieurs médecins
              </span>
              <span
                v-for="value in selectedDoctors"
                :key="value"
                class="doctor-select__chip"
                :class="{ 'is-lses': value === LSES }"
                :style="{
                  '--chip':
                    doctorOptions.find((option) => option.value === value)?.color ??
                    undefined,
                }"
              >
                {{ doctorChipLabel(value) }}
                <button
                  type="button"
                  :aria-label="`Retirer ${value}`"
                  @click.stop="toggleDoctor(value)"
                >
                  <Icon name="lucide:x" size="11" />
                </button>
              </span>
              <Icon name="lucide:chevron-down" size="15" class="doctor-select__chevron" />
            </div>
            <div v-if="doctorSelectOpen" class="doctor-select__panel">
              <input
                ref="doctorSearchInput"
                v-model="doctorSearch"
                type="search"
                class="doctor-select__search"
                placeholder="Rechercher un médecin…"
                aria-label="Rechercher un médecin"
                @keydown.escape.stop.prevent="doctorSelectOpen = false"
              />
              <ul role="listbox" aria-multiselectable="true">
                <li
                  v-for="option in filteredDoctors"
                  :key="option.value"
                  role="option"
                  :aria-selected="selectedDoctors.includes(option.value)"
                  :class="{
                    'is-selected': selectedDoctors.includes(option.value),
                    'is-extra': option.value === LSES,
                  }"
                  @click="toggleDoctor(option.value)"
                >
                  <span
                    class="doctor-select__dot"
                    :class="{ 'is-lses': option.value === LSES }"
                    :style="{ background: option.color ?? 'var(--dp-text-dim)' }"
                  ></span>
                  <span>{{ option.label }}</span>
                  <small v-if="option.grade" class="doctor-select__grade">{{
                    option.grade
                  }}</small>
                  <Icon
                    v-if="selectedDoctors.includes(option.value)"
                    name="lucide:check"
                    size="14"
                    class="doctor-select__check"
                  />
                </li>
                <li v-if="!filteredDoctors.length" class="doctor-select__empty">
                  Aucun médecin trouvé.
                </li>
              </ul>
            </div>
          </div>
          <label class="rooms-form__wide">
            <span class="rooms-form__label">Accident</span>
            <input
              v-model="form.accident"
              type="text"
              maxlength="200"
              placeholder="Ex. chute à moto, blessure par balle…"
            />
          </label>
          <label :class="{ 'rooms-form__wide': reasonChoice !== OTHER_REASON }">
            <span class="rooms-form__label">Raison de la présence</span>
            <select v-model="reasonChoice">
              <option value="">Non précisée</option>
              <option v-for="reason in reasons" :key="reason.id" :value="reason.name">
                {{ reason.name }}
              </option>
              <option :value="OTHER_REASON">Autre…</option>
            </select>
          </label>
          <label v-if="reasonChoice === OTHER_REASON">
            <span class="rooms-form__label">Autre raison</span>
            <input
              v-model="otherReason"
              type="text"
              maxlength="64"
              placeholder="Saisir la raison"
              required
            />
          </label>
          <fieldset class="rooms-form__wide rooms-form__choices">
            <legend>Forces de l’ordre</legend>
            <div class="rooms-form__segmented">
              <label
                v-for="status in POLICE_STATUSES"
                :key="status.value"
                :class="{ 'is-selected': form.police_status === status.value }"
              >
                <input
                  v-model="form.police_status"
                  type="radio"
                  name="police-status"
                  :value="status.value"
                />
                <Icon :name="status.icon" size="13" /> {{ status.label }}
              </label>
            </div>
          </fieldset>
        </div>

        <p v-if="formError" class="rooms__error" role="alert">
          <Icon name="lucide:circle-alert" size="16" />
          <span>{{ formError }}</span>
        </p>
      </template>
    </ConfirmDialog>

    <ConfirmDialog
      v-model:visible="bedDialogVisible"
      title="Modifier le lit"
      message="Mettez à jour les informations de ce lit."
      icon="lucide:pencil"
      :busy="busy"
      :close-on-confirm="false"
      confirm-label="Enregistrer"
      cancel-label="Annuler"
      @confirm="saveBedLabel"
    >
      <template #content>
        <div class="rooms-form">
          <div class="rooms-form__intro rooms-form__wide">
            <span class="rooms-form__eyebrow">Configuration</span>
            <span class="rooms-form__hint"
              >Le nom sera utilisé dans les listes et les affectations du Dispatch.</span
            >
          </div>
          <label class="rooms-form__wide"
            >Nom du lit
            <input
              v-model="bedLabel"
              type="text"
              maxlength="32"
              placeholder="Ex. Lit 1, Lit fenêtre…"
              required
            />
          </label>
          <label class="rooms-check">
            <input v-model="bedIsPlace" type="checkbox" />
            <span
              >Lieu d’intervention
              <small
                >Proposé dans les lieux du Dispatch : « {{ renamedBedRoomName }} -
                {{ bedLabel.trim() || renamedBed?.label }} »</small
              ></span
            >
          </label>
          <label class="rooms-check">
            <input v-model="bedIsConsultation" type="checkbox" />
            <span>Lieu de consultation</span>
          </label>
          <div v-if="bedIsPlace" class="rooms-color-field rooms-form__wide">
            <label class="rooms-color-field__check">
              <input
                type="checkbox"
                :checked="Boolean(bedColor)"
                @change="toggleBedColor"
              />
              Couleur
            </label>
            <input
              v-if="bedColor"
              v-model="bedColor"
              type="color"
              aria-label="Couleur du lieu d'intervention"
            />
          </div>
        </div>
        <p v-if="bedError" class="rooms__error" role="alert">
          <Icon name="lucide:circle-alert" size="16" />
          <span>{{ bedError }}</span>
        </p>
      </template>
    </ConfirmDialog>

    <ConfirmDialog
      v-model:visible="roomDialogVisible"
      :title="editingRoom ? 'Modifier la chambre' : 'Ajouter une chambre'"
      :message="
        editingRoom
          ? 'Mettez à jour les informations de cette chambre.'
          : 'Renseignez les informations de la nouvelle chambre.'
      "
      :icon="editingRoom ? 'lucide:pencil' : 'lucide:plus'"
      :busy="busy"
      :close-on-confirm="false"
      :confirm-label="editingRoom ? 'Enregistrer' : 'Ajouter'"
      cancel-label="Annuler"
      @confirm="saveRoom"
    >
      <template #content>
        <div class="rooms-form">
          <div class="rooms-form__intro rooms-form__wide">
            <span class="rooms-form__eyebrow">Configuration</span>
            <span class="rooms-form__hint"
              >Le nom sera utilisé dans les listes et les affectations du Dispatch.</span
            >
          </div>
          <label class="rooms-form__wide"
            >Nom de la chambre
            <input
              v-model="roomName"
              type="text"
              maxlength="64"
              placeholder="Ex. Chambre 1, Soins intensifs…"
              required
            />
          </label>
          <label class="rooms-check">
            <input v-model="roomIsPlace" type="checkbox" />
            <span
              >Lieu d’intervention
              <small>Proposée dans les lieux du Dispatch</small></span
            >
          </label>
          <label class="rooms-check">
            <input v-model="roomIsConsultation" type="checkbox" />
            <span>Lieu de consultation</span>
          </label>
          <div v-if="roomIsPlace" class="rooms-color-field rooms-form__wide">
            <label class="rooms-color-field__check">
              <input
                type="checkbox"
                :checked="Boolean(roomColor)"
                @change="toggleRoomColor"
              />
              Couleur
            </label>
            <input
              v-if="roomColor"
              v-model="roomColor"
              type="color"
              aria-label="Couleur du lieu d'intervention"
            />
          </div>
        </div>
        <p v-if="roomError" class="rooms__error" role="alert">
          {{ roomError }}
        </p>
      </template>
    </ConfirmDialog>

    <ConfirmDialog
      v-model:visible="reasonsDialogVisible"
      title="Raisons proposées"
      message="Gérez les raisons disponibles lors de l’affectation d’un patient."
      icon="lucide:list"
      :busy="busy"
      :close-on-confirm="false"
      confirm-label="Fermer"
      cancel-label="Annuler"
      @confirm="reasonsDialogVisible = false"
    >
      <template #content>
        <div class="reasons-content">
          <div class="reasons-content__intro">
            <span class="rooms-form__eyebrow">Liste des raisons</span>
            <span class="rooms-form__hint"
              >Ajoutez ou retirez les raisons proposées lors de l’affectation d’un
              patient.</span
            >
          </div>
          <p class="rooms-dialog__hint">
            Proposées à l’affectation d’un patient. On peut toujours saisir une autre
            raison.
          </p>
          <form class="rooms__add" @submit.prevent="addReason">
            <input
              v-model="newReasonName"
              type="text"
              maxlength="64"
              placeholder="Nouvelle raison"
              aria-label="Nouvelle raison"
            />
            <button
              type="submit"
              class="rooms-button rooms-button--primary"
              :disabled="busy"
            >
              <Icon name="lucide:plus" size="15" /> Ajouter
            </button>
          </form>
          <p v-if="reasonError" class="rooms__error" role="alert">
            <Icon name="lucide:circle-alert" size="16" /><span>{{ reasonError }}</span>
          </p>
          <ul v-if="reasons.length" class="rooms__reasons">
            <li
              v-for="reason in reasons"
              :key="reason.id"
              :style="{ '--reason-color': reasonColor(reason.name) }"
            >
              <span
                class="bed__reason"
                :style="{ '--reason-color': reasonColor(reason.name) }"
                >{{ reason.name }}</span
              >
              <div class="reason-actions">
                <label
                  class="reason-color"
                  :aria-label="`Couleur de la raison ${reason.name}`"
                  :title="`Modifier la couleur de ${reason.name}`"
                >
                  <input
                    type="color"
                    :value="reasonColor(reason.name)"
                    @change="
                      setReasonColor(reason, ($event.target as HTMLInputElement).value)
                    "
                  />
                </label>
                <button
                  type="button"
                  class="rooms-button rooms-button--danger"
                  :disabled="busy"
                  :aria-label="`Supprimer la raison ${reason.name}`"
                  @click="deleteReason(reason)"
                >
                  <Icon name="lucide:trash-2" size="13" />
                </button>
              </div>
            </li>
          </ul>
          <p v-else class="rooms-dialog__hint">Aucune raison pour l’instant.</p>
        </div>
      </template>
    </ConfirmDialog>

    <ConfirmDialog
      v-model:visible="confirmVisible"
      title="Confirmation"
      :message="confirmMessage"
      @confirm="onConfirm"
      @cancel="onCancel"
    />
  </div>
</template>

<style scoped>
.rooms {
  display: grid;
  gap: 16px;
}
.rooms__toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}
.rooms__counts,
.rooms__manage {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}
.rooms__count {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  padding: 8px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  color: var(--dp-text-2);
  background: var(--dp-panel-2);
  font-size: 11px;
}
.rooms__count :deep(svg) {
  color: var(--dp-accent);
}
.rooms__count strong {
  color: var(--dp-text);
  font-size: 14px;
  font-variant-numeric: tabular-nums;
}
.rooms__add {
  display: flex;
  gap: 8px;
}
.reasons-content {
  display: grid;
  gap: 18px;
  padding: 24px;
  background:
    radial-gradient(
      circle at 100% 0,
      color-mix(in srgb, var(--dp-accent) 9%, transparent),
      transparent 38%
    ),
    var(--dp-panel);
}
.reasons-content__intro {
  display: grid;
  gap: 4px;
  padding: 4px 0 16px;
  border-bottom: 1px solid color-mix(in srgb, var(--dp-accent) 22%, var(--dp-line));
}
.reasons-content .rooms-dialog__hint {
  display: none;
}
.reasons-content .rooms__add input {
  flex: 1;
  min-width: 0;
  min-height: 40px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  box-shadow: inset 0 1px 0 color-mix(in srgb, white 5%, transparent);
  padding: 0 11px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 12px;
}
.reasons-content .rooms__add input:focus-visible {
  border-color: var(--dp-accent-line);
  outline: 2px solid color-mix(in srgb, var(--dp-accent) 24%, transparent);
  outline-offset: 1px;
}
.reasons-content .rooms__reasons {
  max-height: 260px;
  overflow: auto;
  padding-right: 2px;
}
.rooms__add input {
  min-width: 0;
  min-height: 40px;
  flex: 1 1 180px;
  padding: 0 11px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 12px;
}
.rooms__add input:focus-visible {
  border-color: var(--dp-accent-line);
  outline: 2px solid color-mix(in srgb, var(--dp-accent) 24%, transparent);
  outline-offset: 1px;
}

.room {
  padding: 14px;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background: var(--dp-panel-2);
}
.room__head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px 12px;
  margin-bottom: 12px;
}
.room__head h3 {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  margin: 0;
  color: var(--dp-text);
  font-size: 15px;
}
.room__head h3 :deep(svg) {
  color: var(--dp-accent);
}
.room__occupancy {
  padding: 3px 9px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  color: var(--dp-text-2);
  font-size: 10px;
  font-variant-numeric: tabular-nums;
}
.room__actions {
  display: flex;
  gap: 6px;
  margin-left: auto;
}
.room__empty {
  margin: 0;
  color: var(--dp-text-dim);
  font-size: 12px;
}
.room__beds {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 250px), 1fr));
  align-items: start;
  gap: 12px;
}

/* Lit : même allure qu'une cellule de la morgue, angles droits et tête de lit en haut. */
.bed {
  position: relative;
  display: grid;
  gap: 10px;
  min-width: 0;
  padding: 18px 14px 14px;
  border: 1px solid var(--dp-line);
  border-top: 4px solid var(--dp-accent);
  border-radius: 6px;
  background:
    linear-gradient(180deg, var(--dp-accent-soft), transparent 46%), var(--dp-panel);
}
.bed::before {
  content: '';
  position: absolute;
  top: 7px;
  left: 50%;
  width: 42px;
  height: 4px;
  transform: translateX(-50%);
  border-radius: 2px;
  background: color-mix(in srgb, var(--dp-accent) 55%, transparent);
}
.bed--free {
  border-style: dashed;
  border-top-style: solid;
  border-top-color: var(--dp-line-strong);
  background: var(--dp-panel);
}
.bed--free::before {
  background: var(--dp-line-strong);
}
.bed__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.bed__label {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  color: var(--dp-accent);
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.04em;
  text-transform: uppercase;
}
.bed--free .bed__label {
  color: var(--dp-text-dim);
}
.bed__rename {
  display: inline-grid;
  width: 20px;
  height: 20px;
  place-items: center;
  padding: 0;
  border: 1px solid transparent;
  border-radius: 6px;
  color: var(--dp-text-dim);
  background: transparent;
  cursor: pointer;
}
.bed__rename:hover:not(:disabled) {
  border-color: var(--dp-line-strong);
  color: var(--dp-text);
  background: var(--dp-panel-3);
}
.bed__rename:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 1px;
}
.bed__rename:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}
.bed__head time {
  color: var(--dp-text);
  font-size: 12px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
}
.bed__free {
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 700;
  text-transform: uppercase;
}
.bed__patient {
  margin: 0;
  overflow-wrap: anywhere;
  color: var(--dp-text);
  font-size: 14px;
  font-weight: 700;
}
.bed__reason {
  justify-self: start;
  max-width: 100%;
  overflow: hidden;
  padding: 3px 9px;
  border: 1px solid color-mix(in srgb, var(--reason-color) 55%, transparent);
  border-radius: 999px;
  color: var(--reason-color);
  background: color-mix(in srgb, var(--reason-color) 16%, transparent);
  font-size: 10px;
  font-weight: 700;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.bed__reason--none {
  border-color: var(--dp-line);
  color: var(--dp-text-dim);
  background: transparent;
  font-weight: 500;
}
.bed__doctors {
  display: flex;
  align-items: center;
  gap: 5px;
  margin-top: 7px;
  color: var(--dp-text-2);
  font-size: 11px;
  font-weight: 600;
}
.bed__empty {
  margin: 0;
  color: var(--dp-text-dim);
  font-size: 12px;
  font-style: italic;
}

/* Une ligne par information : libellé à gauche, valeur à droite, toutes alignées. */
.bed__rows {
  display: grid;
  grid-template-columns: max-content minmax(0, 1fr);
  align-items: center;
  gap: 7px 12px;
  margin: 0;
  padding: 10px 0;
  border-top: 1px solid var(--dp-line);
  border-bottom: 1px solid var(--dp-line);
}
.bed__rows dt {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  color: var(--dp-text-dim);
  font-size: 9px;
  font-weight: 700;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.bed__rows dd {
  display: flex;
  min-width: 0;
  min-height: 26px;
  align-items: center;
  margin: 0;
  overflow-wrap: anywhere;
  color: var(--dp-text-2);
  font-size: 11px;
}
.bed__badge {
  display: inline-flex;
  min-height: 24px;
  align-items: center;
  gap: 5px;
  padding: 0 8px;
  border: 1px solid var(--dp-line);
  border-radius: 6px;
  background: transparent;
  font: inherit;
  font-size: 10px;
  font-weight: 600;
}
.bed__badge.is-ok {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.bed__badge.is-ko {
  border-color: var(--dp-danger-line);
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}
.bed__badge.is-warn {
  border-color: var(--dp-warn-line);
  color: var(--dp-warn);
  background: var(--dp-warn-soft);
}
.bed__badge.is-muted {
  color: var(--dp-text-dim);
}
.bed__toggle {
  cursor: pointer;
  transition:
    filter 0.16s ease,
    border-color 0.16s ease;
}
.bed__toggle:hover:not(:disabled) {
  filter: brightness(1.2);
  border-color: var(--dp-line-strong);
}
.bed__toggle:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}
.bed__toggle:disabled {
  cursor: wait;
}

/* Boutons de même largeur sur une seule ligne. */
.bed__actions {
  display: grid;
  grid-auto-columns: minmax(0, 1fr);
  grid-auto-flow: column;
  gap: 6px;
}
.bed__actions .rooms-button {
  min-width: 0;
  padding: 0 6px;
}
.bed--free .bed__actions {
  grid-template-columns: minmax(0, 1fr);
  grid-auto-columns: 34px;
}

.rooms-button {
  display: inline-flex;
  min-height: 32px;
  align-items: center;
  justify-content: center;
  gap: 6px;
  padding: 0 10px;
  border: 1px solid var(--dp-line);
  border-radius: 8px;
  color: var(--dp-text-2);
  background: transparent;
  font: inherit;
  font-size: 10px;
  font-weight: 650;
  cursor: pointer;
  white-space: nowrap;
  transition:
    background 0.16s ease,
    border-color 0.16s ease,
    color 0.16s ease;
}
.rooms-button:hover:not(:disabled) {
  border-color: var(--dp-line-strong);
  color: var(--dp-text);
  background: var(--dp-panel-3);
}
.rooms-button:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}
.rooms-button:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}
.rooms-button--primary {
  border-color: transparent;
  color: color-mix(in srgb, var(--dp-accent) 15%, var(--dp-on-accent));
  background: var(--dp-accent);
}
.rooms-button--primary:hover:not(:disabled) {
  filter: brightness(1.08);
  color: color-mix(in srgb, var(--dp-accent) 15%, var(--dp-on-accent));
  background: var(--dp-accent);
}
.rooms-button--danger {
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}
.rooms__toolbar .rooms-button {
  min-height: 40px;
  padding: 0 14px;
  font-size: 11px;
}

.rooms__empty {
  display: grid;
  min-height: 170px;
  justify-items: center;
  align-content: center;
  gap: 9px;
  padding: 24px;
  border: 1px dashed var(--dp-line-strong);
  border-radius: 14px;
  color: var(--dp-text-dim);
  text-align: center;
  font-size: 12px;
}
.rooms__empty p {
  margin: 0;
}
.rooms__error {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0;
  padding: 10px 12px;
  border: 1px solid var(--dp-danger-line);
  border-radius: 10px;
  color: color-mix(in srgb, var(--dp-danger) 50%, var(--dp-lift));
  background: var(--dp-danger-soft);
  font-size: 12px;
}

.rooms-dialog {
  position: fixed;
  inset: 50% auto auto 50%;
  width: min(600px, calc(100vw - 28px));
  max-height: min(90dvh, 760px);
  margin: 0;
  padding: 0;
  overflow: auto;
  transform: translate(-50%, -50%);
  border: 1px solid var(--dp-line-strong);
  border-radius: 18px;
  color: var(--dp-text);
  background: var(--dp-panel);
  box-shadow: 0 24px 80px rgba(0, 0, 0, 0.55);
}
.rooms-dialog--small {
  width: min(440px, calc(100vw - 28px));
}
.rooms-dialog::backdrop {
  background: rgba(5, 8, 11, 0.76);
  backdrop-filter: blur(5px);
}
.rooms-dialog__content {
  display: grid;
  gap: 16px;
  margin: 0;
  padding: clamp(18px, 4vw, 26px);
}
.rooms-dialog__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding-bottom: 14px;
  border-bottom: 1px solid var(--dp-line);
}
.rooms-dialog__header h2 {
  margin: 0;
  font-size: 18px;
  letter-spacing: -0.02em;
}
.rooms-dialog__header small {
  color: var(--dp-text-dim);
  font-size: 13px;
  font-weight: 500;
}
.rooms-dialog__close {
  display: grid;
  width: 32px;
  height: 32px;
  place-items: center;
  border: 1px solid var(--dp-line);
  border-radius: 8px;
  color: var(--dp-text-2);
  background: transparent;
  cursor: pointer;
}
.rooms-dialog__close:hover:not(:disabled) {
  color: var(--dp-text);
  background: var(--dp-panel-3);
}
.rooms-dialog__footer {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  padding-top: 14px;
  border-top: 1px solid var(--dp-line);
}
.rooms-dialog__footer .rooms-button {
  min-height: 40px;
  padding: 0 14px;
  font-size: 11px;
}
.rooms-dialog__hint {
  margin: 0;
  color: var(--dp-text-dim);
  font-size: 11px;
}
.rooms-dialog .rooms__add .rooms-button {
  min-height: 40px;
}
.rooms__reasons {
  display: grid;
  gap: 10px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.rooms__reasons li {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  min-height: 54px;
  padding: 8px 10px 8px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background: var(--dp-panel-2);
  box-shadow: 0 8px 18px color-mix(in srgb, black 10%, transparent);
  transition:
    border-color 0.16s ease,
    transform 0.16s ease,
    background 0.16s ease;
}
.rooms__reasons li:hover {
  border-color: var(--dp-line-strong);
  background: var(--dp-panel-2);
  transform: translateY(-1px);
}
.reason-actions {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  flex: 0 0 auto;
}
.rooms__reasons .rooms-button {
  width: 30px;
  min-height: 28px;
  padding: 0;
}
.reason-color {
  display: grid;
  width: 34px;
  height: 34px;
  place-items: center;
  min-width: 34px;
  max-width: 34px;
  flex: 0 0 34px;
  border: 1px solid var(--dp-line);
  border: 2px solid color-mix(in srgb, var(--reason-color) 55%, var(--dp-line));
  border-radius: 11px;
  cursor: pointer;
  overflow: hidden;
  background: var(--dp-bg);
}
.reason-color input {
  width: 38px !important;
  height: 38px !important;
  min-width: 38px !important;
  max-width: 38px !important;
  min-height: 38px !important;
  max-height: 38px !important;
  inline-size: 38px !important;
  block-size: 38px !important;
  aspect-ratio: 1 / 1;
  padding: 0 !important;
  border: 0;
  box-sizing: border-box;
  appearance: none;
  cursor: pointer;
  background: transparent;
}
.reason-color input::-webkit-color-swatch-wrapper {
  padding: 0;
}
.reason-color input::-webkit-color-swatch {
  border: 0;
  border-radius: 8px;
}

.rooms-form {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  align-items: start;
  gap: 12px;
  padding: 22px 24px 24px;
  background: var(--dp-panel);
}
.rooms-form__intro {
  display: grid;
  gap: 4px;
  padding-bottom: 4px;
  border-bottom: 1px solid var(--dp-line);
}
.rooms-form__eyebrow {
  color: var(--dp-text);
  font-size: 12px;
  font-weight: 700;
}
.rooms-form__hint {
  color: var(--dp-text-dim);
  font-size: 11px;
  line-height: 1.45;
}
.rooms-form > label {
  display: grid;
  align-content: start;
  gap: 6px;
  color: var(--dp-text-2);
  font-size: 11px;
  font-weight: 650;
}
.rooms-form input:not([type='checkbox'], [type='radio']),
.rooms-form select {
  width: 100%;
  min-height: 40px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  padding: 0 11px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 12px;
}
.rooms-form select {
  cursor: pointer;
}
.doctor-select {
  position: relative;
  display: grid;
  gap: 6px;
}
.doctor-select__label {
  color: var(--dp-text-2);
  font-size: 11px;
  font-weight: 600;
}
.doctor-select__control {
  display: flex;
  min-height: 38px;
  flex-wrap: wrap;
  align-items: center;
  gap: 5px;
  padding: 5px 34px 5px 8px;
  border: 1px solid var(--dp-line-strong);
  border-radius: 8px;
  background: var(--dp-bg);
  cursor: pointer;
  position: relative;
}
.doctor-select__control:focus-visible,
.doctor-select.is-open .doctor-select__control {
  border-color: var(--dp-accent);
  outline: none;
}
.doctor-select__placeholder {
  padding-left: 2px;
  color: var(--dp-text-dim);
  font-size: 12px;
}
.doctor-select__chip {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 2px 4px 2px 8px;
  border: 1px solid color-mix(in srgb, var(--chip) 55%, transparent);
  border-radius: 999px;
  color: var(--dp-text);
  background: color-mix(in srgb, var(--chip) 18%, transparent);
  font-size: 11px;
  font-weight: 600;
}
/* LSES : bleu et pointillés, comme les tuiles temporaires du Dispatch. */
.doctor-select__chip.is-lses {
  border: 1px dashed var(--dp-info-line);
  color: var(--dp-info);
  background: var(--dp-info-soft);
  font-weight: 800;
  letter-spacing: 0.06em;
}
.doctor-select__dot.is-lses {
  background: var(--dp-info) !important;
}
.doctor-select__chip button {
  display: grid;
  width: 16px;
  height: 16px;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 50%;
  color: inherit;
  background: transparent;
  cursor: pointer;
}
.doctor-select__chip button:hover {
  background: color-mix(in srgb, var(--chip) 35%, transparent);
}
.doctor-select__chevron {
  position: absolute;
  top: 50%;
  right: 10px;
  color: var(--dp-text-dim);
  transform: translateY(-50%);
  transition: transform 0.15s ease;
}
.doctor-select.is-open .doctor-select__chevron {
  transform: translateY(-50%) rotate(180deg);
}
/* Dans le flux de la fenêtre (qui défile) : la liste n'est jamais coupée. */
/* Par-dessus les champs suivants le temps de choisir, au lieu de les pousser. */
.doctor-select__panel {
  position: absolute;
  z-index: 30;
  top: calc(100% + 4px);
  right: 0;
  left: 0;
  display: grid;
  gap: 6px;
  padding: 6px;
  border: 1px solid var(--dp-line-strong);
  border-radius: 10px;
  background: var(--dp-panel);
  box-shadow: 0 12px 28px rgb(0 0 0 / 0.35);
}
.doctor-select__search {
  height: 32px;
  padding: 0 9px;
  border: 1px solid var(--dp-line);
  border-radius: 7px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 12px;
}
.doctor-select__search:focus {
  border-color: var(--dp-accent);
  outline: none;
}
.doctor-select__panel ul {
  display: grid;
  gap: 2px;
  max-height: 220px;
  margin: 0;
  padding: 0;
  overflow-y: auto;
  list-style: none;
}
.doctor-select__panel li {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 7px 8px;
  border-radius: 6px;
  color: var(--dp-text);
  font-size: 12px;
  cursor: pointer;
}
.doctor-select__panel li:hover {
  background: var(--dp-bg);
}
.doctor-select__panel li.is-selected {
  background: var(--dp-accent-soft);
}
.doctor-select__check {
  margin-left: auto;
  color: var(--dp-accent);
}
.doctor-select__panel li.doctor-select__empty {
  color: var(--dp-text-dim);
  cursor: default;
}
.doctor-select__dot {
  width: 8px;
  height: 8px;
  flex: 0 0 8px;
  border-radius: 50%;
}
/* Grade à droite du nom ; LSES séparé des médecins par un trait. */
.doctor-select__grade {
  margin-left: auto;
  color: var(--dp-text-dim);
  font-size: 10px;
}
.doctor-select__grade + .doctor-select__check {
  margin-left: 6px;
}
.doctor-select__panel li.is-extra {
  margin-top: 4px;
  border-top: 1px solid var(--dp-line);
}
/* Case à cocher sur une ligne : « Lieu d'intervention », « Lieu de consultation ». */
.rooms-form > label.rooms-check {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 10px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font-size: 12px;
  cursor: pointer;
}
.rooms-form > label.rooms-check strong {
  color: var(--dp-text);
  font-size: 11px;
  font-weight: 650;
}
.rooms-check input {
  flex-shrink: 0;
  width: 16px;
  height: 16px;
  margin: 1px 0 0;
  accent-color: var(--dp-accent);
  cursor: pointer;
}
.rooms-check span {
  display: grid;
  gap: 3px;
}
.rooms-check small {
  display: none;
}
.rooms-check:has(input:focus-visible) {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}
.rooms-color-field {
  display: flex;
  align-items: center;
  gap: 10px;
  min-height: 40px;
  padding: 8px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 13px;
  box-shadow: inset 0 1px 0 color-mix(in srgb, white 5%, transparent);
  color: var(--dp-text);
  background: var(--dp-bg);
  font-size: 12px;
}
.rooms-color-field__check {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  cursor: pointer;
}
.rooms-color-field__check input {
  width: 16px;
  height: 16px;
  margin: 0;
  accent-color: var(--dp-accent);
  cursor: pointer;
}
.rooms-color-field > input[type='color'] {
  width: 34px !important;
  height: 34px !important;
  min-width: 34px !important;
  max-width: 34px !important;
  min-height: 34px !important;
  max-height: 34px !important;
  inline-size: 34px !important;
  block-size: 34px !important;
  aspect-ratio: 1 / 1;
  margin-left: auto;
  padding: 0 !important;
  border: 2px solid color-mix(in srgb, var(--dp-accent) 35%, var(--dp-line));
  border-radius: 11px;
  background: transparent;
  box-sizing: border-box;
  appearance: none;
  cursor: pointer;
}
.rooms-color-field > input[type='color']::-webkit-color-swatch-wrapper,
.admin-status-row__color input[type='color']::-webkit-color-swatch-wrapper {
  padding: 0;
}
.rooms-color-field > input[type='color']::-webkit-color-swatch,
.admin-status-row__color input[type='color']::-webkit-color-swatch {
  border: 0;
  border-radius: 8px;
}
.rooms-form__choices {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin: 0;
  padding: 0;
  border: 0;
}
.rooms-form__choices legend {
  margin-bottom: 6px;
  padding: 0;
  color: var(--dp-text-2);
  font-size: 11px;
  font-weight: 650;
}
.rooms-form__choices label {
  display: inline-flex;
  min-height: 36px;
  flex: 1 1 120px;
  align-items: center;
  justify-content: center;
  gap: 6px;
  padding: 0 12px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  color: var(--dp-text-2);
  background: var(--dp-bg);
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
}
.rooms-form__choices label.is-selected {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.rooms-form__choices input {
  position: absolute;
  opacity: 0;
  pointer-events: none;
}
.rooms-form__choices label:focus-within {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}
.rooms-form select:focus-visible,
.rooms-form input:focus-visible {
  border-color: var(--dp-accent-line);
  outline: 2px solid color-mix(in srgb, var(--dp-accent) 24%, transparent);
  outline-offset: 1px;
}
.rooms-form__wide {
  grid-column: 1 / -1;
}

.rooms-spin {
  animation: rooms-spin 1s linear infinite;
}
@keyframes rooms-spin {
  to {
    transform: rotate(360deg);
  }
}

@media (max-width: 640px) {
  .rooms-form {
    grid-template-columns: 1fr;
    padding: 18px;
  }
  .room__actions {
    margin-left: 0;
  }
  .rooms-dialog__footer {
    flex-direction: column-reverse;
  }
  .rooms-dialog__footer > button {
    width: 100%;
  }
}

/* ==========================================================================
   Refonte des chambres : cartes plates, lits sans poignée, actions discrètes.
   ========================================================================== */
.rooms__intro {
  margin: 0;
  color: var(--dp-text-dim);
  font-size: 12px;
}
.rooms__toolbar .rooms-button {
  min-height: 34px;
  border-radius: 999px;
}
.rooms__toolbar .rooms-button--primary {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.rooms__toolbar .rooms-button--primary:hover:not(:disabled) {
  filter: none;
  color: var(--dp-accent);
  background: color-mix(in srgb, var(--dp-accent) 22%, transparent);
}

.room {
  padding: 14px 16px 16px;
  border-radius: 14px;
  background: var(--dp-panel);
}
.room__head {
  margin-bottom: 12px;
}
.room__head h3 {
  font-size: 14px;
  font-weight: 750;
}
.room__occupancy {
  border: 0;
  color: var(--dp-text-2);
  background: color-mix(in srgb, var(--dp-lift) 6%, transparent);
  font-weight: 650;
}
.room__actions .rooms-button {
  min-height: 28px;
  border-color: transparent;
  border-radius: 999px;
}
.room__actions .rooms-button:hover:not(:disabled) {
  border-color: transparent;
  background: color-mix(in srgb, var(--dp-lift) 7%, transparent);
}
.room__actions .rooms-button--danger,
.bed__delete {
  width: 28px;
  padding: 0;
  border-color: transparent;
  color: var(--dp-text-dim);
  background: transparent;
}
.room__actions .rooms-button--danger:hover:not(:disabled),
.bed__actions .bed__delete:hover:not(:disabled) {
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}

/* Lit : carte arrondie ; occupé = trait vert à gauche, libre = pointillés. */
.bed {
  gap: 9px;
  padding: 12px 13px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: color-mix(in srgb, var(--dp-lift) 3%, var(--dp-panel));
}
.bed::before {
  display: none;
}
.bed--occupied {
  box-shadow: inset 3px 0 0 var(--dp-accent);
}
.bed--free {
  border-style: dashed;
  border-color: var(--dp-line-strong);
  background: transparent;
}
.bed__label {
  font-weight: 700;
}
.bed__empty {
  color: var(--dp-text-dim);
  font-style: italic;
}
.bed__actions .rooms-button {
  min-height: 30px;
  border-radius: 999px;
}
.bed--free .bed__actions {
  grid-auto-columns: 30px;
}
.bed--free .rooms-button--primary {
  border-color: transparent;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.bed--free .rooms-button--primary:hover:not(:disabled) {
  filter: none;
  color: var(--dp-accent);
  background: color-mix(in srgb, var(--dp-accent) 22%, transparent);
}
.bed__actions .bed__delete {
  width: 30px;
}
/* Formulaires des chambres : mêmes libellés et champs que le formulaire de la
   morgue ; forces de l'ordre en sélecteur segmenté. */
.rooms-form {
  gap: 14px 12px;
}
.rooms-form > label {
  gap: 7px;
}
.rooms-form__label,
.doctor-select__label,
.rooms-form__choices legend {
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.rooms-form__label i {
  color: var(--dp-danger);
  font-style: normal;
}
.doctor-select {
  gap: 7px;
}
.rooms-form__choices legend {
  margin-bottom: 7px;
}
.rooms-form input:not([type='checkbox'], [type='radio']),
.rooms-form select,
.doctor-select__control {
  min-height: 38px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  background: var(--dp-panel-2);
  transition:
    border-color 0.15s ease,
    box-shadow 0.15s ease;
}
.rooms-form input:not([type='checkbox'], [type='radio'])::placeholder {
  color: var(--dp-text-dim);
}
.rooms-form input:not([type='checkbox'], [type='radio']):hover,
.rooms-form select:hover,
.doctor-select__control:hover {
  border-color: var(--dp-line-strong);
}
.rooms-form select:focus-visible,
.rooms-form input:focus-visible,
.doctor-select__control:focus-visible,
.doctor-select.is-open .doctor-select__control {
  border-color: var(--dp-accent-line);
  outline: 0;
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--dp-accent) 16%, transparent);
}
.rooms-form select {
  --chevron: var(--dp-text-dim);
  padding-right: 30px;
  appearance: none;
  -webkit-appearance: none;
  background-image:
    linear-gradient(45deg, transparent 50%, var(--chevron) 50%),
    linear-gradient(135deg, var(--chevron) 50%, transparent 50%);
  background-position:
    calc(100% - 16px) 52%,
    calc(100% - 11px) 52%;
  background-size: 5px 5px;
  background-repeat: no-repeat;
}
.rooms-form select:hover {
  --chevron: var(--dp-accent);
}

.rooms-form__choices {
  display: block;
}
.rooms-form__segmented {
  display: flex;
  gap: 4px;
  padding: 4px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
}
.rooms-form__segmented label {
  position: relative;
  border: 0;
  background: transparent;
  display: inline-flex;
  min-height: 32px;
  flex: 1 1 0;
  align-items: center;
  justify-content: center;
  gap: 6px;
  padding: 0 10px;
  border-radius: 9px;
  color: var(--dp-text-2);
  font-size: 11px;
  font-weight: 650;
  cursor: pointer;
  transition:
    background 0.15s ease,
    color 0.15s ease;
}
.rooms-form__segmented label:hover:not(.is-selected) {
  color: var(--dp-text);
  background: color-mix(in srgb, var(--dp-lift) 6%, transparent);
}
.rooms-form__segmented label.is-selected {
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.rooms-form__segmented input {
  position: absolute;
  opacity: 0;
  pointer-events: none;
}
.rooms-form__segmented label:focus-within {
  outline: 2px solid var(--dp-accent);
  outline-offset: 1px;
}
</style>

<style>
/* Preset à fond clair : texte du motif foncé, dans sa teinte. */
:root[data-scheme='light'] .bed__reason:not(.bed__reason--none) {
  color: hsl(var(--reason-hue) 65% 30%);
}
/* Compteurs dans le header commun : mêmes pastilles que l'Agenda et la Crise. */
.hospital-header {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}
.hospital-header__chip {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  padding: 5px 11px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  color: color-mix(in srgb, var(--dp-text-2) 85%, var(--dp-text-dim));
  background: var(--dp-panel);
  font-size: 11px;
  font-weight: 600;
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}
.hospital-header__chip strong {
  color: var(--dp-text);
  font-weight: 750;
}
</style>
