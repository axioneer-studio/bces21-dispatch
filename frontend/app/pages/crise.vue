<script setup lang="ts">
import ConfirmDialog from '~/components/ConfirmDialog.vue'
import { demoVictims, useTutorialDemo } from '~/utils/tutorials/demo'
import { groupColor, type AffiliationGroup } from '~/utils/groups'

definePageMeta({ layout: 'dispatch' })

/** Compte spectateur : la page se consulte sans rien pouvoir modifier. */
const spectator = useSpectator()
/** Spectateur avec « Prendre en charge les blessés » : il modifie les lignes de blessés. */
const canAdmit = useCanAdmitPatients()
useHead({ title: 'Crise' })

interface CrisisEmployee {
  id: number
  name: string
}

interface CrisisBed {
  id: number
  label: string
  patient_name: string | null
}

interface CrisisVictim {
  id: number
  full_name: string
  affiliation: string
  coma: boolean
  severe: boolean
  unconscious: boolean
  injuries: string
  repatriating_doctor: string
  treating_doctor: string
  arrived_at: string | null
  care_done: boolean
  /** Heure où « Soigné » a été coché ; `null` tant qu'il ne l'est pas. */
  cared_at: string | null
  channel_added: boolean
  bed_id: number | null
  created_at: string
}

interface CrisisData {
  zip_code: string | null
  primo: CrisisEmployee | null
  helpers: CrisisEmployee[]
  victims: CrisisVictim[]
  employees: CrisisEmployee[]
  beds: CrisisBed[]
  groups: AffiliationGroup[]
}

type VictimText =
  'full_name' | 'affiliation' | 'injuries' | 'repatriating_doctor' | 'treating_doctor'
type VictimFlag = 'coma' | 'severe' | 'unconscious' | 'care_done' | 'channel_added'
type VictimPatch = Partial<Record<VictimText, string> & Record<VictimFlag, boolean>> & {
  arrived?: boolean
  bed_id?: number | null
}

const toast = useAppToast()

/** ZIP de la crise : celui de l'intervention « Primo » du Dispatch quand elle existe. */
const zipCode = ref<string | null>(null)
const zipDraft = ref('')
const zipInput = ref<HTMLInputElement | null>(null)
const primo = ref<CrisisEmployee | null>(null)
const helpers = ref<CrisisEmployee[]>([])
const victims = ref<CrisisVictim[]>([])
const employees = ref<CrisisEmployee[]>([])
const beds = ref<CrisisBed[]>([])
/** Groupes gérés dans Administration, proposés pour l'appartenance avec leur couleur. */
const groups = ref<AffiliationGroup[]>([])
const groupNames = computed(() => groups.value.map((group) => group.name))
const loaded = ref(false)
const loadError = ref('')
/** Requêtes en cours : le rafraîchissement attend qu'elles soient finies. */
const pending = ref(0)
/**
 * Numéros de chargement et de modification : une réponse de chargement n'est
 * appliquée que si c'est la plus récente et qu'aucune modification n'a été
 * lancée entre-temps (sinon elle afficherait un état périmé ; la diffusion de
 * la modification relancera un chargement).
 */
let loadSeq = 0
let mutationSeq = 0
const table = ref<HTMLElement | null>(null)

const resetVisible = ref(false)
const resetting = ref(false)
const victimToDelete = ref<CrisisVictim | null>(null)

function groupKey(victim: CrisisVictim) {
  return victim.affiliation.trim().toLocaleLowerCase('fr')
}

/**
 * Blessés regroupés par appartenance : les groupes dans l'ordre où ils sont
 * apparus, et dans chaque groupe les blessés dans l'ordre de saisie (le plus
 * récent en bas de son groupe). Les appartenances inconnues forment un groupe.
 */
/** Visite guidée : des blessés d'exemple s'il n'y en a aucun (ce navigateur seulement). */
const tutorialDemo = useTutorialDemo()
const shownVictims = computed<CrisisVictim[]>(() =>
  tutorialDemo.value && !victims.value.length ? demoVictims() : victims.value,
)

const sortedByCreation = computed(() =>
  [...shownVictims.value].sort(
    (a, b) => Date.parse(a.created_at) - Date.parse(b.created_at) || a.id - b.id,
  ),
)

const sortedVictims = computed(() => {
  const byCreation = sortedByCreation.value
  const groupRank = new Map<string, number>()
  for (const victim of byCreation) {
    if (!groupRank.has(groupKey(victim))) groupRank.set(groupKey(victim), groupRank.size)
  }
  return byCreation
    .map((victim, index) => ({ victim, index }))
    .sort(
      (a, b) =>
        groupRank.get(groupKey(a.victim))! - groupRank.get(groupKey(b.victim))! ||
        a.index - b.index,
    )
    .map(({ victim }) => victim)
})

/** Arrivé à l'hôpital depuis le plus longtemps sans médecin soignant : à prendre en charge en premier. */
const nextToTreatId = computed(() => {
  const waiting = shownVictims.value.filter(
    (victim) => victim.arrived_at && !victim.treating_doctor && !victim.care_done,
  )
  waiting.sort(
    (a, b) => Date.parse(a.arrived_at!) - Date.parse(b.arrived_at!) || a.id - b.id,
  )
  return waiting[0]?.id ?? null
})

/** Heure de saisie de la première ligne de la crise. */
const firstEntryAt = computed(() => sortedByCreation.value[0]?.created_at ?? null)

const counts = computed(() => ({
  total: shownVictims.value.length,
  severe: shownVictims.value.filter((victim) => victim.severe).length,
  arrived: shownVictims.value.filter((victim) => victim.arrived_at).length,
  cared: shownVictims.value.filter((victim) => victim.care_done).length,
}))

/** Agents qu'on peut encore ajouter à l'équipe. */
const availableHelpers = computed(() => {
  const taken = new Set([primo.value?.id, ...helpers.value.map((helper) => helper.id)])
  return employees.value.filter((employee) => !taken.has(employee.id))
})

const doctorOptions = computed(() => [
  ...employees.value.map((employee) => employee.name),
  ...victims.value.flatMap((victim) => [
    victim.repatriating_doctor,
    victim.treating_doctor,
  ]),
])

/**
 * Lits proposés au blessé : les lits libres de l'onglet Chambres, plus le sien.
 * Un lit choisi ici y installe le blessé, il n'est donc plus libre pour les autres.
 */
