<script setup lang="ts">
/**
 * Logs : réservés à « Gérer l'hôpital » et aux super-admins
 * (middleware access.global, page `logs` ; l'API vérifie le même droit).
 * Tuiles du Dispatch, interventions et Centrale, Tempêtes, événements de l'Agenda.
 */
definePageMeta({ layout: 'dispatch' })
useHead({ title: 'Logs' })

interface TileMove {
  id: number
  moved_at: string
  moved_by: string
  employee_id: number | null
  employee_name: string
  /** `null` = « Hors service ». */
  from_label: string | null
  to_label: string | null
}

const OFF_DUTY = 'Hors service'

/** Types de logs : un onglet chacun. */
const sections = [
  { key: 'tout', label: 'Tout', icon: 'lucide:layers' },
  { key: 'tuiles', label: 'Tuiles du Dispatch', icon: 'lucide:move' },
  { key: 'interventions', label: 'Interventions & Centrale', icon: 'lucide:siren' },
  { key: 'tempetes', label: 'Tempêtes', icon: 'lucide:cloud-lightning' },
  { key: 'agenda', label: 'Agenda', icon: 'lucide:calendar-days' },
] as const
type LogsSection = (typeof sections)[number]['key']

const { active: activeSection, select: selectSection } = useHashTab(
  sections.map((section) => section.key) as LogsSection[],
  'tout',
)

function moveSectionTab(step: -1 | 1) {
  const index = sections.findIndex((section) => section.key === activeSection.value)
  const next = sections[(index + step + sections.length) % sections.length]
  if (!next) return
  selectSection(next.key)
  nextTick(() => document.querySelector<HTMLElement>(`#logs-tab-${next.key}`)?.focus())
}

const headers = import.meta.server ? useRequestHeaders(['cookie']) : undefined
const { data, refresh, pending } = await useAsyncData('logs-tile-moves', () =>
  $fetch<TileMove[]>('/api/logs/tile-moves', { credentials: 'include', headers }),
)
const moves = computed(() => data.value ?? [])

interface StormLog {
  id: number
  triggered_at: string
  /** `null` = Tempête automatique. */
  triggered_by: string | null
  people: string[]
  with_interventions: boolean
  deleted_interventions: number
}
const { data: stormsData, refresh: refreshStorms } = await useAsyncData(
  'logs-storms',
  () => $fetch<StormLog[]>('/api/logs/storms', { credentials: 'include', headers }),
)
const storms = computed(() => stormsData.value ?? [])
const openStormId = ref<number | null>(null)

// --- Interventions et Centrale : créations, modifications, suppressions ---
interface SlotChange {
  field: string
  from: string | null
  to: string | null
}
interface SlotLog {
  id: number
  logged_at: string
  logged_by: string
  /** `intervention` ou `centrale` ; nom de l'agenda pour un événement. */
  target: string
  action: 'created' | 'updated' | 'deleted'
  slot_id: number | null
  slot_label: string
  changes: SlotChange[]
}
/** Ligne affichée : intervention, événement, ou n'importe quel log dans « Tout ». */
interface LogLine {
  /** Unique entre tous les types de logs. */
  key: string
  kind: Exclude<LogsSection, 'tout'>
  logged_at: string
  logged_by: string
  target: string
  action: SlotLog['action'] | 'moved' | 'storm'
  action_label: string
  label: string
  changes: SlotChange[]
  /** Événement : son agenda et ses dates ; Tempête : ce qu'elle a retiré. */
  detail?: string
  /** Au survol du détail, et dans la recherche. */
  more?: string
}
/** Événement de l'Agenda (les anniversaires, automatiques, n'ont pas de log). */
interface AgendaLog {
  id: number
  logged_at: string
  logged_by: string
  action: SlotLog['action']
  event_id: number | null
  event_title: string
  calendar_name: string | null
  period: string
  changes: SlotChange[]
}
const { data: interventionData, refresh: refreshInterventions } = await useAsyncData(
  'logs-interventions',
  () => $fetch<SlotLog[]>('/api/logs/interventions', { credentials: 'include', headers }),
)
const { data: agendaData, refresh: refreshAgenda } = await useAsyncData(
  'logs-agenda',
  () => $fetch<AgendaLog[]>('/api/logs/agenda', { credentials: 'include', headers }),
)
// --- Période : la même dans tous les onglets ---
const PERIODS = [
  { value: '', label: 'Toutes les dates' },
  { value: 'hour', label: 'Dernière heure' },
  { value: 'today', label: 'Aujourd’hui' },
  { value: 'yesterday', label: 'Hier' },
  { value: 'week', label: '7 derniers jours' },
  { value: 'month', label: '30 derniers jours' },
  { value: 'day', label: 'Un jour précis' },
] as const
const period = ref<(typeof PERIODS)[number]['value']>('')
/** « Un jour précis » (AAAA-MM-JJ), à l'heure locale. */
const periodDay = ref('')
const now = useNow({ interval: 60_000 })
const [DefinePeriod, PeriodField] = createReusableTemplate()
/** Début et fin (exclue) de la période ; `null` : toutes les dates. */
const periodRange = computed<[number, number] | null>(() => {
  const at = now.value
  const day = (offset: number) =>
    new Date(at.getFullYear(), at.getMonth(), at.getDate() + offset).getTime()
  switch (period.value) {
    case 'hour':
      return [at.getTime() - 3_600_000, Infinity]
    case 'today':
      return [day(0), Infinity]
    case 'yesterday':
      return [day(-1), day(0)]
    case 'week':
      return [day(-6), Infinity]
    case 'month':
      return [day(-29), Infinity]
    case 'day': {
      if (!periodDay.value) return null
      const start = new Date(`${periodDay.value}T00:00:00`)
      const end = new Date(start)
      end.setDate(end.getDate() + 1)
      return [start.getTime(), end.getTime()]
    }
    default:
      return null
  }
})
function inPeriod(moment: string) {
  if (!periodRange.value) return true
  const at = Date.parse(moment)
  return at >= periodRange.value[0] && at < periodRange.value[1]
}
const shownStorms = computed(() => storms.value.filter((s) => inPeriod(s.triggered_at)))

