<script setup lang="ts">
import {
  assignUser,
  createFleetEntry,
  fetchRepairCompanies,
  repairFleet,
  createSlot,
  fetchSnapshot,
  saveDispatchNote,
  updateSlot,
  unassignUser,
} from '~/composables/useDispatchApi'
import { useDispatchSocket } from '~/composables/useDispatchSocket'
import { touchDragging } from '~/composables/useTouchDrag'
import type { Agent } from '~/utils/agent'
import { sortAgentsByGradeAndArrival } from '~/utils/agent'
import {
  demoIntervention,
  demoTemporaryAgent,
  useTutorialDemo,
} from '~/utils/tutorials/demo'
import ConfirmDialog from '~/components/ConfirmDialog.vue'
import FleetRepairDialog from '~/components/FleetRepairDialog.vue'
import { apiError, type FleetRepairCompany } from '~/utils/stock'
import MarkdownIt from 'markdown-it'

const md = new MarkdownIt({ html: false, breaks: true, linkify: true })

definePageMeta({ layout: 'dispatch' })
useHead({ title: 'Dispatch' })

interface DispatchUser {
  id: number
  is_super_admin: boolean
  grade_permissions: string[]
}

const {
  data: meData,
  pending: mePending,
  refresh: refreshMe,
} = await useAsyncData<DispatchUser | null>('me-dispatch', async () => {
  try {
    const headers = import.meta.server ? useRequestHeaders(['cookie']) : undefined
    return await $fetch<DispatchUser>('/api/me', {
      credentials: 'include',
      headers,
    })
  } catch {
    return null
  }
})

if (!mePending && !meData.value) {
  await navigateTo('/')
}

const { data: agentsData, pending: agentsPending } = await useAsyncData<Agent[]>(
  'dispatch-employees',
  async () => {
    try {
      const headers = import.meta.server ? useRequestHeaders(['cookie']) : undefined
      return await $fetch<Agent[]>('/api/employees', {
        credentials: 'include',
        headers,
      })
    } catch {
      return []
    }
  },
)

/** Visite guidée : exemples affichés dans ce navigateur seulement, jamais enregistrés. */
const tutorialDemo = useTutorialDemo()
const agents = computed<Agent[]>(() => {
  const list = agentsData.value ?? []
  return tutorialDemo.value &&
    !list.some((agent) => agent.is_temporary && agent.is_active)
    ? [...list, demoTemporaryAgent()]
    : list
})
const toast = useAppToast()
/** Spectateur : le Dispatch en lecture seule, sans aucune action. */
const spectator = useSpectator()
// Droits du grade, action par action (Direction › Grades).
watch(meData, (me) => setGradeRights(me), { immediate: true })
const rights = useDispatchRights()
const canManageAssignments = rights.tiles
const canManageSlots = rights.interventions
const temporaryTile = useTemporaryTile()

async function refreshAgents() {
  try {
    agentsData.value = await $fetch<Agent[]>('/api/employees', {
      credentials: 'include',
    })
  } catch {
    toast.error('Mise à jour des employés impossible.')
  }
}
// Droits du compte en direct : un grade qui gagne ou perd un droit (Direction),
// ou un employé qui change de grade, s'applique sans recharger la page.
const LIVE_RIGHTS_PATHS = [
  '/api/me',
  '/api/direction',
  '/api/employee',
  '/api/admin',
  '/api/auth',
]
useLiveRefresh(() => refreshMe(), { paths: LIVE_RIGHTS_PATHS })
// Le reste du Dispatch arrive par WebSocket (snapshot) ; les tuiles des agents
// (grade, compétences, photo…) suivent aussi toute autre modification.
useLiveRefresh(
  async () => {
    agentsData.value = await $fetch<Agent[]>('/api/employees', {
      credentials: 'include',
    })
  },
  {
    onFocus: false,
    isBusy: () => touchDragging.value,
    paths: [
      '/api/employee',
      '/api/direction',
      '/api/admin/users',
      '/api/formation',
      '/api/trainings',
      '/api/me',
    ],
  },
)

const dispatchStore = useDispatchStore()
const {
  slots,
  interventions,
  interventionNumbers,
  centrale,
  hopital,
  snapshot,
  connected,
  applySnapshot,
  beginEmployeeMove,
  completeEmployeeMove,
  cancelEmployeeMove,
} = dispatchStore
const { connect, disconnect } = useDispatchSocket(refreshAgents)
const movingEmployees = new Set<number>()
const noteDraft = ref('')
const noteDirty = ref(false)
const savingNote = ref(false)
const editingNote = ref(false)
const noteEditor = ref<HTMLTextAreaElement | null>(null)
const noteText = computed(() => snapshot.value.note?.trim() ?? '')
const noteHtml = computed(() => {
  const note = noteText.value
  return note ? md.render(note) : ''
})

const { data: initialSnapshot } = await useAsyncData(
  'dispatch-snapshot-initial',
  async () => {
    try {
      return await fetchSnapshot()
    } catch {
      return null
    }
  },
)

if (initialSnapshot.value) {
  applySnapshot(initialSnapshot.value)
  noteDraft.value = initialSnapshot.value.note ?? ''
}

onMounted(() => connect())
onBeforeUnmount(() => disconnect())

watch(
  () => snapshot.value.note,
  (note) => {
    if (!editingNote.value && !noteDirty.value) noteDraft.value = note ?? ''
  },
)