function bedChoices(victim: CrisisVictim) {
  return beds.value.filter((bed) => !bed.patient_name || bed.id === victim.bed_id)
}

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

/** Heure courante, à la seconde, pour la durée de la crise en direct. */
const now = ref(Date.now())
let clock: ReturnType<typeof setInterval> | undefined

/**
 * Fin de la crise : tous les blessés soignés, à l'heure du dernier soin.
 * `null` tant qu'il en reste un à soigner (le chrono tourne).
 */
const finishedAt = computed(() => {
  const victims = shownVictims.value
  if (!victims.length || !victims.every((victim) => victim.care_done)) return null
  const latest = victims.reduce<number>((max, victim) => {
    const at = victim.cared_at ? new Date(victim.cared_at).getTime() : 0
    return Math.max(max, at)
  }, 0)
  // Heure de soin inconnue (serveur pas encore à jour) : le chrono continue.
  return latest || null
})

/** Durée de la crise : « 04:05 », puis « 01:23:45 » passé une heure ; figée à la fin. */
const elapsedLabel = computed(() => {
  if (!firstEntryAt.value) return ''
  const end = finishedAt.value || now.value
  const total = Math.max(
    0,
    Math.floor((end - new Date(firstEntryAt.value).getTime()) / 1000),
  )
  const pad = (value: number) => String(value).padStart(2, '0')
  const hours = Math.floor(total / 3600)
  const clock = `${pad(Math.floor((total % 3600) / 60))}:${pad(total % 60)}`
  return hours ? `${pad(hours)}:${clock}` : clock
})

function formatTime(value: string) {
  return new Date(value).toLocaleTimeString('fr-FR', {
    hour: '2-digit',
    minute: '2-digit',
  })
}

async function load() {
  const seq = ++loadSeq
  const mutationsAtStart = mutationSeq
  try {
    const data = await $fetch<CrisisData>('/api/crisis', {
      credentials: 'include',
    })
    if (seq !== loadSeq || mutationsAtStart !== mutationSeq) return
    zipCode.value = data.zip_code
    if (document.activeElement !== zipInput.value) zipDraft.value = data.zip_code ?? ''
    primo.value = data.primo
    helpers.value = data.helpers
    victims.value = data.victims
    employees.value = data.employees
    beds.value = data.beds
    groups.value = data.groups
    loadError.value = ''
  } catch (cause) {
    if (seq !== loadSeq) return
    loadError.value = messageFromError(cause, 'Impossible de charger la crise.')
  } finally {
    if (seq === loadSeq) loaded.value = true
  }
}

/**
 * Rafraîchissement en direct. Pendant une requête ou une confirmation, il est
 * reporté (et non abandonné) ; une saisie en cours est protégée par
 * useLiveRefresh. Une case cochée qui garde le focus ne bloque plus rien.
 */
useLiveRefresh(load, {
  isBusy: () => pending.value > 0 || resetVisible.value || Boolean(victimToDelete.value),
  // Les victimes occupent des lits ; l'équipe de crise vient du Dispatch.
  paths: [
    '/api/crisis',
    '/api/hospital',
    '/api/dispatch',
    '/api/admin/groups',
    '/api/employee',
    '/api/direction',
    '/api/admin/users',
  ],
})
onMounted(() => {
  void load()
  clock = setInterval(() => (now.value = Date.now()), 1000)
})
onBeforeUnmount(() => clearInterval(clock))

async function request<T>(
  action: () => Promise<T>,
  failure: string,
): Promise<T | undefined> {
  pending.value += 1
  mutationSeq += 1
  try {
    return await action()
  } catch (cause) {
    toast.error(messageFromError(cause, failure))
    await load()
    return undefined
  } finally {
    pending.value -= 1
  }
}

// --- Équipe ---

async function saveTeam(nextPrimo: CrisisEmployee | null, nextHelpers: CrisisEmployee[]) {
  const previous = { primo: primo.value, helpers: helpers.value }
  primo.value = nextPrimo
  helpers.value = nextHelpers.filter((helper) => helper.id !== nextPrimo?.id)
  const done = await request(
    () =>
      $fetch('/api/crisis/team', {
        method: 'PUT',
        credentials: 'include',
        body: {
          primo_id: nextPrimo?.id ?? null,
          helper_ids: helpers.value.map((helper) => helper.id),
        },
      }),
    'Impossible de mettre à jour l’équipe.',
  )
  if (done === undefined) {
    primo.value = previous.primo
    helpers.value = previous.helpers
  }
}

async function saveZip() {
  const value = zipDraft.value.trim() || null
  zipDraft.value = value ?? ''
  if (value === zipCode.value) return
  const previous = zipCode.value
  zipCode.value = value
  const done = await request(
    () =>
      $fetch('/api/crisis/zip', {
        method: 'PUT',
        credentials: 'include',
        body: { zip_code: value },
      }),
    'Impossible d’enregistrer le ZIP.',
  )
  if (done === undefined) {
    zipCode.value = previous
    zipDraft.value = previous ?? ''
  }
}

function onPrimoChange(event: Event) {
  const id = Number((event.target as HTMLSelectElement).value)
  void saveTeam(
    employees.value.find((employee) => employee.id === id) ?? null,
    helpers.value,
  )
}

function onHelperAdd(event: Event) {
  const select = event.target as HTMLSelectElement
  const employee = employees.value.find((item) => item.id === Number(select.value))
  select.value = ''
  if (employee) void saveTeam(primo.value, [...helpers.value, employee])
}

function removeHelper(helper: CrisisEmployee) {
  void saveTeam(
    primo.value,
    helpers.value.filter((item) => item.id !== helper.id),
  )
}

// --- Blessés ---

async function patchVictim(victim: CrisisVictim, patch: VictimPatch) {
  const updated = await request(
    () =>
      $fetch<CrisisVictim>(`/api/crisis/victims/${victim.id}`, {
        method: 'PATCH',
        credentials: 'include',
        body: patch,
      }),
    'Impossible d’enregistrer le blessé.',
  )
  // La liste a pu être rechargée pendant la requête : on met à jour la ligne affichée.
  if (updated) {
    const row = victims.value.find((item) => item.id === updated.id)
    Object.assign(row ?? victim, updated)
  }
  // Lit choisi, ou libéré une fois soigné : la liste des lits libres change.
  if (updated && ('bed_id' in patch || patch.care_done)) await load()
}

