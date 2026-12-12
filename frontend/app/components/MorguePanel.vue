<script setup lang="ts">
import ConfirmDialog from '~/components/ConfirmDialog.vue'
import AutopsyReportDialog from '~/components/AutopsyReportDialog.vue'
import { groupColor, type AffiliationGroup } from '~/utils/groups'

interface MorgueEntry {
  id: number
  death_date: string
  identity: string
  /** Identifiant du personnage en jeu (ex. 829-10462), vide si inconnu. */
  cid: string
  affiliation: string
  info_shareable: boolean
  autopsy_done: boolean
  examiner_id: number | null
  examiner_name: string | null
  emergency_contacts: string
  recoverable: boolean
  incinerated_at: string | null
  coffined_at: string | null
  /** PDF du rapport d'autopsie rangé dans les Documents, s'il a été généré. */
  report_document_id: number | null
  report_generated_at: string | null
}

/** Corps en cellule réfrigérée, puis urne (incinéré) ou cercueil, qui s'excluent. */
type MorgueState = 'body' | 'urn' | 'coffin'

const STATES: Record<
  MorgueState,
  { label: string; icon: string; order: number; removeLabel: string }
> = {
  body: {
    label: 'Cellule réfrigérée',
    icon: 'lucide:snowflake',
    order: 0,
    removeLabel: 'le corps',
  },
  coffin: {
    label: 'Cercueil',
    icon: 'lucide:cross',
    order: 1,
    removeLabel: 'le cercueil',
  },
  urn: {
    label: 'Urne',
    icon: 'lucide:amphora',
    order: 2,
    removeLabel: 'l’urne',
  },
}

function entryState(entry: MorgueEntry): MorgueState {
  if (entry.incinerated_at) return 'urn'
  if (entry.coffined_at) return 'coffin'
  return 'body'
}

interface MorgueExaminer {
  id: number
  name: string
}

interface MorgueData {
  entries: MorgueEntry[]
  examiners: MorgueExaminer[]
  can_manage_autopsy: boolean
  is_forensic: boolean
  groups: AffiliationGroup[]
}

const props = defineProps<{ active: boolean }>()

const toast = useAppToast()

const entries = ref<MorgueEntry[]>([])
const examiners = ref<MorgueExaminer[]>([])
/** Légistes et Direction : seuls à renseigner l'autopsie et le légiste. */
const canManageAutopsy = ref(false)
/** Médecins légistes : seuls à incinérer ou à mettre en cercueil. */
const isForensic = ref(false)
/** Compte spectateur : il voit la morgue sans aucune action. */
const spectator = useSpectator()
const loaded = ref(false)
const loadError = ref('')
/** Défunt en cours d'enregistrement, d'incinération, de mise en cercueil ou de retrait. */
const busyId = ref<number | null>(null)

const morgueDialogVisible = ref(false)
const confirmVisible = ref(false)
const confirmMessage = ref('')
let confirmResolve: ((value: boolean) => void) | null = null
const editingId = ref<number | null>(null)
const saving = ref(false)
const formError = ref('')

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
/** Défunt dont le rapport d'autopsie est ouvert, par-dessus la Morgue. */
const autopsyVisible = ref(false)
const autopsyEntry = ref<MorgueEntry | null>(null)

const form = reactive({
  death_date: '',
  identity: '',
  cid: '',
  affiliation: '',
  info_shareable: false,
  emergency_contacts: '',
})

/** Corps en cellule, puis cercueils, puis urnes ; chacun du décès le plus ancien au plus récent. */
const sortedEntries = computed(() =>
  [...entries.value].sort(
    (a, b) =>
      STATES[entryState(a)].order - STATES[entryState(b)].order ||
      a.death_date.localeCompare(b.death_date) ||
      a.id - b.id,
  ),
)
const counts = computed(() => {
  const result: Record<MorgueState, number> = { body: 0, coffin: 0, urn: 0 }
  for (const entry of entries.value) result[entryState(entry)] += 1
  return result
})

/** Groupes gérés dans Administration, proposés pour l'appartenance avec leur couleur. */
const groups = ref<AffiliationGroup[]>([])
const groupNames = computed(() => groups.value.map((group) => group.name))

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

/** Couleur stable par appartenance, pour reconnaître un groupe d'un coup d'œil. */
function affiliationHue(name: string) {
  let hash = 0
  for (const char of name.toLowerCase()) hash = (hash * 31 + char.charCodeAt(0)) % 360
  return hash
}

/** Couleur du groupe dans Administration si elle existe, sinon une teinte tirée du nom. */
function affiliationStyle(name: string) {
  const color = groupColor(groups.value, name)
  return color
    ? { '--affiliation-color': color }
    : { '--affiliation-hue': affiliationHue(name) }
}

async function load() {
  try {
    const data = await $fetch<MorgueData>('/api/hospital/morgue', {
      credentials: 'include',
    })
    entries.value = data.entries
    examiners.value = data.examiners
    canManageAutopsy.value = data.can_manage_autopsy
    isForensic.value = data.is_forensic
    groups.value = data.groups
    loadError.value = ''
  } catch (cause) {
    loadError.value = messageFromError(cause, 'Impossible de charger la morgue.')
  } finally {
    loaded.value = true
  }
}