watch(connected, (v) => {
  if (v) toast.success('Synchronisation en direct.')
})

const byKind = (kind: string) => slots.value.find((s) => s.kind === kind) ?? null
const astreinte = computed(() => byKind('astreinte'))
const conges = computed(() => byKind('conges'))
const ipt = computed(() => byKind('ipt'))
const astreinteFin = computed(() => byKind('astreinte-fin'))
const pause = computed(() => byKind('pause'))
const clearCentraleVisible = ref(false)
const clearingCentrale = ref(false)
const activeAgents = computed(() => agents.value.filter((agent) => agent.is_active))
const hasCentraleInfo = computed(() =>
  Boolean(
    centrale.value?.status ||
    centrale.value?.location ||
    centrale.value?.zip_code ||
    centrale.value?.consultation_room,
  ),
)

/** Pendant une visite, une intervention d'exemple s'il n'y en a aucune. */
const shownInterventions = computed(() =>
  tutorialDemo.value && !interventions.value.length
    ? [demoIntervention(snapshot.value.statuses)]
    : interventions.value,
)

// Agents pas encore assignés → pool "Hors service BCES"
const pool = computed(() => {
  const taken = new Set<number>()
  for (const s of slots.value) for (const a of s.assignments) taken.add(a.employee_id)
  return sortAgentsByGradeAndArrival(
    activeAgents.value.filter((agent) => !taken.has(agent.id)),
  )
})
/** Hors service BCES : les tuiles temporaires (LSES) n'y sont pas comptées. */
const poolCount = computed(() => pool.value.filter((agent) => !agent.is_temporary).length)
/** Nombre de personnes dans un poste (en-têtes des zones). */
const headcount = (slot: { assignments: unknown[] } | null | undefined) =>
  slot?.assignments.length ?? 0
const interventionCount = computed(() =>
  interventions.value.reduce((total, slot) => total + headcount(slot), 0),
)
/** Hôpital compte aussi la Centrale et les interventions : tout le service actif. */
const hopitalCount = computed(
  () => headcount(hopital.value) + headcount(centrale.value) + interventionCount.value,
)
const allEmployeesOffDuty = computed(
  () =>
    !agentsPending.value &&
    activeAgents.value.length > 0 &&
    pool.value.length === activeAgents.value.length,
)

async function onEmployeeDrop(employeeId: number, targetSlotId: number | null) {
  if (!canManageAssignments.value || movingEmployees.has(employeeId)) return
  const sourceSlot = slots.value.find((slot) =>
    slot.assignments.some((assignment) => assignment.employee_id === employeeId),
  )
  if (sourceSlot?.id === targetSlotId || (targetSlotId === null && !sourceSlot)) return

  movingEmployees.add(employeeId)
  beginEmployeeMove(employeeId, targetSlotId)
  try {
    const updatedSlot =
      targetSlotId === null
        ? await unassignUser(sourceSlot!.id, employeeId)
        : await assignUser(targetSlotId, employeeId)
    completeEmployeeMove(employeeId, updatedSlot)
  } catch {
    toast.error(
      targetSlotId === null ? 'Désassignation impossible.' : 'Assignation impossible.',
    )
    cancelEmployeeMove(employeeId)
    try {
      applySnapshot(await fetchSnapshot())
    } catch {
      toast.error('Synchronisation du Dispatch impossible.')
    }
  } finally {
    movingEmployees.delete(employeeId)
  }
}

const adding = ref<boolean>(false)
async function addIntervention() {
  if (adding.value) return
  adding.value = true
  try {
    await createSlot('intervention')
  } catch {
    toast.error('Création impossible.')
  } finally {
    adding.value = false
  }
}

/** Tuile lâchée sur « Créer » : nouvelle intervention avec cette personne dedans. */
async function addInterventionWith(employeeId: number) {
  if (adding.value || movingEmployees.has(employeeId)) return
  adding.value = true
  try {
    const slot = await createSlot('intervention')
    // Le direct peut arriver après la réponse : la carte doit déjà exister.
    if (!slots.value.some((item) => item.id === slot.id)) {
      applySnapshot({ ...snapshot.value, slots: [...snapshot.value.slots, slot] })
    }
    await onEmployeeDrop(employeeId, slot.id)
  } catch {
    toast.error('Création impossible.')
  } finally {
    adding.value = false
  }
}

async function clearCentraleInfo() {
  if (!centrale.value || clearingCentrale.value || !hasCentraleInfo.value) return
  clearingCentrale.value = true
  try {
    await updateSlot(centrale.value.id, {
      status: null,
      location: null,
      zip_code: null,
      consultation_room: null,
    })
    clearCentraleVisible.value = false
    toast.success('Les informations de Centrale ont été vidées.')
  } catch {
    toast.error('Impossible de vider les informations de Centrale.')
  } finally {
    clearingCentrale.value = false
  }
}

const addingFleetEntry = ref(false)
async function addFleetEntry() {
  if (addingFleetEntry.value) return
  addingFleetEntry.value = true
  try {
    await createFleetEntry()
  } catch {
    toast.error('Ajout de la ligne impossible.')
  } finally {
    addingFleetEntry.value = false
  }
}

/** Fuseau du site : sans lui, le serveur écrirait l'heure de la répa en UTC. */
const siteTimeZone = String(useRuntimeConfig().public.timezone || 'Europe/Paris')

