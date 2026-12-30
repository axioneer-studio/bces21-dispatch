<script setup lang="ts">
import ConfirmDialog from '~/components/ConfirmDialog.vue'

definePageMeta({ layout: 'dispatch' })
useHead({ title: 'Pôles & Spé' })

/**
 * Formations générales, rangées en pôles (ex. Pilote Medicopter, Stock,
 * Formateur) et en spécialités (ex. Médecin légiste). Les périodes d'essai et de
 * formation (Internes, Résidents) sont suivies par les formateurs dans la page
 * Formation, avec leurs propres routes (/api/formation).
 */
type TrainingCategory = 'pole' | 'specialty'

interface Training {
  id: number
  name: string
  /** Facultatif : sans emoji, la validation ne se voit que dans l'équipe. */
  emoji: string | null
  kind: 'general'
  category: TrainingCategory
  /** Droits donnés à ceux qui l'ont validée. */
  permissions: string[]
}

interface PermissionOption {
  key: string
  label: string
}

/** Rôle dans une formation. */
type MemberStatus = 'lead' | 'second' | 'validated' | 'in_progress'

interface TrainingMember {
  training_id: number
  employee_id: number
  status: MemberStatus
}

interface TrainingEmployee {
  id: number
  name: string
  phone: string | null
  grade_id: number | null
  grade_name: string | null
  grade_level: number | null
  grade_color: string | null
  /** AAAA-MM-JJ : ancienneté, à grade égal. */
  arrival_date: string | null
  /** Grade « Période d'essai » ou « En formation » : ne rejoint ni pôle ni spécialité. */
  in_formation: boolean
  competencies: string[]
}

interface TrainingPage {
  trainings: Training[]
  employees: TrainingEmployee[]
  members: TrainingMember[]
  permission_options: PermissionOption[]
  /** Ajouter, modifier et supprimer les formations : ceux qui gèrent l'hôpital. */
  can_manage: boolean
  /** Direction et « Gérer l'hôpital » : gèrent toute l'équipe et le Responsable. */
  can_assign_lead: boolean
  /** Tuile liée au compte connecté. */
  employee_id: number | null
}

/** Ce que chaque droit permet, sous son nom dans la fenêtre d'une formation. */
const PERMISSION_HINTS: Record<string, string> = {
  'training.validate':
    'Valide les formations de période d’essai et de période de formation.',
  'hospital.forensic': 'Autopsie, incinération et mise en cercueil à la morgue.',
  'human_resources.manage':
    'Ouvre Ressources humaines : gérer les employés et leurs compétences.',
  'stock.manage': 'Gestion des stocks du BCES (page Stock).',
}

/** Rôles d'une formation, dans leur ordre d'affichage. Seul « En cours » n'a pas l'emoji, ni la validation. */
const STATUSES: { value: MemberStatus; label: string; icon: string }[] = [
  { value: 'lead', label: 'Responsable', icon: 'lucide:crown' },
  { value: 'second', label: 'Second', icon: 'lucide:shield' },
  { value: 'validated', label: 'Validé', icon: 'lucide:check' },
  { value: 'in_progress', label: 'En cours', icon: 'lucide:hourglass' },
]
const STATUS_RANK = Object.fromEntries(
  STATUSES.map((status, index) => [status.value, index]),
) as Record<MemberStatus, number>

const toast = useAppToast()

const trainings = ref<Training[]>([])
const employees = ref<TrainingEmployee[]>([])
const members = ref<TrainingMember[]>([])
const canManage = ref(false)
const canAssignLead = ref(false)
const ownEmployeeId = ref<number | null>(null)
const permissionOptions = ref<PermissionOption[]>([])

function permissionLabel(key: string) {
  return permissionOptions.value.find((option) => option.key === key)?.label ?? key
}
const loaded = ref(false)
const loadError = ref('')
/** Validations en cours, par « formation:employé ». */
const busy = ref<string[]>([])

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

/** Un même emoji peut s'écrire avec ou sans sélecteur de variante (U+FE0F). */
function emojiKey(value: string) {
  return value.replace(/️/g, '').trim()
}

/** Validée : par l'emoji dans les compétences, ou, sans emoji, par un rôle autre que « En cours ». */
function hasTraining(employee: TrainingEmployee, training: Training) {
  const emoji = training.emoji
  if (!emoji) {
    return members.value.some(
      (member) =>
        member.training_id === training.id &&
        member.employee_id === employee.id &&
        member.status !== 'in_progress',
    )
  }
  return employee.competencies.some((item) => emojiKey(item) === emojiKey(emoji))
}

/** Le compte connecté est le Responsable de cette formation. */
/** Rôle du compte connecté dans cette formation (Responsable, Second, En cours), s'il en a un. */
function ownStatus(training: Training): MemberStatus | null {
  if (ownEmployeeId.value === null) return null
  return (
    members.value.find(
      (member) =>
        member.training_id === training.id && member.employee_id === ownEmployeeId.value,
    )?.status ?? null
  )
}

/**
 * Rôles que le compte peut donner, changer ou retirer : la Direction et
 * « Gérer l'hôpital » tous, le Responsable Second, Validé et En cours, le
 * Second Validé et En cours.
 */
function assignableStatuses(training: Training) {
  if (canAssignLead.value) return STATUSES
  const own = ownStatus(training)
  if (own === 'lead') return STATUSES.filter((status) => status.value !== 'lead')
  if (own === 'second')
    return STATUSES.filter(
      (status) => status.value === 'validated' || status.value === 'in_progress',
    )
  return []
}

/** Gérer l'équipe d'une formation : la Direction, son Responsable et ses Seconds. */
function canEditRoster(training: Training) {
  return assignableStatuses(training).length > 0
}

/** Un membre ne se change ou ne se retire que si son rôle fait partie de ceux que le compte peut donner. */
function canEditRow(training: Training, status: MemberStatus) {
  return assignableStatuses(training).some((item) => item.value === status)
}

function memberStatus(
  training: Training,
  employee: TrainingEmployee,
): MemberStatus | null {
  const member = members.value.find(
    (item) => item.training_id === training.id && item.employee_id === employee.id,
  )
  if (member) return member.status
  return hasTraining(employee, training) ? 'validated' : null
}