const ACTION_ICONS = {
  created: 'lucide:plus',
  updated: 'lucide:pencil',
  deleted: 'lucide:trash-2',
  moved: 'lucide:move',
  storm: 'lucide:cloud-lightning',
} as const
const ACTION_LABELS = {
  created: 'Créé',
  updated: 'Modifié',
  deleted: 'Supprimé',
} as const

const interventionLogs = computed(() =>
  (interventionData.value ?? []).map((log): LogLine => ({
    key: `interventions-${log.id}`,
    kind: 'interventions',
    logged_at: log.logged_at,
    logged_by: log.logged_by,
    target: log.target,
    action: log.action,
    // « Créée » : une intervention.
    action_label: `${ACTION_LABELS[log.action]}e`,
    label: slotName(log.slot_label),
    changes: log.changes,
  })),
)
const agendaLogs = computed(() =>
  (agendaData.value ?? []).map((log): LogLine => ({
    key: `agenda-${log.id}`,
    kind: 'agenda',
    logged_at: log.logged_at,
    logged_by: log.logged_by,
    target: log.calendar_name ?? '',
    action: log.action,
    action_label: ACTION_LABELS[log.action],
    label: log.event_title,
    changes: log.changes,
    detail: [log.calendar_name, log.period].filter(Boolean).join(' · '),
  })),
)
const moveLines = computed(() =>
  moves.value.map((move): LogLine => ({
    key: `tuiles-${move.id}`,
    kind: 'tuiles',
    logged_at: move.moved_at,
    logged_by: move.moved_by,
    target: '',
    action: 'moved',
    action_label: 'Déplacé',
    label: move.employee_name,
    changes: [{ field: '', from: placeOf(move.from_label), to: placeOf(move.to_label) }],
  })),
)
const stormLines = computed(() =>
  storms.value.map((storm): LogLine => ({
    key: `tempetes-${storm.id}`,
    kind: 'tempetes',
    logged_at: storm.triggered_at,
    logged_by: storm.triggered_by ?? 'Automatique',
    target: '',
    action: 'storm',
    action_label: 'Lancée',
    label: 'Tempête',
    changes: [],
    detail: [
      `${plural(storm.people.length, 'personne')} retirée${storm.people.length > 1 ? 's' : ''}`,
      storm.with_interventions &&
        `${plural(storm.deleted_interventions, 'intervention')} supprimée${storm.deleted_interventions > 1 ? 's' : ''}`,
    ]
      .filter(Boolean)
      .join(' · '),
    more: storm.people.join(', '),
  })),
)
const allLogs = computed(() =>
  [
    ...moveLines.value,
    ...interventionLogs.value,
    ...stormLines.value,
    ...agendaLogs.value,
  ].sort((a, b) => Date.parse(b.logged_at) - Date.parse(a.logged_at)),
)
const sectionOf = (key: LogsSection) => sections.find((section) => section.key === key)!
const slotSearch = reactive({ tout: '', interventions: '', agenda: '' })
/** Filtre : type de log, case (Centrale ou interventions), ou agenda de l'événement. */
const slotTarget = reactive({ tout: '', interventions: '', agenda: '' })
function filterSlotLogs(logs: LogLine[], key: keyof typeof slotSearch) {
  const wanted = normalize(slotSearch[key].trim())
  return logs.filter((log) => {
    const target = key === 'tout' ? log.kind : log.target
    if (slotTarget[key] && target !== slotTarget[key]) return false
    if (!inPeriod(log.logged_at)) return false
    if (!wanted) return true
    return normalize(
      [
        log.label,
        log.logged_by,
        log.action_label,
        log.detail ?? '',
        log.more ?? '',
        ...log.changes.flatMap((c) => [c.field, c.from ?? '', c.to ?? '']),
      ].join(' '),
    ).includes(wanted)
  })
}
const isColor = (value: string | null) => /^#[0-9a-f]{6}$/i.test(value ?? '')
/** « Intervention · Intervention » (anciens logs, titre par défaut) → « Intervention ». */
function slotName(label: string) {
  const [kind, detail] = label.split(' · ')
  return kind && detail?.toLowerCase() === kind.toLowerCase() ? kind : label
}

/** Lignes identiques à la suite (même auteur, action, case et changements, à moins
 * d'une minute d'écart) : une seule ligne « ×N ». */