/** Date de la dernière répa flotte, affichée dans l'en-tête de la flotte. */
const fleetRepairedLabel = computed(() => {
  const value = snapshot.value.state?.fleet_repaired_at
  if (!value) return ''
  const date = new Date(value)
  const day = date.toLocaleDateString('fr-FR', {
    day: '2-digit',
    month: '2-digit',
    timeZone: siteTimeZone,
  })
  const time = date.toLocaleTimeString('fr-FR', {
    hour: '2-digit',
    minute: '2-digit',
    timeZone: siteTimeZone,
  })
  return `${day} à ${time}`
})

/** Pastille compacte : le jour seul (« 12/12 »), l'heure est dans l'infobulle. */
const fleetRepairedShort = computed(() => fleetRepairedLabel.value.split(' à ')[0] ?? '')

/** Entreprise de la dernière répa flotte, après le jour. */
const fleetRepairedCompany = computed(
  () => snapshot.value.state?.fleet_repaired_company ?? '',
)

/**
 * Répa flotte : choix de l'entreprise puis confirmation ; la flotte se
 * recharge par le direct. Les entreprises sont relues à chaque ouverture.
 */
const linksVisible = ref(false)
const clearFleetVisible = ref(false)
const clearingFleet = ref(false)
const repairCompanies = ref<FleetRepairCompany[]>([])
const loadingRepairCompanies = ref(false)
async function openFleetRepair() {
  clearFleetVisible.value = true
  loadingRepairCompanies.value = true
  try {
    repairCompanies.value = await fetchRepairCompanies()
  } catch {
    toast.error('Impossible de charger les entreprises de répa.')
  } finally {
    loadingRepairCompanies.value = false
  }
}
async function clearFleetEntries(companyId: number) {
  if (clearingFleet.value) return
  clearingFleet.value = true
  try {
    const repair = await repairFleet(companyId)
    toast.success(`Répa flotte faite par ${repair.company_name} : la flotte est vidée.`)
    clearFleetVisible.value = false
  } catch (cause) {
    toast.error(apiError(cause, 'Impossible de faire la répa flotte.'))
  } finally {
    clearingFleet.value = false
  }
}

async function saveNote() {
  if (savingNote.value || !noteDirty.value) return
  savingNote.value = true
  try {
    const updatedSnapshot = await saveDispatchNote(noteDraft.value)
    applySnapshot(updatedSnapshot)
    noteDirty.value = false
  } catch {
    toast.error('Mise à jour du bloc-notes impossible.')
  } finally {
    savingNote.value = false
  }
}

async function editNote() {
  if (!rights.note.value || editingNote.value || savingNote.value) return
  if (!noteDirty.value) noteDraft.value = snapshot.value.note ?? ''
  editingNote.value = true
  await nextTick()
  noteEditor.value?.focus()
  const end = noteEditor.value?.value.length ?? 0
  noteEditor.value?.setSelectionRange(end, end)
}

async function finishNoteEdit() {
  editingNote.value = false
  await saveNote()
}
</script>