function onText(victim: CrisisVictim, field: VictimText, event: Event) {
  const value = (event.target as HTMLInputElement | HTMLTextAreaElement).value.trim()
  if (value === victim[field]) return
  victim[field] = value
  void patchVictim(victim, { [field]: value })
}

function setText(victim: CrisisVictim, field: VictimText, value: string) {
  victim[field] = value
  void patchVictim(victim, { [field]: value })
}

function toggleFlag(victim: CrisisVictim, field: VictimFlag) {
  victim[field] = !victim[field]
  // « Canal » suit « Soigné » : le serveur le décoche aussi quand on décoche « Soigné ».
  if (field === 'care_done' && !victim.care_done) victim.channel_added = false
  // Soigné : le blessé quitte son lit de l'onglet Chambres.
  if (field === 'care_done' && victim.care_done) victim.bed_id = null
  void patchVictim(victim, { [field]: victim[field] })
}

/** Soigné et ajouté au canal : la ligne est terminée et grisée. Soigné seul : à ajouter au canal. */
function rowState(victim: CrisisVictim) {
  if (victim.care_done && victim.channel_added) return 'is-done'
  if (victim.care_done) return 'is-cared'
  return ''
}

function toggleArrived(victim: CrisisVictim) {
  void patchVictim(victim, { arrived: !victim.arrived_at })
}

function onBed(victim: CrisisVictim, event: Event) {
  const raw = (event.target as HTMLSelectElement).value
  const bedId = raw ? Number(raw) : null
  victim.bed_id = bedId
  void patchVictim(victim, { bed_id: bedId })
}

async function addVictim() {
  const created = await request(
    () =>
      $fetch<CrisisVictim>('/api/crisis/victims', {
        method: 'POST',
        credentials: 'include',
        body: {},
      }),
    'Impossible d’ajouter un blessé.',
  )
  if (!created) return
  if (!victims.value.some((item) => item.id === created.id)) victims.value.push(created)
  await nextTick()
  table.value
    ?.querySelector<HTMLInputElement>(`#crisis-name-${created.id}`)
    ?.focus({ preventScroll: true })
}

async function deleteVictim() {
  const victim = victimToDelete.value
  victimToDelete.value = null
  if (!victim) return
  const done = await request(
    () =>
      $fetch(`/api/crisis/victims/${victim.id}`, {
        method: 'DELETE',
        credentials: 'include',
      }),
    'Impossible de retirer le blessé.',
  )
  if (done !== undefined) {
    victims.value = victims.value.filter((item) => item.id !== victim.id)
    if (victim.bed_id !== null) await load()
  }
}

async function resetCrisis() {
  if (resetting.value) return
  resetting.value = true
  const done = await request(
    () => $fetch('/api/crisis/reset', { method: 'POST', credentials: 'include' }),
    'Réinitialisation de la crise impossible.',
  )
  resetting.value = false
  if (done === undefined) return
  await load()
  toast.success('Crise réinitialisée : liste des blessés et équipe vidées, lits libérés.')
}
</script>

