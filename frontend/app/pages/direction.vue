<script setup lang="ts">
definePageMeta({ layout: 'dispatch' })
useHead({ title: 'Direction' })

interface GradePermission {
  key: string
  label: string
}

interface Grade {
  id: number
  name: string
  level: number
  color: string
  /** Couleurs pour les daltoniens ; null : automatiques. */
  color_protanopia: string | null
  color_deuteranopia: string | null
  color_tritanopia: string | null
  permissions: string[]
  is_direction: boolean
  google_sheets_info_enabled: boolean
  /** Période d'essai : en formation initiale (CDD, Interne). */
  is_trial: boolean
  /** En formation : en formation complémentaire (CDI, Résident). */
  is_training: boolean
  employees_count: number
  /** Grade de la Direction (= is_direction) : super-admin par son grade. */
  is_service_chief: boolean
}

/** Compte de l'onglet Super-admins. */
interface SuperAdminAccount {
  id: number
  name: string
  discord_username: string
  discord_avatar: string | null
  employee_name: string | null
  grade_name: string | null
  grade_color: string | null
  /** Statut du compte, donné ou retiré dans l'onglet. */
  is_super_admin: boolean
  /** Direction : super-admin par son grade, même sans le statut du compte. */
  is_service_chief: boolean
  /** Le compte connecté : son propre statut ne se change pas. */
  is_self: boolean
  /** Rôles Discord spéciaux : super-admin automatique via le .env. */
  is_dev: boolean
  is_staff_21: boolean
}

interface DirectionSuperAdmins {
  accounts: SuperAdminAccount[]
  /** Grades « Fait partie de la Direction », du plus haut au plus bas. */
  direction_grade_names: string[]
  /** Employés actifs d'un grade de la Direction. */
  chief_count: number
}

interface DirectionRadio {
  id: number
  serial: string
  employee_id: number | null
  employee_name: string | null
  is_on: boolean
  is_loading: boolean
  is_direction: boolean
}

/** « radio » : fréquence BCES ; « shared » : fréquence commune, partagée avec les autres services. */
type FrequencyKind = 'radio' | 'shared'

interface FrequencySetting {
  kind: FrequencyKind
  current: string | null
  min: number | null
  max: number | null
}

type FrequencyField = 'min' | 'max' | 'current'
type FrequencyForm = Record<FrequencyField, string>

const FREQUENCY_LABELS: Record<FrequencyKind, string> = {
  radio: 'Fréquence Radio BCES',
  shared: 'Fréquence Radio Commune',
}
const FREQUENCY_FIELDS: {
  field: FrequencyField
  label: string
  short: string
}[] = [
  { field: 'min', label: 'Borne basse', short: 'Min' },
  { field: 'max', label: 'Borne haute', short: 'Max' },
]
const FREQUENCY_ICONS: Record<FrequencyKind, string> = {
  radio: 'lucide:radio',
  shared: 'lucide:radio-tower',
}

const requestHeaders = import.meta.server ? useRequestHeaders(['cookie']) : undefined
const [
  { data: initialGrades },
  { data: permissionOptions },
  { data: initialRadios },
  { data: initialFrequencies },
  { data: initialSuperAdmins },
] = await Promise.all([
  useAsyncData('direction-grades', () =>
    $fetch<Grade[]>('/api/direction/grades', {
      credentials: 'include',
      headers: requestHeaders,
    }),
  ),
  useAsyncData('direction-grade-permissions', () =>
    $fetch<GradePermission[]>('/api/direction/permissions', {
      credentials: 'include',
      headers: requestHeaders,
    }),
  ),
  useAsyncData('direction-radios', () =>
    $fetch<DirectionRadio[]>('/api/direction/radios', {
      credentials: 'include',
      headers: requestHeaders,
    }),
  ),
  useAsyncData('direction-frequencies', () =>
    $fetch<FrequencySetting[]>('/api/direction/frequencies', {
      credentials: 'include',
      headers: requestHeaders,
    }),
  ),
  // Onglet réservé à la Direction et aux super-admins : refusé (403)
  // pour les autres, il reste caché.
  useAsyncData('direction-super-admins', async () => {
    try {
      return await $fetch<DirectionSuperAdmins>('/api/direction/super-admins', {
        credentials: 'include',
        headers: requestHeaders,
      })
    } catch {
      return null
    }
  }),
])

const directionSections = ['grades', 'radios', 'frequencies', 'super-admins'] as const
const { active: activeSection, select: selectSection } = useHashTab(
  directionSections,
  'grades',
)

const superAdmins = ref<DirectionSuperAdmins | null>(initialSuperAdmins.value ?? null)
const canManageSuperAdmins = computed(() => superAdmins.value !== null)
const visibleSections = computed(() =>
  directionSections.filter(
    (section) => section !== 'super-admins' || canManageSuperAdmins.value,
  ),
)
watch(activeSection, (section) => {
  if (section === 'super-admins' && !canManageSuperAdmins.value) selectSection('grades')
})

function moveSectionTab(step: -1 | 1) {
  const sections = visibleSections.value
  const index = sections.indexOf(activeSection.value)
  const next = sections[(index + step + sections.length) % sections.length]
  if (!next) return
  selectSection(next)
  nextTick(() => document.querySelector<HTMLElement>(`#direction-tab-${next}`)?.focus())
}