/**
 * Équipe d'une formation : Responsables, Seconds, Validés puis En cours ; puis
 * du plus haut grade au plus bas (niveau 1 = le plus haut) ; puis le plus
 * ancien d'abord (date d'arrivée) ; puis par ordre alphabétique. Sans grade ou
 * sans date d'arrivée : en dernier.
 */
function compareRosterRows(
  a: { employee: TrainingEmployee; status: MemberStatus },
  b: { employee: TrainingEmployee; status: MemberStatus },
) {
  return (
    STATUS_RANK[a.status] - STATUS_RANK[b.status] ||
    compareEmployees(a.employee, b.employee)
  )
}

/** Grade (le plus haut d'abord), ancienneté, puis ordre alphabétique. */
function compareEmployees(a: TrainingEmployee, b: TrainingEmployee) {
  const gradeA = a.grade_level ?? Number.POSITIVE_INFINITY
  const gradeB = b.grade_level ?? Number.POSITIVE_INFINITY
  if (gradeA !== gradeB) return gradeA < gradeB ? -1 : 1
  const arrivalA = a.arrival_date ?? '9999-12-31'
  const arrivalB = b.arrival_date ?? '9999-12-31'
  if (arrivalA !== arrivalB) return arrivalA < arrivalB ? -1 : 1
  return a.name.localeCompare(b.name, 'fr', { sensitivity: 'base' })
}

function rosterFor(training: Training) {
  return employees.value
    .map((employee) => ({ employee, status: memberStatus(training, employee) }))
    .filter(
      (row): row is { employee: TrainingEmployee; status: MemberStatus } =>
        row.status !== null,
    )
    .sort(compareRosterRows)
}

/** Employés qui ont validé la formation (l'emoji), quel que soit leur rôle. */
function validatedFor(training: Training) {
  return employees.value.filter((employee) => hasTraining(employee, training))
}

/** Choix de la catégorie dans la fenêtre d'une formation. */
const CATEGORY_OPTIONS: {
  value: TrainingCategory
  label: string
  icon: string
  hint: string
}[] = [
  {
    value: 'pole',
    label: 'Pôle',
    icon: 'lucide:layers',
    hint: 'Équipe du service : Pilote Medicopter, Stock…',
  },
  {
    value: 'specialty',
    label: 'Spécialité',
    icon: 'lucide:stethoscope',
    hint: 'Compétence médicale : Médecin légiste…',
  },
]

/** Icône de chaque droit, dans la fenêtre et sur les cartes. */
const PERMISSION_ICONS: Record<string, string> = {
  'training.validate': 'lucide:graduation-cap',
  'hospital.forensic': 'lucide:skull',
  'human_resources.manage': 'lucide:users-round',
  'stock.manage': 'lucide:package',
}
const permissionIcon = (key: string) => PERMISSION_ICONS[key] ?? 'lucide:key-round'

/** Recherche : par nom de formation ou par employé de son équipe. */
const trainingSearch = ref('')
function matchesSearch(training: Training) {
  const query = trainingSearch.value.trim().toLocaleLowerCase('fr')
  if (!query) return true
  return [
    training.name,
    training.emoji ?? '',
    ...rosterFor(training).map((row) => row.employee.name),
  ]
    .join(' ')
    .toLocaleLowerCase('fr')
    .includes(query)
}

/** Une section par catégorie : les spécialités, puis les pôles. */
const sections = computed(() => [
  {
    category: 'specialty' as const,
    title: 'Spécialités',
    detail: 'Ex. Cardio-Thoracique, Kinésithérapie, Neurologie.',
    trainings: trainings.value.filter(
      (training) => training.category === 'specialty' && matchesSearch(training),
    ),
  },
  {
    category: 'pole' as const,
    title: 'Pôles',
    detail: 'Ex. Pôle Formation, Pôle Stock, Pôle Com / Event.',
    trainings: trainings.value.filter(
      (training) => training.category === 'pole' && matchesSearch(training),
    ),
  },
])

/** Employés à ajouter : ni déjà dans l'équipe, ni en période d'essai ou en formation. */
function candidatesFor(training: Training) {
  return employees.value
    .filter(
      (employee) => !employee.in_formation && memberStatus(training, employee) === null,
    )
    .sort(compareEmployees)
}

const { gradeColor } = useGradeColors()

/** Employés à ajouter, rangés par grade dans le menu. */
function candidateGroups(training: Training) {
  const groups: {
    label: string
    options: { value: string; label: string; color: string }[]
  }[] = []
  for (const employee of candidatesFor(training)) {
    const label = employee.grade_name ?? 'Sans grade'
    let group = groups.find((item) => item.label === label)
    if (!group) groups.push((group = { label, options: [] }))
    group.options.push({
      value: String(employee.id),
      label: employee.name,
      color:
        gradeColor(employee.grade_name, employee.grade_color) || 'var(--dp-text-dim)',
    })
  }
  return groups
}

/** Rôle choisi pour le prochain employé ajouté à chaque formation : « En cours » par défaut. */
const addStatus = reactive<Record<number, MemberStatus>>({})
const addStatusFor = (training: Training) => addStatus[training.id] ?? 'in_progress'

async function load() {
  try {
    const data = await $fetch<TrainingPage>('/api/trainings', {
      credentials: 'include',
    })
    trainings.value = data.trainings
    employees.value = data.employees
    members.value = data.members
    canManage.value = data.can_manage
    canAssignLead.value = data.can_assign_lead
    ownEmployeeId.value = data.employee_id
    permissionOptions.value = data.permission_options
    loadError.value = ''
  } catch (cause) {
    loadError.value = messageFromError(cause, 'Impossible de charger les formations.')
  } finally {
    loaded.value = true
  }
}

// --- Validation d'une formation pour un employé ---

/**
 * Donne un rôle à l'employé dans la formation (« validated » pour une simple
 * validation), ou l'en retire avec `null` : l'emoji suit le rôle. Avec emoji, le
 * Validé n'a pas de ligne dans l'équipe ; sans emoji, il en a une.
 */