/** Rafraîchissement en arrière-plan, sans toucher à un défunt en cours de modification. */
function refresh() {
  if (
    !props.active ||
    saving.value ||
    busyId.value !== null ||
    morgueDialogVisible.value ||
    confirmVisible.value ||
    autopsyVisible.value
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
/* Popups à la place des alertes inline. */
watch(loadError, (msg) => {
  if (msg) toast.error(msg)
})
watch(formError, (msg) => {
  if (msg) toast.error(msg)
})

function openDialog(entry?: MorgueEntry) {
  editingId.value = entry?.id ?? null
  formError.value = ''
  form.death_date = entry?.death_date ?? today()
  form.identity = entry?.identity ?? ''
  form.cid = entry?.cid ?? ''
  form.affiliation = entry?.affiliation ?? ''
  form.info_shareable = entry?.info_shareable ?? false
  form.emergency_contacts = entry?.emergency_contacts ?? ''
  morgueDialogVisible.value = true
}

function closeDialog() {
  if (saving.value) return
  morgueDialogVisible.value = false
}

async function save() {
  if (saving.value) return
  if (!form.death_date) {
    formError.value = 'La date du décès est obligatoire.'
    return
  }
  saving.value = true
  formError.value = ''
  const id = editingId.value
  try {
    const saved = await $fetch<MorgueEntry>(
      id === null ? '/api/hospital/morgue' : `/api/hospital/morgue/${id}`,
      {
        method: id === null ? 'POST' : 'PATCH',
        credentials: 'include',
        body: { ...form },
      },
    )
    entries.value =
      id === null
        ? [...entries.value, saved]
        : entries.value.map((entry) => (entry.id === id ? saved : entry))
    morgueDialogVisible.value = false
    toast.success(
      id === null ? 'Défunt ajouté à la morgue.' : 'Fiche du défunt mise à jour.',
    )
  } catch (cause) {
    formError.value = messageFromError(cause, 'Impossible d’enregistrer ce défunt.')
  } finally {
    saving.value = false
  }
}

/**
 * Autopsie et récupération : renseignées après l'ajout, d'un clic sur la case.
 * Le légiste qui déclare l'autopsie devient le légiste du défunt.
 */
async function toggle(entry: MorgueEntry, field: 'autopsy_done' | 'recoverable') {
  if (busyId.value !== null) return
  busyId.value = entry.id
  try {
    const saved = await $fetch<MorgueEntry>(
      field === 'autopsy_done'
        ? `/api/hospital/morgue/${entry.id}/autopsy`
        : `/api/hospital/morgue/${entry.id}`,
      {
        method: field === 'autopsy_done' ? 'PUT' : 'PATCH',
        credentials: 'include',
        body:
          field === 'autopsy_done'
            ? { done: !entry.autopsy_done }
            : { recoverable: !entry.recoverable },
      },
    )
    entries.value = entries.value.map((item) => (item.id === entry.id ? saved : item))
  } catch (cause) {
    toast.error(messageFromError(cause, 'Impossible de mettre à jour ce défunt.'))
  } finally {
    busyId.value = null
  }
}

/** Légistes au choix, avec celui déjà désigné même s'il n'a plus le rôle. */
function examinerOptions(entry: MorgueEntry) {
  if (
    entry.examiner_id === null ||
    examiners.value.some((examiner) => examiner.id === entry.examiner_id)
  ) {
    return examiners.value
  }
  return [
    ...examiners.value,
    { id: entry.examiner_id, name: entry.examiner_name ?? 'Inconnu' },
  ]
}

async function setExaminer(entry: MorgueEntry, select: HTMLSelectElement) {
  const examinerId = select.value ? Number(select.value) : null
  if (busyId.value !== null || examinerId === entry.examiner_id) return
  busyId.value = entry.id
  try {
    const saved = await $fetch<MorgueEntry>(`/api/hospital/morgue/${entry.id}/examiner`, {
      method: 'PUT',
      credentials: 'include',
      body: { examiner_id: examinerId },
    })
    entries.value = entries.value.map((item) => (item.id === entry.id ? saved : item))
  } catch (cause) {
    toast.error(messageFromError(cause, 'Impossible de changer le légiste.'))
    // Le menu revient sur le légiste enregistré.
    select.value = String(entry.examiner_id ?? '')
  } finally {
    busyId.value = null
  }
}

function openAutopsy(entry: MorgueEntry) {
  autopsyEntry.value = entry
  autopsyVisible.value = true
}

/** PDF généré : la fiche (autopsie faite, lien du rapport) vient du serveur. */
function onAutopsySaved() {
  void load()
}

/** Rapport en PDF, ouvert dans le navigateur. */
function reportUrl(documentId: number) {
  return `/api/documents/files/${documentId}/download?inline=true`
}

/* Fenêtre fermée : la Morgue reprend les changements faits entre-temps. */
watch(autopsyVisible, (open) => {
  if (!open) refresh()
})

function entryLabel(entry: MorgueEntry) {
  return entry.identity ? `« ${entry.identity} »` : 'ce défunt non identifié'
}

const FINAL_ACTIONS = {
  incinerate: {
    confirm: (label: string) =>
      `Procéder à l’incinération de ${label} ? Le corps sera remplacé par une urne. C’est définitif.`,
    success: 'Incinération enregistrée.',
    failure: 'Impossible d’enregistrer l’incinération.',
  },
  coffin: {
    confirm: (label: string) => `Mettre ${label} en cercueil ? C’est définitif.`,
    success: 'Mise en cercueil enregistrée.',
    failure: 'Impossible d’enregistrer la mise en cercueil.',
  },
} as const

/** Incinération ou mise en cercueil : définitives, après l'autopsie, réservées aux légistes. */
async function finalize(entry: MorgueEntry, action: keyof typeof FINAL_ACTIONS) {
  if (busyId.value !== null) return
  const texts = FINAL_ACTIONS[action]
  if (!(await confirm(texts.confirm(entryLabel(entry))))) return
  busyId.value = entry.id
  try {
    const saved = await $fetch<MorgueEntry>(
      `/api/hospital/morgue/${entry.id}/${action}`,
      {
        method: 'POST',
        credentials: 'include',
      },
    )
    entries.value = entries.value.map((item) => (item.id === entry.id ? saved : item))
    toast.success(texts.success)
  } catch (cause) {
    toast.error(messageFromError(cause, texts.failure))
  } finally {
    busyId.value = null
  }
}

async function remove(entry: MorgueEntry) {
  if (busyId.value !== null) return
  const what = STATES[entryState(entry)].removeLabel
  if (!(await confirm(`Retirer ${what} de ${entryLabel(entry)} de la morgue ?`))) return
  busyId.value = entry.id
  try {
    await $fetch(`/api/hospital/morgue/${entry.id}`, {
      method: 'DELETE',
      credentials: 'include',
    })
    entries.value = entries.value.filter((item) => item.id !== entry.id)
    toast.success('Défunt retiré de la morgue.')
  } catch (cause) {
    toast.error(messageFromError(cause, 'Impossible de retirer ce défunt.'))
  } finally {
    busyId.value = null
  }
}
</script>

<template>
  <div class="morgue">
    <!-- Compteurs dans le header commun, seulement quand l'onglet Morgue est ouvert. -->
    <AppHeaderResources v-if="active">
      <div
        class="hospital-header hospital-header--morgue"
        data-tour="hospital-morgue-counts"
        aria-label="Résumé de la morgue"
      >
        <span class="hospital-header__chip"
          ><Icon
            name="lucide:snowflake"
            size="12"
            class="morgue__shape morgue__shape--body"
            aria-hidden="true"
          /><strong>{{ counts.body }}</strong> corps en cellule</span
        >
        <span class="hospital-header__chip"
          ><Icon
            name="lucide:cross"
            size="12"
            class="morgue__shape morgue__shape--coffin"
            aria-hidden="true"
          /><strong>{{ counts.coffin }}</strong> cercueil{{
            counts.coffin > 1 ? 's' : ''
          }}</span
        >
        <span class="hospital-header__chip"
          ><Icon
            name="lucide:amphora"
            size="12"
            class="morgue__shape morgue__shape--urn"
            aria-hidden="true"
          /><strong>{{ counts.urn }}</strong> urne{{ counts.urn > 1 ? 's' : '' }}</span
        >
      </div>
    </AppHeaderResources>

    <div class="morgue__toolbar">
      <p class="morgue__intro">
        Corps en cellule réfrigérée et urnes des défunts incinérés.
      </p>
      <button
        v-if="!spectator"
        type="button"
        class="morgue-button morgue-button--primary"
        data-tour="hospital-morgue-add"
        @click="openDialog()"
      >
        <Icon name="lucide:plus" size="16" /> Ajouter un défunt
      </button>
    </div>

    <div v-if="sortedEntries.length" class="morgue__grid">
      <article
        v-for="entry in sortedEntries"
        :key="entry.id"
        class="morgue-case"
        data-tour="hospital-morgue-case"
        :class="`morgue-case--${entryState(entry)}`"
        :aria-busy="busyId === entry.id"
      >
        <header class="morgue-case__head">
          <span class="morgue-case__kind">
            <Icon :name="STATES[entryState(entry)].icon" size="13" />
            {{ STATES[entryState(entry)].label }}
          </span>
          <time :datetime="entry.death_date" title="Date du décès">{{
            formatDate(entry.death_date)
          }}</time>
        </header>

        <h3 class="morgue-case__identity" :class="{ 'is-unknown': !entry.identity }">
          {{ entry.identity || 'Identité inconnue' }}
          <span v-if="entry.cid" class="morgue-case__cid" title="CID">{{
            entry.cid
          }}</span>
        </h3>
        <span
          v-if="entry.affiliation"
          class="morgue-case__affiliation"
          :class="{
            'morgue-case__affiliation--colored': groupColor(groups, entry.affiliation),
          }"
          :style="affiliationStyle(entry.affiliation)"
          >{{ entry.affiliation }}</span
        >
        <span v-else class="morgue-case__affiliation morgue-case__affiliation--none"
          >Appartenance inconnue</span
        >

        <dl class="morgue-case__rows">
          <dt><Icon name="lucide:info" size="12" /> Infos</dt>
          <dd>
            <span
              class="morgue-case__badge"
              :class="entry.info_shareable ? 'is-ok' : 'is-ko'"
            >
              <Icon
                :name="
                  entry.info_shareable ? 'lucide:circle-check' : 'lucide:circle-alert'
                "
                size="12"
              />
              {{ entry.info_shareable ? 'Communicables' : 'Non communicables' }}
            </span>
          </dd>

          <dt><Icon name="lucide:microscope" size="12" /> Autopsie</dt>
          <dd data-tour="hospital-morgue-autopsy">
            <button
              v-if="canManageAutopsy && !spectator && entryState(entry) === 'body'"
              type="button"
              class="morgue-case__badge morgue-case__toggle"
              :class="entry.autopsy_done ? 'is-ok' : 'is-muted'"
              :aria-pressed="entry.autopsy_done"
              :disabled="busyId !== null"
              title="Cliquer pour changer"
              @click="toggle(entry, 'autopsy_done')"
            >
              <Icon
                :name="
                  entry.autopsy_done ? 'lucide:circle-check' : 'lucide:circle-dashed'
                "
                size="12"
              />
              {{ entry.autopsy_done ? 'Effectuée' : 'Non effectuée' }}
            </button>
            <span
              v-else
              class="morgue-case__badge"
              :class="entry.autopsy_done ? 'is-ok' : 'is-muted'"
            >
              <Icon
                :name="
                  entry.autopsy_done ? 'lucide:circle-check' : 'lucide:circle-dashed'
                "
                size="12"
              />
              {{ entry.autopsy_done ? 'Effectuée' : 'Non effectuée' }}
            </span>
          </dd>

          <dt><Icon name="lucide:stethoscope" size="12" /> Légiste</dt>
          <dd data-tour="hospital-morgue-examiner">
            <select
              v-if="canManageAutopsy && !spectator && entryState(entry) === 'body'"
              class="morgue-case__select"
              :value="entry.examiner_id ?? ''"
              :disabled="busyId !== null"
              aria-label="Médecin légiste"
              @change="setExaminer(entry, $event.target as HTMLSelectElement)"
            >
              <option value="">Aucun</option>
              <option
                v-for="examiner in examinerOptions(entry)"
                :key="examiner.id"
                :value="examiner.id"
              >
                {{ examiner.name }}
              </option>
            </select>
            <template v-else>{{ entry.examiner_name || '—' }}</template>
          </dd>

          <dt><Icon name="lucide:hand-heart" size="12" /> Proches</dt>
          <dd data-tour="hospital-morgue-recovery">
            <button
              v-if="!spectator"
              type="button"
              class="morgue-case__badge morgue-case__toggle"
              :class="entry.recoverable ? 'is-ok' : 'is-ko'"
              :aria-pressed="entry.recoverable"
              :disabled="busyId !== null"
              title="Cliquer pour changer"
              @click="toggle(entry, 'recoverable')"
            >
              <Icon
                :name="entry.recoverable ? 'lucide:circle-check' : 'lucide:lock'"
                size="12"
              />
              {{ entry.recoverable ? 'Récupérable' : 'Non récupérable' }}
            </button>
            <span
              v-else
              class="morgue-case__badge"
              :class="entry.recoverable ? 'is-ok' : 'is-ko'"
            >
              <Icon
                :name="entry.recoverable ? 'lucide:circle-check' : 'lucide:lock'"
                size="12"
              />
              {{ entry.recoverable ? 'Récupérable' : 'Non récupérable' }}
            </span>
          </dd>

          <dt><Icon name="lucide:phone" size="12" /> Contacts</dt>
          <dd class="morgue-case__contacts">
            {{ entry.emergency_contacts || '—' }}
          </dd>
        </dl>

        <div
          v-if="canManageAutopsy && !spectator"
          class="morgue-case__report"
          data-tour="hospital-morgue-report"
        >
          <button
            type="button"
            class="morgue-button morgue-button--report"
            :disabled="busyId !== null"
            @click="openAutopsy(entry)"
          >
            <Icon name="lucide:file-pen-line" size="13" />
            {{ entry.report_document_id ? 'Rapport d’autopsie' : 'Faire l’autopsie' }}
          </button>
          <a
            v-if="entry.report_document_id"
            class="morgue-case__report-link"
            :href="reportUrl(entry.report_document_id)"
            target="_blank"
            rel="noopener"
            title="Ouvrir le rapport en PDF"
          >
            <Icon name="lucide:file-text" size="13" /> PDF
          </a>
        </div>

        <template v-if="isForensic && !spectator && entryState(entry) === 'body'">
          <div
            v-if="entry.autopsy_done"
            class="morgue-case__actions"
            data-tour="hospital-morgue-finalize"
          >
            <button
              type="button"
              class="morgue-button morgue-button--warn"
              :disabled="busyId !== null"
              @click="finalize(entry, 'incinerate')"
            >
              <Icon name="lucide:flame" size="13" /> Incinérer
            </button>
            <button
              type="button"
              class="morgue-button morgue-button--coffin"
              :disabled="busyId !== null"
              @click="finalize(entry, 'coffin')"
            >
              <Icon name="lucide:cross" size="13" /> Cercueil
            </button>
          </div>
          <p v-else class="morgue-case__hint" data-tour="hospital-morgue-finalize">
            <Icon name="lucide:info" size="12" /> Autopsie requise avant l’incinération ou
            la mise en cercueil.
          </p>
        </template>

        <footer
          v-if="!spectator"
          class="morgue-case__actions"
          data-tour="hospital-morgue-actions"
        >
          <button
            type="button"
            class="morgue-button"
            :disabled="busyId !== null"
            @click="openDialog(entry)"
          >
            <Icon name="lucide:pencil" size="13" /> Modifier
          </button>
          <button
            type="button"
            class="morgue-button morgue-button--danger"
            :disabled="busyId !== null"
            :aria-label="`Retirer ${STATES[entryState(entry)].removeLabel}`"
            :title="`Retirer ${STATES[entryState(entry)].removeLabel}`"
            @click="remove(entry)"
          >
            <Icon name="lucide:log-out" size="13" /> Retirer
          </button>
        </footer>
      </article>
    </div>

    <div v-else-if="loaded && !loadError" class="morgue__empty">
      <Icon name="lucide:snowflake" size="21" />
      <p>Aucun défunt à la morgue.</p>
    </div>

    <ConfirmDialog
      v-model:visible="morgueDialogVisible"
      :title="editingId === null ? 'Ajouter un défunt' : 'Modifier le défunt'"
      :message="
        editingId === null
          ? 'Ajoutez une fiche à la morgue.'
          : 'Modifiez les informations du défunt.'
      "
      :icon="editingId === null ? 'lucide:user-plus' : 'lucide:pencil'"
      :busy="saving"
      :close-on-confirm="false"
      :confirm-label="editingId === null ? 'Ajouter' : 'Enregistrer'"
      cancel-label="Annuler"
      @confirm="save"
      @cancel="closeDialog"
    >
      <template #content>
        <form class="morgue-form" @submit.prevent="save">
          <label class="morgue-form__wide">
            <span class="morgue-form__label">Identité</span>
            <input
              v-model="form.identity"
              type="text"
              maxlength="120"
              placeholder="Nom et prénom — laisser vide si inconnue"
            />
          </label>
          <label>
            <span class="morgue-form__label">CID</span>
            <input
              v-model="form.cid"
              type="text"
              maxlength="32"
              placeholder="Ex. 829-10462"
            />
          </label>
          <label>
            <span class="morgue-form__label"
              >Date du décès <i aria-hidden="true">*</i></span
            >
            <input v-model="form.death_date" type="date" required />
          </label>
          <label class="morgue-form__wide">
            <span class="morgue-form__label">Appartenance</span>
            <ChoiceField
              v-model="form.affiliation"
              :options="groupNames"
              :color="groupColor(groups, form.affiliation)"
              :maxlength="64"
              placeholder="Inconnue"
              label="Appartenance connue"
            />
          </label>
          <label class="morgue-form__wide">
            <span class="morgue-form__label">Contacts d’urgence</span>
            <textarea
              v-model="form.emergency_contacts"
              maxlength="500"
              rows="2"
              placeholder="Nom et numéro des proches à appeler pour récupérer le corps ou l’urne"
            ></textarea>
          </label>
          <label class="morgue-form__switch morgue-form__wide">
            <span class="morgue-form__switch-text">
              <strong>Informations communicables</strong>
              <small>Les informations du défunt peuvent être données aux proches.</small>
            </span>
            <input v-model="form.info_shareable" type="checkbox" role="switch" />
          </label>
        </form>
      </template>
    </ConfirmDialog>

    <AutopsyReportDialog
      v-model:visible="autopsyVisible"
      :entry="autopsyEntry"
      @saved="onAutopsySaved"
    />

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
.morgue__toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 18px;
}
.morgue__counts {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}
.morgue__count {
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
.morgue__count strong {
  color: var(--dp-text);
  font-size: 14px;
  font-variant-numeric: tabular-nums;
}

/* Icônes du résumé : taille uniforme et alignement avec le texte. */
.morgue__shape {
  display: inline-block;
  flex-shrink: 0;
  width: 24px;
  height: 24px;
  vertical-align: middle;
  margin-right: 6px;
}
.morgue__shape svg {
  width: 100%;
  height: 100%;
  display: block;
}
.morgue__shape--body {
  color: var(--dp-info);
}
.morgue__shape--coffin {
  color: var(--coffin);
}
.morgue__shape--urn {
  color: var(--dp-warn);
}

/* Bois du cercueil, et sa silhouette : épaules larges, tête et pied plus étroits. */
.morgue {
  --coffin: color-mix(in srgb, #a55916 70%, var(--dp-lift));
  --coffin-soft: color-mix(in srgb, var(--coffin) 14%, transparent);
  --coffin-line: color-mix(in srgb, var(--coffin) 50%, transparent);
  --coffin-shape: polygon(26% 0, 74% 0, 100% 15%, 90% 100%, 10% 100%, 0 15%);
}

/* Toutes les cases ont la même taille, qu'elles contiennent un corps ou une urne. */
.morgue__grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 250px), 1fr));
  grid-auto-rows: 1fr;
  gap: 14px;
}