const grades = ref<Grade[]>(initialGrades.value ?? [])
const editingId = ref<number | null>(null)
const saving = ref(false)
const deletingGradeId = ref<number | null>(null)
const error = ref('')
const gradeDialogVisible = ref(false)
const gradeForm = ref<HTMLFormElement | null>(null)
const gradeSearch = ref('')
const form = reactive({
  name: '',
  level: 1,
  color: '#46996d',
  color_protanopia: null as string | null,
  color_deuteranopia: null as string | null,
  color_tritanopia: null as string | null,
  permissions: [] as string[],
  is_direction: false,
  google_sheets_info_enabled: false,
  is_trial: false,
  is_training: false,
})
const visibleGrades = computed(() => {
  const query = gradeSearch.value.trim().toLocaleLowerCase('fr')
  if (!query) return grades.value
  return grades.value.filter((grade) => {
    // Nom court et libellé complet : les deux se cherchent.
    const permissions = grade.permissions.flatMap((key) => [
      PERMISSION_DETAILS[key]?.title ?? '',
      permissionOptions.value?.find((permission) => permission.key === key)?.label ?? key,
    ])
    return [grade.name, String(grade.level), ...permissions]
      .join(' ')
      .toLocaleLowerCase('fr')
      .includes(query)
  })
})
const assignedEmployeeCount = computed(() =>
  grades.value.reduce((total, grade) => total + grade.employees_count, 0),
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

// --- Super-admins : statut donné ou retiré par la Direction et les super-admins ---

const superAdminSearch = ref('')
const savingSuperAdminId = ref<number | null>(null)
/** Comptes qui ont les droits super-admin : par leur statut ou par la Direction. */
const superAdminCount = computed(
  () =>
    superAdmins.value?.accounts.filter(
      (account) => account.is_super_admin || account.is_service_chief,
    ).length ?? 0,
)
/** Super-admin en ce moment : statut du compte, Direction, ou rôle Dev / Staff 21. */
function hasAdminRights(account: SuperAdminAccount) {
  return (
    account.is_super_admin ||
    account.is_service_chief ||
    account.is_dev ||
    account.is_staff_21
  )
}
function initials(name: string) {
  const parts = name.trim().split(/\s+/).filter(Boolean)
  const letters = parts.length > 1 ? [parts[0], parts.at(-1)] : [name.trim()]
  return (
    letters
      .map((part) => part?.charAt(0) ?? '')
      .join('')
      .slice(0, 2)
      .toLocaleUpperCase('fr') || '?'
  )
}
const superAdminFilter = ref<'all' | 'admins' | 'others'>('all')
const accountFilters = computed(() => {
  const accounts = superAdmins.value?.accounts ?? []
  const admins = accounts.filter(hasAdminRights).length
  return [
    {
      value: 'all' as const,
      label: 'Tous',
      icon: 'lucide:users-round',
      count: accounts.length,
    },
    {
      value: 'admins' as const,
      label: 'Super-admins',
      icon: 'lucide:shield-check',
      count: admins,
    },
    {
      value: 'others' as const,
      label: 'Sans droits',
      icon: 'lucide:user',
      count: accounts.length - admins,
    },
  ]
})
/** Ordre de la liste : Staff 21, Dev, Direction, puis les autres (par nom). */
function accountRank(account: SuperAdminAccount) {
  if (account.is_staff_21) return 0
  if (account.is_dev) return 1
  if (account.is_service_chief) return 2
  return 3
}
const visibleAccounts = computed(() => {
  const accounts = (superAdmins.value?.accounts ?? [])
    .filter((account) =>
      superAdminFilter.value === 'all'
        ? true
        : (superAdminFilter.value === 'admins') === hasAdminRights(account),
    )
    .sort((a, b) => accountRank(a) - accountRank(b) || a.name.localeCompare(b.name, 'fr'))
  const query = superAdminSearch.value.trim().toLocaleLowerCase('fr')
  if (!query) return accounts
  return accounts.filter((account) =>
    [
      account.name,
      account.discord_username,
      account.employee_name ?? '',
      account.grade_name ?? '',
    ]
      .join(' ')
      .toLocaleLowerCase('fr')
      .includes(query),
  )
})

async function setSuperAdmin(account: SuperAdminAccount, event: Event) {
  const input = event.target as HTMLInputElement
  if (savingSuperAdminId.value !== null) {
    input.checked = account.is_super_admin
    return
  }
  savingSuperAdminId.value = account.id
  error.value = ''
  try {
    superAdmins.value = await $fetch<DirectionSuperAdmins>(
      `/api/direction/super-admins/${account.id}`,
      {
        method: 'PUT',
        body: { is_super_admin: input.checked },
        credentials: 'include',
      },
    )
  } catch (cause) {
    input.checked = account.is_super_admin
    error.value = messageFromError(
      cause,
      'Modification du statut super-admin impossible.',
    )
  } finally {
    savingSuperAdminId.value = null
  }
}

const { gradeColor } = useGradeColors()

/** Un champ par mode daltonien, avec le nom et l'explication d'Apparence. */
const VISION_FIELDS = COLOR_VISIONS.flatMap(({ value, label, explanation }) =>
  value === 'none'
    ? []
    : [{ key: `color_${value}` as const, vision: value, label, explanation }],
)
/** Tous les grades avec celui du formulaire, tel quel ou sans réglage à la main. */
function gradesWithForm(manual: boolean) {
  const edited = {
    id: editingId.value,
    name: form.name.trim(),
    level: Number(form.level) || 1,
    color: form.color,
    color_protanopia: manual ? form.color_protanopia : null,
    color_deuteranopia: manual ? form.color_deuteranopia : null,
    color_tritanopia: manual ? form.color_tritanopia : null,
  }
  // Même ordre que le serveur : du plus haut au plus bas.
  const list = [...grades.value.filter((grade) => grade.id !== edited.id), edited].sort(
    (a, b) => a.level - b.level || a.name.localeCompare(b.name, 'fr'),
  )
  return { list, index: list.indexOf(edited) }
}
/** Couleurs que le site donnerait au grade du formulaire, sans réglage à la main. */
const automaticColors = computed(() => {
  const { list, index } = gradesWithForm(false)
  return {
    protanopia: gradeColorsFor(list, 'protanopia')[index]!,
    deuteranopia: gradeColorsFor(list, 'deuteranopia')[index]!,
    tritanopia: gradeColorsFor(list, 'tritanopia')[index]!,
  }
})
/** Par mode, le nom du grade avec lequel celui-ci serait confondu. */
const confusedWith = computed(() => {
  const { list, index } = gradesWithForm(true)
  return {
    protanopia: confusedGrade(list, 'protanopia', index)?.name,
    deuteranopia: confusedGrade(list, 'deuteranopia', index)?.name,
    tritanopia: confusedGrade(list, 'tritanopia', index)?.name,
  }
})

function resetForm() {
  editingId.value = null
  form.name = ''
  form.level = 1
  form.color = '#46996d'
  form.color_protanopia = null
  form.color_deuteranopia = null
  form.color_tritanopia = null
  form.permissions = []
  form.is_direction = false
  form.google_sheets_info_enabled = false
  form.is_trial = false
  form.is_training = false
}

async function openGradeDialog(grade?: Grade) {
  resetForm()
  error.value = ''
  if (grade) {
    editingId.value = grade.id
    form.name = grade.name
    form.level = grade.level
    form.color = grade.color
    form.color_protanopia = grade.color_protanopia ?? null
    form.color_deuteranopia = grade.color_deuteranopia ?? null
    form.color_tritanopia = grade.color_tritanopia ?? null
    form.permissions = [...grade.permissions]
    form.is_direction = grade.is_direction
    form.google_sheets_info_enabled = grade.google_sheets_info_enabled
    form.is_trial = grade.is_trial
    form.is_training = grade.is_training
  }
  gradeDialogVisible.value = true
  await nextTick()
  gradeForm.value?.querySelector<HTMLInputElement>('[autocomplete="off"]')?.focus()
}

function closeGradeDialog() {
  if (saving.value) return
  gradeDialogVisible.value = false
  error.value = ''
  resetForm()
}

async function saveGrade() {
  if (saving.value) return
  if (!form.name.trim() || !Number.isInteger(form.level) || form.level < 1) {
    error.value = 'Renseignez le nom du grade et un niveau hiérarchique (1 ou plus).'
    return
  }
  saving.value = true
  error.value = ''
  try {
    const payload = {
      name: form.name.trim(),
      level: Math.floor(form.level),
      color: form.color,
      color_protanopia: form.color_protanopia,
      color_deuteranopia: form.color_deuteranopia,
      color_tritanopia: form.color_tritanopia,
      permissions: [...new Set(form.permissions)],
      is_direction: form.is_direction,
      google_sheets_info_enabled: form.google_sheets_info_enabled,
      is_trial: form.is_trial,
      is_training: form.is_training,
    }
    const saved = editingId.value
      ? await $fetch<Grade>(`/api/direction/grades/${editingId.value}`, {
          method: 'PATCH',
          body: payload,
          credentials: 'include',
        })
      : await $fetch<Grade>('/api/direction/grades', {
          method: 'POST',
          body: payload,
          credentials: 'include',
        })
    const existingIndex = grades.value.findIndex((grade) => grade.id === saved.id)
    if (existingIndex < 0) grades.value.push(saved)
    else grades.value.splice(existingIndex, 1, saved)
    grades.value.sort((a, b) => a.level - b.level || a.name.localeCompare(b.name, 'fr'))
    saving.value = false
    closeGradeDialog()
  } catch (cause) {
    error.value = messageFromError(cause, 'Enregistrement du grade impossible.')
  } finally {
    saving.value = false
  }
}

async function deleteGrade(grade: Grade) {
  if (!window.confirm(`Supprimer le grade « ${grade.name} » ?`)) return
  if (deletingGradeId.value !== null) return
  deletingGradeId.value = grade.id
  error.value = ''
  try {
    await $fetch(`/api/direction/grades/${grade.id}`, {
      method: 'DELETE',
      credentials: 'include',
    })
    grades.value = grades.value.filter((item) => item.id !== grade.id)
    if (editingId.value === grade.id) closeGradeDialog()
  } catch (cause) {
    error.value = messageFromError(cause, 'Suppression du grade impossible.')
  } finally {
    deletingGradeId.value = null
  }
}

// --- Radios : seule la Direction voit le numéro de série complet ---

const radios = ref<DirectionRadio[]>(initialRadios.value ?? [])
const radioForm = reactive({ serial: '' })
const creatingRadio = ref(false)
const busyRadioId = ref<number | null>(null)
/** Numéro en cours de saisie, par radio. */
const serialDrafts = reactive<Record<number, string>>({})
const directionRadioCount = computed(
  () => radios.value.filter((radio) => radio.is_direction).length,
)

const radioStatusLabel = (radio: DirectionRadio) =>
  radio.is_on ? 'ON' : radio.is_loading ? 'Indisponible' : 'OFF'
const radioStatusKey = (radio: DirectionRadio) =>
  radio.is_on ? 'on' : radio.is_loading ? 'standby' : 'off'

/** Recharge la liste : le tri par numéro de série est fait par le serveur. */
async function refreshRadios() {
  radios.value = await $fetch<DirectionRadio[]>('/api/direction/radios', {
    credentials: 'include',
  })
}

async function createRadio() {
  const serial = radioForm.serial.trim()
  if (creatingRadio.value || !serial) return
  creatingRadio.value = true
  error.value = ''
  try {
    await $fetch('/api/direction/radios', {
      method: 'POST',
      body: { serial },
      credentials: 'include',
    })
    radioForm.serial = ''
    await refreshRadios()
  } catch (cause) {
    error.value = messageFromError(cause, 'Création de la radio impossible.')
  } finally {
    creatingRadio.value = false
  }
}

async function updateRadio(radio: DirectionRadio, patch: Pick<DirectionRadio, 'serial'>) {
  if (busyRadioId.value !== null) return false
  busyRadioId.value = radio.id
  error.value = ''
  try {
    await $fetch(`/api/direction/radios/${radio.id}`, {
      method: 'PATCH',
      body: patch,
      credentials: 'include',
    })
    await refreshRadios()
    return true
  } catch (cause) {
    error.value = messageFromError(cause, 'Mise à jour de la radio impossible.')
    return false
  } finally {
    busyRadioId.value = null
  }
}

async function commitSerial(radio: DirectionRadio) {
  const draft = serialDrafts[radio.id]
  if (draft === undefined) return
  const serial = draft.trim()
  if (!serial || serial === radio.serial) {
    delete serialDrafts[radio.id]
    return
  }
  // Le brouillon reste affiché si le numéro est refusé (doublon…), pour le corriger.
  if (await updateRadio(radio, { serial })) delete serialDrafts[radio.id]
}

function cancelSerial(radio: DirectionRadio, event: KeyboardEvent) {
  delete serialDrafts[radio.id]
  ;(event.target as HTMLInputElement).blur()
}

async function deleteRadio(radio: DirectionRadio) {
  if (busyRadioId.value !== null) return
  if (!window.confirm(`Supprimer la radio ${radio.serial} ?`)) return
  busyRadioId.value = radio.id
  error.value = ''
  try {
    await $fetch(`/api/direction/radios/${radio.id}`, {
      method: 'DELETE',
      credentials: 'include',
    })
    radios.value = radios.value.filter((item) => item.id !== radio.id)
    delete serialDrafts[radio.id]
  } catch (cause) {
    error.value = messageFromError(cause, 'Suppression de la radio impossible.')
  } finally {
    busyRadioId.value = null
  }
}

// --- Fréquences : bornes et valeur actuelle ---

const frequencySettings = ref<FrequencySetting[]>(initialFrequencies.value ?? [])
/** Résumé de la plage saisie, affiché sous le nom de la fréquence. */
function frequencyRange(kind: FrequencyKind) {
  const form = frequencyForms[kind]
  const min = form?.min.trim()
  const max = form?.max.trim()
  if (min && max) return `Tirage entre ${min} et ${max} MHz`
  return 'Plage incomplète : renseignez le min et le max'
}

/**
 * Fréquence en service au Dispatch, placée sur la plage saisie :
 * position en % (bornée), et si elle sort de la plage.
 */
function frequencyGauge(setting: FrequencySetting) {
  const form = frequencyForms[setting.kind]
  const min = Number(form?.min)
  const max = Number(form?.max)
  const current = Number(setting.current)
  const ready = form?.min.trim() && form?.max.trim() && max > min
  if (!ready) return null
  if (!setting.current || Number.isNaN(current)) return { position: null, outside: false }
  const ratio = (current - min) / (max - min)
  return {
    position: Math.min(100, Math.max(0, ratio * 100)),
    outside: ratio < 0 || ratio > 1,
  }
}

const frequencyForms = reactive<Partial<Record<FrequencyKind, FrequencyForm>>>(
  Object.fromEntries(
    frequencySettings.value.map((setting) => [setting.kind, formFromSetting(setting)]),
  ),
)
const frequencyErrors = reactive<Partial<Record<FrequencyKind, string>>>({})
const editingFrequency = ref<FrequencyKind | null>(null)
const savingFrequency = ref<FrequencyKind | null>(null)

function formFromSetting(setting: FrequencySetting): FrequencyForm {
  return {
    min: setting.min?.toString() ?? '',
    max: setting.max?.toString() ?? '',
    current: setting.current ?? '',
  }
}

function onFrequencyInput(kind: FrequencyKind, field: FrequencyField, event: Event) {
  const input = event.target as HTMLInputElement
  const digits = input.value.replace(/\D/g, '').slice(0, 5)
  input.value = digits
  const form = frequencyForms[kind]
  if (form) form[field] = digits
  delete frequencyErrors[kind]
}

function frequencyProblem(form: FrequencyForm): string {
  if (!form.min || !form.max) return 'Renseignez les deux bornes.'
  const [low, high] = [Number(form.min), Number(form.max)]
  if (low > high) return 'La borne basse doit être inférieure ou égale à la borne haute.'
  return ''
}

async function saveFrequency(kind: FrequencyKind) {
  editingFrequency.value = null
  const form = frequencyForms[kind]
  const saved = frequencySettings.value.find((setting) => setting.kind === kind)
  if (!form || !saved) return
  const savedForm = formFromSetting(saved)
  if (form.min === savedForm.min && form.max === savedForm.max) return
  const problem = frequencyProblem(form)
  if (problem) {
    frequencyErrors[kind] = problem
    return
  }
  savingFrequency.value = kind
  try {
    const updated = await $fetch<FrequencySetting>(`/api/direction/frequencies/${kind}`, {
      method: 'PUT',
      body: { min: Number(form.min), max: Number(form.max) },
      credentials: 'include',
    })
    frequencySettings.value = frequencySettings.value.map((setting) =>
      setting.kind === kind ? updated : setting,
    )
    frequencyForms[kind] = formFromSetting(updated)
    delete frequencyErrors[kind]
  } catch (cause) {
    frequencyErrors[kind] = messageFromError(
      cause,
      'Enregistrement de la fréquence impossible.',
    )
  } finally {
    savingFrequency.value = null
  }
}

function onFrequencyFocusOut(kind: FrequencyKind, event: FocusEvent) {
  if ((event.currentTarget as HTMLElement).contains(event.relatedTarget as Node | null))
    return
  saveFrequency(kind)
}
/*
 * Tout se met à jour en direct (cf. useLiveRefresh). Les grades et les radios
 * se modifient dans des fenêtres à part : on remplace simplement les listes.
 * Une fréquence en cours de saisie garde ce qui a été tapé.
 */
function fetchDirection<T>(path: string) {
  return $fetch<T>(path, { credentials: 'include' })
}

function applyFrequencies(fresh: FrequencySetting[]) {
  const previous = new Map(frequencySettings.value.map((item) => [item.kind, item]))
  for (const setting of fresh) {
    const form = frequencyForms[setting.kind]
    const before = previous.get(setting.kind)
    const untouched =
      !form || !before || JSON.stringify(form) === JSON.stringify(formFromSetting(before))
    if (untouched && editingFrequency.value !== setting.kind)
      frequencyForms[setting.kind] = formFromSetting(setting)
  }
  frequencySettings.value = fresh
}

async function refreshDirection() {
  await Promise.allSettled([
    fetchDirection<Grade[]>('/api/direction/grades').then((fresh) => {
      grades.value = fresh
    }),
    fetchDirection<GradePermission[]>('/api/direction/permissions').then((fresh) => {
      permissionOptions.value = fresh
    }),
    refreshRadios(),
    fetchDirection<FrequencySetting[]>('/api/direction/frequencies').then(
      applyFrequencies,
    ),
    superAdmins.value !== null
      ? fetchDirection<DirectionSuperAdmins>('/api/direction/super-admins').then(
          (fresh) => {
            superAdmins.value = fresh
          },
        )
      : Promise.resolve(),
  ])
}

useLiveRefresh(refreshDirection, {
  paths: [
    '/api/employee',
    '/api/direction',
    '/api/admin/users',
    '/api/me',
    '/api/dispatch/radios',
  ],
})
// Présentation des droits du grade : un nom court, ce qu'il débloque, et la page concernée.
const PERMISSION_DETAILS: Record<
  string,
  { area: string; icon: string; title: string; text: string }
> = {
  'dispatch.manage_slots': {
    area: 'Dispatch',
    icon: 'lucide:siren',
    title: 'Gérer les interventions',
    text: 'Créer et supprimer les interventions, choisir leur ZIP et leur statut (Centrale comprise).',
  },
  'dispatch.manage_assignments': {
    area: 'Dispatch',
    icon: 'lucide:move',
    title: 'Déplacer les tuiles',
    text: 'Glisser les tuiles des employés d’une zone à l’autre, et lancer la Tempête.',
  },
  'dispatch.manage_radios': {
    area: 'Dispatch',
    icon: 'lucide:radio',
    title: 'Affecter les radios',
    text: 'Choisir qui porte chaque radio et l’allumer ou l’éteindre.',
  },
  'dispatch.manage_state': {
    area: 'Dispatch',
    icon: 'lucide:heart-pulse',
    title: 'Statut de l’hôpital',
    text: 'Passer l’hôpital en ouvert, fermé ou nuit.',
  },
  'dispatch.manage_frequencies': {
    area: 'Dispatch',
    icon: 'lucide:audio-lines',
    title: 'Fréquences radio',
    text: 'Générer ou choisir une nouvelle fréquence radio du service.',
  },
  'dispatch.manage_note': {
    area: 'Dispatch',
    icon: 'lucide:notebook-pen',
    title: 'Prise de note centrale',
    text: 'Modifier le bloc-notes partagé du Dispatch.',
  },
  'dispatch.manage_temporary': {
    area: 'Dispatch',
    icon: 'lucide:user-round-plus',
    title: 'Tuiles temporaires',
    text: 'Ajouter, modifier et supprimer les tuiles temporaires (LSES).',
  },
  'agenda.manage_events': {
    area: 'Agenda',
    icon: 'lucide:calendar-days',
    title: 'Gérer l’agenda',
    text: 'Créer, modifier et supprimer les événements.',
  },
}
/** Libellé complet d'un droit, tel que le serveur le décrit. */
function permissionLabel(key: string) {
  return (
    permissionOptions.value?.find((permission) => permission.key === key)?.label ?? key
  )
}
const permissionGroups = computed(() => {
  const groups = new Map<
    string,
    { key: string; icon: string; title: string; text: string }[]
  >()
  for (const permission of permissionOptions.value ?? []) {
    const detail = PERMISSION_DETAILS[permission.key]
    const area = detail?.area ?? 'Autres'
    if (!groups.has(area)) groups.set(area, [])
    groups.get(area)!.push({
      key: permission.key,
      icon: detail?.icon ?? 'lucide:key-round',
      title: detail?.title ?? permission.label,
      text: detail ? detail.text : '',
    })
  }
  return [...groups].map(([area, items]) => ({ area, items }))
})
</script>

<template>
  <main class="direction-page">
    <!-- Hero au style de Ressources humaines (composant commun PageHero). -->
    <PageHero
      eyebrow="Organisation du service"
      title="Direction"
      description="Définissez la hiérarchie des grades, les capacités opérationnelles associées et le parc de radios."
      :stats-label="
        activeSection === 'grades'
          ? 'Résumé de la hiérarchie'
          : activeSection === 'radios'
            ? 'Résumé des radios'
            : activeSection === 'frequencies'
              ? 'Résumé des fréquences'
              : 'Résumé des super-admins'
      "
    >
      <template #stats>
        <template v-if="activeSection === 'grades'">
          <PageHeroStat
            icon="lucide:shield"
            :value="grades.length"
            label="Grades"
            tone="blue"
          />
          <PageHeroStat
            icon="lucide:users-round"
            :value="assignedEmployeeCount"
            label="Agents classés"
            tone="teal"
          />
        </template>
        <template v-else-if="activeSection === 'radios'">
          <PageHeroStat
            icon="lucide:radio"
            :value="radios.length"
            label="Radios"
            tone="blue"
          />
          <PageHeroStat
            icon="lucide:radio-tower"
            :value="directionRadioCount"
            label="Radios Direction"
            tone="amber"
          />
        </template>
        <template v-else-if="activeSection === 'frequencies'">
          <PageHeroStat
            icon="lucide:radio"
            :value="frequencySettings.length"
            label="Fréquences"
            tone="violet"
          />
        </template>
        <template v-else-if="activeSection === 'super-admins' && superAdmins">
          <PageHeroStat
            icon="lucide:shield-check"
            :value="superAdminCount"
            :label="superAdminCount > 1 ? 'Super-admins' : 'Super-admin'"
            tone="green"
          />
          <PageHeroStat
            icon="lucide:users-round"
            :value="superAdmins.accounts.length"
            label="Comptes"
            tone="blue"
          />
        </template>
      </template>
    </PageHero>

    <nav
      class="direction-nav"
      data-tour="direction-tabs"
      role="tablist"
      aria-label="Sections de la Direction"
      @keydown.left.prevent="moveSectionTab(-1)"
      @keydown.right.prevent="moveSectionTab(1)"
    >
      <button
        id="direction-tab-grades"
        type="button"
        role="tab"
        :aria-selected="activeSection === 'grades'"
        aria-controls="direction-grades"
        :tabindex="activeSection === 'grades' ? 0 : -1"
        :class="{ 'is-active': activeSection === 'grades' }"
        @click="selectSection('grades')"
      >
        <Icon name="lucide:shield" size="16" /> Grades
        <span>{{ grades.length }}</span>
      </button>
      <button
        id="direction-tab-radios"
        type="button"
        role="tab"
        :aria-selected="activeSection === 'radios'"
        aria-controls="direction-radios"
        :tabindex="activeSection === 'radios' ? 0 : -1"
        :class="{ 'is-active': activeSection === 'radios' }"
        @click="selectSection('radios')"
      >
        <Icon name="lucide:mic" size="16" /> Radios
        <span>{{ radios.length }}</span>
      </button>
      <button
        id="direction-tab-frequencies"
        type="button"
        role="tab"
        :aria-selected="activeSection === 'frequencies'"
        aria-controls="direction-frequencies"
        :tabindex="activeSection === 'frequencies' ? 0 : -1"
        :class="{ 'is-active': activeSection === 'frequencies' }"
        @click="selectSection('frequencies')"
      >
        <Icon name="lucide:radio" size="16" /> Fréquences
        <span>{{ frequencySettings.length }}</span>
      </button>
      <button
        v-if="canManageSuperAdmins"
        id="direction-tab-super-admins"
        data-tour="direction-tab-super-admins"
        type="button"
        role="tab"
        :aria-selected="activeSection === 'super-admins'"
        aria-controls="direction-super-admins"
        :tabindex="activeSection === 'super-admins' ? 0 : -1"
        :class="{ 'is-active': activeSection === 'super-admins' }"
        @click="selectSection('super-admins')"
      >
        <Icon name="lucide:shield-check" size="16" /> Super-admins
        <span>{{ superAdminCount }}</span>
      </button>
    </nav>

    <div v-if="error && !gradeDialogVisible" class="direction-error" role="alert">
      <Icon name="lucide:circle-alert" size="17" /><span>{{ error }}</span>
      <button type="button" aria-label="Fermer" @click="error = ''">
        <Icon name="lucide:x" size="15" />
      </button>
    </div>

    <ShareDialog
      :visible="gradeDialogVisible"
      :icon="editingId ? 'lucide:shield-ellipsis' : 'lucide:shield-plus'"
      :title="editingId ? 'Modifier un grade' : 'Ajouter un grade'"
      :error="error"
      :busy="saving"
      :confirm-label="editingId ? 'Enregistrer le grade' : 'Créer le grade'"
      @confirm="saveGrade"
      @cancel="closeGradeDialog"
    >
      <template #content>
        <form ref="gradeForm" class="direction-grade-form" @submit.prevent="saveGrade">
          <p class="direction-grade-form__intro">
            Son niveau hiérarchique, sa couleur et ce que ses employés peuvent gérer.
          </p>
          <div class="direction-form">
            <label>
              <span>Nom du grade</span>
              <input
                v-model="form.name"
                required
                maxlength="64"
                autocomplete="off"
                placeholder="Ex. Médecin-chef"
              />
            </label>
            <label>
              <span>Niveau hiérarchique</span>
              <input
                v-model.number="form.level"
                type="number"
                min="1"
                step="1"
                required
              />
            </label>
            <label class="direction-color-field">
              <span>Couleur du grade</span>
              <span class="direction-color-control">
                <ColorField v-model="form.color" label="Couleur du grade" />
                <code>{{ form.color.toUpperCase() }}</code>
              </span>
            </label>
            <fieldset class="direction-rights direction-vision">
              <legend>Couleurs pour les daltoniens</legend>
              <p class="direction-rights__hint">
                Une personne daltonienne distingue mal certaines couleurs. Celles-ci sont
                vues par ceux qui activent un mode daltonien dans Apparence. En
                automatique, la couleur ne change que si elle se confond avec celle d'un
                autre grade.
              </p>
              <div class="direction-vision__grid">
                <div
                  v-for="mode in VISION_FIELDS"
                  :key="mode.key"
                  class="direction-vision__item"
                >
                  <ColorField
                    :model-value="form[mode.key] ?? automaticColors[mode.vision]"
                    :label="`Couleur du grade, ${mode.label.toLowerCase()}`"
                    @update:model-value="form[mode.key] = $event"
                  />
                  <span class="direction-vision__text">
                    <strong>{{ mode.label }}</strong>
                    <code>{{
                      (form[mode.key] ?? automaticColors[mode.vision]).toUpperCase()
                    }}</code>
                  </span>
                  <small class="direction-vision__explanation">{{
                    mode.explanation
                  }}</small>
                  <button
                    v-if="form[mode.key]"
                    type="button"
                    class="direction-vision__reset"
                    :aria-label="`${mode.label} : revenir à la couleur automatique`"
                    @click="form[mode.key] = null"
                  >
                    <Icon name="lucide:rotate-ccw" size="12" /> Automatique
                  </button>
                  <span v-else class="direction-vision__auto">Automatique</span>
                  <small
                    v-if="confusedWith[mode.vision]"
                    class="direction-vision__warning"
                    role="status"
                  >
                    <Icon name="lucide:triangle-alert" size="12" />
                    <span>Trop proche de « {{ confusedWith[mode.vision] }} ».</span>
                  </small>
                </div>
              </div>
            </fieldset>
            <fieldset class="direction-rights direction-options">
              <legend>Particularités du grade</legend>
              <div class="direction-rights__grid">
                <label class="direction-right" :class="{ 'is-on': form.is_direction }">
                  <input v-model="form.is_direction" type="checkbox" />
                  <span class="direction-right__icon">
                    <Icon name="lucide:crown" size="16" />
                  </span>
                  <span class="direction-right__body">
                    <strong>Fait partie de la Direction</strong>
                    <small>
                      Super-admin par son grade, peut recevoir une radio Direction.
                    </small>
                  </span>
                  <Icon
                    class="direction-right__check"
                    :name="form.is_direction ? 'lucide:check' : 'lucide:plus'"
                    size="14"
                  />
                </label>
                <label
                  class="direction-right"
                  :class="{ 'is-on': form.google_sheets_info_enabled }"
                >
                  <input v-model="form.google_sheets_info_enabled" type="checkbox" />
                  <span class="direction-right__icon">
                    <Icon name="lucide:sheet" size="16" />
                  </span>
                  <span class="direction-right__body">
                    <strong>Texte Google Sheets</strong>
                    <small>
                      S’affiche seulement si tous les grades présents au Dispatch l’ont
                      activé.
                    </small>
                  </span>
                  <Icon
                    class="direction-right__check"
                    :name="
                      form.google_sheets_info_enabled ? 'lucide:check' : 'lucide:plus'
                    "
                    size="14"
                  />
                </label>
                <label class="direction-right" :class="{ 'is-on': form.is_trial }">
                  <input
                    v-model="form.is_trial"
                    type="checkbox"
                    @change="form.is_trial && (form.is_training = false)"
                  />
                  <span class="direction-right__icon">
                    <Icon name="lucide:hourglass" size="16" />
                  </span>
                  <span class="direction-right__body">
                    <strong>Période d’essai</strong>
                    <small>En formation initiale.</small>
                  </span>
                  <Icon
                    class="direction-right__check"
                    :name="form.is_trial ? 'lucide:check' : 'lucide:plus'"
                    size="14"
                  />
                </label>
                <label class="direction-right" :class="{ 'is-on': form.is_training }">
                  <input
                    v-model="form.is_training"
                    type="checkbox"
                    @change="form.is_training && (form.is_trial = false)"
                  />
                  <span class="direction-right__icon">
                    <Icon name="lucide:graduation-cap" size="16" />
                  </span>
                  <span class="direction-right__body">
                    <strong>En formation</strong>
                    <small>
                      En formation complémentaire. Après la période d’essai.
                    </small>
                  </span>
                  <Icon
                    class="direction-right__check"
                    :name="form.is_training ? 'lucide:check' : 'lucide:plus'"
                    size="14"
                  />
                </label>
              </div>
            </fieldset>
            <fieldset class="direction-rights">
              <legend>Ce que ce grade peut gérer</legend>
              <p class="direction-rights__hint">
                Cochez les actions réservées que les employés de ce grade peuvent faire.
              </p>
              <div
                v-for="group in permissionGroups"
                :key="group.area"
                class="direction-rights__group"
              >
                <h4>{{ group.area }}</h4>
                <div class="direction-rights__grid">
                  <label
                    v-for="permission in group.items"
                    :key="permission.key"
                    class="direction-right"
                    :class="{
                      'is-on': form.permissions.includes(permission.key),
                    }"
                  >
                    <input
                      v-model="form.permissions"
                      type="checkbox"
                      :value="permission.key"
                    />
                    <span class="direction-right__icon">
                      <Icon :name="permission.icon" size="16" />
                    </span>
                    <span class="direction-right__body">
                      <strong>{{ permission.title }}</strong>
                      <small v-if="permission.text">{{ permission.text }}</small>
                    </span>
                    <Icon
                      class="direction-right__check"
                      :name="
                        form.permissions.includes(permission.key)
                          ? 'lucide:check'
                          : 'lucide:plus'
                      "
                      size="14"
                    />
                  </label>
                </div>
              </div>
              <p v-if="!permissionOptions?.length" class="direction-muted">
                Aucune permission disponible.
              </p>
            </fieldset>
          </div>
          <button type="submit" hidden aria-hidden="true" tabindex="-1" />
        </form>
      </template>
    </ShareDialog>

    <section
      v-show="activeSection === 'grades'"
      id="direction-grades"
      class="direction-section"
      role="tabpanel"
      aria-labelledby="direction-tab-grades"
    >
      <div class="direction-section__heading">
        <div>
          <h2>Hiérarchie des grades</h2>
          <p>
            Les grades attribués à des employés ne peuvent être supprimés qu’après
            réattribution.
          </p>
        </div>
        <div class="direction-section__tools">
          <label class="direction-search">
            <Icon name="lucide:search" size="15" />
            <input
              v-model="gradeSearch"
              type="search"
              aria-label="Rechercher un grade"
              placeholder="Rechercher un grade"
            />
          </label>
          <button
            type="button"
            class="direction-button direction-button--primary direction-add"
            data-tour="direction-add-grade"
            @click="openGradeDialog()"
          >
            <Icon name="lucide:plus" size="17" /> Ajouter un grade
          </button>
        </div>
      </div>
      <article
        v-for="grade in visibleGrades"
        :key="grade.id"
        class="direction-grade"
        data-tour="direction-grade"
      >
        <div
          class="direction-grade__level"
          :style="{ '--grade-color': gradeColor(grade.name, grade.color) }"
        >
          <span>Niveau</span><strong>{{ grade.level }}</strong>
        </div>
        <div class="direction-grade__main">
          <div class="direction-grade__title">
            <span
              class="direction-grade__swatch"
              :style="{ backgroundColor: gradeColor(grade.name, grade.color) }"
            />
            <h3>{{ grade.name }}</h3>
            <code>{{ grade.color.toUpperCase() }}</code><span
              v-if="grade.is_direction"
              class="direction-grade__badge direction-grade__badge--chief"
              title="Fait partie de la Direction : super-admin par son grade, peut recevoir une radio Direction."
              ><Icon name="lucide:crown" size="11" /> Direction</span
            ><span v-if="grade.is_training" class="direction-grade__badge"
              ><Icon name="lucide:graduation-cap" size="11" /> En formation</span
            ><span v-if="grade.is_trial" class="direction-grade__badge"
              ><Icon name="lucide:graduation-cap" size="11" /> Période d’essai</span
            ><span
              >{{ grade.employees_count }} employé{{
                grade.employees_count > 1 ? 's' : ''
              }}</span
            >
          </div>
          <div class="direction-permissions" data-tour="direction-grade-permissions">
            <span
              v-for="key in grade.permissions"
              :key="key"
              :title="permissionLabel(key)"
            >
              <Icon
                v-if="PERMISSION_DETAILS[key]"
                :name="PERMISSION_DETAILS[key].icon"
                size="12"
              />
              {{ PERMISSION_DETAILS[key]?.title ?? permissionLabel(key) }}
            </span>
            <small v-if="!grade.permissions.length"
              >Aucune permission opérationnelle</small
            >
          </div>
        </div>
        <div class="direction-actions" data-tour="direction-grade-actions">
          <button type="button" class="direction-button" @click="openGradeDialog(grade)">
            <Icon name="lucide:pencil" size="14" /> Modifier
          </button>
          <button
            type="button"
            class="direction-button direction-button--danger"
            :disabled="deletingGradeId !== null"
            @click="deleteGrade(grade)"
          >
            <Icon name="lucide:trash-2" size="14" />
            {{ deletingGradeId === grade.id ? 'Suppression…' : 'Supprimer' }}
          </button>
        </div>
      </article>
      <div v-if="!visibleGrades.length" class="direction-empty">
        <Icon :name="gradeSearch ? 'lucide:search-x' : 'lucide:shield'" size="21" />
        <p>
          {{
            gradeSearch
              ? 'Aucun grade ne correspond à cette recherche.'
              : 'Aucun grade n’est configuré : ajoutez-en un avec « Ajouter un grade ».'
          }}
        </p>
        <button
          v-if="gradeSearch"
          type="button"
          class="direction-button"
          @click="gradeSearch = ''"
        >
          Effacer la recherche
        </button>
      </div>
    </section>

    <section
      v-show="activeSection === 'radios'"
      id="direction-radios"
      class="direction-section"
      role="tabpanel"
      aria-labelledby="direction-tab-radios"
    >
      <div class="direction-section__heading">
        <div>
          <h2>Parc de radios</h2>
          <p>
            Le Dispatch n’affiche que les deux premiers caractères du numéro de série (ex.
            0VXXXXX). L’affectation et l’état se gèrent depuis le Dispatch.
          </p>
        </div>
        <form
          class="direction-section__tools direction-radio-create"
          data-tour="direction-radio-create"
          @submit.prevent="createRadio"
        >
          <label class="direction-search">
            <Icon name="lucide:radio" size="16" />
            <span class="sr-only">Numéro de série</span>
            <input
              v-model="radioForm.serial"
              required
              maxlength="16"
              autocomplete="off"
              spellcheck="false"
              placeholder="Ex. 0Va4ZeS"
            />
          </label>
          <button
            class="direction-button direction-button--primary direction-add"
            type="submit"
            :disabled="creatingRadio || !radioForm.serial.trim()"
          >
            <Icon
              :name="creatingRadio ? 'lucide:loader-circle' : 'lucide:plus'"
              size="15"
              :class="{ 'direction-spin': creatingRadio }"
            />
            {{ creatingRadio ? 'Ajout…' : 'Ajouter la radio' }}
          </button>
        </form>
      </div>

      <div v-if="radios.length" class="direction-radio-list">
        <div class="direction-radio-cols" aria-hidden="true">
          <span>Numéro de série</span><span>Porteur</span><span>État</span><span />
        </div>
        <article
          v-for="radio in radios"
          :key="radio.id"
          class="direction-radio"
          data-tour="direction-radio"
        >
          <input
            class="direction-radio__serial"
            :value="serialDrafts[radio.id] ?? radio.serial"
            maxlength="16"
            autocomplete="off"
            spellcheck="false"
            aria-label="Numéro de série"
            :disabled="busyRadioId === radio.id"
            @input="serialDrafts[radio.id] = ($event.target as HTMLInputElement).value"
            @blur="commitSerial(radio)"
            @keydown.enter.prevent="($event.target as HTMLInputElement).blur()"
            @keydown.esc="cancelSerial(radio, $event)"
          />
          <span
            class="direction-radio__holder"
            :class="{ 'direction-muted': !radio.employee_name }"
          >
            <span class="direction-radio__avatar" aria-hidden="true">
              <template v-if="radio.employee_name">{{
                initials(radio.employee_name)
              }}</template>
              <Icon v-else name="lucide:user-x" size="13" />
            </span>
            <span class="direction-radio__name">{{
              radio.employee_name ?? 'Non attribuée'
            }}</span>
            <span v-if="radio.is_direction" class="direction-grade__badge"
              ><Icon name="lucide:radio-tower" size="11" /> Direction</span
            >
          </span>
          <span
            class="direction-radio__status"
            data-tour="direction-radio-status"
            :data-status="radioStatusKey(radio)"
            ><i aria-hidden="true" />{{ radioStatusLabel(radio) }}</span
          >
          <button
            type="button"
            class="direction-button direction-button--danger"
            :disabled="busyRadioId !== null"
            :aria-label="`Supprimer la radio ${radio.serial}`"
            data-tour="direction-radio-delete"
            @click="deleteRadio(radio)"
          >
            <Icon name="lucide:trash-2" size="14" />
          </button>
        </article>
      </div>
      <div v-if="!radios.length" class="direction-empty">
        <Icon name="lucide:radio" size="21" />
        <p>Aucune radio n’est enregistrée.</p>
      </div>
    </section>

    <section
      v-show="activeSection === 'frequencies'"
      id="direction-frequencies"
      class="direction-section"
      role="tabpanel"
      aria-labelledby="direction-tab-frequencies"
    >
      <div class="direction-section__heading">
        <div>
          <h2>Fréquences radio</h2>
          <p>
            Définissez les bornes min/max de chaque fréquence. Dans le Dispatch,
            double-cliquez sur une fréquence pour la saisir ou en générer une
            aléatoirement dans cette plage.
          </p>
        </div>
      </div>
      <div v-if="frequencySettings.length" class="direction-frequency-grid">
        <div
          v-for="setting in frequencySettings"
          :key="setting.kind"
          class="direction-frequency"
          data-tour="direction-frequency"
          @focusin="editingFrequency = setting.kind"
          @focusout="onFrequencyFocusOut(setting.kind, $event)"
        >
          <div class="direction-frequency__head">
            <span class="direction-frequency__icon" aria-hidden="true">
              <Icon :name="FREQUENCY_ICONS[setting.kind]" size="17" />
            </span>
            <div class="direction-frequency__title">
              <span class="direction-frequency__label">{{
                FREQUENCY_LABELS[setting.kind]
              }}</span>
              <span class="direction-frequency__range">{{
                frequencyRange(setting.kind)
              }}</span>
            </div>
            <Icon
              v-if="savingFrequency === setting.kind"
              name="lucide:loader-circle"
              size="14"
              class="direction-spin direction-frequency__saving"
            />
            <span
              class="direction-frequency__current"
              :class="{
                'is-empty': !setting.current,
                'is-outside': frequencyGauge(setting)?.outside,
              }"
              :title="
                frequencyGauge(setting)?.outside
                  ? 'La fréquence du Dispatch sort de cette plage'
                  : 'Fréquence en service sur le Dispatch'
              "
            >
              <small>Au Dispatch</small>
              <strong
                >{{ setting.current || '—' }}<em v-if="setting.current"> MHz</em></strong
              >
            </span>
          </div>
          <div
            class="direction-frequency__gauge"
            :class="{ 'is-outside': frequencyGauge(setting)?.outside }"
            aria-hidden="true"
          >
            <span class="direction-frequency__track" />
            <span
              v-if="frequencyGauge(setting)?.position != null"
              class="direction-frequency__marker"
              :style="{ left: `${frequencyGauge(setting)!.position}%` }"
            />
          </div>
          <div class="direction-frequency__fields">
            <template v-for="(item, index) in FREQUENCY_FIELDS" :key="item.field">
              <span
                v-if="index > 0"
                class="direction-frequency__sep"
                aria-hidden="true"
              />
              <label class="direction-frequency__field">
                <span>{{ item.short }}</span>
                <input
                  class="direction-frequency__input"
                  :class="{
                    'direction-frequency__input--current': item.field === 'current',
                    'direction-frequency__input--invalid': frequencyErrors[setting.kind],
                  }"
                  type="text"
                  inputmode="numeric"
                  pattern="[0-9]*"
                  maxlength="5"
                  autocomplete="off"
                  :value="frequencyForms[setting.kind]?.[item.field] ?? ''"
                  :placeholder="item.field === 'current' ? 'Aucune' : '?'"
                  :aria-label="`${FREQUENCY_LABELS[setting.kind]} : ${item.label}`"
                  :disabled="savingFrequency === setting.kind"
                  @input="onFrequencyInput(setting.kind, item.field, $event)"
                  @keydown.enter.prevent="($event.target as HTMLInputElement).blur()"
                />
                <small>MHz</small>
              </label>
            </template>
          </div>
          <p
            v-if="frequencyErrors[setting.kind]"
            class="direction-frequency__error"
            role="alert"
          >
            {{ frequencyErrors[setting.kind] }}
          </p>
        </div>
      </div>
      <div v-if="!frequencySettings.length" class="direction-empty">
        <Icon name="lucide:radio" size="21" />
        <p>Aucune fréquence configurée.</p>
      </div>
    </section>

    <section
      v-if="superAdmins"
      v-show="activeSection === 'super-admins'"
      id="direction-super-admins"
      class="direction-section"
      role="tabpanel"
      aria-labelledby="direction-tab-super-admins"
    >
      <div class="direction-section__heading">
        <div>
          <h2>Super-admins</h2>
          <p>
            La Direction<template v-if="superAdmins.direction_grade_names.length">
              (grade{{ superAdmins.direction_grade_names.length > 1 ? 's' : '' }}
              «
              {{ superAdmins.direction_grade_names.join(' », « ') }}
              »)</template
            >
            est super-admin par son grade. Un compte coché garde le statut quel que soit
            son grade, même s’il quitte la Direction. Votre propre statut ne se change pas
            ici.
          </p>
        </div>
        <label class="direction-search">
          <Icon name="lucide:search" size="15" />
          <input
            v-model="superAdminSearch"
            type="search"
            aria-label="Rechercher un compte"
            placeholder="Rechercher un compte"
          />
        </label>
      </div>

      <p
        v-if="!superAdmins.direction_grade_names.length"
        class="direction-muted direction-chief-note"
      >
        Aucun grade ne fait partie de la Direction : cochez « Fait partie de la Direction
        » sur un grade, dans l’onglet Grades.
      </p>
      <p
        v-else-if="!superAdmins.chief_count"
        class="direction-muted direction-chief-note"
      >
        Personne n’a un grade de la Direction pour l’instant.
      </p>

      <div
        v-if="superAdmins?.accounts.length"
        class="direction-account-filters"
        role="group"
        aria-label="Filtrer les comptes"
      >
        <button
          v-for="filter in accountFilters"
          :key="filter.value"
          type="button"
          class="direction-account-filter"
          :class="{ 'is-active': superAdminFilter === filter.value }"
          :aria-pressed="superAdminFilter === filter.value"
          @click="superAdminFilter = filter.value"
        >
          <Icon :name="filter.icon" size="13" />
          {{ filter.label }}
          <span>{{ filter.count }}</span>
        </button>
      </div>
      <div
        v-if="visibleAccounts.length"
        class="direction-account-cols"
        aria-hidden="true"
      >
        <span>Compte</span><span>Tuile</span><span>Super-admin</span>
      </div>
      <article
        v-for="account in visibleAccounts"
        :key="account.id"
        class="direction-account"
        :class="{
          'is-admin': hasAdminRights(account),
          'is-self': account.is_self,
        }"
        data-tour="direction-account"
      >
        <div class="direction-account__name">
          <span
            class="direction-account__avatar"
            :style="{
              '--grade-color':
                gradeColor(account.grade_name, account.grade_color) ??
                'var(--dp-line-strong)',
            }"
            aria-hidden="true"
            >{{ initials(account.name)
            }}<span v-if="hasAdminRights(account)" class="direction-account__badge"
              ><Icon name="lucide:shield-check" size="10" /></span
          ></span>
          <span class="direction-account__ident">
            <strong>
              {{ account.name }}
              <em v-if="account.is_self">Vous</em>
            </strong>
            <small>@{{ account.discord_username }}</small>
          </span>
        </div>
        <div
          class="direction-account__tile"
          :class="{ 'is-empty': !account.employee_name }"
        >
          <Icon
            :name="account.employee_name ? 'lucide:id-card' : 'lucide:link-2-off'"
            size="13"
          />
          <span>{{ account.employee_name ?? 'Aucune tuile liée' }}</span>
          <span
            v-if="account.grade_name"
            class="direction-account__grade"
            :style="{
              '--grade-color':
                gradeColor(account.grade_name, account.grade_color) ?? 'var(--dp-line)',
            }"
            >{{ account.grade_name }}</span
          >
        </div>
        <div class="direction-account__status">
          <span
            v-if="account.is_service_chief"
            class="direction-grade__badge direction-grade__badge--chief"
            title="Direction : super-admin par son grade, même sans le statut du compte."
            ><Icon name="lucide:crown" size="11" /> Direction</span
          >
          <span
            v-if="account.is_dev"
            class="direction-grade__badge direction-grade__badge--dev"
            title="Dev : super-admin automatique via le .env."
            ><Icon name="lucide:code-2" size="11" /> Dev</span
          >
          <span
            v-if="account.is_staff_21"
            class="direction-grade__badge direction-grade__badge--staff-21"
            title="Staff 21 : super-admin automatique via le .env."
            ><Icon name="lucide:users" size="11" /> Staff 21</span
          >
          <label
            class="direction-switch"
            :class="{ 'is-locked': account.is_self }"
            :data-tour="account.is_self ? undefined : 'direction-account-toggle'"
            :title="
              account.is_self
                ? 'Votre propre statut ne se change pas ici.'
                : account.is_service_chief
                  ? 'Statut du compte : il le garde s’il quitte la Direction.'
                  : undefined
            "
          >
            <input
              type="checkbox"
              role="switch"
              :checked="account.is_super_admin"
              :disabled="account.is_self || savingSuperAdminId !== null"
              :aria-label="`Super-admin : ${account.name}`"
              @change="setSuperAdmin(account, $event)"
            />
            <span class="direction-switch__track" aria-hidden="true">
              <span class="direction-switch__thumb">
                <Icon
                  v-if="savingSuperAdminId === account.id"
                  name="lucide:loader-circle"
                  size="10"
                  class="direction-spin"
                />
              </span>
            </span>
            Super-admin
          </label>
        </div>
      </article>
      <div v-if="!visibleAccounts.length" class="direction-empty">
        <Icon
          :name="superAdminSearch ? 'lucide:search-x' : 'lucide:users-round'"
          size="21"
        />
        <p>
          {{
            superAdminSearch
              ? 'Aucun compte ne correspond à cette recherche.'
              : superAdminFilter !== 'all'
                ? 'Aucun compte dans ce filtre.'
                : 'Aucun compte validé.'
          }}
        </p>
      </div>
    </section>
  </main>