<template>
  <main class="crisis-page" :class="{ 'is-readonly': spectator }">
    <!-- Bilan dans le header commun, comme l'Agenda : la page garde l'équipe et le tableau. -->
    <AppHeaderResources>
      <div class="crisis-header" data-tour="crisis-summary">
        <span class="crisis-header__chip">
          <span
            class="crisis-header__dot"
            :class="{
              'is-loading': !loaded,
              'is-error': loadError,
              'is-live': loaded && !loadError && counts.total && finishedAt === null,
            }"
            aria-hidden="true"
          />
          {{
            !loaded
              ? 'Chargement…'
              : loadError
                ? 'Indisponible'
                : finishedAt
                  ? `Tous soignés à ${formatTime(new Date(finishedAt).toISOString())}`
                  : firstEntryAt
                    ? `En cours depuis ${formatTime(firstEntryAt)}`
                    : 'Aucune crise en cours'
          }}
          <span
            v-if="loaded && !loadError && firstEntryAt"
            class="crisis-header__elapsed"
            :class="{ 'is-finished': finishedAt }"
            :title="`Durée de la crise depuis la première ligne (${formatTime(firstEntryAt)})`"
          >
            <Icon name="lucide:timer" size="12" />
            <strong>{{ elapsedLabel }}</strong>
          </span>
        </span>
        <ul class="crisis-header__stats" aria-label="Bilan de la crise">
          <li class="crisis-header__chip">
            <Icon name="lucide:users" size="12" />
            <strong>{{ counts.total }}</strong>
            blessé{{ counts.total > 1 ? 's' : '' }}
          </li>
          <li class="crisis-header__chip" :class="{ 'is-danger': counts.severe }">
            <Icon name="lucide:triangle-alert" size="12" />
            <strong>{{ counts.severe }}</strong>
            grave{{ counts.severe > 1 ? 's' : '' }}
          </li>
          <li class="crisis-header__chip" :class="{ 'is-info': counts.arrived }">
            <Icon name="lucide:hospital" size="12" />
            <strong>{{ counts.arrived }}</strong>
            arrivé{{ counts.arrived > 1 ? 's' : '' }}
          </li>
          <li class="crisis-header__chip" :class="{ 'is-accent': counts.cared }">
            <Icon name="lucide:heart-pulse" size="12" />
            <strong>{{ counts.cared }}</strong>
            soigné{{ counts.cared > 1 ? 's' : '' }}
          </li>
        </ul>
      </div>
    </AppHeaderResources>

    <!-- Spectateur : champs du haut (ZIP, équipe) désactivés d'un coup. -->
    <fieldset class="crisis-lock" :disabled="spectator">
      <section class="crisis-bar">
        <div class="crisis-team">
          <label class="crisis-team__zip" data-tour="crisis-zip">
            <span>ZIP</span>
            <input
              ref="zipInput"
              v-model="zipDraft"
              type="text"
              maxlength="16"
              placeholder="—"
              @change="saveZip"
              @keydown.enter="zipInput?.blur()"
            />
          </label>
          <label class="crisis-team__primo" data-tour="crisis-primo">
            <span>Primo Intervenant</span>
            <select :value="primo?.id ?? ''" @change="onPrimoChange">
              <option value="">Aucun</option>
              <option
                v-for="employee in employees"
                :key="employee.id"
                :value="employee.id"
              >
                {{ employee.name }}
              </option>
            </select>
          </label>
          <div class="crisis-team__helpers" data-tour="crisis-helpers">
            <span>Agents en assistance</span>
            <div class="crisis-team__chips">
              <span v-for="helper in helpers" :key="helper.id" class="crisis-chip">
                {{ helper.name }}
                <button
                  v-if="!spectator"
                  type="button"
                  :aria-label="`Retirer ${helper.name} de l’équipe`"
                  @click="removeHelper(helper)"
                >
                  <Icon name="lucide:x" size="12" />
                </button>
              </span>
              <span v-if="spectator && !helpers.length" class="crisis-team__none"
                >Aucun</span
              >
              <select
                v-if="!spectator && availableHelpers.length"
                class="crisis-team__add"
                aria-label="Ajouter un agent en assistance"
                value=""
                @change="onHelperAdd"
              >
                <option value="">+ Ajouter un agent</option>
                <option
                  v-for="employee in availableHelpers"
                  :key="employee.id"
                  :value="employee.id"
                >
                  {{ employee.name }}
                </option>
              </select>
            </div>
          </div>
        </div>

        <div v-if="!spectator" class="crisis-actions">
          <button
            type="button"
            class="crisis-add"
            data-tour="crisis-add-victim"
            :disabled="pending > 0"
            @click="addVictim"
          >
            <Icon name="lucide:user-plus" size="14" /> Ajouter un blessé
          </button>
          <button
            type="button"
            class="crisis-reset"
            data-tour="crisis-storm"
            :disabled="resetting"
            @click="resetVisible = true"
          >
            <Icon name="lucide:tornado" size="14" />
            {{ resetting ? 'Réinitialisation…' : 'Tempête' }}
          </button>
        </div>
      </section>
    </fieldset>

    <section class="crisis-list">
      <p v-if="loadError" class="crisis-error">
        <Icon name="lucide:circle-alert" size="15" /> {{ loadError }}
      </p>
      <div v-else-if="!loaded" class="crisis-empty">
        <Icon name="lucide:loader-circle" size="20" class="crisis-spin" />
      </div>
      <template v-else>
        <div ref="table" class="crisis-table-wrap">
          <table class="crisis-table">
            <thead>
              <tr>
                <th class="is-check">Canal</th>
                <th class="is-bed">Chambre</th>
                <th class="is-name">Nom Prénom</th>
                <th class="is-choice">Appartenance</th>
                <th class="is-check">
                  <span class="crisis-check-head">Coma</span>
                </th>
                <th class="is-check">
                  <span class="crisis-check-head">Grave</span>
                </th>
                <th class="is-check">
                  <span class="crisis-check-head">Inconscient</span>
                </th>
                <th class="is-injuries">Analyse des blessures</th>
                <th class="is-choice">Médecin rapatrie</th>
                <th class="is-choice">Médecin soignant</th>
                <th class="is-check">Arrivé</th>
                <th class="is-time">Heure</th>
                <th class="is-check">Soigné</th>
                <th class="is-action"><span class="sr-only">Actions</span></th>
              </tr>
            </thead>
            <tbody>
              <tr
                v-for="victim in sortedVictims"
                :key="victim.id"
                data-tour="crisis-victim"
                :class="[
                  rowState(victim),
                  {
                    'is-severe': victim.severe,
                    'is-next': victim.id === nextToTreatId,
                  },
                ]"
                :title="
                  victim.id === nextToTreatId
                    ? 'Arrivé depuis le plus longtemps sans médecin soignant'
                    : undefined
                "
              >
                <td class="is-check" data-tour="crisis-victim-channel">
                  <input
                    type="checkbox"
                    :checked="victim.channel_added"
                    :disabled="!canAdmit || !victim.care_done"
                    aria-label="Ajouté au canal"
                    :title="
                      victim.care_done
                        ? 'Ajouté au canal'
                        : 'Cochez « Soigné » avant « Canal »'
                    "
                    @change="toggleFlag(victim, 'channel_added')"
                  />
                </td>
                <td class="is-bed" data-tour="crisis-victim-bed">
                  <select
                    :value="victim.bed_id ?? ''"
                    aria-label="Chambre"
                    :disabled="!canAdmit || victim.care_done"
                    :title="
                      victim.care_done
                        ? 'Blessé soigné : il a quitté son lit'
                        : 'Lit où installer le blessé (onglet Chambres)'
                    "
                    @change="onBed(victim, $event)"
                  >
                    <option value="">—</option>
                    <option
                      v-for="bed in bedChoices(victim)"
                      :key="bed.id"
                      :value="bed.id"
                    >
                      {{ bed.label }}
                    </option>
                  </select>
                </td>
                <td class="is-name">
                  <input
                    :id="`crisis-name-${victim.id}`"
                    type="text"
                    maxlength="120"
                    :value="victim.full_name"
                    placeholder="Inconnu"
                    aria-label="Nom et prénom"
                    :disabled="!canAdmit"
                    @change="onText(victim, 'full_name', $event)"
                    @keydown.enter="($event.target as HTMLInputElement).blur()"
                  />
                </td>
                <td class="is-choice">
                  <ChoiceField
                    :model-value="victim.affiliation"
                    :options="groupNames"
                    :color="groupColor(groups, victim.affiliation)"
                    :maxlength="64"
                    placeholder="Inconnue"
                    label="Appartenance"
                    :disabled="!canAdmit"
                    @update:model-value="setText(victim, 'affiliation', $event)"
                  />
                </td>
                <td class="is-check">
                  <input
                    type="checkbox"
                    :checked="victim.coma"
                    aria-label="Coma"
                    :disabled="!canAdmit"
                    @change="toggleFlag(victim, 'coma')"
                  />
                </td>
                <td class="is-check">
                  <input
                    type="checkbox"
                    :checked="victim.severe"
                    aria-label="Blessure grave"
                    :disabled="!canAdmit"
                    @change="toggleFlag(victim, 'severe')"
                  />
                </td>
                <td class="is-check">
                  <input
                    type="checkbox"
                    :checked="victim.unconscious"
                    aria-label="Inconscient"
                    :disabled="!canAdmit"
                    @change="toggleFlag(victim, 'unconscious')"
                  />
                </td>
                <td class="is-injuries">
                  <input
                    type="text"
                    maxlength="500"
                    :value="victim.injuries"
                    placeholder="Type de balle, localisation, allergies…"
                    aria-label="Analyse des blessures"
                    :disabled="!canAdmit"
                    @change="onText(victim, 'injuries', $event)"
                    @keydown.enter="($event.target as HTMLInputElement).blur()"
                  />
                </td>
                <td class="is-choice">
                  <ChoiceField
                    :model-value="victim.repatriating_doctor"
                    :options="spectator ? [] : doctorOptions"
                    label="Médecin qui rapatrie"
                    :disabled="!canAdmit"
                    @update:model-value="setText(victim, 'repatriating_doctor', $event)"
                  />
                </td>
                <td class="is-choice">
                  <ChoiceField
                    :model-value="victim.treating_doctor"
                    :options="spectator ? [] : doctorOptions"
                    label="Médecin soignant"
                    :disabled="!canAdmit"
                    @update:model-value="setText(victim, 'treating_doctor', $event)"
                  />
                </td>
                <td class="is-check" data-tour="crisis-victim-arrived">
                  <input
                    type="checkbox"
                    :checked="Boolean(victim.arrived_at)"
                    aria-label="Arrivé à l’hôpital"
                    :disabled="!canAdmit"
                    @change="toggleArrived(victim)"
                  />
                </td>
                <td class="is-time">
                  {{ victim.arrived_at ? formatTime(victim.arrived_at) : '' }}
                </td>
                <td class="is-check" data-tour="crisis-victim-cared">
                  <input
                    type="checkbox"
                    :checked="victim.care_done"
                    aria-label="Soins terminés"
                    :disabled="!canAdmit"
                    @change="toggleFlag(victim, 'care_done')"
                  />
                </td>
                <td class="is-action">
                  <button
                    v-if="!spectator"
                    type="button"
                    class="crisis-delete"
                    data-tour="crisis-victim-delete"
                    :aria-label="`Retirer ${victim.full_name || 'ce blessé'} de la liste`"
                    @click="victimToDelete = victim"
                  >
                    <Icon name="lucide:trash-2" size="14" />
                  </button>
                </td>
              </tr>
              <tr v-if="!shownVictims.length" class="crisis-table__empty">
                <td colspan="14">
                  <Icon name="lucide:heart-pulse" size="22" />
                  <strong>Aucun blessé pour l’instant</strong>
                  <span v-if="!spectator">
                    Ajoutez une ligne avec « Ajouter un blessé ».
                  </span>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
      </template>
    </section>

    <Teleport to="body">
      <ConfirmDialog
        v-model:visible="resetVisible"
        title="Réinitialiser la crise ?"
        message="Blessés, équipe et lits de la crise sont vidés, et l’intervention « Primo » quitte le Dispatch. Un Primo à la Centrale y reste."
        confirm-label="Tempête"
        danger
        @confirm="resetCrisis"
        @cancel="resetVisible = false"
      />
      <ConfirmDialog
        :visible="Boolean(victimToDelete)"
        title="Retirer ce blessé ?"
        :message="`${victimToDelete?.full_name || 'Ce blessé'} sera retiré de la liste.`"
        confirm-label="Retirer"
        danger
        @confirm="deleteVictim"
        @cancel="victimToDelete = null"
      />
    </Teleport>
  </main>