async function setStatus(
  training: Training,
  employee: TrainingEmployee,
  status: MemberStatus | null,
) {
  const key = `${training.id}:${employee.id}`
  if (busy.value.includes(key)) return
  busy.value = [...busy.value, key]
  try {
    const updated = await $fetch<TrainingEmployee>(
      `/api/trainings/${training.id}/employees/${employee.id}`,
      {
        method: status ? 'PUT' : 'DELETE',
        body: status ? { status } : undefined,
        credentials: 'include',
      },
    )
    employee.competencies = updated.competencies
    members.value = members.value.filter(
      (item) => item.training_id !== training.id || item.employee_id !== employee.id,
    )
    if (status && (status !== 'validated' || !training.emoji)) {
      members.value = [
        ...members.value,
        { training_id: training.id, employee_id: employee.id, status },
      ]
    }
  } catch (cause) {
    toast.error(messageFromError(cause, 'Validation de la formation impossible.'))
  } finally {
    busy.value = busy.value.filter((item) => item !== key)
  }
}

function addEmployee(training: Training, id: string) {
  const employee = employees.value.find((item) => item.id === Number(id))
  if (employee) void setStatus(training, employee, addStatusFor(training))
}

// --- Ajout, modification et suppression d'une formation ---

const dialogVisible = ref(false)
const dialogError = ref('')
const editingId = ref<number | null>(null)
const saving = ref(false)
const form = reactive({
  name: '',
  emoji: '',
  category: 'pole' as TrainingCategory,
  permissions: [] as string[],
})

/** Ouvre la fenêtre pour une formation de la catégorie de la section (elle ne se choisit pas). */
async function openDialog(category: TrainingCategory, training?: Training) {
  editingId.value = training?.id ?? null
  form.category = category
  form.name = training?.name ?? ''
  form.emoji = training?.emoji ?? ''
  form.permissions = [...(training?.permissions ?? [])]
  dialogError.value = ''
  dialogVisible.value = true
}

function closeDialog() {
  if (!saving.value) dialogVisible.value = false
}

async function saveTraining() {
  if (saving.value) return
  if (!form.name.trim()) {
    dialogError.value = 'Donnez un nom à la formation.'
    return
  }
  dialogError.value = ''
  saving.value = true
  try {
    const body = {
      name: form.name,
      emoji: form.emoji.trim() || null,
      category: form.category,
      permissions: form.permissions,
    }
    if (editingId.value) {
      await $fetch<Training>(`/api/trainings/${editingId.value}`, {
        method: 'PATCH',
        body,
        credentials: 'include',
      })
    } else {
      await $fetch<Training>('/api/trainings', {
        method: 'POST',
        body,
        credentials: 'include',
      })
    }
    saving.value = false
    dialogVisible.value = false
    await load()
  } catch (cause) {
    dialogError.value = messageFromError(
      cause,
      'Enregistrement de la formation impossible.',
    )
  } finally {
    saving.value = false
  }
}

const deleting = ref<Training | null>(null)
const deleteVisible = ref(false)
const deleteMessage = computed(() => {
  const training = deleting.value
  if (!training) return ''
  const count = validatedFor(training).length
  if (!count) return 'Aucun employé ne l’a validée.'
  const employeesLabel = `${count} employé${count > 1 ? 's' : ''}`
  return training.emoji
    ? `L’emoji ${training.emoji} sera retiré des compétences de ${employeesLabel}.`
    : `${employeesLabel} perdr${count > 1 ? 'ont' : 'a'} cette validation et ses droits.`
})

function askDelete(training: Training) {
  deleting.value = training
  deleteVisible.value = true
}

async function deleteTraining() {
  const training = deleting.value
  if (!training) return
  try {
    await $fetch(`/api/trainings/${training.id}`, {
      method: 'DELETE',
      credentials: 'include',
    })
    await load()
  } catch (cause) {
    toast.error(messageFromError(cause, 'Suppression de la formation impossible.'))
  } finally {
    deleting.value = null
  }
}

/** Rafraîchissement en arrière-plan, sauf pendant une saisie. */
function refresh() {
  if (saving.value || busy.value.length || dialogVisible.value || deleteVisible.value)
    return
  void load()
}

// --- Sections repliables : retenues par le navigateur, d'une visite à l'autre ---

const COLLAPSED_KEY = 'bces.poles.collapsed'
const collapsed = reactive<Record<TrainingCategory, boolean>>({
  pole: false,
  specialty: false,
})

function toggleSection(category: TrainingCategory) {
  collapsed[category] = !collapsed[category]
  try {
    localStorage.setItem(COLLAPSED_KEY, JSON.stringify(collapsed))
  } catch {
    // Stockage indisponible (navigation privée…) : l'état reste pour cette visite.
  }
}

function restoreCollapsed() {
  try {
    const saved = JSON.parse(localStorage.getItem(COLLAPSED_KEY) ?? '{}') as Partial<
      Record<TrainingCategory, unknown>
    >
    for (const category of Object.keys(collapsed) as TrainingCategory[])
      collapsed[category] = saved[category] === true
  } catch {
    // Valeur illisible ou stockage indisponible : tout reste ouvert.
  }
}

useLiveRefresh(refresh, {
  onFocus: false,
  paths: ['/api/trainings', '/api/employee', '/api/direction', '/api/admin/users'],
})
onMounted(() => {
  restoreCollapsed()
  void load()
  window.addEventListener('focus', refresh)
})
onBeforeUnmount(() => {
  window.removeEventListener('focus', refresh)
})
</script>