</template>

<style scoped>
.direction-page {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: clamp(22px, 4vw, 48px);
  background: var(--dp-bg);
}
.direction-header,
.direction-section,
.direction-error {
  width: 100%;
  margin-right: 0;
  margin-left: 0;
}
.direction-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 24px;
  margin-bottom: 22px;
}
.direction-eyebrow {
  margin-bottom: 9px;
  color: var(--dp-accent);
  font-size: 10px;
  font-weight: 800;
  letter-spacing: 0.15em;
}
.direction-header h1 {
  margin: 0;
  font-size: clamp(28px, 3.2vw, 38px);
  letter-spacing: -0.04em;
}
.direction-header p,
.direction-section__heading p {
  margin: 9px 0 0;
  color: var(--dp-text-2);
  font-size: 13px;
  line-height: 1.6;
}
.direction-count {
  display: grid;
  min-width: 126px;
  grid-template-columns: auto auto;
  align-items: center;
  gap: 3px 10px;
  padding: 14px 16px;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background:
    linear-gradient(
      145deg,
      color-mix(in srgb, var(--dp-lift) 2.5%, transparent),
      transparent 70%
    ),
    var(--dp-panel);
  color: var(--dp-accent);
}
.direction-count strong {
  color: var(--dp-text);
  font-size: 21px;
  font-variant-numeric: tabular-nums;
}
.direction-count span {
  grid-column: 2;
  color: var(--dp-text-2);
  font-size: 11px;
}
.direction-overview {
  display: flex;
  gap: 8px;
}
.direction-count--muted {
  color: var(--dp-text-dim);
}
.direction-section {
  margin-bottom: 18px;
  padding: clamp(18px, 2.5vw, 28px);
  border: 1px solid var(--dp-line);
  border-radius: 18px;
  background: var(--dp-panel);
  box-shadow: 0 16px 40px rgba(0, 0, 0, 0.14);
}
.direction-section__heading {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 18px;
  margin-bottom: 20px;
}
.direction-section h2 {
  margin: 0;
  font-size: 20px;
  letter-spacing: -0.02em;
}
.direction-form {
  display: grid;
  grid-template-columns: minmax(200px, 1fr) 150px;
  align-items: end;
  gap: 12px;
}
.direction-form > label {
  display: grid;
  gap: 6px;
  color: var(--dp-text-2);
  font-size: 10px;
  font-weight: 650;
}
.direction-form input:not([type='checkbox']) {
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
.direction-color-field {
  min-width: 0;
}
.direction-color-control {
  display: flex;
  min-height: 36px;
  align-items: center;
  gap: 8px;
}
.direction-color-control code,
.direction-grade__title code {
  color: var(--dp-text-dim);
  font-size: 10px;
}
.direction-form fieldset {
  display: grid;
  grid-column: 1 / -1;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 260px), 1fr));
  gap: 11px 16px;
  margin: 0;
  padding: 14px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
}
.direction-form legend {
  padding: 0 6px;
  color: var(--dp-text-dim);
  font-size: 10px;
}
.direction-form fieldset label {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  color: var(--dp-text-2);
  font-size: 11px;
  line-height: 1.5;
}
.direction-button {
  display: inline-flex;
  min-height: 38px;
  align-items: center;
  justify-content: center;
  gap: 7px;
  padding: 0 12px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  color: var(--dp-text-2);
  background: transparent;
  font-size: 10px;
  font-weight: 650;
  cursor: pointer;
  transition:
    background 0.16s ease,
    border-color 0.16s ease,
    transform 0.16s ease;
}
.direction-button--primary {
  justify-self: start;
  color: color-mix(in srgb, var(--dp-accent) 15%, var(--dp-on-accent));
  border-color: transparent;
  background: var(--dp-accent);
}
.direction-button--danger {
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}
.direction-button:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}
.direction-grade {
  display: grid;
  grid-template-columns: 58px minmax(0, 1fr) auto;
  align-items: center;
  gap: 16px;
  padding: 16px;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background: var(--dp-panel-2);
}
.direction-grade + .direction-grade {
  margin-top: 10px;
}
.direction-grade__level {
  display: grid;
  width: 58px;
  height: 58px;
  place-content: center;
  justify-items: center;
  border: 1px solid color-mix(in srgb, var(--grade-color) 60%, transparent);
  border-radius: 14px;
  color: var(--grade-color);
  background: color-mix(in srgb, var(--grade-color) 16%, transparent);
}
.direction-grade__level span {
  font-size: 9px;
}
.direction-grade__level strong {
  font-size: 21px;
}
.direction-grade__main {
  min-width: 0;
}
.direction-grade__title {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 10px;
}
.direction-grade__title h3 {
  margin: 0;
  font-size: 15px;
}
.direction-grade__title > span:last-child {
  padding: 4px 8px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  color: var(--dp-text-2);
  background: color-mix(in srgb, var(--dp-lift) 2.5%, transparent);
  font-size: 10px;
}
.direction-grade__swatch {
  width: 11px;
  height: 11px;
  border: 1px solid color-mix(in srgb, var(--dp-lift) 25%, transparent);
  border-radius: 50%;
}
.direction-permissions {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 10px;
}
.direction-permissions > span {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 4px 9px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  color: var(--dp-text-2);
  background: color-mix(in srgb, var(--dp-lift) 2.5%, transparent);
  font-size: 10px;
}
.direction-permissions small,
.direction-muted {
  color: var(--dp-text-dim);
  font-size: 11px;
}
.direction-actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: 7px;
}
.direction-empty {
  display: grid;
  min-height: 170px;
  justify-items: center;
  align-content: center;
  gap: 10px;
  padding: 24px;
  border: 1px dashed var(--dp-line-strong);
  border-radius: 14px;
  color: var(--dp-text-dim);
  text-align: center;
  font-size: 12px;
}
.direction-search {
  display: flex;
  min-width: min(280px, 100%);
  min-height: 42px;
  align-items: center;
  gap: 9px;
  padding: 0 12px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  color: var(--dp-text-dim);
  background: var(--dp-bg);
}
.direction-search:focus-within {
  border-color: var(--dp-accent-line);
}
.direction-search input {
  width: 100%;
  min-width: 0;
  min-height: 38px;
  border: 0;
  outline: 0;
  color: var(--dp-text);
  background: transparent;
  font: inherit;
  font-size: 12px;
}
.direction-empty {
  display: grid;
  justify-items: center;
  gap: 9px;
}
.direction-empty p {
  margin: 0;
}
.direction-button--primary {
  text-decoration: none;
}
.direction-page {
  background:
    radial-gradient(
      ellipse at 86% 0,
      color-mix(in srgb, var(--dp-accent) 11%, transparent),
      transparent 40%
    ),
    var(--dp-bg);
}
.direction-header {
  padding: clamp(22px, 3vw, 34px);
  border: 1px solid var(--dp-line);
  border-radius: 22px;
  background:
    linear-gradient(
      110deg,
      color-mix(in srgb, var(--dp-accent) 12%, transparent),
      transparent 72%
    ),
    var(--dp-panel);
  box-shadow: 0 18px 48px rgba(0, 0, 0, 0.16);
}
.direction-header h1 {
  letter-spacing: -0.03em;
}
.direction-header__actions {
  display: flex;
  align-items: center;
  gap: 10px;
}
/* Comme Ressources humaines : la recherche rétrécit quand la place manque,
   le bouton garde sa taille et ne sort jamais du cadre. */