</template>

<style scoped>
/* Spectateur : les champs se lisent comme du texte (sans cadre, sans flèche),
   pour qu'on ne cherche pas à les modifier. */
.crisis-page.is-readonly .crisis-team input:disabled,
.crisis-page.is-readonly .crisis-team select:disabled,
.crisis-page.is-readonly .crisis-table :deep(input:not([type='checkbox']):disabled),
.crisis-page.is-readonly .crisis-table :deep(select:disabled) {
  border-color: transparent;
  background: transparent;
  background-image: none;
  color: var(--dp-text);
  opacity: 1;
  cursor: default;
  appearance: none;
  -webkit-appearance: none;
  padding-left: 0;
  padding-right: 0;
  box-shadow: none;
}
.crisis-page.is-readonly .crisis-team :disabled::placeholder {
  color: var(--dp-text-dim);
}
.crisis-page.is-readonly .crisis-table input[type='checkbox']:disabled {
  cursor: default;
}
/* Même rendu que « Aucun » du Primo en lecture seule. */
.crisis-team__none {
  display: flex;
  min-height: 34px;
  align-items: center;
  color: var(--dp-text);
  font-size: 11px;
  font-weight: 400;
}
/* Ne change pas la mise en page : ne sert qu'à désactiver les champs. */
.crisis-lock {
  display: contents;
  min-width: 0;
  margin: 0;
  padding: 0;
  border: 0;
}

.crisis-page {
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

.crisis-bar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 14px 22px;
  padding: 14px 16px;
  border: 1px solid var(--dp-line);
  border-radius: 16px;
  background: var(--dp-panel);
}
.crisis-bar__title {
  display: flex;
  align-items: center;
  gap: 11px;
}
.crisis-bar__icon {
  display: grid;
  width: 38px;
  height: 38px;
  place-items: center;
  border: 1px solid var(--dp-danger-line);
  border-radius: 11px;
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}
.crisis-bar h1 {
  margin: 0;
  font-size: 18px;
  letter-spacing: -0.02em;
}
.crisis-bar__title p {
  margin: 3px 0 0;
  color: var(--dp-text-dim);
  font-size: 11px;
}
.crisis-bar__title .crisis-bar__start {
  display: flex;
  align-items: center;
  gap: 5px;
  color: var(--dp-text-2);
  font-variant-numeric: tabular-nums;
}
.crisis-team__zip {
  display: grid;
  gap: 5px;
  color: var(--dp-text-2);
  font-size: 10px;
}
.crisis-team__zip input {
  width: 90px;
  min-height: 34px;
  padding: 0 9px;
  border: 1px solid var(--dp-line);
  border-radius: 8px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 11px;
  font-variant-numeric: tabular-nums;
}
.crisis-team__zip input:focus-visible {
  border-color: var(--dp-accent-line);
  outline: 2px solid color-mix(in srgb, var(--dp-accent) 24%, transparent);
  outline-offset: 1px;
}