interface SlotLogGroup {
  log: LogLine
  count: number
  /** Heure de la plus ancienne ligne du groupe. */
  firstAt: string
}
const GROUP_WINDOW_MS = 60_000
function groupSlotLogs(logs: LogLine[]): SlotLogGroup[] {
  const groups: SlotLogGroup[] = []
  const signature = (log: LogLine) =>
    JSON.stringify([
      log.logged_by,
      log.kind,
      log.action,
      log.label,
      log.target,
      log.detail,
      log.changes,
    ])
  for (const log of logs) {
    const last = groups.at(-1)
    if (
      last &&
      signature(last.log) === signature(log) &&
      Date.parse(last.firstAt) - Date.parse(log.logged_at) <= GROUP_WINDOW_MS
    ) {
      last.count += 1
      last.firstAt = log.logged_at
    } else {
      groups.push({ log, count: 1, firstAt: log.logged_at })
    }
  }
  return groups
}

const slotTabs = computed(() => {
  const tabs = [
    {
      key: 'tout' as const,
      title: 'Tous les logs',
      icon: sectionOf('tout').icon,
      all: allLogs.value,
      targetLabel: 'Filtrer par type de log',
      targets: sections.map(({ key, label }) =>
        key === 'tout'
          ? { value: '', label: 'Tous les types' }
          : { value: key as string, label: label as string },
      ),
      empty: 'Tout ce qui se passe au Dispatch et dans l’Agenda apparaîtra ici.',
    },
    {
      key: 'interventions' as const,
      title: 'Interventions & Centrale',
      icon: 'lucide:siren',
      all: interventionLogs.value,
      targetLabel: 'Filtrer par case',
      targets: [
        { value: '', label: 'Toutes les cases' },
        { value: 'centrale', label: 'Centrale' },
        { value: 'intervention', label: 'Interventions' },
      ],
      empty:
        'Chaque intervention créée, modifiée ou supprimée, et chaque changement de la Centrale apparaîtra ici.',
    },
    {
      key: 'agenda' as const,
      title: 'Événements de l’Agenda',
      icon: 'lucide:calendar-days',
      all: agendaLogs.value,
      targetLabel: 'Filtrer par agenda',
      targets: [
        { value: '', label: 'Tous les agendas' },
        ...sortedUnique(agendaLogs.value.map((log) => log.target).filter(Boolean)).map(
          (name) => ({ value: name, label: name }),
        ),
      ],
      empty:
        'Chaque événement créé, modifié ou supprimé apparaîtra ici, sauf les anniversaires.',
    },
  ]
  return tabs.map((tab) => {
    const shown = filterSlotLogs(tab.all, tab.key)
    return {
      ...tab,
      shown,
      groups: groupSlotLogs(shown),
      filtered: Boolean(
        slotSearch[tab.key].trim() || slotTarget[tab.key] || periodRange.value,
      ),
    }
  })
})

// Changement au Dispatch ou à l'Agenda : les listes se rechargent seules.
useLiveRefresh(() => Promise.all([refresh(), refreshStorms(), refreshInterventions()]), {
  paths: ['/api/dispatch'],
})
useLiveRefresh(() => refreshAgenda(), { paths: ['/api/agenda'] })
const toast = useAppToast()

const search = ref('')
const personFilter = ref('')
const authorFilter = ref('')
const placeFilter = ref('')

const normalize = (text: string) =>
  text
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()

const placeOf = (label: string | null) => label ?? OFF_DUTY
const sortedUnique = (values: string[]) =>
  [...new Set(values)].sort((a, b) => a.localeCompare(b, 'fr'))

const people = computed(() => sortedUnique(moves.value.map((m) => m.employee_name)))
const authors = computed(() => sortedUnique(moves.value.map((m) => m.moved_by)))
const places = computed(() =>
  sortedUnique(moves.value.flatMap((m) => [placeOf(m.from_label), placeOf(m.to_label)])),
)

const hasFilters = computed(
  () =>
    Boolean(search.value.trim()) ||
    Boolean(personFilter.value) ||
    Boolean(authorFilter.value) ||
    Boolean(placeFilter.value) ||
    periodRange.value !== null,
)

function resetFilters() {
  search.value = ''
  personFilter.value = ''
  authorFilter.value = ''
  placeFilter.value = ''
  period.value = ''
}

const shownMoves = computed(() => {
  const query = normalize(search.value.trim())
  return moves.value.filter((move) => {
    if (personFilter.value && move.employee_name !== personFilter.value) return false
    if (authorFilter.value && move.moved_by !== authorFilter.value) return false
    if (
      placeFilter.value &&
      placeOf(move.from_label) !== placeFilter.value &&
      placeOf(move.to_label) !== placeFilter.value
    )
      return false
    if (!inPeriod(move.moved_at)) return false
    if (!query) return true
    return normalize(
      [
        move.employee_name,
        move.moved_by,
        placeOf(move.from_label),
        placeOf(move.to_label),
      ].join(' '),
    ).includes(query)
  })
})

// --- Effacer les logs (tout, ou avant un jour) : bouton sur la carte ---
interface LogsKindSummary {
  count: number
  oldest: string | null
}
const { data: summary, refresh: refreshSummary } = await useAsyncData(
  'logs-summary',
  () =>
    $fetch<{
      tile_moves: LogsKindSummary
      storms: LogsKindSummary
      interventions: LogsKindSummary
      agenda: LogsKindSummary
    }>('/api/logs/summary', {
      credentials: 'include',
      headers,
    }),
)