<template>
  <main class="training-page">
    <!-- Compteurs et recherche dans le header commun : plus de grande barre en haut. -->
    <AppHeaderResources>
      <div class="training-header" aria-label="Résumé des pôles et spécialités">
        <span
          class="training-header__chip"
          title="Valider une formation ajoute son emoji, si elle en a un, aux compétences de l’employé (Ressources humaines)."
          ><Icon name="lucide:badge-check" size="12" /><strong>{{
            trainings.length
          }}</strong>
          formation{{ trainings.length > 1 ? 's' : '' }}</span
        >
        <span class="training-header__chip"
          ><Icon name="lucide:users" size="12" /><strong>{{ employees.length }}</strong>
          employé{{ employees.length > 1 ? 's' : '' }} actif{{
            employees.length > 1 ? 's' : ''
          }}</span
        >
      </div>
      <AppHeaderSearch
        v-model="trainingSearch"
        placeholder="Formation ou employé…"
        label="Rechercher une formation ou un employé"
      />
    </AppHeaderResources>

    <p v-if="loadError" class="training-error">
      <Icon name="lucide:circle-alert" size="15" /> {{ loadError }}
    </p>
    <div v-else-if="!loaded" class="training-empty">
      <Icon name="lucide:loader-circle" size="20" class="training-spin" />
    </div>
    <template v-else>
      <section
        v-for="section in sections"
        :key="section.category"
        class="training-section"
        :class="{ 'is-collapsed': collapsed[section.category] }"
      >
        <header class="training-section__head" data-tour="training-section">
          <button
            type="button"
            class="training-section__toggle"
            :aria-expanded="!collapsed[section.category]"
            :aria-controls="`training-section-${section.category}`"
            :title="
              collapsed[section.category] ? 'Afficher la liste' : 'Réduire la liste'
            "
            @click="toggleSection(section.category)"
          >
            <Icon
              name="lucide:chevron-down"
              size="16"
              class="training-section__chevron"
            />
            <span class="training-section__label">
              <span class="training-section__title"
                >{{ section.title }}
                <span class="training-count">{{ section.trainings.length }}</span></span
              >
              <span class="training-section__detail">{{ section.detail }}</span>
            </span>
          </button>
          <button
            v-if="canManage"
            type="button"
            class="training-button"
            data-tour="training-add-training"
            @click="openDialog(section.category)"
          >
            <Icon name="lucide:plus" size="14" /> Ajouter
          </button>
        </header>
        <div
          v-show="!collapsed[section.category]"
          :id="`training-section-${section.category}`"
          class="training-section__body"
        >
          <p v-if="!section.trainings.length" class="training-muted">
            {{
              trainingSearch.trim()
                ? 'Aucun résultat pour cette recherche.'
                : section.category === 'specialty'
                  ? 'Aucune spécialité.'
                  : 'Aucun pôle.'
            }}
          </p>
          <div v-else class="training-cards">
            <article
              v-for="training in section.trainings"
              :key="training.id"
              class="training-card"
              data-tour="training-card"
            >
              <header class="training-card__head">
                <span v-if="training.emoji" class="training-card__emoji">{{
                  training.emoji
                }}</span>
                <span v-else class="training-card__emoji is-empty" title="Sans emoji"
                  ><Icon name="lucide:badge-check" size="16"
                /></span>
                <div class="training-card__heading">
                  <h3 :title="training.name">{{ training.name }}</h3>
                  <div class="training-card__meta">
                    <span class="training-card__count"
                      ><Icon name="lucide:user-check" size="11" />
                      {{ validatedFor(training).length }} validé{{
                        validatedFor(training).length > 1 ? 's' : ''
                      }}</span
                    >
                    <span
                      v-for="key in training.permissions"
                      :key="key"
                      class="training-right"
                      data-tour="training-right"
                      title="Droit donné à ceux qui ont validé la formation"
                      ><Icon :name="permissionIcon(key)" size="11" />
                      {{ permissionLabel(key) }}</span
                    >
                  </div>
                </div>
                <span
                  v-if="canManage"
                  class="training-head__actions"
                  data-tour="training-card-actions"
                >
                  <button
                    type="button"
                    :aria-label="`Modifier ${training.name}`"
                    title="Modifier"
                    @click="openDialog(section.category, training)"
                  >
                    <Icon name="lucide:pencil" size="13" />
                  </button>
                  <button
                    type="button"
                    class="is-danger"
                    :aria-label="`Supprimer ${training.name}`"
                    title="Supprimer"
                    @click="askDelete(training)"
                  >
                    <Icon name="lucide:trash-2" size="13" />
                  </button>
                </span>
              </header>
              <ul
                v-if="rosterFor(training).length"
                class="training-roster"
                data-tour="training-roster"
              >
                <li
                  v-for="row in rosterFor(training)"
                  :key="row.employee.id"
                  class="training-roster__row"
                  :class="`is-${row.status}`"
                >
                  <SelectMenu
                    v-if="canEditRow(training, row.status)"
                    class="training-status-menu"
                    data-tour="training-member-status"
                    :class="`is-${row.status}`"
                    :model-value="row.status"
                    :disabled="busy.includes(`${training.id}:${row.employee.id}`)"
                    :label="`Rôle de ${row.employee.name}`"
                    :groups="[{ options: assignableStatuses(training) }]"
                    @update:model-value="
                      setStatus(training, row.employee, $event as MemberStatus)
                    "
                  />
                  <span v-else class="training-status" :class="`is-${row.status}`">{{
                    STATUSES[STATUS_RANK[row.status]]?.label
                  }}</span>
                  <span class="training-roster__name">{{ row.employee.name }}</span>
                  <span class="training-roster__phone">{{
                    row.employee.phone || '—'
                  }}</span>
                  <button
                    v-if="canEditRow(training, row.status)"
                    type="button"
                    class="training-roster__remove"
                    data-tour="training-member-remove"
                    :disabled="busy.includes(`${training.id}:${row.employee.id}`)"
                    :aria-label="`Retirer ${row.employee.name} de la formation`"
                    title="Retirer de la formation"
                    @click="setStatus(training, row.employee, null)"
                  >
                    <Icon name="lucide:x" size="12" />
                  </button>
                </li>
              </ul>
              <p v-else class="training-muted">Personne pour l’instant.</p>
              <div
                v-if="canEditRoster(training) && candidatesFor(training).length"
                class="training-add"
                data-tour="training-add-member"
              >
                <SelectMenu
                  class="training-add__status"
                  :model-value="addStatusFor(training)"
                  :label="`Rôle à donner dans ${training.name}`"
                  :groups="[{ options: assignableStatuses(training) }]"
                  @update:model-value="addStatus[training.id] = $event as MemberStatus"
                />
                <SelectMenu
                  class="training-add__employee"
                  model-value=""
                  icon="lucide:user-plus"
                  placeholder="Ajouter un employé…"
                  :label="`Ajouter un employé à ${training.name}`"
                  :groups="candidateGroups(training)"
                  @update:model-value="addEmployee(training, $event)"
                />
              </div>
            </article>
          </div>
        </div>
      </section>
    </template>

    <ShareDialog
      :visible="dialogVisible"
      :icon="editingId ? 'lucide:badge-check' : 'lucide:badge-plus'"
      :title="editingId ? 'Modifier la formation' : 'Ajouter une formation'"
      :error="dialogError"
      :busy="saving"
      :confirm-label="editingId ? 'Enregistrer' : 'Créer la formation'"
      @confirm="saveTraining"
      @cancel="closeDialog"
    >
      <template #content>
        <form class="training-dialog-form" @submit.prevent="saveTraining">
          <div class="training-form">
            <fieldset class="training-kind">
              <legend>Rangée dans</legend>
              <label
                v-for="option in CATEGORY_OPTIONS"
                :key="option.value"
                class="training-kind__option"
                :class="{ 'is-on': form.category === option.value }"
              >
                <input v-model="form.category" type="radio" :value="option.value" />
                <span class="training-kind__icon"
                  ><Icon :name="option.icon" size="16"
                /></span>
                <span class="training-kind__body">
                  <strong>{{ option.label }}</strong>
                  <small>{{ option.hint }}</small>
                </span>
                <Icon
                  class="training-kind__check"
                  :name="
                    form.category === option.value
                      ? 'lucide:circle-check'
                      : 'lucide:circle'
                  "
                  size="15"
                />
              </label>
            </fieldset>
            <EmojiField v-model="form.emoji" label="Emoji (facultatif)" clearable />
            <label>
              <span>Nom de la formation</span>
              <input
                v-model="form.name"
                name="name"
                required
                maxlength="64"
                placeholder="Ex. Pilote Medicopter"
              />
            </label>
            <fieldset class="training-rights-field">
              <legend>Droits donnés à ceux qui l’ont validée</legend>
              <label
                v-for="option in permissionOptions"
                :key="option.key"
                class="training-right-option"
                :class="{ 'is-selected': form.permissions.includes(option.key) }"
              >
                <input v-model="form.permissions" type="checkbox" :value="option.key" />
                <span class="training-right-option__icon"
                  ><Icon :name="permissionIcon(option.key)" size="16"
                /></span>
                <span class="training-right-option__text">
                  <strong>{{ option.label }}</strong>
                  <small v-if="PERMISSION_HINTS[option.key]">{{
                    PERMISSION_HINTS[option.key]
                  }}</small>
                </span>
                <Icon
                  class="training-right-option__check"
                  :name="
                    form.permissions.includes(option.key) ? 'lucide:check' : 'lucide:plus'
                  "
                  size="14"
                />
              </label>
              <p class="training-muted">
                Le compte lié à la tuile de l’employé reçoit ces droits tant qu’il a
                validé la formation.
              </p>
            </fieldset>
            <p v-if="editingId" class="training-muted">
              Changer, retirer ou ajouter l’emoji ne fait perdre la validation à personne
              : il suit les employés qui ont validé la formation.
            </p>
          </div>
          <button type="submit" hidden aria-hidden="true" tabindex="-1" />
        </form>
      </template>
    </ShareDialog>

    <ConfirmDialog
      v-model:visible="deleteVisible"
      :title="
        deleting
          ? `Supprimer « ${[deleting.emoji, deleting.name].filter(Boolean).join(' ')} » ?`
          : 'Supprimer la formation ?'
      "
      :message="deleteMessage"
      confirm-label="Supprimer"
      danger
      @confirm="deleteTraining"
      @cancel="deleting = null"
    />
  </main>