.crisis-team {
  display: flex;
  flex: 1;
  flex-wrap: wrap;
  align-items: flex-start;
  gap: 12px 18px;
  min-width: 0;
}
.crisis-team__primo,
.crisis-team__helpers {
  display: grid;
  gap: 5px;
  color: var(--dp-text-2);
  font-size: 10px;
}
.crisis-team__primo select,
.crisis-team__add {
  min-height: 34px;
  padding: 0 9px;
  border: 1px solid var(--dp-line);
  border-radius: 8px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 11px;
}
.crisis-team__primo select {
  min-width: 190px;
}
.crisis-team__chips {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  max-height: 74px;
  gap: 6px;
  overflow-y: auto;
  padding-right: 4px;
}
.crisis-chip {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  min-height: 28px;
  padding: 0 4px 0 10px;
  border: 1px solid var(--dp-accent-line);
  border-radius: 14px;
  color: var(--dp-text);
  background: var(--dp-accent-soft);
  font-size: 11px;
}
.crisis-chip button {
  display: grid;
  width: 20px;
  height: 20px;
  place-items: center;
  border: 0;
  border-radius: 50%;
  color: var(--dp-text-2);
  background: transparent;
  cursor: pointer;
}
.crisis-chip button:hover {
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}

.crisis-reset {
  display: inline-flex;
  min-height: 36px;
  align-items: center;
  gap: 7px;
  margin-left: auto;
  padding: 0 14px;
  border: 1px solid var(--dp-danger-line);
  border-radius: 9px;
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
  font-size: 11px;
  font-weight: 700;
  cursor: pointer;
}
.crisis-reset:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.crisis-list {
  display: grid;
  gap: 10px;
  min-width: 0;
  padding: 12px;
  border: 1px solid var(--dp-line);
  border-radius: 16px;
  background: var(--dp-panel);
}
.crisis-table-wrap {
  overflow-x: auto;
  border: 1px solid var(--dp-line);
  border-radius: 11px;
}
.crisis-table {
  width: 100%;
  min-width: 1380px;
  border-collapse: collapse;
  font-size: 11px;
}
.crisis-table th {
  position: sticky;
  top: 0;
  /* Au-dessus des cases grisées (leur opacité les fait passer devant) et des
     menus des lignes quand on fait défiler. */
  z-index: 3;
  padding: 9px 6px;
  border-bottom: 1px solid var(--dp-line-strong);
  color: var(--dp-text-2);
  background: var(--dp-panel-2);
  font-size: 10px;
  font-weight: 700;
  text-align: center;
  white-space: nowrap;
}
.crisis-table td {
  padding: 5px 6px;
  border-bottom: 1px solid var(--dp-line);
  vertical-align: middle;
}
.crisis-table tbody tr:last-child td {
  border-bottom: 0;
}
.crisis-table tbody tr.is-severe td:first-child {
  box-shadow: inset 3px 0 0 var(--dp-danger);
}
.crisis-table tbody tr.is-cared td {
  background: var(--dp-accent-soft);
}
.crisis-table tbody tr.is-cared td:last-child {
  box-shadow: inset -3px 0 0 var(--dp-accent);
}
.crisis-table tbody tr.is-done td {
  opacity: 0.5;
}
/* Prochain blessé à prendre en charge : surligné et encadré en orange, qui pulse doucement. */
.crisis-table tbody tr.is-next td {
  background: var(--dp-warn-soft);
  box-shadow:
    inset 0 1px 0 var(--dp-warn),
    inset 0 -1px 0 var(--dp-warn);
  animation: crisis-next 1.6s ease-in-out infinite;
}
.crisis-table tbody tr.is-next td:first-child {
  box-shadow:
    inset 3px 0 0 var(--dp-warn),
    inset 0 1px 0 var(--dp-warn),
    inset 0 -1px 0 var(--dp-warn);
}
.crisis-table tbody tr.is-next.is-severe td:first-child {
  box-shadow:
    inset 3px 0 0 var(--dp-danger),
    inset 0 1px 0 var(--dp-warn),
    inset 0 -1px 0 var(--dp-warn);
}
@keyframes crisis-next {
  50% {
    background: transparent;
  }
}
@media (prefers-reduced-motion: reduce) {
  .crisis-table tbody tr.is-next td {
    animation: none;
  }
}
.crisis-table input[type='checkbox']:disabled {
  opacity: 0.35;
  cursor: not-allowed;
}
.crisis-table .is-check,
.crisis-table .is-time,
.crisis-table .is-action {
  width: 1%;
  text-align: center;
  white-space: nowrap;
}
/* Coma, Grave et Inconscient : titres de même largeur, pour un espacement régulier. */
.crisis-check-head {
  display: inline-block;
  min-width: 58px;
}
.crisis-table .is-bed {
  width: 1%;
  white-space: nowrap;
}
.crisis-table .is-bed select {
  width: auto;
  min-width: 150px;
}
.crisis-table .is-name {
  width: 170px;
}
.crisis-table .is-choice {
  width: 150px;
}
.crisis-table .is-time {
  min-width: 52px;
  color: var(--dp-text-2);
  font-variant-numeric: tabular-nums;
}
.crisis-table input[type='text'],
.crisis-table select {
  width: 100%;
  min-width: 0;
  min-height: 32px;
  padding: 0 8px;
  border: 1px solid var(--dp-line);
  border-radius: 7px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 11px;
}
.crisis-table input[type='text']:focus-visible,
.crisis-table select:focus-visible {
  border-color: var(--dp-accent-line);
  outline: 2px solid color-mix(in srgb, var(--dp-accent) 24%, transparent);
  outline-offset: 1px;
}
.crisis-table input[type='checkbox'] {
  width: 16px;
  height: 16px;
  accent-color: var(--dp-accent);
  cursor: pointer;
}
.crisis-table__empty td {
  padding: 26px;
  color: var(--dp-text-dim);
  text-align: center;
}