/** Jour (AAAA-MM-JJ) : on efface ce qui est antérieur à ce jour, à 0 h locale. */
const clearBefore = ref('')
const clearMode = ref<'all' | 'before'>('all')
const clearVisible = ref(false)
const clearing = ref(false)
/** Type de logs à effacer. */
type ClearKind = 'tile-moves' | 'storms' | 'interventions' | 'agenda'
const clearKind = ref<ClearKind>('tile-moves')
const CLEAR_WORDS = {
  'tile-moves': {
    one: 'déplacement',
    title: 'Effacer les déplacements',
    feminine: false,
  },
  storms: { one: 'Tempête', title: 'Effacer les Tempêtes', feminine: true },
  interventions: {
    one: 'ligne',
    title: 'Effacer les logs des interventions et de la Centrale',
    feminine: true,
  },
  agenda: { one: 'ligne', title: 'Effacer les logs de l’Agenda', feminine: true },
} as const
const clearTotal = computed(() => {
  const counts = {
    'tile-moves': summary.value?.tile_moves.count ?? moves.value.length,
    storms: summary.value?.storms.count ?? storms.value.length,
    interventions:
      summary.value?.interventions.count ?? interventionData.value?.length ?? 0,
    agenda: summary.value?.agenda.count ?? agendaLogs.value.length,
  }
  return counts[clearKind.value]
})
const plural = (count: number, word: string) => `${count} ${word}${count > 1 ? 's' : ''}`

function openClear(kind: ClearKind) {
  clearKind.value = kind
  clearMode.value = 'all'
  clearBefore.value = ''
  clearVisible.value = true
  void refreshSummary()
}

async function confirmClear() {
  if (clearMode.value === 'before' && !clearBefore.value) return
  const before =
    clearMode.value === 'before' && clearBefore.value
      ? new Date(`${clearBefore.value}T00:00:00`).toISOString()
      : undefined
  clearing.value = true
  try {
    const { deleted } = await $fetch<{ deleted: number }>(
      `/api/logs/${clearKind.value}`,
      {
        method: 'DELETE',
        credentials: 'include',
        query: before ? { before } : undefined,
      },
    )
    const word = CLEAR_WORDS[clearKind.value].one
    toast.success(
      deleted
        ? `${plural(deleted, word)} effacé${CLEAR_WORDS[clearKind.value].feminine ? 'e' : ''}${deleted > 1 ? 's' : ''}.`
        : 'Rien à effacer.',
    )
    clearVisible.value = false
    await Promise.all([
      refresh(),
      refreshStorms(),
      refreshInterventions(),
      refreshAgenda(),
      refreshSummary(),
    ])
  } catch (cause) {
    toast.error(apiError(cause, 'Impossible d’effacer les logs.'))
  } finally {
    clearing.value = false
  }
}

function formatMoment(value: string) {
  return new Date(value).toLocaleString('fr-FR', {
    day: '2-digit',
    month: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
  })
}
</script>