.morgue-case {
  position: relative;
  display: flex;
  flex-direction: column;
  gap: 10px;
  min-width: 0;
  padding: 14px;
  border: 1px solid var(--dp-line);
  background: var(--dp-panel-2);
  transition:
    border-color 0.16s ease,
    opacity 0.16s ease;
}
.morgue-case[aria-busy='true'] {
  opacity: 0.6;
}
/* Toutes les cases ont la même forme : seuls la couleur de l’icône et le libellé changent. */
.morgue-case--body {
  border-top: 4px solid var(--dp-info);
  padding-top: 18px;
}
.morgue-case--body .morgue-case__kind {
  color: var(--dp-info);
}
.morgue-case--urn {
  border-top: 4px solid var(--dp-warn);
  padding-top: 18px;
}
.morgue-case--urn .morgue-case__kind {
  color: var(--dp-warn);
}
.morgue-case--coffin {
  border-top: 4px solid var(--coffin);
  padding-top: 18px;
}
.morgue-case--coffin .morgue-case__kind {
  color: var(--coffin);
}

/* En-tête, identité et appartenance centrés, pour un corps comme pour une urne. */
.morgue-case__head {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 3px;
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.04em;
}
.morgue-case__head time {
  color: var(--dp-text);
  font-size: 12px;
  font-variant-numeric: tabular-nums;
  letter-spacing: 0;
}
.morgue-case__kind {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  text-transform: uppercase;
}
.morgue-case__hint {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  margin: 0;
  color: var(--dp-text-dim);
  font-size: 10px;
  text-align: center;
}
.morgue-case__identity {
  margin: 0;
  overflow-wrap: anywhere;
  text-align: center;
  color: var(--dp-text);
  font-size: 14px;
  font-weight: 700;
}
.morgue-case__identity.is-unknown {
  color: var(--dp-text-dim);
  font-style: italic;
  font-weight: 600;
}
.morgue-case__cid {
  display: block;
  margin-top: 2px;
  color: var(--dp-text-dim);
  font-size: 11px;
  font-weight: 600;
  font-style: normal;
  font-variant-numeric: tabular-nums;
}
.morgue-case__report {
  display: grid;
  justify-items: center;
  gap: 5px;
}
.morgue-case__report .morgue-button {
  width: 100%;
}
.morgue-button--report {
  border-color: var(--dp-info-line);
  color: var(--dp-info);
  background: var(--dp-info-soft);
}
.morgue-case__report-link {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  color: var(--dp-info);
  font-size: 10px;
  font-weight: 650;
  text-decoration: underline;
}
.morgue-case__report-link:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}
.morgue-case__affiliation {
  align-self: center;
  max-width: 100%;
  overflow: hidden;
  padding: 3px 9px;
  border: 1px solid hsl(var(--affiliation-hue) 55% 55% / 0.5);
  border-radius: 999px;
  color: hsl(var(--affiliation-hue) 70% 72%);
  background: hsl(var(--affiliation-hue) 55% 45% / 0.16);
  font-size: 10px;
  font-weight: 700;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.morgue-case__affiliation--colored {
  border-color: color-mix(in srgb, var(--affiliation-color) 60%, transparent);
  color: color-mix(in srgb, var(--affiliation-color) 65%, var(--dp-lift));
  background: color-mix(in srgb, var(--affiliation-color) 18%, transparent);
}
.morgue-case__affiliation--none {
  border-color: var(--dp-line);
  color: var(--dp-text-dim);
  background: transparent;
  font-weight: 500;
}
/* Une ligne par information : libellé à gauche, valeur à droite, toutes alignées. */
.morgue-case__rows {
  display: grid;
  grid-template-columns: max-content minmax(0, 1fr);
  align-items: center;
  gap: 7px 12px;
  margin: 0;
  padding: 10px 0;
  border-top: 1px solid var(--dp-line);
  border-bottom: 1px solid var(--dp-line);
}
.morgue-case__rows dt {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  color: var(--dp-text-dim);
  font-size: 9px;
  font-weight: 700;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.morgue-case__rows dd {
  display: flex;
  min-width: 0;
  min-height: 26px;
  align-items: center;
  margin: 0;
  overflow-wrap: anywhere;
  color: var(--dp-text-2);
  font-size: 11px;
}
.morgue-case__contacts {
  white-space: pre-line;
}
.morgue-case__badge {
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
.morgue-case__badge.is-ok {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.morgue-case__badge.is-ko {
  border-color: var(--dp-danger-line);
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}
.morgue-case__badge.is-muted {
  color: var(--dp-text-dim);
}
.morgue-case__select {
  width: 100%;
  min-width: 0;
  min-height: 26px;
  padding: 0 6px;
  border: 1px solid var(--dp-line);
  border-radius: 6px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 11px;
  cursor: pointer;
}
.morgue-case__select:focus-visible {
  border-color: var(--dp-accent-line);
  outline: 2px solid color-mix(in srgb, var(--dp-accent) 24%, transparent);
  outline-offset: 1px;
}
.morgue-case__select:disabled {
  opacity: 0.6;
  cursor: wait;
}
.morgue-case__toggle,
.morgue-case__recovery {
  cursor: pointer;
  transition:
    filter 0.16s ease,
    border-color 0.16s ease;
}
.morgue-case__toggle:hover:not(:disabled),
.morgue-case__recovery:hover:not(:disabled) {
  filter: brightness(1.2);
  border-color: var(--dp-line-strong);
}
.morgue-case__toggle:focus-visible,
.morgue-case__recovery:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}
.morgue-case__toggle:disabled,
.morgue-case__recovery:disabled {
  cursor: wait;
}
/* Récupération et boutons calés en bas de la case. */
.morgue-case__recovery {
  display: flex;
  width: 100%;
  align-items: center;
  justify-content: center;
  gap: 6px;
  margin: auto 0 0;
  padding: 6px 8px;
  border: 1px solid transparent;
  border-radius: 7px;
  font: inherit;
  font-size: 10px;
  font-weight: 700;
}
.morgue-case__recovery--static {
  cursor: default;
}
.morgue-case__recovery.is-ok {
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.morgue-case__recovery.is-ko {
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}
/* Boutons de même largeur sur une seule ligne. */
.morgue-case__actions {
  display: grid;
  grid-auto-columns: minmax(0, 1fr);
  grid-auto-flow: column;
  gap: 6px;
}
.morgue-case__actions .morgue-button {
  min-width: 0;
  padding: 0 6px;
}

.morgue-button {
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
  transition:
    background 0.16s ease,
    border-color 0.16s ease,
    color 0.16s ease;
}
.morgue-button:hover:not(:disabled) {
  border-color: var(--dp-line-strong);
  color: var(--dp-text);
  background: var(--dp-panel-3);
}
.morgue-button:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}
.morgue-button:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}
.morgue-button--primary {
  min-height: 40px;
  padding: 0 14px;
  border-color: transparent;
  color: color-mix(in srgb, var(--dp-accent) 15%, var(--dp-on-accent));
  background: var(--dp-accent);
  font-size: 11px;
}
.morgue-button--primary:hover:not(:disabled) {
  filter: brightness(1.08);
  color: color-mix(in srgb, var(--dp-accent) 15%, var(--dp-on-accent));
  background: var(--dp-accent);
}
.morgue-button--warn {
  border-color: var(--dp-warn-line);
  color: var(--dp-warn);
  background: var(--dp-warn-soft);
}
.morgue-button--coffin {
  border-color: var(--coffin-line);
  color: var(--coffin);
  background: var(--coffin-soft);
}
.morgue-button--danger {
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}

.morgue__empty {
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
.morgue__empty p {
  margin: 0;
}
.morgue-dialog {
  position: fixed;
  inset: 50% auto auto 50%;
  width: min(640px, calc(100vw - 28px));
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
.morgue-dialog::backdrop {
  background: rgba(5, 8, 11, 0.76);
  backdrop-filter: blur(5px);
}
.morgue-dialog__content {
  display: grid;
  gap: 16px;
  margin: 0;
  padding: clamp(18px, 4vw, 26px);
}
.morgue-dialog__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding-bottom: 14px;
  border-bottom: 1px solid var(--dp-line);
}
.morgue-dialog__header h2 {
  margin: 0;
  font-size: 18px;
  letter-spacing: -0.02em;
}
.morgue-dialog__close {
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
.morgue-dialog__close:hover:not(:disabled) {
  color: var(--dp-text);
  background: var(--dp-panel-3);
}
.morgue-dialog__footer {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  padding-top: 14px;
  border-top: 1px solid var(--dp-line);
}

.morgue-form {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  align-items: start;
  gap: 12px;
  padding: 22px 24px 24px;
  overflow-y: auto;
  background: var(--dp-panel);
}
.morgue-form > label {
  display: grid;
  align-content: start;
  gap: 6px;
  color: var(--dp-text-2);
  font-size: 11px;
  font-weight: 650;
}
.morgue-form input:not([type='checkbox']),
.morgue-form select,
.morgue-form textarea {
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
.morgue-form input:not([type='checkbox'])::placeholder,
.morgue-form textarea::placeholder {
  color: var(--dp-text-dim);
}
.morgue-form textarea {
  min-height: 72px;
  padding: 9px 11px;
  resize: vertical;
}
.morgue-form input:focus-visible,
.morgue-form textarea:focus-visible {
  border-color: var(--dp-accent);
  outline: 2px solid color-mix(in srgb, var(--dp-accent) 14%, transparent);
  outline-offset: 0;
}
.morgue-form__wide {
  grid-column: 1 / -1;
}
.morgue-form > label.morgue-form__check {
  display: flex;
  align-items: center;
  gap: 10px;
  min-height: 42px;
  padding: 10px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font-weight: 550;
  cursor: pointer;
}
.morgue-form__check input {
  width: 16px;
  height: 16px;
  margin: 0;
  accent-color: var(--dp-accent);
  cursor: pointer;
}

.morgue-spin {
  animation: morgue-spin 1s linear infinite;
}
@keyframes morgue-spin {
  to {
    transform: rotate(360deg);
  }
}

@media (max-width: 640px) {
  .morgue-form {
    grid-template-columns: 1fr;
    gap: 12px;
    padding: 16px;
  }
  .morgue-dialog__footer {
    flex-direction: column-reverse;
  }
  .morgue-dialog__footer > button {
    width: 100%;
  }
}

/* ==========================================================================
   Refonte de la morgue : fiches alignées à gauche, couleur du type en trait
   à gauche et en pastille, boutons arrondis.
   ========================================================================== */
.morgue__intro {
  margin: 0;
  color: var(--dp-text-dim);
  font-size: 12px;
}
.morgue__toolbar .morgue-button--primary {
  min-height: 34px;
  border-color: var(--dp-accent-line);
  border-radius: 999px;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.morgue__toolbar .morgue-button--primary:hover:not(:disabled) {
  filter: none;
  color: var(--dp-accent);
  background: color-mix(in srgb, var(--dp-accent) 22%, transparent);
}
.morgue__grid {
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 290px), 1fr));
  grid-auto-rows: auto;
  align-items: start;
}

.morgue-case {
  --kind: var(--dp-text-dim);
  gap: 10px;
  padding: 14px 15px 15px 17px;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background: var(--dp-panel);
  box-shadow: inset 3px 0 0 var(--kind);
}
.morgue-case--body,
.morgue-case--urn,
.morgue-case--coffin {
  padding-top: 14px;
  border-top: 1px solid var(--dp-line);
}
.morgue-case--body {
  --kind: var(--dp-info);
}
.morgue-case--urn {
  --kind: var(--dp-warn);
}
.morgue-case--coffin {
  --kind: var(--coffin);
}

/* En-tête : type en pastille à gauche, date du décès à droite. */
.morgue-case__head {
  flex-direction: row;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.morgue-case__kind {
  gap: 5px;
  padding: 3px 9px;
  border-radius: 999px;
  color: var(--kind);
  background: color-mix(in srgb, var(--kind) 13%, transparent);
  font-size: 9.5px;
  letter-spacing: 0.06em;
}
.morgue-case--body .morgue-case__kind,
.morgue-case--urn .morgue-case__kind,
.morgue-case--coffin .morgue-case__kind {
  color: var(--kind);
}
.morgue-case__head time {
  color: var(--dp-text-2);
  font-size: 11px;
  font-weight: 650;
}
.morgue-case__identity {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 2px 8px;
  text-align: left;
  font-size: 15px;
  font-weight: 750;
}
.morgue-case__cid {
  display: inline;
  margin: 0;
}
.morgue-case__affiliation {
  align-self: flex-start;
}
.morgue-case__rows {
  padding: 10px 0 2px;
  border-bottom: 0;
}

.morgue-case__recovery {
  justify-content: flex-start;
  padding: 7px 10px;
  border-radius: 999px;
}
.morgue-case__report {
  justify-items: stretch;
}
.morgue-button--report {
  border-color: transparent;
}
.morgue-case__report-link {
  justify-self: center;
}
.morgue-case__hint {
  justify-content: flex-start;
  text-align: left;
}
.morgue-case .morgue-button {
  min-height: 30px;
  border-radius: 999px;
}
.morgue-case__actions .morgue-button--danger {
  border-color: transparent;
}
/* Bas de fiche : rapport et PDF côte à côte, puis Modifier / Retirer discrets
   sous un trait. */
.morgue-case__report {
  display: flex;
  gap: 6px;
  margin-top: auto;
}
.morgue-case__report .morgue-button {
  flex: 1;
  width: auto;
}
.morgue-case .morgue-button--report {
  border-color: transparent;
  color: var(--dp-info);
  background: var(--dp-info-soft);
}
.morgue-case .morgue-button--report:hover:not(:disabled) {
  color: var(--dp-info);
  background: color-mix(in srgb, var(--dp-info) 22%, transparent);
}
.morgue-case__report-link {
  display: inline-flex;
  min-height: 30px;
  align-items: center;
  gap: 5px;
  padding: 0 12px;
  border: 1px solid var(--dp-info-line);
  border-radius: 999px;
  color: var(--dp-info);
  font-size: 10px;
  font-weight: 700;
  text-decoration: none;
  transition: background 0.16s ease;
}
.morgue-case__report-link:hover {
  background: var(--dp-info-soft);
}
.morgue-case__actions[data-tour='hospital-morgue-actions'] {
  margin-top: auto;
  padding-top: 10px;
  border-top: 1px solid var(--dp-line);
}
.morgue-case__report + .morgue-case__actions,
.morgue-case__report ~ .morgue-case__actions {
  margin-top: 0;
}
.morgue-case__actions[data-tour='hospital-morgue-actions'] .morgue-button {
  border-color: transparent;
  color: var(--dp-text-2);
  background: transparent;
}
.morgue-case__actions[data-tour='hospital-morgue-actions']
  .morgue-button:hover:not(:disabled) {
  color: var(--dp-text);
  background: color-mix(in srgb, var(--dp-lift) 7%, transparent);
}
.morgue-case__actions[data-tour='hospital-morgue-actions']
  .morgue-button--danger:hover:not(:disabled) {
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}
/* Formulaire du défunt : libellés discrets, champs aux couleurs du thème,
   interrupteur pour « Informations communicables ». */
.morgue-form {
  gap: 14px 12px;
}
.morgue-form > label {
  gap: 7px;
}
.morgue-form__label {
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.morgue-form__label i {
  color: var(--dp-danger);
  font-style: normal;
}
.morgue-form input:not([type='checkbox']),
.morgue-form select,
.morgue-form textarea {
  min-height: 38px;
  border-radius: 10px;
  background: var(--dp-panel-2);
  transition:
    border-color 0.15s ease,
    box-shadow 0.15s ease;
}
.morgue-form input:not([type='checkbox']):hover,
.morgue-form select:hover,
.morgue-form textarea:hover {
  border-color: var(--dp-line-strong);
}
.morgue-form input:focus-visible,
.morgue-form select:focus-visible,
.morgue-form textarea:focus-visible {
  border-color: var(--dp-accent-line);
  outline: 0;
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--dp-accent) 16%, transparent);
}
.morgue-form select {
  --chevron: var(--dp-text-dim);
  padding-right: 30px;
  cursor: pointer;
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
.morgue-form select:hover {
  --chevron: var(--dp-accent);
}
.morgue-form textarea {
  min-height: 64px;
}

.morgue-form > label.morgue-form__switch {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
  padding: 11px 13px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
  cursor: pointer;
}
.morgue-form__switch-text {
  display: grid;
  gap: 2px;
}
.morgue-form__switch-text strong {
  color: var(--dp-text);
  font-size: 12px;
  font-weight: 650;
}
.morgue-form__switch-text small {
  color: var(--dp-text-dim);
  font-size: 10.5px;
  font-weight: 500;
}
/* Interrupteur dessiné : piste grise, vert une fois coché. */
.morgue-form__switch input {
  position: relative;
  flex-shrink: 0;
  width: 34px;
  height: 20px;
  margin: 0;
  border-radius: 999px;
  background: var(--dp-line-strong);
  cursor: pointer;
  appearance: none;
  -webkit-appearance: none;
  transition: background 0.18s ease;
}
.morgue-form__switch input::after {
  content: '';
  position: absolute;
  top: 3px;
  left: 3px;
  width: 14px;
  height: 14px;
  border-radius: 50%;
  background: var(--dp-text);
  transition: transform 0.18s ease;
}
.morgue-form__switch input:checked {
  background: var(--dp-accent);
}
.morgue-form__switch input:checked::after {
  transform: translateX(14px);
  background: var(--dp-on-accent, #fff);
}
.morgue-form__switch input:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}
</style>

<style>
/* Preset à fond clair : texte de l'appartenance foncé, dans sa teinte. */
:root[data-scheme='light']
  .morgue-case__affiliation:not(.morgue-case__affiliation--colored) {
  color: hsl(var(--affiliation-hue) 65% 30%);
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
/* Icônes de la morgue : couleurs des cartes, à la taille des pastilles. */
.hospital-header--morgue {
  --coffin: color-mix(in srgb, #a55916 70%, var(--dp-lift));
}
.hospital-header--morgue .morgue__shape {
  width: 12px;
  height: 12px;
  margin-right: 0;
}
</style>