.crisis-delete {
  display: grid;
  width: 30px;
  height: 30px;
  place-items: center;
  border: 1px solid transparent;
  border-radius: 7px;
  color: var(--dp-text-dim);
  background: transparent;
  cursor: pointer;
}
.crisis-delete:hover {
  border-color: var(--dp-danger-line);
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}
.crisis-add {
  display: inline-flex;
  min-height: 36px;
  align-items: center;
  justify-self: start;
  gap: 7px;
  padding: 0 14px;
  border: 1px solid var(--dp-accent-line);
  border-radius: 9px;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
  font-size: 11px;
  font-weight: 700;
  cursor: pointer;
}
.crisis-add:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  padding: 0;
  margin: -1px;
  overflow: hidden;
  clip: rect(0, 0, 0, 0);
  white-space: nowrap;
  border: 0;
}
.crisis-error {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0;
  padding: 12px;
  border: 1px solid var(--dp-danger-line);
  border-radius: 10px;
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
  font-size: 12px;
}
.crisis-empty {
  display: grid;
  min-height: 140px;
  place-items: center;
  color: var(--dp-text-dim);
}
.crisis-spin {
  animation: crisis-spin 1s linear infinite;
}
@keyframes crisis-spin {
  to {
    transform: rotate(360deg);
  }
}

/* --- Refonte visuelle : surfaces plates, pastilles douces, un seul cadre. --- */
.crisis-page {
  gap: 14px;
  background: var(--dp-bg);
}
.crisis-bar {
  gap: 14px 24px;
  padding: 16px 18px;
  border-radius: 14px;
}
.crisis-bar__icon {
  width: 40px;
  height: 40px;
  border: 0;
  border-radius: 12px;
}
.crisis-bar h1 {
  font-size: 19px;
  font-weight: 750;
}
.crisis-bar__title .crisis-bar__start {
  margin-top: 4px;
  color: var(--dp-text-dim);
}

.crisis-stats {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.crisis-stats li {
  --stat: var(--dp-lift);
  display: inline-flex;
  align-items: baseline;
  gap: 5px;
  min-height: 30px;
  padding: 6px 12px;
  border-radius: 999px;
  color: var(--dp-text-2);
  background: color-mix(in srgb, var(--stat) 6%, transparent);
  font-size: 11.5px;
  font-weight: 550;
}
.crisis-stats strong {
  color: var(--dp-text);
  font-size: 13px;
  font-weight: 750;
  font-variant-numeric: tabular-nums;
}
.crisis-stats .is-danger {
  --stat: var(--dp-danger);
  background: color-mix(in srgb, var(--stat) 12%, transparent);
}
.crisis-stats .is-info {
  --stat: var(--dp-info);
  background: color-mix(in srgb, var(--stat) 12%, transparent);
}
.crisis-stats .is-accent {
  --stat: var(--dp-accent);
  background: color-mix(in srgb, var(--stat) 12%, transparent);
}
.crisis-stats .is-danger strong,
.crisis-stats .is-info strong,
.crisis-stats .is-accent strong {
  color: var(--stat);
}

.crisis-team {
  gap: 12px 16px;
  padding-left: 22px;
  border-left: 1px solid var(--dp-line);
}
.crisis-team__zip,
.crisis-team__primo,
.crisis-team__helpers {
  gap: 6px;
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 650;
  letter-spacing: 0.05em;
  text-transform: uppercase;
}
.crisis-team__zip input,
.crisis-team__primo select,
.crisis-team__add {
  min-height: 34px;
  border-color: var(--dp-line);
  border-radius: 9px;
  background: var(--dp-panel-2);
  letter-spacing: normal;
  text-transform: none;
}
.crisis-team__zip input:hover,
.crisis-team__primo select:hover:not(:disabled),
.crisis-team__add:hover {
  border-color: var(--dp-line-strong);
}
.crisis-team__add {
  border-style: dashed;
  color: var(--dp-text-2);
  cursor: pointer;
}
.crisis-chip {
  min-height: 30px;
  border: 0;
  border-radius: 999px;
  font-weight: 600;
  letter-spacing: normal;
  text-transform: none;
}

.crisis-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-left: auto;
}
.crisis-add,
.crisis-reset {
  min-height: 36px;
  margin: 0;
  padding: 0 15px;
  border-radius: 999px;
  font-size: 12px;
  transition:
    background 0.15s ease,
    border-color 0.15s ease;
}
.crisis-add:hover:not(:disabled) {
  background: color-mix(in srgb, var(--dp-accent) 20%, transparent);
}
.crisis-reset:hover:not(:disabled) {
  background: color-mix(in srgb, var(--dp-danger) 20%, transparent);
}