<template>
  <main class="logs-page">
    <DefinePeriod>
      <label class="logs-field">
        <Icon name="lucide:calendar" size="14" />
        <select v-model="period" aria-label="Filtrer par période">
          <option v-for="item in PERIODS" :key="item.value" :value="item.value">
            {{ item.label }}
          </option>
        </select>
      </label>
      <label v-if="period === 'day'" class="logs-field">
        <input v-model="periodDay" type="date" aria-label="Jour à afficher" />
      </label>
    </DefinePeriod>

    <nav
      class="logs-nav"
      role="tablist"
      aria-label="Types de logs"
      @keydown.left.prevent="moveSectionTab(-1)"
      @keydown.right.prevent="moveSectionTab(1)"
    >
      <button
        v-for="section in sections"
        :id="`logs-tab-${section.key}`"
        :key="section.key"
        type="button"
        role="tab"
        :aria-selected="activeSection === section.key"
        :aria-controls="`logs-${section.key}`"
        :tabindex="activeSection === section.key ? 0 : -1"
        :class="{ 'is-active': activeSection === section.key }"
        @click="selectSection(section.key)"
      >
        <Icon :name="section.icon" size="16" /> {{ section.label }}
      </button>
    </nav>

    <section
      v-show="activeSection === 'tuiles'"
      id="logs-tuiles"
      class="logs-card"
      role="tabpanel"
      aria-labelledby="logs-tab-tuiles"
    >
      <header class="logs-card__head">
        <div class="logs-card__title">
          <Icon name="lucide:move" size="16" />
          <h2>Déplacements des tuiles</h2>
          <span class="logs-count">
            {{ hasFilters ? `${shownMoves.length} / ${moves.length}` : moves.length }}
          </span>
        </div>
        <button
          type="button"
          class="logs-button logs-button--danger"
          :disabled="!moves.length"
          @click="openClear('tile-moves')"
        >
          <Icon name="lucide:trash-2" size="14" /> Effacer les logs
        </button>
      </header>

      <div class="logs-filters">
        <label class="logs-field logs-field--search">
          <Icon name="lucide:search" size="14" />
          <input
            v-model="search"
            type="search"
            placeholder="Rechercher…"
            aria-label="Rechercher dans les déplacements"
          />
        </label>
        <label class="logs-field">
          <Icon name="lucide:user" size="14" />
          <select v-model="personFilter" aria-label="Filtrer par personne">
            <option value="">Toutes les personnes</option>
            <option v-for="name in people" :key="name" :value="name">{{ name }}</option>
          </select>
        </label>
        <label class="logs-field">
          <Icon name="lucide:user-round-pen" size="14" />
          <select v-model="authorFilter" aria-label="Filtrer par auteur">
            <option value="">Tous les auteurs</option>
            <option v-for="name in authors" :key="name" :value="name">{{ name }}</option>
          </select>
        </label>
        <label class="logs-field">
          <Icon name="lucide:map-pin" size="14" />
          <select v-model="placeFilter" aria-label="Filtrer par case">
            <option value="">Toutes les cases</option>
            <option v-for="place in places" :key="place" :value="place">
              {{ place }}
            </option>
          </select>
        </label>
        <PeriodField />
        <button v-if="hasFilters" type="button" class="logs-reset" @click="resetFilters">
          <Icon name="lucide:x" size="13" /> Effacer
        </button>
      </div>

      <ol v-if="shownMoves.length" class="logs-list">
        <li v-for="move in shownMoves" :key="move.id" class="logs-row">
          <time class="logs-row__time" :datetime="move.moved_at">
            {{ formatMoment(move.moved_at) }}
          </time>
          <strong class="logs-row__who" :title="move.employee_name">
            {{ move.employee_name }}
          </strong>
          <span class="logs-row__path">
            <span class="logs-place" :class="{ 'is-off': !move.from_label }">
              {{ move.from_label ?? OFF_DUTY }}
            </span>
            <Icon name="lucide:arrow-right" size="13" class="logs-row__arrow" />
            <span class="logs-place" :class="{ 'is-off': !move.to_label }">
              {{ move.to_label ?? OFF_DUTY }}
            </span>
          </span>
          <span class="logs-row__by" :title="`Déplacé par ${move.moved_by}`">
            <Icon name="lucide:user-round" size="12" />
            {{ move.moved_by }}
          </span>
        </li>
      </ol>

      <div v-else class="logs-empty">
        <span class="logs-empty__icon" aria-hidden="true">
          <Icon name="lucide:scroll-text" size="20" />
        </span>
        <strong>{{
          pending
            ? 'Chargement…'
            : hasFilters
              ? 'Aucun déplacement trouvé'
              : 'Aucun déplacement pour l’instant'
        }}</strong>
        <p v-if="!pending && !hasFilters">
          Chaque tuile déplacée sur le Dispatch apparaîtra ici.
        </p>
      </div>
    </section>

    <section
      v-for="tab in slotTabs"
      v-show="activeSection === tab.key"
      :id="`logs-${tab.key}`"
      :key="tab.key"
      class="logs-card"
      role="tabpanel"
      :aria-labelledby="`logs-tab-${tab.key}`"
    >
      <header class="logs-card__head">
        <div class="logs-card__title">
          <Icon :name="tab.icon" size="16" />
          <h2>{{ tab.title }}</h2>
          <span class="logs-count">
            {{
              tab.filtered ? `${tab.shown.length} / ${tab.all.length}` : tab.all.length
            }}
          </span>
        </div>
        <button
          v-if="tab.key !== 'tout'"
          type="button"
          class="logs-button logs-button--danger"
          :disabled="!tab.all.length"
          @click="openClear(tab.key)"
        >
          <Icon name="lucide:trash-2" size="14" /> Effacer les logs
        </button>
      </header>

      <div class="logs-filters">
        <label class="logs-field logs-field--search">
          <Icon name="lucide:search" size="14" />
          <input
            v-model="slotSearch[tab.key]"
            type="search"
            placeholder="Rechercher…"
            :aria-label="`Rechercher dans les logs ${tab.title}`"
          />
        </label>
        <label class="logs-field">
          <Icon name="lucide:filter" size="14" />
          <select v-model="slotTarget[tab.key]" :aria-label="tab.targetLabel">
            <option
              v-for="target in tab.targets"
              :key="target.value"
              :value="target.value"
            >
              {{ target.label }}
            </option>
          </select>
        </label>
        <PeriodField />
      </div>

      <ol v-if="tab.shown.length" class="logs-list">
        <li
          v-for="{ log, count, firstAt } in tab.groups"
          :key="log.key"
          class="logs-row logs-row--slot"
        >
          <time
            class="logs-row__time"
            :datetime="log.logged_at"
            :title="
              count > 1
                ? `Du ${formatMoment(firstAt)} au ${formatMoment(log.logged_at)}`
                : undefined
            "
          >
            {{ formatMoment(log.logged_at) }}
          </time>
          <span class="logs-row__slot">
            <Icon
              v-if="tab.key === 'tout'"
              :name="sectionOf(log.kind).icon"
              size="14"
              class="logs-row__kind"
              :title="sectionOf(log.kind).label"
            />
            <span class="logs-action" :class="`is-${log.action}`">
              <Icon :name="ACTION_ICONS[log.action]" size="12" />
              {{ log.action_label }}
            </span>
            <strong :title="log.label">{{ log.label }}</strong>
            <span v-if="count > 1" class="logs-times" :title="`${count} fois à la suite`">
              ×{{ count }}
            </span>
          </span>
          <span class="logs-changes">
            <small v-if="log.detail" class="logs-detail" :title="log.more">{{
              log.detail
            }}</small>
            <span v-for="change in log.changes" :key="change.field" class="logs-change">
              <small v-if="change.field">{{ change.field }}</small>
              <span
                class="logs-place"
                :class="{ 'is-off': !change.from }"
                :title="change.from ?? undefined"
              >
                <span
                  v-if="isColor(change.from)"
                  class="logs-swatch"
                  role="img"
                  :aria-label="change.from ?? ''"
                  :style="{ background: change.from ?? undefined }"
                />
                <template v-else>{{ change.from ?? 'vide' }}</template>
              </span>
              <Icon name="lucide:arrow-right" size="12" class="logs-row__arrow" />
              <span
                class="logs-place"
                :class="{ 'is-off': !change.to }"
                :title="change.to ?? undefined"
              >
                <span
                  v-if="isColor(change.to)"
                  class="logs-swatch"
                  role="img"
                  :aria-label="change.to ?? ''"
                  :style="{ background: change.to ?? undefined }"
                />
                <template v-else>{{ change.to ?? 'vide' }}</template>
              </span>
            </span>
          </span>
          <span class="logs-row__by" :title="`Par ${log.logged_by}`">
            <Icon name="lucide:user-round" size="12" />
            {{ log.logged_by }}
          </span>
        </li>
      </ol>

      <div v-else class="logs-empty">
        <span class="logs-empty__icon" aria-hidden="true">
          <Icon :name="tab.icon" size="20" />
        </span>
        <strong>{{
          tab.filtered ? 'Aucune ligne trouvée' : 'Aucun log pour l’instant'
        }}</strong>
        <p v-if="!tab.filtered">{{ tab.empty }}</p>
      </div>
    </section>

    <section
      v-show="activeSection === 'tempetes'"
      id="logs-tempetes"
      class="logs-card"
      role="tabpanel"
      aria-labelledby="logs-tab-tempetes"
    >
      <header class="logs-card__head">
        <div class="logs-card__title">
          <Icon name="lucide:cloud-lightning" size="16" />
          <h2>Tempêtes</h2>
          <span class="logs-count">
            {{ periodRange ? `${shownStorms.length} / ${storms.length}` : storms.length }}
          </span>
        </div>
        <button
          type="button"
          class="logs-button logs-button--danger"
          :disabled="!storms.length"
          @click="openClear('storms')"
        >
          <Icon name="lucide:trash-2" size="14" /> Effacer les logs
        </button>
      </header>

      <div class="logs-filters">
        <PeriodField />
      </div>

      <ol v-if="shownStorms.length" class="logs-list">
        <li v-for="storm in shownStorms" :key="storm.id" class="logs-storm">
          <div class="logs-row logs-row--storm">
            <time class="logs-row__time" :datetime="storm.triggered_at">
              {{ formatMoment(storm.triggered_at) }}
            </time>
            <strong class="logs-row__who">
              <span v-if="storm.triggered_by">{{ storm.triggered_by }}</span>
              <span v-else class="logs-auto">
                <Icon name="lucide:clock" size="12" /> Automatique
              </span>
            </strong>
            <span class="logs-row__path">
              <button
                type="button"
                class="logs-place logs-place--button"
                :disabled="!storm.people.length"
                :aria-expanded="openStormId === storm.id"
                @click="openStormId = openStormId === storm.id ? null : storm.id"
              >
                <Icon name="lucide:users" size="12" />
                {{ plural(storm.people.length, 'personne') }} retirée{{
                  storm.people.length > 1 ? 's' : ''
                }}
                <Icon
                  v-if="storm.people.length"
                  :name="
                    openStormId === storm.id ? 'lucide:chevron-up' : 'lucide:chevron-down'
                  "
                  size="12"
                />
              </button>
              <span v-if="storm.with_interventions" class="logs-place logs-place--danger">
                <Icon name="lucide:trash-2" size="12" />
                {{ plural(storm.deleted_interventions, 'intervention') }} supprimée{{
                  storm.deleted_interventions > 1 ? 's' : ''
                }}
              </span>
            </span>
          </div>
          <p v-if="openStormId === storm.id" class="logs-storm__people">
            {{ storm.people.join(', ') }}
          </p>
        </li>
      </ol>

      <div v-else class="logs-empty">
        <span class="logs-empty__icon" aria-hidden="true">
          <Icon name="lucide:cloud-lightning" size="20" />
        </span>
        <strong>{{
          periodRange ? 'Aucune Tempête trouvée' : 'Aucune Tempête pour l’instant'
        }}</strong>
        <p v-if="!periodRange">
          Chaque Tempête, lancée à la main ou automatique, apparaîtra ici.
        </p>
      </div>
    </section>

    <ConfirmDialog
      v-model:visible="clearVisible"
      :title="CLEAR_WORDS[clearKind].title"
      message="Les lignes effacées ne peuvent pas être récupérées."
      confirm-label="Effacer"
      danger
      icon="lucide:trash-2"
      :busy="clearing"
      :close-on-confirm="false"
      :confirm-disabled="clearMode === 'before' && !clearBefore"
      @confirm="confirmClear"
    >
      <template #content>
        <div class="logs-clear">
          <p class="logs-clear__label">Quoi effacer</p>
          <div class="logs-clear__options" role="radiogroup" aria-label="Quoi effacer">
            <label class="logs-option" :class="{ 'is-on': clearMode === 'all' }">
              <input
                v-model="clearMode"
                class="logs-option__input"
                type="radio"
                value="all"
              />
              <span class="logs-option__dot" aria-hidden="true" />
              <span class="logs-option__text">
                <strong>Tout effacer</strong>
                <small>{{ plural(clearTotal, CLEAR_WORDS[clearKind].one) }}</small>
              </span>
            </label>
            <label class="logs-option" :class="{ 'is-on': clearMode === 'before' }">
              <input
                v-model="clearMode"
                class="logs-option__input"
                type="radio"
                value="before"
              />
              <span class="logs-option__dot" aria-hidden="true" />
              <span class="logs-option__text">
                <strong>Effacer avant un jour</strong>
                <small>Tout ce qui précède ce jour, à 0 h.</small>
              </span>
              <span
                class="logs-option__date"
                :class="{ 'is-off': clearMode !== 'before' }"
              >
                <Icon name="lucide:calendar" size="14" />
                <input
                  v-model="clearBefore"
                  type="date"
                  aria-label="Effacer les logs d’avant ce jour"
                  @focus="clearMode = 'before'"
                  @click="clearMode = 'before'"
                />
              </span>
            </label>
          </div>
        </div>
      </template>
    </ConfirmDialog>
  </main>