.direction-section__tools {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 10px;
  min-width: 0;
}
.direction-section__tools .direction-search {
  width: min(280px, 100%);
  min-width: 0;
}
.direction-section__tools .direction-add {
  flex-shrink: 0;
}
.direction-add {
  min-height: 42px;
  padding: 0 16px;
  font-size: 11px;
  white-space: nowrap;
}
.direction-section {
  background:
    linear-gradient(
      145deg,
      color-mix(in srgb, var(--dp-lift) 2.5%, transparent),
      transparent 55%
    ),
    var(--dp-panel);
}
.direction-grade {
  transition:
    border-color 0.16s ease,
    background 0.16s ease,
    transform 0.16s ease;
}
.direction-grade:hover {
  transform: translateY(-1px);
  border-color: var(--dp-line-strong);
  background: var(--dp-panel-2);
}
.direction-form input:focus-visible,
.direction-search:focus-within {
  outline: 2px solid color-mix(in srgb, var(--dp-accent) 24%, transparent);
  outline-offset: 1px;
}
.direction-button:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}
.direction-button:hover:not(:disabled) {
  border-color: var(--dp-line-strong);
  color: var(--dp-text);
  background-color: var(--dp-panel-3);
}
.direction-button--primary:hover:not(:disabled) {
  filter: brightness(1.08);
  color: color-mix(in srgb, var(--dp-accent) 15%, var(--dp-on-accent));
  background: var(--dp-accent);
}
.direction-grade-form__intro {
  margin: 0 0 14px;
  color: var(--dp-text-dim);
  font-size: 12px;
}
.direction-grade-form .direction-form {
  gap: 14px;
}
.direction-grade-form .direction-form > label {
  font-size: 11px;
}
.direction-grade-form .direction-form input:not([type='checkbox']) {
  min-height: 40px;
  font-size: 12px;
}
.direction-grade-form .direction-form fieldset {
  gap: 12px 16px;
}
.direction-grade-form .direction-form fieldset label {
  line-height: 1.5;
}
/* Droits du grade : cartes cochables rangées par page. */
.direction-form fieldset.direction-rights {
  display: grid;
  grid-template-columns: 1fr;
  gap: 14px;
  padding: 16px;
  background: color-mix(in srgb, var(--dp-bg) 55%, transparent);
}
.direction-rights legend {
  padding: 0 6px;
  color: var(--dp-text);
  font-size: 12px;
  font-weight: 700;
}
.direction-vision__grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 180px), 1fr));
  gap: 8px;
}
.direction-vision__item {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr);
  min-width: 0;
  grid-template-rows: auto 1fr auto auto;
  align-items: start;
  gap: 8px 10px;
  padding: 10px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  background: var(--dp-panel-2);
}
.direction-vision__text {
  display: grid;
  flex: 1;
  gap: 2px;
  min-width: 0;
}
.direction-vision__text strong {
  color: var(--dp-text);
  font-size: 12px;
}
.direction-vision__text code,
.direction-vision__auto {
  color: var(--dp-text-dim);
  font-size: 10px;
}
.direction-vision__warning {
  display: flex;
  grid-column: 1 / -1;
  align-items: start;
  gap: 6px;
  color: var(--dp-warn);
  font-size: 11px;
  line-height: 1.4;
}
.direction-vision__explanation {
  grid-column: 1 / -1;
  color: var(--dp-text-2);
  font-size: 11px;
  line-height: 1.4;
}
.direction-vision__auto,
.direction-vision__reset {
  grid-column: 1 / -1;
  justify-self: start;
}
.direction-vision__reset {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  min-height: 28px;
  padding: 0 9px;
  border: 1px solid var(--dp-line);
  border-radius: 8px;
  color: var(--dp-text-2);
  background: transparent;
  font: inherit;
  font-size: 11px;
  cursor: pointer;
}
.direction-vision__reset:hover {
  border-color: var(--dp-line-strong);
  color: var(--dp-text);
}
.direction-vision__reset:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}
.direction-rights__hint {
  margin: -4px 0 0;
  color: var(--dp-text-dim);
  font-size: 11px;
}
.direction-rights__group {
  display: grid;
  gap: 8px;
}
.direction-rights__group h4 {
  margin: 0;
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}
.direction-rights__grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 240px), 1fr));
  gap: 8px;
}
.direction-form fieldset label.direction-right {
  position: relative;
  display: flex;
  align-items: center;
  gap: 11px;
  padding: 11px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 11px;
  background: var(--dp-panel);
  cursor: pointer;
  transition:
    border-color 0.15s,
    background 0.15s;
}
.direction-right:hover {
  border-color: var(--dp-line-strong);
}
.direction-right input {
  position: absolute;
  opacity: 0;
  pointer-events: none;
}
.direction-right:has(input:focus-visible) {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}
.direction-right__icon {
  display: grid;
  flex: none;
  width: 32px;
  height: 32px;
  place-items: center;
  border-radius: 9px;
  color: var(--dp-text-dim);
  background: color-mix(in srgb, var(--dp-text) 6%, transparent);
}
.direction-right__body {
  display: grid;
  flex: 1;
  min-width: 0;
  gap: 2px;
}
.direction-right__body strong {
  color: var(--dp-text);
  font-size: 12px;
  font-weight: 650;
}
.direction-right__body small {
  color: var(--dp-text-dim);
  font-size: 10.5px;
  line-height: 1.4;
}
.direction-right__check {
  flex: none;
  color: var(--dp-text-dim);
}
.direction-right.is-on {
  border-color: color-mix(in srgb, var(--dp-accent) 55%, transparent);
  background: color-mix(in srgb, var(--dp-accent) 9%, var(--dp-panel));
}
.direction-right.is-on .direction-right__icon {
  color: var(--dp-accent);
  background: color-mix(in srgb, var(--dp-accent) 16%, transparent);
}
.direction-right.is-on .direction-right__check {
  color: var(--dp-accent);
}
.direction-nav {
  display: flex;
  gap: 6px;
  width: 100%;
  margin: 0 0 16px;
  padding: 7px;
  overflow-x: auto;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background: var(--dp-panel);
}
.direction-nav button {
  display: inline-flex;
  min-height: 42px;
  align-items: center;
  gap: 8px;
  padding: 0 14px;
  border: 1px solid transparent;
  border-radius: 9px;
  color: var(--dp-text-2);
  background: transparent;
  font: inherit;
  font-size: 11px;
  font-weight: 650;
  cursor: pointer;
  white-space: nowrap;
  transition:
    background 0.15s ease,
    color 0.15s ease;
}
.direction-nav button:hover {
  color: var(--dp-text);
  background: var(--dp-panel-2);
}
.direction-nav button.is-active {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.direction-nav button:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: -2px;
}
/* Compteurs des onglets. Pas les icônes : elles se dessinent avec leur fond. */
.direction-nav button span:not(.iconify) {
  display: grid;
  min-width: 20px;
  height: 20px;
  place-items: center;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  color: var(--dp-text);
  background: var(--dp-panel-3);
  font-size: 9px;
  font-variant-numeric: tabular-nums;
}
.direction-nav button.is-active span:not(.iconify) {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: color-mix(in srgb, var(--dp-accent) 13%, transparent);
}
.direction-radio-create {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  gap: 12px;
  margin-bottom: 18px;
  padding: 14px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
}
.direction-radio-create > label:first-child {
  display: grid;
  flex: 1 1 220px;
  gap: 6px;
  color: var(--dp-text-2);
  font-size: 10px;
  font-weight: 650;
}
.direction-radio-create input:not([type='checkbox']),
.direction-radio__serial {
  width: 100%;
  min-width: 0;
  min-height: 38px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  padding: 0 11px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font-family: ui-monospace, 'SFMono-Regular', monospace;
  font-size: 12px;
}
.direction-radio-create input:focus-visible,
.direction-radio__serial:focus-visible {
  outline: 2px solid color-mix(in srgb, var(--dp-accent) 24%, transparent);
  outline-offset: 1px;
  border-color: var(--dp-accent-line);
}
.direction-check {
  display: inline-flex;
  min-height: 38px;
  align-items: center;
  gap: 8px;
  color: var(--dp-text-2);
  font-size: 11px;
  cursor: pointer;
}
.direction-check input {
  accent-color: var(--dp-accent);
}
.direction-radio-cols,
.direction-radio {
  display: grid;
  grid-template-columns: minmax(120px, 1fr) minmax(0, 1.4fr) 100px 40px;
  align-items: center;
  gap: 12px;
}
.direction-radio-cols {
  padding: 0 12px 8px;
  color: var(--dp-text-dim);
  font-size: 9px;
  font-weight: 700;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}