</template>

<style scoped>
.training-page {
  display: flex;
  flex: 1;
  min-height: 0;
  flex-direction: column;
  gap: 12px;
  overflow: auto;
  padding: 16px;
  background:
    radial-gradient(
      ellipse at 86% 0,
      color-mix(in srgb, var(--dp-accent) 11%, transparent),
      transparent 40%
    ),
    var(--dp-bg);
}

.training-bar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 14px 22px;
  padding: 14px 16px;
  border: 1px solid var(--dp-line);
  border-radius: 16px;
  background: var(--dp-panel);
}
.training-bar__title {
  display: flex;
  flex: 1;
  align-items: center;
  gap: 11px;
  min-width: 240px;
}
.training-bar__icon {
  display: grid;
  width: 38px;
  height: 38px;
  flex-shrink: 0;
  place-items: center;
  border: 1px solid var(--dp-accent-line);
  border-radius: 11px;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.training-bar h1 {
  margin: 0;
  font-size: 18px;
  letter-spacing: -0.02em;
}
.training-bar__title p {
  margin: 3px 0 0;
  color: var(--dp-text-dim);
  font-size: 11px;
}
.training-bar__counts {
  display: flex;
  gap: 14px;
  color: var(--dp-text-2);
  font-size: 11px;
}
.training-bar__counts strong {
  color: var(--dp-text);
  font-size: 14px;
  font-variant-numeric: tabular-nums;
}

.training-button {
  display: inline-flex;
  min-height: 34px;
  align-items: center;
  gap: 7px;
  padding: 0 13px;
  border: 1px solid var(--dp-line-strong);
  border-radius: 9px;
  color: var(--dp-text);
  background: var(--dp-panel-2);
  font: inherit;
  font-size: 11px;
  font-weight: 650;
  cursor: pointer;
}
.training-button:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}
.training-button--primary {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}

.training-section {
  display: grid;
  gap: 12px;
  min-width: 0;
  padding: 14px 16px;
  border: 1px solid var(--dp-line);
  border-radius: 16px;
  background: var(--dp-panel);
}
.training-section__head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}
.training-section__label {
  display: grid;
  gap: 3px;
  min-width: 0;
}
.training-section__title {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  color: var(--dp-text);
  font-size: 14px;
  font-weight: 700;
}
.training-section__detail {
  color: var(--dp-text-dim);
  font-size: 11px;
}
/* Titre cliquable : réduit ou rouvre la liste. */
.training-section__toggle {
  display: flex;
  flex: 1;
  align-items: flex-start;
  gap: 8px;
  min-width: 0;
  margin: -4px;
  padding: 4px;
  border: 0;
  border-radius: 9px;
  color: inherit;
  background: transparent;
  font: inherit;
  text-align: left;
  cursor: pointer;
}
.training-section__toggle:hover {
  background: var(--dp-panel-2);
}
.training-section__toggle:focus-visible {
  outline: 2px solid var(--dp-accent-line);
  outline-offset: 1px;
}
.training-section__chevron {
  flex-shrink: 0;
  margin-top: 1px;
  color: var(--dp-text-2);
  transition: transform 0.15s;
}
.training-section.is-collapsed .training-section__chevron {
  transform: rotate(-90deg);
}
.training-section__body {
  display: grid;
  gap: 12px;
  min-width: 0;
}
.training-count {
  padding: 1px 8px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 600;
}
.training-muted {
  margin: 0;
  color: var(--dp-text-dim);
  font-size: 11px;
}
.training-error {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0;
  padding: 12px 14px;
  border: 1px solid var(--dp-danger-line);
  border-radius: 12px;
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
  font-size: 12px;
}
.training-empty {
  display: grid;
  min-height: 160px;
  place-items: center;
  color: var(--dp-text-dim);
}
.training-spin {
  animation: training-spin 1s linear infinite;
}
@keyframes training-spin {
  to {
    transform: rotate(360deg);
  }
}