</template>

<style scoped>
.logs-page {
  display: flex;
  flex: 1;
  min-height: 0;
  flex-direction: column;
  gap: 14px;
  overflow: hidden;
  padding: 18px 20px 20px;
  background: var(--dp-bg);
}

.logs-nav {
  display: flex;
  flex: none;
  gap: 6px;
  padding: 7px;
  overflow-x: auto;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background: var(--dp-panel);
}

.logs-nav button {
  display: inline-flex;
  min-height: 42px;
  align-items: center;
  gap: 8px;
  padding: 0 14px;
  border: 1px solid transparent;
  border-radius: 9px;
  background: transparent;
  color: var(--dp-text-2);
  font: inherit;
  font-size: 11px;
  font-weight: 650;
  white-space: nowrap;
  cursor: pointer;
  transition:
    background 0.15s ease,
    color 0.15s ease;
}

.logs-nav button:hover {
  background: var(--dp-panel-2);
  color: var(--dp-text);
}

.logs-nav button.is-active {
  border-color: var(--dp-accent-line);
  background: var(--dp-accent-soft);
  color: var(--dp-accent);
}

.logs-nav button:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: -2px;
}

.logs-card {
  display: flex;
  flex: 1;
  min-height: 0;
  flex-direction: column;
  border: 1px solid var(--dp-line);
  border-radius: 16px;
  background: var(--dp-panel);
  overflow: hidden;
}