.direction-radio {
  padding: 10px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
}
.direction-radio + .direction-radio {
  margin-top: 8px;
}
.direction-radio__serial {
  min-height: 34px;
  background: transparent;
  border-color: transparent;
}
.direction-radio__serial:hover:not(:disabled) {
  border-color: var(--dp-line-strong);
  background: var(--dp-bg);
}
.direction-radio__holder {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 8px;
  color: var(--dp-text);
  font-size: 12px;
  font-weight: 600;
}
.direction-radio__holder > .direction-radio__name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.direction-radio__holder .direction-grade__badge {
  flex-shrink: 0;
}
.direction-radio__status {
  justify-self: start;
  padding: 4px 9px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 700;
}
.direction-radio__status[data-status='on'] {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.direction-radio__status[data-status='standby'] {
  border-color: var(--dp-warn-line);
  color: var(--dp-warn);
  background: var(--dp-warn-soft);
}
.direction-radio .direction-button {
  min-height: 34px;
  padding: 0;
}
.direction-grade__badge {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 3px 8px;
  border: 1px solid color-mix(in srgb, var(--dp-info) 45%, transparent);
  border-radius: 999px;
  color: var(--dp-info);
  background: var(--dp-info-soft);
  font-size: 10px;
  font-weight: 650;
}
.direction-grade__badge--chief {
  border-color: var(--dp-warn-line);
  color: var(--dp-warn);
  background: var(--dp-warn-soft);
}
.direction-grade__badge--dev {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.direction-grade__badge--staff-21 {
  border-color: var(--dp-info-line);
  color: var(--dp-info);
  background: var(--dp-info-soft);
}
.direction-warning {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0 0 14px;
  padding: 10px 12px;
  border: 1px solid var(--dp-warn-line);
  border-radius: 12px;
  color: var(--dp-warn);
  background: var(--dp-warn-soft);
  font-size: 12px;
}
.direction-chief-note {
  margin: 0 0 14px;
  font-size: 12px;
}
.direction-account-filters {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-bottom: 14px;
}
.direction-account-filter {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-height: 32px;
  padding: 0 11px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  color: var(--dp-text-2);
  background: transparent;
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
}
.direction-account-filter span {
  padding: 1px 6px;
  border-radius: 999px;
  color: var(--dp-text-dim);
  background: color-mix(in srgb, var(--dp-text) 8%, transparent);
  font-size: 10px;
}
.direction-account-filter:hover {
  border-color: var(--dp-line-strong);
}
.direction-account-filter.is-active {
  border-color: color-mix(in srgb, var(--dp-accent) 55%, transparent);
  color: var(--dp-text);
  background: color-mix(in srgb, var(--dp-accent) 12%, transparent);
}
.direction-account-filter.is-active span {
  color: var(--dp-accent);
}
.direction-account-cols,
.direction-account {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1.1fr) minmax(240px, auto);
  align-items: center;
  gap: 14px;
}
.direction-account-cols {
  padding: 0 14px 8px;
  color: var(--dp-text-dim);
  font-size: 9px;
  font-weight: 700;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}
.direction-account-cols span:last-child {
  text-align: right;
}
.direction-account {
  position: relative;
  padding: 10px 14px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
  transition:
    border-color 0.15s,
    background 0.15s;
}
.direction-account:hover {
  border-color: var(--dp-line-strong);
}
.direction-account + .direction-account {
  margin-top: 6px;
}
.direction-account.is-admin {
  border-color: color-mix(in srgb, var(--dp-accent) 35%, var(--dp-line));
  background: color-mix(in srgb, var(--dp-accent) 5%, var(--dp-panel-2));
}
/* Droits d'admin : petit bouclier sur l'avatar plutôt qu'une barre. */
.direction-account__avatar {
  position: relative;
}
.direction-account__badge {
  position: absolute;
  right: -4px;
  bottom: -3px;
  display: grid;
  width: 16px;
  height: 16px;
  place-items: center;
  border: 2px solid color-mix(in srgb, var(--dp-accent) 5%, var(--dp-panel-2));
  border-radius: 50%;
  color: var(--dp-on-accent);
  background: var(--dp-accent);
}
.direction-account__name {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 11px;
}
.direction-account__avatar {
  display: grid;
  flex: none;
  width: 34px;
  height: 34px;
  place-items: center;
  border: 1px solid color-mix(in srgb, var(--grade-color) 60%, transparent);
  border-radius: 50%;
  color: var(--dp-text);
  background: color-mix(in srgb, var(--grade-color) 22%, var(--dp-panel));
  font-size: 11px;
  font-weight: 700;
  letter-spacing: 0.02em;
}
.direction-account__ident {
  display: grid;
  min-width: 0;
  gap: 2px;
}
.direction-account__ident strong,
.direction-account__ident small,
.direction-account__tile > span:not(.direction-account__grade) {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.direction-account__ident strong {
  color: var(--dp-text);
  font-size: 12px;
}
.direction-account__ident strong em {
  margin-left: 6px;
  padding: 1px 6px;
  border-radius: 999px;
  color: var(--dp-accent);
  background: color-mix(in srgb, var(--dp-accent) 14%, transparent);
  font-size: 9px;
  font-style: normal;
  font-weight: 700;
  vertical-align: 1px;
}
.direction-account__ident small {
  color: var(--dp-text-dim);
  font-size: 10px;
}
.direction-account__tile {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 8px;
  color: var(--dp-text-2);
  font-size: 12px;
}
.direction-account__tile > .iconify {
  flex: none;
  color: var(--dp-text-dim);
}
.direction-account__tile.is-empty {
  color: var(--dp-text-dim);
  font-style: italic;
}
.direction-account__grade {
  flex-shrink: 0;
  padding: 3px 8px;
  border: 1px solid color-mix(in srgb, var(--grade-color) 55%, transparent);
  border-radius: 999px;
  color: var(--dp-text);
  background: color-mix(in srgb, var(--grade-color) 18%, transparent);
  font-size: 10px;
  font-weight: 650;
}
.direction-account__status {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: flex-end;
  gap: 8px;
}
.direction-switch.is-locked {
  color: var(--dp-text-dim);
  cursor: not-allowed;
  opacity: 0.45;
  filter: grayscale(1);
}
.direction-switch {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  color: var(--dp-text-2);
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
}
.direction-switch input {
  position: absolute;
  opacity: 0;
  pointer-events: none;
}
.direction-switch__track {
  position: relative;
  display: inline-block;
  width: 32px;
  height: 18px;
  border: 1px solid var(--dp-line-strong);
  border-radius: 999px;
  background: var(--dp-bg);
  transition:
    background 0.15s,
    border-color 0.15s;
}
.direction-switch__thumb {
  position: absolute;
  top: 2px;
  left: 2px;
  display: grid;
  width: 12px;
  height: 12px;
  place-items: center;
  border-radius: 50%;
  color: var(--dp-bg);
  background: var(--dp-text-dim);
  transition:
    transform 0.15s,
    background 0.15s;
}
.direction-switch input:checked + .direction-switch__track {
  border-color: var(--dp-accent);
  background: color-mix(in srgb, var(--dp-accent) 35%, transparent);
}
.direction-switch input:checked + .direction-switch__track .direction-switch__thumb {
  transform: translateX(14px);
  background: var(--dp-accent);
}
.direction-switch input:checked ~ * {
  color: var(--dp-text);
}
.direction-switch input:focus-visible + .direction-switch__track {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}
.direction-switch input:disabled + .direction-switch__track {
  opacity: 0.6;
}
.direction-switch:not(.is-locked):has(input:disabled) {
  cursor: progress;
}
@media (max-width: 760px) {
  .direction-account-cols {
    display: none;
  }
  .direction-account {
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
  }
  .direction-account__status {
    justify-content: flex-start;
    padding-left: 45px;
  }
}
.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  margin: -1px;
  padding: 0;
  overflow: hidden;
  clip: rect(0, 0, 0, 0);
  white-space: nowrap;
  border: 0;
}
/* --- Radios : une seule liste, lignes séparées par un filet. --- */
.direction-radio-create {
  flex-wrap: nowrap;
  align-items: center;
  margin: 0;
  padding: 0;
  border: 0;
  background: none;
}
.direction-radio-create > label.direction-search {
  display: flex;
  flex: 0 1 280px;
  gap: 9px;
  color: var(--dp-text-dim);
  font-size: 12px;
  font-weight: 400;
}
.direction-radio-create .direction-search input {
  min-height: 0;
  padding: 0;
  border: 0;
  background: transparent;
  outline: none;
  letter-spacing: 0.04em;
}
.direction-radio-list {
  overflow: hidden;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background: var(--dp-panel-2);
}
.direction-radio-cols,
.direction-radio {
  grid-template-columns: minmax(140px, 0.8fr) minmax(0, 1.6fr) 110px 36px;
  gap: 16px;
}
.direction-radio-cols {
  padding: 11px 18px;
  border-bottom: 1px solid var(--dp-line);
  background: color-mix(in srgb, var(--dp-lift) 2%, transparent);
}
.direction-radio {
  padding: 8px 18px 8px 12px;
  border: 0;
  border-radius: 0;
  background: transparent;
  transition: background 0.12s ease;
}
.direction-radio + .direction-radio {
  margin-top: 0;
  border-top: 1px solid var(--dp-line);
}
.direction-radio:hover {
  background: color-mix(in srgb, var(--dp-lift) 2.5%, transparent);
}
.direction-radio__serial {
  justify-self: start;
  width: auto;
  max-width: 100%;
  min-height: 32px;
  border-radius: 8px;
  color: var(--dp-text);
  font-size: 12.5px;
  font-weight: 600;
  letter-spacing: 0.06em;
  field-sizing: content;
  min-width: 110px;
}
.direction-radio__holder {
  gap: 10px;
  font-size: 12.5px;
}
.direction-radio__avatar {
  display: grid;
  flex: 0 0 28px;
  width: 28px;
  height: 28px;
  place-items: center;
  border-radius: 50%;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
  font-size: 10px;
  font-weight: 750;
  letter-spacing: 0.02em;
}
.direction-muted .direction-radio__avatar {
  color: var(--dp-text-dim);
  background: color-mix(in srgb, var(--dp-lift) 5%, transparent);
}
.direction-muted .direction-radio__name {
  color: var(--dp-text-dim);
  font-weight: 500;
  font-style: italic;
}
.direction-radio__holder .direction-grade__badge {
  border: 0;
  background: color-mix(in srgb, var(--dp-info) 13%, transparent);
}
.direction-radio__status {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 5px 10px;
  border: 0;
  color: var(--dp-text-dim);
  background: color-mix(in srgb, var(--dp-lift) 5%, transparent);
  letter-spacing: 0.04em;
}
.direction-radio__status i {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: currentColor;
  opacity: 0.8;
}
.direction-radio__status[data-status='on'],
.direction-radio__status[data-status='standby'] {
  border: 0;
}
.direction-radio__status[data-status='on'] i {
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--dp-accent) 25%, transparent);
}
/* Suppression : discrète au repos, rouge au survol de la ligne ou du bouton. */
.direction-radio .direction-button--danger {
  width: 34px;
  min-height: 34px;
  border: 0;
  border-radius: 8px;
  color: var(--dp-text-dim);
  background: transparent;
}
.direction-radio:hover .direction-button--danger:not(:disabled) {
  color: var(--dp-danger);
}
.direction-radio .direction-button--danger:hover:not(:disabled),
.direction-radio .direction-button--danger:focus-visible {
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}