.training-head__actions {
  display: inline-flex;
  gap: 2px;
}
.training-head__actions button {
  display: grid;
  width: 22px;
  height: 22px;
  place-items: center;
  border: 0;
  border-radius: 6px;
  color: var(--dp-text-dim);
  background: transparent;
  cursor: pointer;
}
.training-head__actions button:hover {
  color: var(--dp-text);
  background: var(--dp-panel);
}
.training-head__actions button.is-danger:hover {
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}

.training-cards {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(380px, 100%), 1fr));
  gap: 10px;
}
.training-card {
  display: grid;
  align-content: start;
  gap: 10px;
  padding: 12px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
}
.training-card__head {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) auto;
  align-items: center;
  gap: 10px;
}
.training-card__emoji {
  display: grid;
  width: 36px;
  height: 36px;
  place-items: center;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  background: var(--dp-bg);
  font-size: 19px;
}
.training-card__emoji.is-empty {
  color: var(--dp-text-dim);
}
/* Nom de la formation et, à côté, les droits qu'elle donne. */
.training-card__title {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}
.training-card h3 {
  min-width: 0;
  margin: 0;
  overflow: hidden;
  font-size: 13px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.training-card__head p {
  margin: 2px 0 0;
  color: var(--dp-text-dim);
  font-size: 10px;
}
.training-right {
  display: inline-flex;
  flex-shrink: 0;
  white-space: nowrap;
  align-items: center;
  gap: 4px;
  padding: 2px 8px;
  border: 1px solid color-mix(in srgb, var(--dp-info) 45%, transparent);
  border-radius: 999px;
  color: var(--dp-info);
  background: var(--dp-info-soft);
  font-size: 10px;
  font-weight: 650;
}
.training-roster {
  display: grid;
  gap: 4px;
  margin: 0;
  padding: 0;
  list-style: none;
}
/* Le nom du médecin a toute la place restante et passe à la ligne plutôt que d'être coupé. */
.training-roster__row {
  display: grid;
  grid-template-columns: 104px minmax(0, 1fr) auto auto;
  align-items: center;
  gap: 8px;
  min-height: 28px;
  font-size: 11px;
}
.training-roster__name {
  min-width: 0;
  color: var(--dp-text);
  font-size: 12px;
  font-weight: 600;
  overflow-wrap: anywhere;
}
.training-roster__phone {
  color: var(--dp-text-2);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}
.training-roster__remove {
  display: grid;
  width: 22px;
  height: 22px;
  place-items: center;
  border: 0;
  border-radius: 50%;
  color: var(--dp-text-dim);
  background: transparent;
  cursor: pointer;
}
.training-roster__remove:hover {
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}
/* Rôle : Responsable et Second en jaune, Validé en vert, En cours en gris. */
.training-status {
  box-sizing: border-box;
  width: 104px;
  min-height: 24px;
  padding: 0 6px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  color: var(--dp-text-2);
  background: var(--dp-bg);
  font: inherit;
  font-size: 10px;
  font-weight: 650;
  text-align: center;
}
span.training-status {
  display: inline-grid;
  place-items: center;
}
.training-status.is-lead,
.training-status.is-second {
  border-color: color-mix(in srgb, var(--dp-warn) 55%, transparent);
  color: var(--dp-warn);
  background: var(--dp-warn-soft);
}
.training-status.is-validated {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.training-add {
  display: grid;
  grid-template-columns: 104px minmax(0, 1fr);
  gap: 8px;
  padding-top: 8px;
  border-top: 1px solid var(--dp-line);
}

/* « dense » : le nom reste à côté de l'emoji quand le menu des emojis s'ouvre en dessous. */
.training-form {
  display: grid;
  grid-template-columns: 80px minmax(0, 1fr);
  grid-auto-flow: row dense;
  gap: 12px;
  padding: 0;
}
.training-form > label {
  display: grid;
  gap: 5px;
  color: var(--dp-text-2);
  font-size: 10px;
}
.training-form input:not([type='radio']):not([type='checkbox']) {
  width: 100%;
  min-height: 36px;
  box-sizing: border-box;
  padding: 0 10px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 12px;
}
.training-rights-field,
.training-form > .training-muted {
  grid-column: 1 / -1;
}
.training-rights-field {
  display: grid;
  gap: 6px;
  min-width: 0;
  margin: 0;
  padding: 0;
  border: 0;
}
.training-rights-field legend {
  margin-bottom: 6px;
  padding: 0;
  color: var(--dp-text-2);
  font-size: 10px;
}
.training-rights-field > .training-muted {
  margin-top: 2px;
  font-size: 10px;
}
.training-right-option {
  display: flex;
  align-items: center;
  gap: 11px;
  padding: 9px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  background: var(--dp-bg);
  cursor: pointer;
  transition:
    border-color 0.15s,
    background-color 0.15s;
}
.training-right-option:hover {
  border-color: var(--dp-line-strong);
}
.training-right-option.is-selected {
  border-color: var(--dp-accent-line);
  background: var(--dp-accent-soft);
}
.training-right-option input {
  flex-shrink: 0;
  width: 16px;
  height: 16px;
  margin: 0;
  accent-color: var(--dp-accent);
  cursor: pointer;
}
.training-right-option__text {
  display: grid;
  gap: 2px;
  min-width: 0;
}
.training-right-option__text strong {
  color: var(--dp-text);
  font-size: 12px;
}
.training-right-option__text small {
  color: var(--dp-text-dim);
  font-size: 10px;
}

/* --- Restyle --- */
.training-search {
  display: flex;
  align-items: center;
  gap: 8px;
  width: min(280px, 100%);
  min-height: 36px;
  padding: 0 11px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  color: var(--dp-text-dim);
  background: var(--dp-bg);
}
.training-search:focus-within {
  border-color: var(--dp-accent-line);
}
.training-search input {
  flex: 1;
  min-width: 0;
  border: 0;
  outline: 0;
  color: var(--dp-text);
  background: transparent;
  font: inherit;
  font-size: 12px;
}
.training-bar__counts span {
  display: inline-flex;
  align-items: baseline;
  gap: 5px;
  padding: 6px 11px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  background: var(--dp-panel-2);
}
.training-button {
  transition:
    border-color 0.15s,
    background 0.15s;
}
.training-section__head .training-button {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.training-button:hover:not(:disabled) {
  border-color: var(--dp-accent);
}

/* Cartes */
.training-cards {
  grid-template-columns: repeat(auto-fill, minmax(min(360px, 100%), 1fr));
  gap: 12px;
}
.training-card {
  gap: 12px;
  padding: 14px;
  border-radius: 14px;
  background: linear-gradient(
    180deg,
    color-mix(in srgb, var(--dp-text) 2.5%, var(--dp-panel-2)),
    var(--dp-panel-2) 70px
  );
  transition:
    border-color 0.16s,
    transform 0.16s;
}
.training-card:hover {
  transform: translateY(-1px);
  border-color: var(--dp-line-strong);
}
.training-card__head {
  align-items: start;
  gap: 12px;
}
.training-card__emoji {
  width: 44px;
  height: 44px;
  border: 1px solid color-mix(in srgb, var(--dp-accent) 30%, var(--dp-line));
  border-radius: 12px;
  background: radial-gradient(
    circle at 30% 25%,
    color-mix(in srgb, var(--dp-accent) 18%, var(--dp-bg)),
    var(--dp-bg) 75%
  );
  font-size: 22px;
}
.training-card__emoji.is-empty {
  border-style: dashed;
  border-color: var(--dp-line-strong);
  background: var(--dp-bg);
}
.training-card__heading {
  display: grid;
  gap: 6px;
  min-width: 0;
}
.training-card h3 {
  font-size: 14px;
  letter-spacing: -0.01em;
}
.training-card__meta {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
}
.training-card__count {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 2px 8px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  color: var(--dp-text-2);
  background: var(--dp-bg);
  font-size: 10px;
  font-weight: 650;
}
.training-head__actions {
  gap: 4px;
  opacity: 0;
  transition: opacity 0.15s;
}
.training-card:hover .training-head__actions,
.training-card:focus-within .training-head__actions {
  opacity: 1;
}
@media (hover: none) {
  .training-head__actions {
    opacity: 1;
  }
}
.training-head__actions button {
  width: 28px;
  height: 28px;
  border: 1px solid var(--dp-line);
  border-radius: 8px;
  background: var(--dp-bg);
}

/* Équipe */
.training-roster {
  gap: 2px;
  margin: 0 -6px;
}
.training-roster__row {
  grid-template-columns: 104px minmax(0, 1fr) auto 22px;
  min-height: 32px;
  padding: 2px 6px;
  border-radius: 8px;
  transition: background 0.12s;
}
.training-roster__row:hover {
  background: color-mix(in srgb, var(--dp-text) 4%, transparent);
}
.training-roster__row.is-lead {
  background: color-mix(in srgb, var(--dp-warn) 6%, transparent);
}
.training-roster__row.is-in_progress .training-roster__name {
  color: var(--dp-text-2);
  font-weight: 500;
}
.training-roster__phone {
  color: var(--dp-text-dim);
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 10.5px;
}
.training-roster__remove {
  opacity: 0;
  transition: opacity 0.12s;
}
.training-roster__row:hover .training-roster__remove,
.training-roster__remove:focus-visible {
  opacity: 1;
}
@media (hover: none) {
  .training-roster__remove {
    opacity: 1;
  }
}
.training-status {
  min-height: 26px;
  cursor: pointer;
}
span.training-status {
  cursor: default;
}
.training-add {
  padding: 10px 0 0;
  border-top: 1px dashed var(--dp-line-strong);
}

/* Fenêtre : Pôle ou Spécialité, en deux cartes */
.training-kind {
  display: grid;
  grid-column: 1 / -1;
  grid-template-columns: 1fr 1fr;
  gap: 8px;
  min-width: 0;
  margin: 0;
  padding: 0;
  border: 0;
}
.training-kind legend {
  margin-bottom: 6px;
  padding: 0;
  color: var(--dp-text-2);
  font-size: 10px;
}
.training-kind__option {
  position: relative;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 11px;
  background: var(--dp-panel);
  cursor: pointer;
  transition:
    border-color 0.15s,
    background 0.15s;
}
.training-kind__option:hover {
  border-color: var(--dp-line-strong);
}
.training-kind__option input {
  position: absolute;
  opacity: 0;
  pointer-events: none;
}
.training-kind__option:has(input:focus-visible) {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}
.training-kind__icon {
  display: grid;
  flex: none;
  width: 32px;
  height: 32px;
  place-items: center;
  border-radius: 9px;
  color: var(--dp-text-dim);
  background: color-mix(in srgb, var(--dp-text) 6%, transparent);
}
.training-kind__body {
  display: grid;
  flex: 1;
  min-width: 0;
  gap: 2px;
}
.training-kind__body strong {
  color: var(--dp-text);
  font-size: 12px;
  font-weight: 650;
}
.training-kind__body small {
  color: var(--dp-text-dim);
  font-size: 10px;
  line-height: 1.35;
}
.training-kind__check {
  flex: none;
  color: var(--dp-text-dim);
}
.training-kind__option.is-on {
  border-color: color-mix(in srgb, var(--dp-accent) 55%, transparent);
  background: color-mix(in srgb, var(--dp-accent) 9%, var(--dp-panel));
}
.training-kind__option.is-on .training-kind__icon,
.training-kind__option.is-on .training-kind__check {
  color: var(--dp-accent);
}
.training-kind__option.is-on .training-kind__icon {
  background: color-mix(in srgb, var(--dp-accent) 16%, transparent);
}
@media (max-width: 520px) {
  .training-kind {
    grid-template-columns: 1fr;
  }
}

/* Fenêtre : droits en cartes, comme les grades de Direction */
.training-right-option {
  position: relative;
  padding: 11px 12px;
  border-radius: 11px;
  background: var(--dp-panel);
}
.training-right-option input {
  position: absolute;
  opacity: 0;
  pointer-events: none;
}
.training-right-option:has(input:focus-visible) {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}
.training-right-option__icon {
  display: grid;
  flex: none;
  width: 32px;
  height: 32px;
  place-items: center;
  border-radius: 9px;
  color: var(--dp-text-dim);
  background: color-mix(in srgb, var(--dp-text) 6%, transparent);
}
.training-right-option__text {
  flex: 1;
}
.training-right-option__check {
  flex: none;
  color: var(--dp-text-dim);
}
.training-right-option.is-selected {
  border-color: color-mix(in srgb, var(--dp-accent) 55%, transparent);
  background: color-mix(in srgb, var(--dp-accent) 9%, var(--dp-panel));
}
.training-right-option.is-selected .training-right-option__icon,
.training-right-option.is-selected .training-right-option__check {
  color: var(--dp-accent);
}
.training-right-option.is-selected .training-right-option__icon {
  background: color-mix(in srgb, var(--dp-accent) 16%, transparent);
}

@media (max-width: 640px) {
  .training-page {
    padding: 12px;
  }
  .training-section__head {
    flex-direction: column;
  }
  .training-form {
    grid-template-columns: 1fr;
  }
}
/* ---- Refonte : header (compteurs + recherche), page à plat, sections sans cadre,
   cartes en --dp-panel. ---- */
.training-header {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}
.training-header__chip {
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
.training-header__chip strong {
  color: var(--dp-text);
  font-weight: 750;
}

.training-page {
  gap: 22px;
  padding: 18px 20px 28px;
  background: var(--dp-bg);
  /* Place de la barre de défilement toujours réservée : réduire une section
     (plus de défilement) ne change plus le nombre de cartes par ligne. */
  scrollbar-gutter: stable;
}

/* Sections : titre, compteur et « Ajouter » sur une ligne, sans grand cadre. */
.training-section {
  gap: 14px;
  padding: 0;
  border: 0;
  border-radius: 0;
  background: transparent;
}
.training-section__head {
  align-items: center;
  padding-bottom: 10px;
  border-bottom: 1px solid var(--dp-line);
}
.training-section__title {
  font-size: 15px;
  letter-spacing: -0.01em;
}
.training-count {
  min-width: 22px;
  padding: 1px 8px;
  border: 0;
  border-radius: 999px;
  background: var(--dp-panel-2);
  color: var(--dp-text-2);
  font-weight: 700;
  text-align: center;
}
.training-section__head .training-button {
  min-height: 32px;
  padding: 0 14px;
  border-color: transparent;
  border-radius: 999px;
}
.training-section__head .training-button:hover:not(:disabled) {
  border-color: var(--dp-accent-line);
}

/* Cartes : fond panneau, sans dégradé ni saut au survol. */
.training-cards {
  grid-template-columns: repeat(auto-fill, minmax(min(320px, 100%), 1fr));
  gap: 14px;
}
.training-card {
  gap: 12px;
  padding: 14px 14px 12px;
  border-color: var(--dp-line);
  border-radius: 14px;
  background: var(--dp-panel);
  transition: border-color 0.15s ease;
}
.training-card:hover {
  transform: none;
  border-color: var(--dp-line-strong);
}
.training-card__head {
  align-items: center;
  padding-bottom: 12px;
  border-bottom: 1px solid var(--dp-line);
}
.training-card__emoji {
  width: 40px;
  height: 40px;
  border: 0;
  border-radius: 12px;
  background: var(--dp-panel-2);
  font-size: 20px;
}
.training-card__emoji.is-empty {
  border: 1px dashed var(--dp-line-strong);
  background: transparent;
}
.training-card h3 {
  font-size: 13.5px;
  font-weight: 700;
}
.training-card__count {
  border: 0;
  background: var(--dp-panel-2);
}
.training-right {
  border-color: transparent;
}
.training-head__actions button {
  border-color: transparent;
  border-radius: 999px;
  background: transparent;
}
.training-head__actions button:hover {
  background: var(--dp-panel-2);
}

/* Équipe : rangées plus aérées, responsable sur fond orangé doux. */
.training-roster__row {
  min-height: 34px;
}
.training-roster__row:hover {
  background: var(--dp-panel-2);
}
.training-status {
  min-height: 24px;
  border-color: transparent;
  background: var(--dp-panel-2);
}
.training-status.is-lead,
.training-status.is-second {
  border-color: transparent;
}
.training-status.is-validated {
  border-color: transparent;
}
.training-add {
  padding-top: 10px;
}

/* Menus de rôle et d'ajout : en pastille, comme les rôles qu'on ne peut pas changer. */
.training-status-menu :deep(.select-menu__trigger),
.training-add :deep(.select-menu__trigger) {
  gap: 5px;
  border-radius: 999px;
  background: var(--dp-panel-2);
}
.training-status-menu,
.training-add > * {
  min-width: 0;
}
.training-status-menu :deep(.select-menu__trigger) {
  min-height: 24px;
  padding: 0 7px 0 10px;
  border-color: transparent;
  font-size: 10px;
  font-weight: 650;
}
.training-add :deep(.select-menu__trigger) {
  min-height: 32px;
  font-size: 11px;
}
/* Pastilles étroites : l'icône du rôle ne se montre que dans la liste. */
.training-status-menu :deep(.select-menu__trigger > .iconify:first-child),
.training-add__status :deep(.select-menu__trigger > .iconify:first-child) {
  display: none;
}
.training-add__employee :deep(.select-menu__trigger) {
  border-style: dashed;
}
.training-status-menu :deep(.select-menu__trigger > span:not(.iconify)) {
  color: inherit;
}
.training-status-menu.is-lead :deep(.select-menu__trigger),
.training-status-menu.is-second :deep(.select-menu__trigger) {
  color: var(--dp-warn);
  background: var(--dp-warn-soft);
}
.training-status-menu.is-validated :deep(.select-menu__trigger) {
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.training-status-menu :deep(.select-menu__trigger:hover:not(:disabled)) {
  border-color: var(--dp-line-strong);
}
.training-status-menu :deep(.select-menu__trigger:focus-visible),
.training-status-menu :deep(.select-menu__trigger.is-open) {
  border-color: var(--dp-accent);
}
</style>