.logs-card__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 14px 18px;
  border-bottom: 1px solid var(--dp-line);
}

.logs-card__title {
  display: flex;
  align-items: center;
  gap: 8px;
  color: var(--dp-text-2);
}

.logs-card__title h2 {
  margin: 0;
  color: var(--dp-text);
  font-size: 14px;
  font-weight: 600;
}

.logs-count {
  padding: 2px 8px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  color: var(--dp-text-2);
  font-size: 11px;
  font-variant-numeric: tabular-nums;
}

.logs-filters {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  padding: 12px 18px;
  border-bottom: 1px solid var(--dp-line);
}

.logs-field {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  min-height: 34px;
  padding: 0 11px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  background: var(--dp-bg);
  color: var(--dp-text-dim);
}

.logs-field:focus-within {
  border-color: var(--dp-accent);
}

.logs-field input,
.logs-field select {
  min-width: 0;
  border: 0;
  outline: 0;
  background: transparent;
  color: var(--dp-text);
  font: inherit;
  font-size: 12px;
  color-scheme: dark;
}

.logs-field select option {
  background: var(--dp-panel);
}

.logs-field--search {
  flex: 1 1 200px;
}

.logs-field--search input {
  width: 100%;
}

.logs-reset {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  min-height: 34px;
  padding: 0 11px;
  border: 1px solid transparent;
  border-radius: 10px;
  background: transparent;
  color: var(--dp-text-dim);
  font-size: 12px;
  cursor: pointer;
}

.logs-reset:hover {
  border-color: var(--dp-line);
  color: var(--dp-text);
}

.logs-list {
  flex: 1;
  min-height: 0;
  margin: 0;
  padding: 0;
  overflow: auto;
  list-style: none;
}

.logs-row {
  display: grid;
  grid-template-columns: 120px minmax(140px, 1fr) minmax(0, 2fr) minmax(120px, auto);
  align-items: center;
  gap: 16px;
  padding: 10px 18px;
  font-size: 12px;
}

.logs-row + .logs-row {
  border-top: 1px solid var(--dp-line);
}

.logs-row__time {
  color: var(--dp-text-dim);
  font-variant-numeric: tabular-nums;
}