/* Onglets : actif en vert doux, sans bordure, comme le reste de l'app. */
.direction-nav {
  gap: 4px;
  padding: 6px;
}
.direction-nav button {
  min-height: 38px;
  border: 0;
}
.direction-nav button:hover {
  background: color-mix(in srgb, var(--dp-lift) 4%, transparent);
}
.direction-nav button.is-active {
  background: var(--dp-accent-soft);
}
.direction-nav button span:not(.iconify) {
  border: 0;
  background: color-mix(in srgb, var(--dp-lift) 7%, transparent);
}
.direction-nav button.is-active span:not(.iconify) {
  border: 0;
  background: color-mix(in srgb, var(--dp-accent) 16%, transparent);
}

@media (max-width: 760px) {
  .direction-radio-cols {
    display: none;
  }
  .direction-radio {
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 8px;
  }
  .direction-radio__serial,
  .direction-radio__holder {
    grid-column: 1 / -1;
  }
  .direction-radio .direction-button {
    width: 40px;
  }
  .direction-radio {
    padding: 10px 12px;
  }
}
.direction-error {
  display: flex;
  align-items: center;
  gap: 9px;
  margin-bottom: 14px;
  padding: 12px 14px;
  border: 1px solid var(--dp-danger-line);
  border-radius: 12px;
  color: color-mix(in srgb, var(--dp-danger) 50%, var(--dp-lift));
  background: var(--dp-danger-soft);
  font-size: 12px;
}
.direction-error span {
  flex: 1;
}
.direction-error button {
  color: inherit;
}
.direction-spin {
  animation: direction-spin 1s linear infinite;
}
@keyframes direction-spin {
  to {
    transform: rotate(360deg);
  }
}