/* Tableau : un seul cadre, en-têtes discrets, champs qui ressemblent à du texte. */
.crisis-list {
  padding: 0;
  overflow: hidden;
  border-radius: 14px;
}
.crisis-list > .crisis-error {
  margin: 12px;
}
.crisis-table-wrap {
  border: 0;
  border-radius: 0;
}
.crisis-table th {
  padding: 11px 8px;
  border-bottom: 1px solid var(--dp-line);
  color: var(--dp-text-dim);
  background: var(--dp-panel-2);
  font-size: 9.5px;
  font-weight: 700;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
/* Menus déroulants : flèche fine dessinée (couleurs du thème), sans la flèche
   du navigateur ; plats au repos, bordure au survol, vert au focus. */
.crisis-team__primo select,
.crisis-team__add,
.crisis-table select {
  --chevron: var(--dp-text-dim);
  padding-right: 28px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  cursor: pointer;
  appearance: none;
  -webkit-appearance: none;
  background-image:
    linear-gradient(45deg, transparent 50%, var(--chevron) 50%),
    linear-gradient(135deg, var(--chevron) 50%, transparent 50%);
  background-position:
    calc(100% - 15px) 52%,
    calc(100% - 10px) 52%;
  background-size: 5px 5px;
  background-repeat: no-repeat;
}
.crisis-team__primo select:hover:not(:disabled),
.crisis-team__add:hover,
.crisis-table select:hover:not(:disabled),
.crisis-team__primo select:focus,
.crisis-team__add:focus,
.crisis-table select:focus {
  --chevron: var(--dp-accent);
}
.crisis-table select:disabled {
  --chevron: transparent;
  cursor: not-allowed;
  opacity: 0.55;
}
/* Valeur vide (« — ») : plus discrète qu'un nom choisi. */
.crisis-table select:has(option[value='']:checked) {
  color: var(--dp-text-dim);
}
.crisis-team__primo select option,
.crisis-team__add option,
.crisis-table select option {
  color: var(--dp-text);
  background: var(--dp-panel-2);
}

/* Nom Prénom : largeur actuelle au minimum ; la colonne s'élargit avec le
   nom le plus long (jusqu'à 360 px) et toutes les cases prennent sa largeur. */
.crisis-table .is-name {
  width: 1%;
  min-width: 170px;
}
.crisis-table .is-name input[type='text'] {
  field-sizing: content;
  width: auto;
  min-width: max(154px, 100%);
  max-width: 360px;
}

/* « Heure » : la règle de la colonne ne doit pas éclaircir son titre. */
.crisis-table th.is-time {
  color: var(--dp-text-dim);
}
.crisis-table th:first-child,
.crisis-table td:first-child {
  padding-left: 14px;
}
.crisis-table th:last-child,
.crisis-table td:last-child {
  padding-right: 14px;
}
.crisis-table td {
  padding: 6px 8px;
  transition: background 0.12s ease;
}
.crisis-table tbody tr:not(.crisis-table__empty):hover td {
  background: color-mix(in srgb, var(--dp-lift) 2.5%, transparent);
}
.crisis-table input[type='text'],
.crisis-table select {
  border-color: transparent;
  border-radius: 8px;
  background: color-mix(in srgb, var(--dp-lift) 3.5%, transparent);
  transition:
    background 0.12s ease,
    border-color 0.12s ease;
}
.crisis-table input[type='text']:hover:not(:disabled),
.crisis-table select:hover:not(:disabled) {
  border-color: var(--dp-line);
}
.crisis-table input[type='text']:focus,
.crisis-table select:focus {
  border-color: var(--dp-accent-line);
  background: var(--dp-bg);
}
.crisis-table tbody tr.is-cared td {
  background: color-mix(in srgb, var(--dp-accent) 7%, transparent);
}
.crisis-table tbody tr.is-cared td:last-child {
  box-shadow: none;
}
.crisis-table tbody tr.is-cared td:first-child {
  box-shadow: inset 3px 0 0 var(--dp-accent);
}
.crisis-table tbody tr.is-done td {
  opacity: 0.45;
}
.crisis-table tbody tr.is-done:hover td {
  opacity: 0.8;
}
.crisis-delete {
  border: 0;
  border-radius: 8px;
}
.crisis-table__empty td {
  padding: 40px 20px;
  color: var(--dp-text-dim);
}
.crisis-table__empty td > * {
  display: block;
  margin: 0 auto;
}
.crisis-table__empty td > .iconify {
  margin-bottom: 10px;
  color: var(--dp-text-dim);
  opacity: 0.7;
}
.crisis-table__empty strong {
  color: var(--dp-text-2);
  font-size: 13px;
  font-weight: 650;
}
.crisis-table__empty span:not(.iconify) {
  margin-top: 4px;
  font-size: 11.5px;
}

@media (max-width: 720px) {
  .crisis-page {
    padding: 10px;
  }
  .crisis-actions {
    margin-left: 0;
  }
  .crisis-team {
    padding-left: 0;
    border-left: 0;
  }
  .crisis-team__primo select {
    min-width: 0;
    width: 100%;
  }
}
/* ==========================================================================
   Bilan dans le header commun (comme l'Agenda) et barre d'équipe allégée.
   ========================================================================== */
.crisis-header {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}
.crisis-header__stats {
  display: flex;
  gap: 8px;
  margin: 0;
  padding: 0;
  list-style: none;
}
/* Mêmes mesures que les pastilles de l'Agenda (agenda-header__chip). */
.crisis-header__chip {
  --chip: currentColor;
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
.crisis-header__chip .iconify {
  color: var(--chip);
}
.crisis-header__chip strong {
  color: var(--dp-text);
  font-weight: 750;
}
.crisis-header__chip.is-danger {
  --chip: var(--dp-danger);
  border-color: color-mix(in srgb, var(--chip) 35%, transparent);
  background: color-mix(in srgb, var(--chip) 10%, var(--dp-panel));
}
.crisis-header__chip.is-info {
  --chip: var(--dp-info);
  border-color: color-mix(in srgb, var(--chip) 35%, transparent);
  background: color-mix(in srgb, var(--chip) 10%, var(--dp-panel));
}
.crisis-header__chip.is-accent {
  --chip: var(--dp-accent);
  border-color: color-mix(in srgb, var(--chip) 35%, transparent);
  background: color-mix(in srgb, var(--chip) 10%, var(--dp-panel));
}
.crisis-header__chip.is-danger strong,
.crisis-header__chip.is-info strong,
.crisis-header__chip.is-accent strong {
  color: var(--chip);
}
/* Durée en direct : séparée du texte par un trait, chiffres fixes. */
.crisis-header__elapsed {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  margin-left: 2px;
  padding-left: 9px;
  border-left: 1px solid var(--dp-line);
  color: var(--dp-danger);
}
/* Chrono arrêté : tous les blessés sont soignés. */
.crisis-header__elapsed.is-finished {
  color: var(--dp-accent);
}
.crisis-header__elapsed strong {
  min-width: 4ch;
  color: var(--dp-text);
}
.crisis-header__dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--dp-accent);
}
.crisis-header__dot.is-loading {
  background: var(--dp-warn);
}
.crisis-header__dot.is-error {
  background: var(--dp-danger);
}
/* Crise en cours : point rouge qui pulse. */
.crisis-header__dot.is-live {
  background: var(--dp-danger);
  box-shadow: 0 0 0 0 color-mix(in srgb, var(--dp-danger) 60%, transparent);
  animation: crisis-live 1.8s ease-out infinite;
}
@keyframes crisis-live {
  to {
    box-shadow: 0 0 0 6px transparent;
  }
}
@media (prefers-reduced-motion: reduce) {
  .crisis-header__dot.is-live {
    animation: none;
  }
}
@media (max-width: 1280px) {
  .crisis-header__stats .iconify {
    display: none;
  }
}

/* Barre d'équipe : les champs à gauche, les actions à droite, sur une ligne. */
.crisis-bar {
  flex-wrap: nowrap;
  align-items: flex-end;
  gap: 16px;
  padding: 12px 16px 14px;
}
.crisis-team {
  flex: 1;
  min-width: 0;
  flex-wrap: wrap;
  align-items: flex-end;
  padding-left: 0;
  border-left: 0;
}
.crisis-team__zip input {
  width: 96px;
}
.crisis-actions {
  flex-shrink: 0;
}
@media (max-width: 1100px) {
  .crisis-bar {
    flex-wrap: wrap;
  }
}
</style>