.logs-row__who {
  overflow: hidden;
  color: var(--dp-text);
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.logs-row__path {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.logs-row__arrow {
  flex: none;
  color: var(--dp-text-dim);
}

.logs-place {
  overflow: hidden;
  padding: 3px 9px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  background: var(--dp-panel-2);
  color: var(--dp-text-2);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.logs-place.is-off {
  border-style: dashed;
  background: transparent;
  color: var(--dp-text-dim);
}

.logs-row__by {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 6px;
  overflow: hidden;
  color: var(--dp-text-dim);
  white-space: nowrap;
}

.logs-empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
  padding: 48px 24px;
  color: var(--dp-text-2);
  text-align: center;
}

.logs-empty__icon {
  display: grid;
  place-items: center;
  width: 44px;
  height: 44px;
  border-radius: 12px;
  background: var(--dp-panel-2);
  color: var(--dp-text-dim);
}

.logs-empty strong {
  color: var(--dp-text);
  font-size: 14px;
}

.logs-empty p {
  margin: 0;
  font-size: 12px;
}

.logs-row--slot {
  grid-template-columns: 120px minmax(180px, 1.2fr) minmax(0, 3fr) minmax(120px, auto);
}

.logs-row__slot {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.logs-row__kind {
  flex: none;
  color: var(--dp-text-dim);
}

.logs-row__slot strong {
  overflow: hidden;
  color: var(--dp-text);
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.logs-action {
  display: inline-flex;
  flex: none;
  align-items: center;
  gap: 4px;
  padding: 2px 7px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  color: var(--dp-text-2);
  font-size: 10px;
  font-weight: 700;
}

.logs-action.is-created {
  border-color: var(--dp-accent-line);
  background: var(--dp-accent-soft);
  color: var(--dp-accent);
}

.logs-action.is-deleted {
  border-color: var(--dp-danger-line);
  background: var(--dp-danger-soft);
  color: var(--dp-danger);
}

.logs-times {
  flex: none;
  padding: 1px 7px;
  border-radius: 999px;
  background: var(--dp-panel-2);
  color: var(--dp-text);
  font-size: 11px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
}

.logs-changes {
  display: flex;
  flex-wrap: wrap;
  gap: 6px 14px;
  min-width: 0;
}

.logs-change {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.logs-detail {
  flex-basis: 100%;
  color: var(--dp-text-dim);
  font-size: 11px;
}

.logs-change .logs-place {
  max-width: 260px;
}

.logs-swatch {
  display: block;
  width: 12px;
  height: 12px;
  margin: 2px 0;
  border-radius: 50%;
}

.logs-change small {
  color: var(--dp-text-dim);
  font-size: 11px;
}

.logs-row--storm {
  grid-template-columns: 120px minmax(140px, 1fr) minmax(0, 3fr);
}

.logs-storm + .logs-storm {
  border-top: 1px solid var(--dp-line);
}

.logs-auto {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  color: var(--dp-text-2);
  font-weight: 600;
}

.logs-place--button {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font: inherit;
  cursor: pointer;
}

.logs-place--button:hover:not(:disabled) {
  border-color: var(--dp-line-strong);
  color: var(--dp-text);
}

.logs-place--button:disabled {
  cursor: default;
}

.logs-place--danger {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  border-color: var(--dp-danger-line);
  background: var(--dp-danger-soft);
  color: var(--dp-danger);
}

.logs-storm__people {
  margin: 0;
  padding: 0 18px 12px calc(120px + 16px + 18px);
  color: var(--dp-text-2);
  font-size: 12px;
  line-height: 1.6;
}

.logs-clear {
  display: grid;
  gap: 10px;
  padding: 18px 24px 20px;
}

.logs-clear__label {
  margin: 0;
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}

.logs-clear__options {
  display: grid;
  gap: 8px;
}

.logs-option {
  position: relative;
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 11px 14px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
  cursor: pointer;
  transition:
    border-color 0.15s ease,
    background 0.15s ease;
}

.logs-option:hover {
  border-color: var(--dp-line-strong);
}

.logs-option.is-on {
  border-color: var(--dp-danger-line);
  background: color-mix(in srgb, var(--dp-danger) 6%, var(--dp-panel-2));
}

.logs-option__input {
  position: absolute;
  opacity: 0;
  pointer-events: none;
}

.logs-option__dot {
  display: grid;
  flex: none;
  place-items: center;
  width: 16px;
  height: 16px;
  border: 1.5px solid var(--dp-line-strong);
  border-radius: 50%;
}

.logs-option.is-on .logs-option__dot {
  border-color: var(--dp-danger);
}

.logs-option.is-on .logs-option__dot::after {
  content: '';
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--dp-danger);
}

.logs-option__input:focus-visible + .logs-option__dot {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}

.logs-option__text {
  display: grid;
  gap: 2px;
  min-width: 0;
}

.logs-option__text strong {
  color: var(--dp-text);
  font-size: 13px;
  font-weight: 600;
}

.logs-option__text small {
  color: var(--dp-text-dim);
  font-size: 11px;
}

.logs-option__text {
  flex: 1;
}

.logs-option__date {
  display: inline-flex;
  flex: none;
  align-items: center;
  gap: 7px;
  height: 34px;
  padding: 0 10px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  background: var(--dp-bg);
  color: var(--dp-text-dim);
  transition:
    border-color 0.15s ease,
    opacity 0.15s ease;
}

.logs-option__date:focus-within {
  border-color: var(--dp-danger-line);
}

.logs-option__date.is-off {
  opacity: 0.5;
}

.logs-option__date input {
  width: 118px;
  border: 0;
  outline: 0;
  background: transparent;
  color: var(--dp-text);
  font: inherit;
  font-size: 12px;
  font-variant-numeric: tabular-nums;
  color-scheme: dark;
}

.logs-option__date input::-webkit-calendar-picker-indicator {
  opacity: 0.55;
  cursor: pointer;
}

.logs-button {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-height: 34px;
  padding: 0 12px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  background: var(--dp-bg);
  color: var(--dp-text-2);
  font: inherit;
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
}

.logs-button:hover:not(:disabled) {
  border-color: var(--dp-line-strong);
  color: var(--dp-text);
}

.logs-button--danger {
  border-color: var(--dp-danger-line);
  background: var(--dp-danger-soft);
  color: var(--dp-danger);
}

.logs-button--danger:hover:not(:disabled) {
  border-color: var(--dp-danger);
  color: var(--dp-danger);
}

.logs-button:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}
</style>