/* Fréquences : une carte par fréquence, côte à côte. */
.direction-frequency-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(340px, 1fr));
  gap: 14px;
}
.direction-frequency {
  display: grid;
  gap: 14px;
  padding: 18px;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background: var(--dp-panel-2);
  transition: border-color 0.15s ease;
}
.direction-frequency:focus-within {
  border-color: var(--dp-accent-line);
}
.direction-frequency__head {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
}
.direction-frequency__icon {
  display: grid;
  flex: 0 0 36px;
  width: 36px;
  height: 36px;
  place-items: center;
  border-radius: 10px;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.direction-frequency__title {
  display: grid;
  gap: 3px;
  min-width: 0;
}
.direction-frequency__label {
  color: var(--dp-text);
  font-size: 13px;
  font-weight: 700;
}
.direction-frequency__range {
  overflow: hidden;
  color: var(--dp-text-dim);
  font-size: 11px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.direction-frequency__saving {
  margin-left: auto;
  color: var(--dp-text-dim);
}
/* Fréquence du Dispatch, en grand à droite de l'en-tête. */
.direction-frequency__current {
  display: grid;
  justify-items: end;
  gap: 2px;
  margin-left: auto;
  padding-left: 12px;
}
.direction-frequency__saving + .direction-frequency__current {
  margin-left: 0;
}
.direction-frequency__current small {
  color: var(--dp-text-dim);
  font-size: 9.5px;
  font-weight: 700;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.direction-frequency__current strong {
  color: var(--dp-accent);
  font-size: 22px;
  font-weight: 800;
  font-variant-numeric: tabular-nums;
  letter-spacing: -0.02em;
  line-height: 1;
}
.direction-frequency__current em {
  color: var(--dp-text-dim);
  font-size: 11px;
  font-style: normal;
  font-weight: 600;
  letter-spacing: 0;
}
.direction-frequency__current.is-empty strong {
  color: var(--dp-text-dim);
}
.direction-frequency__current.is-outside strong {
  color: var(--dp-warn);
}
/* Plage min → max, et position de la fréquence du Dispatch. */
.direction-frequency__gauge {
  position: relative;
  height: 8px;
  margin: 0 4px;
}
.direction-frequency__track {
  position: absolute;
  inset: 2px 0;
  border-radius: 999px;
  background: linear-gradient(
    90deg,
    color-mix(in srgb, var(--dp-accent) 25%, transparent),
    color-mix(in srgb, var(--dp-accent) 55%, transparent)
  );
}
.direction-frequency__marker {
  position: absolute;
  top: 50%;
  width: 14px;
  height: 14px;
  border: 3px solid var(--dp-panel-2);
  border-radius: 50%;
  background: var(--dp-accent);
  box-shadow: 0 0 0 1px var(--dp-accent-line);
  transform: translate(-50%, -50%);
  transition: left 0.25s ease;
}
.direction-frequency__gauge.is-outside .direction-frequency__track {
  background: color-mix(in srgb, var(--dp-warn) 30%, transparent);
}
.direction-frequency__gauge.is-outside .direction-frequency__marker {
  background: var(--dp-warn);
  box-shadow: 0 0 0 1px var(--dp-warn-line);
}
.direction-frequency__fields {
  display: flex;
  align-items: center;
  gap: 10px;
}
/* Trait entre min et max : se lit comme une plage. */
.direction-frequency__sep {
  flex: 0 0 14px;
  height: 2px;
  border-radius: 1px;
  background: var(--dp-line-strong);
}
.direction-frequency__field {
  display: flex;
  flex: 1;
  align-items: center;
  gap: 8px;
  min-width: 0;
  min-height: 40px;
  padding: 0 12px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  background: var(--dp-bg);
  cursor: text;
  transition: border-color 0.15s ease;
}
.direction-frequency__field:hover {
  border-color: var(--dp-line-strong);
}
.direction-frequency__field:focus-within {
  border-color: var(--dp-accent-line);
  outline: 2px solid color-mix(in srgb, var(--dp-accent) 24%, transparent);
  outline-offset: 1px;
}
.direction-frequency__field:has(.direction-frequency__input--invalid) {
  border-color: var(--dp-danger);
}
.direction-frequency__field > span {
  color: var(--dp-text-dim);
  font-size: 9.5px;
  font-weight: 700;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.direction-frequency__field > small {
  color: var(--dp-text-dim);
  font-size: 10.5px;
}
.direction-frequency__input {
  flex: 1;
  width: 100%;
  min-width: 0;
  padding: 0;
  border: 0;
  color: var(--dp-text);
  background: transparent;
  outline: none;
  font: inherit;
  font-size: 15px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
  text-align: right;
}
.direction-frequency__input::placeholder {
  color: var(--dp-text-dim);
  font-weight: 500;
}
.direction-frequency__input:disabled {
  opacity: 0.6;
  cursor: wait;
}
.direction-frequency__error {
  margin: -6px 0 0;
  color: var(--dp-danger);
  font-size: 10px;
}

@media (max-width: 760px) {
  .direction-page {
    padding: 22px 18px;
  }
  .direction-header {
    align-items: flex-start;
    flex-direction: column;
  }
  .direction-header__actions {
    width: 100%;
    flex-wrap: wrap;
  }
  .direction-overview {
    flex: 1;
  }
  .direction-count {
    flex: 1;
  }
  .direction-add {
    width: 100%;
  }
  .direction-section__heading {
    align-items: flex-start;
    flex-direction: column;
  }
  .direction-section__tools {
    width: 100%;
    flex-wrap: wrap;
  }
  .direction-section__tools .direction-search {
    flex: 1 1 100%;
  }
  .direction-search {
    width: 100%;
  }
  .direction-grade {
    grid-template-columns: 48px minmax(0, 1fr);
    align-items: start;
    gap: 12px;
    padding: 13px;
  }
  .direction-grade__level {
    width: 48px;
    height: 48px;
  }
  .direction-actions {
    grid-column: 2;
    width: auto;
    justify-content: flex-start;
    padding-left: 0;
  }
  .direction-form {
    grid-template-columns: 1fr;
  }
  .direction-form fieldset {
    grid-column: auto;
  }
}
</style>