<template>
  <main class="dp">
    <DispatchHeader
      :all-employees-off-duty="allEmployeesOffDuty"
      :can-reset-assignments="rights.tiles.value"
      :can-delete-interventions="rights.interventions.value"
    />
    <ConfirmDialog
      v-model:visible="clearCentraleVisible"
      title="Vider l'intervention de Centrale"
      message="Le statut, le lieu et le ZIP seront effacés."
      icon="lucide:eraser"
      confirm-label="Vider"
      cancel-label="Annuler"
      :busy="clearingCentrale"
      :close-on-confirm="false"
      @confirm="clearCentraleInfo"
      @cancel="clearCentraleVisible = false"
    />

    <DispatchLinksDialog v-model:visible="linksVisible" :links="snapshot.links ?? []" />

    <FleetRepairDialog
      v-model:visible="clearFleetVisible"
      :companies="repairCompanies"
      :entries="snapshot.fleet.length"
      :busy="clearingFleet"
      :loading="loadingRepairCompanies"
      @confirm="clearFleetEntries"
    />

    <div class="dp__board">
      <!-- Centrale prend la hauteur de ses agents (jusqu'à 70 % de la
           colonne), Intervention le reste. -->
      <div class="dp__left">
        <section class="z z--centrale" data-tour="dispatch-centrale">
          <header class="z__head">
            <Icon name="lucide:phone" size="12" />
            <span>Centrale</span>
            <button
              v-if="canManageSlots"
              type="button"
              class="z__plus z__clear"
              :disabled="!hasCentraleInfo || clearingCentrale"
              title="Vider les informations de Centrale"
              aria-label="Vider les informations de Centrale"
              @click="clearCentraleVisible = true"
            >
              <Icon name="lucide:eraser" size="13" />
            </button>
          </header>
          <div class="z__rail z__rail--one">
            <InterventionCard
              v-if="centrale"
              :slot="centrale"
              :agents="agents"
              :fixed="true"
              compact
              label="Centrale"
              @employee-drop="onEmployeeDrop"
              @employee-remove="onEmployeeDrop"
            />
            <EmptySlotState v-else message="Chargement…" />
          </div>
        </section>

        <section class="z z--inter" data-tour="dispatch-interventions">
          <header class="z__head">
            <Icon name="lucide:siren" size="12" />
            <span>Intervention</span>
            <button
              v-if="canManageSlots"
              type="button"
              class="z__plus"
              data-tour="dispatch-create-intervention"
              :disabled="adding"
              title="Créer une intervention"
              aria-label="Créer une intervention"
              @click="addIntervention"
            >
              <Icon name="lucide:plus" size="13" />
            </button>
          </header>
          <div class="z__rail">
            <InterventionCard
              v-for="slot in shownInterventions"
              :key="slot.id"
              :slot="slot"
              :agents="agents"
              :hospital-slot-id="hopital?.id"
              :number="interventionNumbers.get(slot.id)"
              @employee-drop="onEmployeeDrop"
              @employee-remove="onEmployeeDrop"
            />
            <InterventionCreateCard
              v-if="canManageSlots"
              class="z__addcard"
              :disabled="adding"
              :droppable="canManageAssignments"
              @create="addIntervention"
              @employee-drop="addInterventionWith"
            />
          </div>
        </section>
      </div>

      <section class="z z--hors" data-tour="dispatch-pool">
        <header class="z__head z__head--hors">
          <Icon name="lucide:user-x" size="12" />
          <span>Hors service BCES</span>
          <span class="z__tail">
            <button
              v-if="rights.temporary.value"
              type="button"
              class="z__plus z__plus--mini"
              title="Ajouter une tuile temporaire (LSES)"
              aria-label="Ajouter une tuile temporaire"
              data-tour="dispatch-temporary-add"
              @click="temporaryTile.create()"
            >
              <Icon name="lucide:plus" size="11" />
            </button>
            <span class="z__count">{{ poolCount }}</span>
          </span>
        </header>
        <SlotPanel
          :pool="pool"
          :agents="agents"
          @employee-drop="onEmployeeDrop"
          @employee-remove="onEmployeeDrop"
        />
      </section>

      <aside class="z z--radio">
        <RadioPanel :radios="snapshot.radios" :agents="agents" :pool="pool" />
      </aside>

      <section class="z z--hopital" data-tour="dispatch-hospital">
        <header class="z__head z__head--alt">
          <Icon name="lucide:heart-pulse" size="12" />
          <span>Hôpital</span>
          <span class="z__count">{{ hopitalCount }}</span>
        </header>
        <SlotPanel
          :slot="hopital ?? undefined"
          :loading="!hopital"
          :agents="agents"
          accent="color-mix(in srgb, var(--dp-danger) 65%, var(--dp-lift))"
          @employee-drop="onEmployeeDrop"
          @employee-remove="onEmployeeDrop"
        />
      </section>

      <div class="dp__lower" data-tour="dispatch-lower">
        <section class="z z--astreinte" data-tour="dispatch-astreinte">
          <header class="z__head">
            <Icon name="lucide:shield-alert" size="12" /><span>Astreinte</span>
            <span class="z__count">{{ headcount(astreinte) }}</span>
          </header>
          <SlotPanel
            :slot="astreinte ?? undefined"
            :loading="!astreinte"
            :agents="agents"
            @employee-drop="onEmployeeDrop"
            @employee-remove="onEmployeeDrop"
          />
        </section>

        <section class="z z--conges">
          <header class="z__head">
            <Icon name="lucide:parasol" size="12" /><span>Congés</span>
            <span class="z__count">{{ headcount(conges) }}</span>
          </header>
          <SlotPanel
            :slot="conges ?? undefined"
            :loading="!conges"
            :agents="agents"
            @employee-drop="onEmployeeDrop"
            @employee-remove="onEmployeeDrop"
          />
        </section>

        <div class="dp__lower-bottom">
          <section class="z z--ipt">
            <header class="z__head">
              <Icon name="lucide:accessibility" size="12" /><span>IPT</span>
              <span class="z__count">{{ headcount(ipt) }}</span>
            </header>
            <SlotPanel
              :slot="ipt ?? undefined"
              :loading="!ipt"
              :agents="agents"
              @employee-drop="onEmployeeDrop"
              @employee-remove="onEmployeeDrop"
            />
          </section>

          <section class="z z--fin">
            <header class="z__head">
              <Icon name="lucide:moon-star" size="12" /><span
                >Astreinte fin de service</span
              >
              <span class="z__count">{{ headcount(astreinteFin) }}</span>
            </header>
            <SlotPanel
              :slot="astreinteFin ?? undefined"
              :loading="!astreinteFin"
              :agents="agents"
              @employee-drop="onEmployeeDrop"
              @employee-remove="onEmployeeDrop"
            />
          </section>

          <section class="z z--pause">
            <header class="z__head">
              <Icon name="lucide:coffee" size="12" /><span>Pause</span>
              <span class="z__count">{{ headcount(pause) }}</span>
            </header>
            <SlotPanel
              :slot="pause ?? undefined"
              :loading="!pause"
              :agents="agents"
              @employee-drop="onEmployeeDrop"
              @employee-remove="onEmployeeDrop"
            />
          </section>
        </div>
      </div>

      <div class="dp__tools">
        <section class="z z--fleet">
          <header class="z__head z__head--fleet">
            <Icon name="lucide:ambulance" size="12" />
            <span>Flotte de véhicules</span>
            <span
              v-if="fleetRepairedLabel"
              class="z__repaired"
              :title="`Dernière répa flotte le ${fleetRepairedLabel}${
                fleetRepairedCompany ? ` par ${fleetRepairedCompany}` : ''
              }`"
            >
              <Icon name="lucide:wrench" size="10" />
              Répa le {{ fleetRepairedShort }}
              <span v-if="fleetRepairedCompany" class="z__repaired-company"
                >· {{ fleetRepairedCompany }}</span
              >
            </span>
            <button
              v-if="!spectator"
              type="button"
              class="z__clear"
              :disabled="clearingFleet"
              title="Faire la répa flotte"
              aria-label="Faire la répa flotte : vider toute la flotte"
              @click="openFleetRepair"
            >
              <Icon name="lucide:wrench" size="12" />
            </button>
            <button
              v-if="!spectator"
              type="button"
              class="z__plus"
              :disabled="addingFleetEntry"
              title="Ajouter une ligne"
              aria-label="Ajouter une ligne à la flotte"
              @click="addFleetEntry"
            >
              <Icon name="lucide:plus" size="12" />
            </button>
          </header>
          <FleetPanel
            :entries="snapshot.fleet"
            :vehicles="snapshot.vehicles"
            :parking-spots="snapshot.parking_spots"
          />
        </section>

        <section class="z z--notes">
          <header class="z__head">
            <Icon name="lucide:notebook-pen" size="12" />
            <span>Prise de note centrale</span>
            <span v-if="savingNote" class="dp__note-status">Mise à jour…</span>
            <button
              type="button"
              class="z__links"
              title="Liens importants"
              aria-label="Ouvrir les liens importants"
              @click="linksVisible = true"
            >
              <Icon name="lucide:globe" size="12" />
            </button>
          </header>
          <textarea
            v-if="editingNote"
            ref="noteEditor"
            v-model="noteDraft"
            class="dp__note-input"
            maxlength="10000"
            placeholder="Notes partagées du Dispatch…"
            aria-label="Bloc-notes partagé du Dispatch"
            @input="noteDirty = true"
            @blur="finishNoteEdit"
          />
          <div
            v-else-if="!rights.note.value"
            class="dp__note-display dp__note-display--read"
            :class="{ 'is-empty': !snapshot.note }"
          >
            <span v-if="!snapshot.note">Aucune note.</span>
            <!-- markdown-it avec html: false : le HTML saisi est échappé. -->
            <!-- eslint-disable-next-line vue/no-v-html -->
            <span v-else class="dp__note-markdown" v-html="noteHtml" />
          </div>
          <div
            v-else
            class="dp__note-display"
            :class="{ 'is-empty': !snapshot.note }"
            aria-label="Double-cliquer pour modifier la prise de note centrale"
            title="Double-cliquer pour modifier"
            role="button"
            tabindex="0"
            @dblclick="editNote"
            @keydown.enter.prevent="editNote"
            @keydown.space.prevent="editNote"
          >
            <span v-if="!snapshot.note">Double-cliquez pour ajouter une note…</span>
            <!-- markdown-it avec html: false : le HTML saisi est échappé. -->
            <!-- eslint-disable-next-line vue/no-v-html -->
            <span v-else class="dp__note-markdown" v-html="noteHtml" />
          </div>
        </section>
      </div>
    </div>
  </main>
</template>

<style scoped>
.dp {
  flex: 1;
  min-height: 0;
  padding: 5px;
  overflow: hidden;
}

.dp__board {
  display: grid;
  grid-template-columns:
    minmax(190px, 220px)
    minmax(0, 1.15fr)
    minmax(0, 1fr)
    minmax(220px, 260px);
  /* Hôpital et Hors service prennent la place qui reste (ils défilent) : les
     blocs du bas gardent toujours leur hauteur, sans passer sous la flotte. */
  grid-template-rows:
    minmax(90px, max-content) minmax(0, 1fr)
    max-content max-content 200px;
  grid-template-areas:
    'left hopital hors radio'
    'left hopital hors radio'
    'left lower lower radio'
    'left lower lower radio'
    'left tools tools radio';
  gap: 4px;
  height: 100%;
  min-height: 0;
}

.dp__lower {
  grid-area: lower;
  align-self: start;
  display: grid;
  grid-template-columns: minmax(0, 1.45fr) minmax(0, 1fr);
  grid-template-rows: auto auto;
  grid-template-areas:
    'astreinte conges'
    'bottom bottom';
  gap: 4px;
  min-width: 0;
  min-height: 0;
}

.dp__lower-bottom {
  grid-area: bottom;
  display: grid;
  grid-template-columns: minmax(0, 0.65fr) minmax(0, 1.35fr) minmax(0, 1fr);
  grid-template-areas: 'ipt fin pause';
  gap: 4px;
  min-width: 0;
  min-height: 0;
}

.dp__tools {
  grid-area: tools;
  display: grid;
  grid-template-columns: minmax(0, 0.8fr) minmax(0, 1.2fr);
  gap: 4px;
  min-width: 0;
  min-height: 0;
}

.dp__note-status {
  color: var(--dp-text-dim);
  font-size: 9px;
}

.z--notes .z__head {
  position: relative;
  justify-content: center;
}

/* Liens importants : même taille et même place que le « + » de la flotte. */
.z__links {
  position: absolute;
  top: 5px;
  right: 8px;
  display: grid;
  width: 16px;
  height: 16px;
  padding: 0;
  place-items: center;
  border: 0;
  border-radius: 3px;
  color: var(--dp-on-info);
  background: var(--dp-info);
  cursor: pointer;
  transition: background 0.12s ease;
}

.z__links:hover {
  background: color-mix(in srgb, var(--dp-info) 88%, var(--dp-lift));
}

.dp__note-input {
  flex: 1;
  width: 100%;
  min-height: 0;
  resize: none;
  border: 0;
  outline: 0;
  padding: 10px 12px;
  color: var(--dp-text);
  background: var(--dp-panel-2);
  font:
    11px/1.55 ui-monospace,
    SFMono-Regular,
    Menlo,
    Monaco,
    Consolas,
    monospace;
  text-align: center;
  scrollbar-width: thin;
  scrollbar-color: var(--dp-line-strong) transparent;
}

.dp__note-display {
  display: flex;
  flex: 1;
  width: 100%;
  align-items: center;
  justify-content: center;
  min-height: 0;
  overflow: auto;
  border: 0;
  padding: 10px 12px;
  color: var(--dp-text);
  background: var(--dp-panel-2);
  font: inherit;
  font-size: 11px;
  line-height: 1.55;
  text-align: left;
  overflow-wrap: anywhere;
  cursor: text;
  scrollbar-width: thin;
  scrollbar-color: var(--dp-line-strong) transparent;
}

.dp__note-display--read {
  cursor: default;
}

.dp__note-display.is-empty {
  color: var(--dp-text-dim);
  font-style: italic;
  justify-content: center;
  text-align: center;
}

.dp__note-markdown {
  width: 100%;
  min-width: 0;
  text-align: center;
}

.dp__note-display :deep(p) {
  margin: 0 0 0.55em;
  color: var(--dp-text);
  text-align: center;
}

.dp__note-display :deep(> :first-child) {
  margin-top: 0;
}

.dp__note-display :deep(> :last-child) {
  margin-bottom: 0;
}

.dp__note-display :deep(h1),
.dp__note-display :deep(h2),
.dp__note-display :deep(h3),
.dp__note-display :deep(h4),
.dp__note-display :deep(h5),
.dp__note-display :deep(h6) {
  margin: 0.8em 0 0.35em;
  color: var(--dp-lift);
  font-weight: 700;
  line-height: 1.25;
  text-align: center;
}

.dp__note-display :deep(h1) {
  font-size: 1.25em;
}

.dp__note-display :deep(h2) {
  font-size: 1.15em;
}

.dp__note-display :deep(h3) {
  color: var(--dp-accent);
  font-size: 1.12em;
}

.dp__note-display :deep(h4),
.dp__note-display :deep(h5),
.dp__note-display :deep(h6) {
  font-size: 1em;
}

.dp__note-display :deep(strong) {
  color: var(--dp-lift);
  font-weight: 700;
}

.dp__note-display :deep(em) {
  color: var(--dp-text-2);
}

.dp__note-display :deep(del) {
  color: var(--dp-text-dim);
  text-decoration-thickness: 1px;
}

.dp__note-display :deep(ul),
.dp__note-display :deep(ol) {
  margin: 0.15em 0 0.55em;
  padding: 0;
  list-style-position: inside;
  text-align: center;
}

.dp__note-display :deep(li) {
  margin: 0.12em 0;
  padding-left: 0.15em;
  text-align: center;
}

.dp__note-display :deep(li::marker) {
  color: var(--dp-accent);
}

.dp__note-display :deep(blockquote) {
  margin: 0.55em 0;
  padding: 0.45em 0.7em;
  border-left: 3px solid var(--dp-accent);
  border-radius: 0 4px 4px 0;
  color: var(--dp-text-2);
  background: var(--dp-accent-soft);
  text-align: center;
}

.dp__note-display :deep(blockquote p) {
  margin: 0;
  line-height: 1.55;
  text-align: center;
}

.dp__note-display :deep(code) {
  padding: 0.12em 0.32em;
  border: 1px solid var(--dp-line);
  border-radius: 4px;
  color: color-mix(in srgb, var(--dp-accent) 30%, var(--dp-text));
  background: var(--dp-panel-3);
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  font-size: 0.92em;
}

.dp__note-display :deep(pre) {
  margin: 0.55em 0;
  padding: 0.65em 0.75em;
  overflow: auto;
  border: 1px solid var(--dp-line);
  border-radius: 5px;
  background: var(--dp-panel-3);
  text-align: center;
}

.dp__note-display :deep(pre code) {
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--dp-text);
}

.dp__note-display :deep(a) {
  color: var(--dp-accent);
  text-decoration: underline;
  text-decoration-color: var(--dp-accent-line);
  text-underline-offset: 2px;
}

.dp__note-display :deep(a:hover) {
  color: color-mix(in srgb, var(--dp-accent) 72%, var(--dp-lift));
  text-decoration-color: var(--dp-accent);
}

.dp__note-display :deep(hr) {
  margin: 0.7em 0;
  border: 0;
  border-top: 1px solid var(--dp-line);
}

.dp__note-display :deep(table) {
  width: 100%;
  margin: 0.55em 0;
  border-spacing: 0;
  border-collapse: separate;
  border: 1px solid var(--dp-line);
  border-radius: 5px;
  overflow: hidden;
  font-size: 0.95em;
}

.dp__note-display :deep(th),
.dp__note-display :deep(td) {
  padding: 0.35em 0.5em;
  border-right: 1px solid var(--dp-line);
  border-bottom: 1px solid var(--dp-line);
  text-align: center;
}

.dp__note-display :deep(th) {
  color: var(--dp-lift);
  background: var(--dp-panel-3);
  font-weight: 700;
}

.dp__note-display :deep(tr:last-child td) {
  border-bottom: 0;
}

.dp__note-display :deep(th:last-child),
.dp__note-display :deep(td:last-child) {
  border-right: 0;
}

.dp__note-input:focus,
.dp__note-display:focus-visible {
  box-shadow: inset 0 0 0 1px var(--dp-accent-line);
}

.dp__spin {
  animation: dp-spin 1s linear infinite;
}

@keyframes dp-spin {
  to {
    transform: rotate(360deg);
  }
}
.z {
  display: flex;
  flex-direction: column;
  min-height: 0;
  min-width: 0;
  background: var(--dp-panel);
  border: 1px solid var(--dp-line);
  overflow: hidden;
}

.dp__left {
  grid-area: left;
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
  min-height: 0;
}
/* Hauteur de ses agents, jusqu'à 70 % de la colonne : au-delà, elle défile. */
.z--centrale {
  flex: 0 1 auto;
  min-height: 160px;
  max-height: 70%;
}
.z--inter {
  flex: 1 1 0;
  min-height: 170px;
}
.z--hors {
  grid-area: hors;
}
.z--radio {
  grid-area: radio;
}
.z--hopital {
  grid-area: hopital;
}
.z--astreinte {
  grid-area: astreinte;
}
.z--conges {
  grid-area: conges;
}
.z--ipt {
  grid-area: ipt;
}
.z--fin {
  grid-area: fin;
}
.z--pause {
  grid-area: pause;
}
.z--fleet,
.z--notes {
  min-height: 0;
}

/* Les 5 sections du bas : hauteur min = une AgentTile quand vide */
.z--astreinte {
  grid-area: astreinte;
}
.z--conges {
  grid-area: conges;
}
.z--ipt {
  grid-area: ipt;
}
.z--fin {
  grid-area: fin;
}
.z--pause {
  grid-area: pause;
}

.z--centrale .z__rail :deep(.iv) {
  width: 100%;
  min-width: 0;
  flex: 0 0 auto;
  align-self: flex-start;
  min-height: 0;
  height: auto;
}

/* Taille du contenu, mais rétrécit et défile quand Centrale est pleine
   (la hauteur de la ligne est limitée par le reste de la grille). */
.z--centrale .z__rail {
  flex: 0 1 auto;
  min-height: 0;
  overflow-y: auto;
  overscroll-behavior: contain;
}

.z--inter .z__rail {
  flex-direction: column;
  align-items: stretch;
  overflow-x: hidden;
  overflow-y: auto;
  overscroll-behavior: contain;
}

.z--inter .z__rail :deep(.iv) {
  width: 100%;
  min-width: 0;
  flex: 0 0 auto;
  min-height: 126px;
  height: auto;
}

.z--inter .z__rail :deep(.z__addcard) {
  width: 100%;
  flex: 0 0 56px;
}

.z__head {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 5px 8px;
  background: var(--dp-panel-3);
  border-bottom: 1px solid var(--dp-line);
  color: var(--dp-text-2);
  font-size: 10px;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.06em;
  flex-shrink: 0;
}

.z__head--alt {
  color: var(--dp-danger);
  box-shadow: inset 3px 0 0 var(--dp-danger-line);
}

.z__head--hors {
  color: var(--dp-warn);
  box-shadow: inset 3px 0 0 var(--dp-warn-line);
}

.z__head > span:first-of-type {
  color: var(--dp-text);
}

.z__count {
  margin-left: auto;
  color: var(--dp-text-dim);
  font-variant-numeric: tabular-nums;
}

/* « + » collé au nombre, à droite de l'en-tête (Hors service BCES). */
.z__tail {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  margin-left: auto;
}

.z__tail .z__count {
  margin-left: 0;
}

/* Même taille que le « + » de Flotte de véhicules (la règle .z__plus, plus
   bas, l'emporterait sinon). */
.z__tail .z__plus--mini {
  display: grid;
  width: 16px;
  height: 16px;
  margin-left: 0;
  padding: 0;
  place-items: center;
}

.z__plus {
  margin-left: auto;
  width: 20px;
  height: 20px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  background: var(--dp-accent);
  color: #fff;
  border: none;
  border-radius: 3px;
  cursor: pointer;
  flex-shrink: 0;
}

.z__plus:hover {
  background: color-mix(in srgb, var(--dp-accent) 90%, white);
}
.z__head--fleet {
  position: relative;
  padding-right: 58px;
}

.z__head--fleet .z__plus {
  position: absolute;
  top: 5px;
  right: 8px;
  display: grid;
  width: 16px;
  height: 16px;
  margin-left: 0;
  padding: 0;
  font-size: 0;
  line-height: 0;
  align-items: center;
  justify-content: center;
  place-items: center;
}

/* Date de la dernière répa : pastille orange douce, poussée à droite. */
.z__repaired {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  /* Même hauteur que le texte des autres en-têtes (15 px) : le header garde 26 px. */
  height: 15px;
  margin-left: auto;
  padding: 0 7px;
  border-radius: 999px;
  line-height: 15px;
  color: color-mix(in srgb, var(--dp-warn) 75%, var(--dp-text));
  background: color-mix(in srgb, var(--dp-warn) 13%, transparent);
  font-size: 9.5px;
  font-weight: 650;
  letter-spacing: 0;
  text-transform: none;
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}

/* Entreprise de la répa : coupée si elle est trop longue. */
.z__repaired-company {
  max-width: 90px;
  overflow: hidden;
  text-overflow: ellipsis;
}

/* Répa flotte : bouton orange à gauche du +, même taille que lui. */
.z__head--fleet .z__clear {
  position: absolute;
  top: 5px;
  right: 28px;
  display: grid;
  width: 16px;
  height: 16px;
  padding: 0;
  place-items: center;
  border: 0;
  border-radius: 3px;
  color: #fff;
  background: var(--dp-warn);
  cursor: pointer;
  transition:
    background 0.12s ease,
    color 0.12s ease;
}

.z__head--fleet .z__clear:hover:not(:disabled) {
  background: color-mix(in srgb, var(--dp-warn) 90%, white);
}

.z__head--fleet .z__clear:disabled {
  opacity: 0.35;
  cursor: not-allowed;
}

.z__head--fleet .z__plus :deep(svg) {
  display: block;
  margin: 0;
}
.z__plus:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.z__body {
  flex: 1;
  min-height: 0;
  padding: 4px;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.z__body--scroll {
  overflow-y: auto;
}

/* Rail horizontal : une carte = une tuile, on défile latéralement. */
.z__rail {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: row;
  align-items: stretch;
  gap: 4px;
  padding: 4px;
  overflow-x: auto;
  overflow-y: hidden;
  scrollbar-width: thin;
  scrollbar-color: var(--dp-line-strong) transparent;
}

.z__rail--one {
  overflow-x: hidden;
}

.z__rail::-webkit-scrollbar {
  height: 8px;
}

.z__rail::-webkit-scrollbar-track {
  background: var(--dp-panel-2);
}

.z__rail::-webkit-scrollbar-thumb {
  background: var(--dp-line-strong);
  border-radius: 4px;
}

.z__addcard {
  flex: 0 0 106px;
  width: 106px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 4px;
  background: transparent;
  border: 1px dashed var(--dp-line-strong);
  border-radius: 3px;
  color: var(--dp-text-dim);
  font-size: 9.5px;
  font-weight: 600;
  cursor: pointer;
  transition:
    border-color 0.12s ease,
    color 0.12s ease,
    background 0.12s ease;
}

.z__addcard:hover:not(:disabled),
.z__addcard[data-drop-over='1'] {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}

.z__addcard:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.z--hors > :deep(.sp) {
  overflow-y: auto;
}

/* Les 5 sections du bas : zone Drag & Drop min = une AgentTile (58px). Elle
   grandit jusqu'à deux rangées de tuiles ; au-delà seulement, elle défile. */
.z--astreinte > :deep(.sp),
.z--conges > :deep(.sp),
.z--ipt > :deep(.sp),
.z--fin > :deep(.sp),
.z--pause > :deep(.sp) {
  min-height: 70px;
  max-height: 134px;
  overflow-y: auto;
}

.z__addline {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  padding: 6px;
  background: transparent;
  border: 1px dashed var(--dp-line-strong);
  border-radius: 3px;
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 600;
  cursor: pointer;
  flex-shrink: 0;
}

.pool {
  display: flex;
  align-items: center;
  gap: 5px;
  padding: 3px 5px;
  background: color-mix(in srgb, var(--dp-lift) 4%, transparent);
  border: 1px dashed color-mix(in srgb, var(--dp-accent) 40%, transparent);
  cursor: grab;
  transition: background 0.12s ease;
}

.pool:hover {
  background: color-mix(in srgb, var(--dp-accent) 14%, transparent);
}
.pool:active {
  cursor: grabbing;
}

.pool__avatar {
  width: 24px;
  height: 24px;
  border-radius: 50%;
  object-fit: cover;
  flex-shrink: 0;
  background: var(--bces-bg-elevated);
}

.pool__avatar--ph {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  background: var(--bces-accent-soft);
  color: var(--bces-accent);
  font-weight: 700;
  font-size: 12px;
}

.pool__meta {
  display: flex;
  flex-direction: column;
  line-height: 1.15;
  min-width: 0;
}

.pool__name {
  font-size: 11px;
  font-weight: 600;
  color: var(--bces-text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.pool__skills {
  font-size: 9px;
  color: var(--bces-text-muted);
}

@media (max-width: 1280px) {
  .dp__board {
    grid-template-columns:
      minmax(170px, 200px)
      minmax(0, 1.15fr)
      minmax(0, 1fr)
      minmax(200px, 230px);
  }
}

@media (max-width: 900px) {
  .dp {
    overflow: hidden;
  }
  .dp__board {
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    grid-template-areas:
      'left left'
      'hopital hopital'
      'hors hors'
      'lower lower'
      'tools tools'
      'radio radio';
    grid-template-rows:
      minmax(420px, max-content) minmax(220px, auto)
      220px 230px 180px 400px;
    height: auto;
    min-height: 100%;
    overflow-y: auto;
  }
}
</style>
