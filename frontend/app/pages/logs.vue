<script setup lang="ts">
/**
 * Logs : réservés à « Gérer l'hôpital » et aux super-admins
 * (middleware access.global, page `logs` ; l'API vérifie le même droit).
 * Un seul fil d'activité, par jour ; les filtres (type, période, auteur) à gauche.
 */
definePageMeta({ layout: 'dispatch' })
useHead({ title: 'Logs' })

/** Types de logs, rangés par thème ; `api` = chemin d'effacement. */
const GROUPS = [
  {
    label: 'Dispatch',
    kinds: [
      { key: 'tuiles', label: 'Tuiles', icon: 'lucide:move', api: 'tile-moves' },
      {
        key: 'interventions',
        label: 'Interventions & Centrale',
        icon: 'lucide:siren',
        api: 'interventions',
      },
      {
        key: 'hopital',
        label: 'Statut de l’hôpital',
        icon: 'lucide:hospital',
        api: 'hospital',
      },
      {
        key: 'tempetes',
        label: 'Tempêtes',
        icon: 'lucide:cloud-lightning',
        api: 'storms',
      },
      {
        key: 'radios',
        label: 'Radios & fréquences',
        icon: 'lucide:radio',
        api: 'activity/radios',
      },
      {
        key: 'note',
        label: 'Prise de note',
        icon: 'lucide:notebook-pen',
        api: 'activity/note',
      },
      {
        key: 'flotte',
        label: 'Flotte',
        icon: 'lucide:ambulance',
        api: 'activity/flotte',
      },
    ],
  },
  {
    label: 'Hôpital',
    kinds: [
      {
        key: 'patients',
        label: 'Chambres & morgue',
        icon: 'lucide:bed',
        api: 'activity/patients',
      },
      {
        key: 'crise',
        label: 'Crise',
        icon: 'lucide:triangle-alert',
        api: 'activity/crise',
      },
      { key: 'agenda', label: 'Agenda', icon: 'lucide:calendar-days', api: 'agenda' },
      {
        key: 'documents',
        label: 'Documents',
        icon: 'lucide:folder-open',
        api: 'activity/documents',
      },
      { key: 'stock', label: 'Stock', icon: 'lucide:boxes', api: 'activity/stock' },
    ],
  },
  {
    label: 'Équipe',
    kinds: [
      {
        key: 'poles',
        label: 'Pôles & spécialités',
        icon: 'lucide:badge-check',
        api: 'activity/poles',
      },
      {
        key: 'formation',
        label: 'Formation',
        icon: 'lucide:graduation-cap',
        api: 'activity/formation',
      },
      {
        key: 'rh',
        label: 'Ressources humaines',
        icon: 'lucide:users',
        api: 'activity/rh',
      },
      {
        key: 'direction',
        label: 'Direction',
        icon: 'lucide:landmark',
        api: 'activity/direction',
      },
      {
        key: 'administration',
        label: 'Administration',
        icon: 'lucide:settings',
        api: 'activity/administration',
      },
    ],
  },
] as const
type Kind = (typeof GROUPS)[number]['kinds'][number]['key']
interface KindInfo {
  key: Kind
  label: string
  icon: string
  api: string
}
const KINDS: KindInfo[] = GROUPS.flatMap((group): KindInfo[] => [...group.kinds])
const kindOf = (key: Kind) => KINDS.find((kind) => kind.key === key)!

const { active: activeKind, select: selectKind } = useHashTab<Kind | 'tout'>(
  ['tout', ...KINDS.map((kind) => kind.key)],
  'tout',
)

// --- Données ---
interface TileMove {
  id: number
  moved_at: string
  moved_by: string
  employee_name: string
  /** `null` = « Hors service ». */
  from_label: string | null
  to_label: string | null
}
interface StormLog {
  id: number
  triggered_at: string
  /** `null` = Tempête automatique. */
  triggered_by: string | null
  people: string[]
  with_interventions: boolean
  deleted_interventions: number
}
interface LogChange {
  field: string
  from: string | null
  to: string | null
}
type Action = 'created' | 'updated' | 'deleted'
interface SlotLog {
  id: number
  logged_at: string
  logged_by: string
  target: 'intervention' | 'centrale' | 'hopital'
  action: Action
  slot_label: string
  changes: LogChange[]
}
/** Événement de l'Agenda (les anniversaires, automatiques, n'ont pas de log). */
interface AgendaLog {
  id: number
  logged_at: string
  logged_by: string
  action: Action
  event_title: string
  calendar_name: string | null
  period: string
  changes: LogChange[]
}

/** Autres actions du site : « logged_by verb label ». */
interface ActivityLog {
  id: number
  logged_at: string
  logged_by: string
  kind: Kind
  action: Action | 'event'
  verb: string
  label: string
  changes: LogChange[]
}
interface LogsSummary {
  tile_moves: { count: number }
  storms: { count: number }
  interventions: { count: number }
  hospital: { count: number }
  agenda: { count: number }
  activity: Partial<Record<Kind, { count: number }>>
}

const headers = import.meta.server ? useRequestHeaders(['cookie']) : undefined
const load = <T,>(path: string) =>
  $fetch<T>(`/api/logs/${path}`, { credentials: 'include', headers })
const [
  { data: moves, refresh: refreshMoves },
  { data: storms, refresh: refreshStorms },
  { data: slots, refresh: refreshSlots },
  { data: events, refresh: refreshEvents },
  { data: activity, refresh: refreshActivity },
  { data: summary, refresh: refreshSummary },
] = await Promise.all([
  useAsyncData('logs-tile-moves', () => load<TileMove[]>('tile-moves')),
  useAsyncData('logs-storms', () => load<StormLog[]>('storms')),
  useAsyncData('logs-interventions', () => load<SlotLog[]>('interventions')),
  useAsyncData('logs-agenda', () => load<AgendaLog[]>('agenda')),
  useAsyncData('logs-activity', () => load<ActivityLog[]>('activity')),
  useAsyncData('logs-summary', () => load<LogsSummary>('summary')),
])

// Le fil se recharge seul à chaque changement du site.
useLiveRefresh(() => Promise.all([refreshMoves(), refreshStorms(), refreshSlots()]), {
  paths: ['/api/dispatch'],
})
useLiveRefresh(() => refreshEvents(), { paths: ['/api/agenda'] })
useLiveRefresh(() => refreshActivity(), { paths: ['/api/'] })
const toast = useAppToast()

// --- Fil d'activité : une phrase par ligne ---
interface LogLine {
  /** Unique entre tous les types de logs. */
  key: string
  kind: Kind
  at: string
  by: string
  /** « a déplacé », « a créé »… */
  verb: string
  /** Ce qui est concerné, en gras. */
  label: string
  tone: 'accent' | 'danger' | 'warn' | 'info' | 'neutral'
  icon: string
  changes: LogChange[]
  detail?: string
  /** Tempête : les personnes retirées, à déplier. */
  people?: string[]
}

const OFF_DUTY = 'Hors service'
/** Auteur des changements faits tout seuls (le même mot que sur le serveur). */
const AUTOMATIC = 'Automatique'
const ACTIONS = {
  created: { verb: 'a créé', tone: 'accent', icon: 'lucide:plus' },
  updated: { verb: 'a modifié', tone: 'info', icon: 'lucide:pencil' },
  deleted: { verb: 'a supprimé', tone: 'danger', icon: 'lucide:trash-2' },
} as const

const plural = (count: number, word: string) => `${count} ${word}${count > 1 ? 's' : ''}`
const normalize = (text: string) =>
  text
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
const isColor = (value: string | null) => /^#[0-9a-f]{6}$/i.test(value ?? '')

/** « Intervention · Intervention » (anciens logs, titre par défaut) → « Intervention ». */
function slotName(label: string) {
  const [kind, detail] = label.split(' · ')
  return kind && detail?.toLowerCase() === kind.toLowerCase() ? kind : label
}

function moveLine(move: TileMove): LogLine {
  return {
    key: `tuiles-${move.id}`,
    kind: 'tuiles',
    at: move.moved_at,
    by: move.moved_by,
    verb: 'a déplacé',
    label: move.employee_name,
    tone: 'neutral',
    icon: kindOf('tuiles').icon,
    changes: [
      { field: '', from: move.from_label ?? OFF_DUTY, to: move.to_label ?? OFF_DUTY },
    ],
  }
}
function slotLine(log: SlotLog): LogLine {
  const line = { key: `slots-${log.id}`, at: log.logged_at, by: log.logged_by }
  if (log.target === 'hopital') {
    return {
      ...line,
      kind: 'hopital',
      verb: 'a changé le',
      label: 'statut de l’hôpital',
      tone: 'warn',
      icon: kindOf('hopital').icon,
      changes: log.changes.map((change) => ({ ...change, field: '' })),
    }
  }
  return {
    ...line,
    ...ACTIONS[log.action],
    kind: 'interventions',
    label: slotName(log.slot_label),
    changes: log.changes,
  }
}
function stormLine(storm: StormLog): LogLine {
  const removed = storm.deleted_interventions
  return {
    key: `tempetes-${storm.id}`,
    kind: 'tempetes',
    at: storm.triggered_at,
    by: storm.triggered_by ?? AUTOMATIC,
    verb: 'a lancé une',
    label: 'Tempête',
    tone: 'danger',
    icon: kindOf('tempetes').icon,
    changes: [],
    detail: storm.with_interventions
      ? `${plural(removed, 'intervention')} supprimée${removed > 1 ? 's' : ''}`
      : undefined,
    people: storm.people,
  }
}
function eventLine(log: AgendaLog): LogLine {
  return {
    ...ACTIONS[log.action],
    key: `agenda-${log.id}`,
    kind: 'agenda',
    at: log.logged_at,
    by: log.logged_by,
    verb: `${ACTIONS[log.action].verb} l’événement`,
    label: log.event_title,
    changes: log.changes,
    detail: [log.calendar_name, log.period].filter(Boolean).join(' · '),
  }
}
function activityLine(log: ActivityLog): LogLine {
  const style =
    log.action === 'event'
      ? { tone: 'neutral' as const, icon: kindOf(log.kind).icon }
      : ACTIONS[log.action]
  return {
    ...style,
    key: `activity-${log.id}`,
    kind: log.kind,
    at: log.logged_at,
    by: log.logged_by,
    verb: log.verb,
    label: log.label,
    changes: log.changes,
  }
}
const lines = computed(() =>
  [
    ...(moves.value ?? []).map(moveLine),
    ...(slots.value ?? []).map(slotLine),
    ...(storms.value ?? []).map(stormLine),
    ...(events.value ?? []).map(eventLine),
    ...(activity.value ?? []).map(activityLine),
  ].sort((a, b) => Date.parse(b.at) - Date.parse(a.at)),
)

// --- Filtres ---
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
const search = ref('')
const author = ref('')
const now = useNow({ interval: 60_000 })
/** Minuit, à `offset` jours d'aujourd'hui. */
const dayStart = (offset: number) =>
  new Date(
    now.value.getFullYear(),
    now.value.getMonth(),
    now.value.getDate() + offset,
  ).getTime()

/** Début et fin (exclue) de la période ; `null` : toutes les dates. */
const periodRange = computed<[number, number] | null>(() => {
  switch (period.value) {
    case 'hour':
      return [now.value.getTime() - 3_600_000, Infinity]
    case 'today':
      return [dayStart(0), Infinity]
    case 'yesterday':
      return [dayStart(-1), dayStart(0)]
    case 'week':
      return [dayStart(-6), Infinity]
    case 'month':
      return [dayStart(-29), Infinity]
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
const authors = computed(() =>
  [...new Set(lines.value.map((line) => line.by))].sort((a, b) =>
    a.localeCompare(b, 'fr'),
  ),
)
const authorChoices = computed(() => [
  {
    options: [
      { value: '', label: 'Tout le monde' },
      ...authors.value.map((name) => ({ value: name, label: name })),
    ],
  },
])

/** Ce qui est caché : `kind:tuiles` (un type) ou `by:Noah Roos` (une personne). */
type Exclusion = `kind:${Kind}` | `by:${string}`
const excluded = ref<Exclusion[]>([])
const isExcluded = (key: Exclusion) => excluded.value.includes(key)
/** Un type ou un auteur choisi exprès est toujours montré. */
const usesExclusion = (key: Exclusion) =>
  key.startsWith('kind:') ? activeKind.value === 'tout' : !author.value
const activeExclusions = computed(() => excluded.value.filter(usesExclusion))
const exclusionGroups = computed(() =>
  [
    ...GROUPS.map((group) => ({
      label: group.label,
      options: group.kinds.map(({ key, label, icon }) => ({
        value: `kind:${key}` as Exclusion,
        label,
        icon: icon as string,
      })),
    })),
    {
      label: 'Personnes',
      options: authors.value.map((name) => ({
        value: `by:${name}` as Exclusion,
        label: name,
        icon: name === AUTOMATIC ? 'lucide:clock' : 'lucide:user-round',
      })),
    },
  ]
    .map((group) => ({
      ...group,
      options: group.options.filter(
        ({ value }) => usesExclusion(value) && !isExcluded(value),
      ),
    }))
    .filter((group) => group.options.length),
)
const exclusionLabel = (key: Exclusion) =>
  key.startsWith('kind:') ? kindOf(key.slice(5) as Kind).label : key.slice(3)
/** Le menu ajoute à la liste ; il ne garde pas de choix. */
const exclusionChoice = computed<Exclusion | ''>({
  get: () => '',
  set: (key) => {
    if (key && !isExcluded(key)) excluded.value = [...excluded.value, key]
  },
})
function include(key: Exclusion) {
  excluded.value = excluded.value.filter((other) => other !== key)
}

const searchText = (line: LogLine) =>
  normalize(
    [
      line.by,
      line.verb,
      line.label,
      kindOf(line.kind).label,
      line.detail ?? '',
      ...(line.people ?? []),
      ...line.changes.flatMap((c) => [c.field, c.from ?? '', c.to ?? '']),
    ].join(' '),
  )

/** Tous les filtres sauf le type : sert aussi aux compteurs par type. */
const matching = computed(() => {
  const words = normalize(search.value).split(/\s+/).filter(Boolean)
  const range = periodRange.value
  return lines.value.filter((line) => {
    if (author.value ? line.by !== author.value : isExcluded(`by:${line.by}`))
      return false
    const at = Date.parse(line.at)
    if (range && (at < range[0] || at >= range[1])) return false
    if (!words.length) return true
    const text = searchText(line)
    return words.every((word) => text.includes(word))
  })
})
/** « Toute l’activité », sans les types exclus. */
const allKinds = computed(() =>
  matching.value.filter((line) => !isExcluded(`kind:${line.kind}`)),
)
const kindCounts = computed(() => {
  const counts: Record<string, number> = { tout: allKinds.value.length }
  for (const line of matching.value) counts[line.kind] = (counts[line.kind] ?? 0) + 1
  return counts
})
const shown = computed(() =>
  activeKind.value === 'tout'
    ? allKinds.value
    : matching.value.filter((line) => line.kind === activeKind.value),
)
/** Colonne de gauche : tout, puis chaque thème. */
const ALL = { key: 'tout', label: 'Toute l’activité', icon: 'lucide:layers' } as const
const FACETS = [{ label: 'Activité', kinds: [ALL] }, ...GROUPS]
const title = computed(() =>
  activeKind.value === 'tout' ? ALL.label : kindOf(activeKind.value).label,
)
const hasFilters = computed(() =>
  Boolean(
    search.value.trim() || author.value || period.value || activeExclusions.value.length,
  ),
)
function resetFilters() {
  search.value = ''
  author.value = ''
  period.value = ''
  periodDay.value = ''
  excluded.value = []
}

// --- Lignes identiques à la suite (« ×N »), puis par jour ---
interface LogGroup {
  line: LogLine
  count: number
  /** Heure de la plus ancienne ligne du groupe. */
  firstAt: string
}
const GROUP_WINDOW_MS = 60_000
const signature = (line: LogLine) => JSON.stringify({ ...line, key: '', at: '' })
const groups = computed(() => {
  const result: LogGroup[] = []
  for (const line of shown.value) {
    const last = result.at(-1)
    if (
      last &&
      Date.parse(last.firstAt) - Date.parse(line.at) <= GROUP_WINDOW_MS &&
      signature(last.line) === signature(line)
    ) {
      last.count += 1
      last.firstAt = line.at
    } else {
      result.push({ line, count: 1, firstAt: line.at })
    }
  }
  return result
})

/** Lignes affichées, par paquets : la suite au clic. */
const PAGE_SIZE = 100
const limit = ref(PAGE_SIZE)
const feed = useTemplateRef<HTMLElement>('feed')
watch([activeKind, search, author, period, periodDay, excluded], () => {
  limit.value = PAGE_SIZE
  feed.value?.scrollTo({ top: 0 })
})

function dayLabel(start: number) {
  if (start === dayStart(0)) return 'Aujourd’hui'
  if (start === dayStart(-1)) return 'Hier'
  const date = new Date(start)
  return date.toLocaleDateString('fr-FR', {
    weekday: 'long',
    day: 'numeric',
    month: 'long',
    year: date.getFullYear() === now.value.getFullYear() ? undefined : 'numeric',
  })
}
const days = computed(() => {
  const result: { start: number; label: string; groups: LogGroup[] }[] = []
  for (const group of groups.value.slice(0, limit.value)) {
    const start = new Date(group.line.at).setHours(0, 0, 0, 0)
    const last = result.at(-1)
    if (last?.start === start) last.groups.push(group)
    else result.push({ start, label: dayLabel(start), groups: [group] })
  }
  return result
})

const timeOf = (value: string) =>
  new Date(value).toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })
const momentOf = (value: string) =>
  new Date(value).toLocaleString('fr-FR', { dateStyle: 'full', timeStyle: 'medium' })
const momentTitle = ({ line, count, firstAt }: LogGroup) =>
  count > 1 ? `${momentOf(firstAt)} → ${momentOf(line.at)}` : momentOf(line.at)

/** Tempête dont la liste des personnes est dépliée. */
const openKey = ref<string | null>(null)

// --- Effacer les logs d'un type (tout, ou avant un jour) ---
const clearKind = ref<Kind | ''>('')
/** Jour (AAAA-MM-JJ) : on efface ce qui est antérieur à ce jour, à 0 h locale. */
const clearBefore = ref('')
const clearMode = ref<'all' | 'before'>('all')
const clearVisible = ref(false)
const clearing = ref(false)
const clearTotal = computed(() => {
  const counts = summary.value
  if (!counts || !clearKind.value) return 0
  const own: Partial<Record<Kind, number>> = {
    tuiles: counts.tile_moves.count,
    tempetes: counts.storms.count,
    interventions: counts.interventions.count,
    hopital: counts.hospital.count,
    agenda: counts.agenda.count,
  }
  // Les calendriers de l'Agenda sont dans les deux.
  const other = counts.activity[clearKind.value]?.count ?? 0
  return (own[clearKind.value] ?? 0) + other
})

const clearChoices = GROUPS.map((group) => ({
  label: group.label,
  options: group.kinds.map(({ key, label, icon }) => ({ value: key, label, icon })),
}))

function openClear() {
  clearKind.value = activeKind.value === 'tout' ? '' : activeKind.value
  clearMode.value = 'all'
  clearBefore.value = ''
  clearVisible.value = true
  void refreshSummary()
}

async function confirmClear() {
  if (!clearKind.value || (clearMode.value === 'before' && !clearBefore.value)) return
  const before =
    clearMode.value === 'before'
      ? new Date(`${clearBefore.value}T00:00:00`).toISOString()
      : undefined
  clearing.value = true
  try {
    const { deleted } = await $fetch<{ deleted: number }>(
      `/api/logs/${kindOf(clearKind.value).api}`,
      {
        method: 'DELETE',
        credentials: 'include',
        query: before ? { before } : undefined,
      },
    )
    toast.success(
      deleted
        ? `${plural(deleted, 'ligne')} effacée${deleted > 1 ? 's' : ''}.`
        : 'Rien à effacer.',
    )
    clearVisible.value = false
    await Promise.all([
      refreshMoves(),
      refreshStorms(),
      refreshSlots(),
      refreshEvents(),
      refreshActivity(),
      refreshSummary(),
    ])
  } catch (cause) {
    toast.error(apiError(cause, 'Impossible d’effacer les logs.'))
  } finally {
    clearing.value = false
  }
}
</script>

<template>
  <main class="logs-page">
    <aside class="logs-side" aria-label="Types de logs">
      <section class="logs-facet logs-facet--kinds">
        <template v-for="group in FACETS" :key="group.label">
          <h2>{{ group.label }}</h2>
          <div class="logs-facet__list">
            <button
              v-for="tab in group.kinds"
              :key="tab.key"
              type="button"
              :aria-pressed="activeKind === tab.key"
              @click="selectKind(tab.key)"
            >
              <Icon :name="tab.icon" size="15" />
              <span class="logs-facet__label">{{ tab.label }}</span>
              <small v-if="kindCounts[tab.key]">{{ kindCounts[tab.key] }}</small>
            </button>
          </div>
        </template>
      </section>
    </aside>

    <section class="logs-main" aria-labelledby="logs-title">
      <header class="logs-head">
        <div class="logs-head__title">
          <h1 id="logs-title">{{ title }}</h1>
          <span class="logs-count" aria-live="polite">
            {{ plural(shown.length, 'ligne') }}
          </span>
        </div>
        <label class="logs-field logs-field--search">
          <Icon name="lucide:search" size="14" />
          <input
            v-model="search"
            type="search"
            placeholder="Une personne, un lieu, une intervention…"
            aria-label="Rechercher dans les logs"
          />
        </label>
        <button
          type="button"
          class="logs-button logs-button--clear"
          :disabled="!lines.length"
          @click="openClear"
        >
          <Icon name="lucide:trash-2" size="14" /> Effacer…
        </button>
      </header>

      <div class="logs-filters">
        <SelectMenu
          v-model="period"
          label="Période"
          icon="lucide:calendar"
          :groups="[{ options: PERIODS }]"
        />
        <label v-if="period === 'day'" class="logs-field">
          <input v-model="periodDay" type="date" aria-label="Jour à afficher" />
        </label>
        <SelectMenu
          v-model="author"
          label="Auteur"
          icon="lucide:user-round"
          :groups="authorChoices"
        />
        <SelectMenu
          v-if="exclusionGroups.length"
          v-model="exclusionChoice"
          label="Exclure des logs"
          icon="lucide:eye-off"
          placeholder="Exclure…"
          :groups="exclusionGroups"
        />
        <button
          v-for="key in activeExclusions"
          :key="key"
          type="button"
          class="logs-excluded"
          :aria-label="`Ne plus exclure : ${exclusionLabel(key)}`"
          title="Ne plus exclure"
          @click="include(key)"
        >
          <span>{{ exclusionLabel(key) }}</span>
          <Icon name="lucide:x" size="13" />
        </button>
        <button v-if="hasFilters" type="button" class="logs-button" @click="resetFilters">
          <Icon name="lucide:x" size="14" /> Réinitialiser
        </button>
      </div>

      <div ref="feed" class="logs-feed">
        <!-- Jours et heures : ceux du navigateur, pas du serveur. -->
        <ClientOnly>
          <section v-for="day in days" :key="day.start" class="logs-day">
            <h2>{{ day.label }}</h2>
            <ol>
              <li v-for="group in day.groups" :key="group.line.key" class="logs-row">
                <time :datetime="group.line.at" :title="momentTitle(group)">
                  {{ timeOf(group.line.at) }}
                </time>
                <span
                  class="logs-row__icon"
                  :class="`is-${group.line.tone}`"
                  :title="kindOf(group.line.kind).label"
                >
                  <Icon :name="group.line.icon" size="14" />
                </span>
                <div class="logs-row__body">
                  <p v-if="group.line.by === AUTOMATIC">
                    <strong class="is-first">{{ group.line.label }}</strong>
                    <span class="logs-auto">
                      <Icon name="lucide:clock" size="11" /> {{ AUTOMATIC }}
                    </span>
                  </p>
                  <p v-else>
                    <strong>{{ group.line.by }}</strong>
                    {{ group.line.verb }}
                    <strong>{{ group.line.label }}</strong>
                    <span
                      v-if="group.count > 1"
                      class="logs-auto"
                      :title="`${group.count} fois à la suite`"
                    >
                      ×{{ group.count }}
                    </span>
                  </p>
                  <small v-if="group.line.detail">{{ group.line.detail }}</small>
                  <span
                    v-for="(change, index) in group.line.changes"
                    :key="index"
                    class="logs-change"
                  >
                    <small v-if="change.field">{{ change.field }}</small>
                    <template v-for="side in ['from', 'to'] as const" :key="side">
                      <Icon v-if="side === 'to'" name="lucide:arrow-right" size="12" />
                      <span
                        class="logs-place"
                        :class="{ 'is-off': [null, OFF_DUTY].includes(change[side]) }"
                        :title="change[side] ?? undefined"
                      >
                        <span
                          v-if="isColor(change[side])"
                          class="logs-swatch"
                          role="img"
                          :aria-label="change[side] ?? ''"
                          :style="{ background: change[side] ?? undefined }"
                        />
                        <template v-else>{{ change[side] ?? 'vide' }}</template>
                      </span>
                    </template>
                  </span>
                  <button
                    v-if="group.line.people?.length"
                    type="button"
                    class="logs-place logs-more"
                    :aria-expanded="openKey === group.line.key"
                    @click="openKey = openKey === group.line.key ? null : group.line.key"
                  >
                    {{ plural(group.line.people.length, 'personne') }} retirée{{
                      group.line.people.length > 1 ? 's' : ''
                    }}
                    <Icon
                      :name="
                        openKey === group.line.key
                          ? 'lucide:chevron-up'
                          : 'lucide:chevron-down'
                      "
                      size="12"
                    />
                  </button>
                  <p v-if="openKey === group.line.key" class="logs-people">
                    {{ group.line.people?.join(', ') }}
                  </p>
                </div>
              </li>
            </ol>
          </section>

          <div v-if="groups.length > limit" class="logs-next">
            <button type="button" @click="limit += PAGE_SIZE">
              Afficher la suite
              <small>{{ groups.length - limit }}</small>
              <Icon name="lucide:chevron-down" size="14" />
            </button>
          </div>

          <div v-if="!groups.length" class="logs-empty">
            <span class="logs-empty__icon" aria-hidden="true">
              <Icon :name="hasFilters ? 'lucide:search-x' : 'lucide:history'" size="22" />
            </span>
            <strong>{{ hasFilters ? 'Aucun résultat' : 'Rien pour l’instant' }}</strong>
            <p>
              {{
                hasFilters
                  ? 'Aucune ligne ne correspond à ces filtres.'
                  : 'L’activité apparaîtra ici dès qu’il se passera quelque chose.'
              }}
            </p>
          </div>
        </ClientOnly>
      </div>
    </section>

    <ConfirmDialog
      v-model:visible="clearVisible"
      title="Effacer des logs"
      message="Les lignes effacées ne peuvent pas être récupérées."
      confirm-label="Effacer"
      danger
      icon="lucide:trash-2"
      :busy="clearing"
      :close-on-confirm="false"
      :confirm-disabled="!clearKind || (clearMode === 'before' && !clearBefore)"
      @confirm="confirmClear"
    >
      <template #content>
        <div class="logs-clear">
          <p class="logs-clear__label">Type de logs</p>
          <SelectMenu
            v-model="clearKind"
            class="logs-clear__kind"
            label="Type de logs à effacer"
            icon="lucide:layers"
            placeholder="Choisir un type…"
            :groups="clearChoices"
          />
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
                <small>{{
                  clearKind ? plural(clearTotal, 'ligne') : 'Choisissez d’abord un type.'
                }}</small>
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
  display: grid;
  flex: 1;
  grid-template-columns: 236px minmax(0, 1fr);
  min-height: 0;
  overflow: hidden;
  background: var(--dp-bg);
}

.logs-side {
  display: flex;
  flex-direction: column;
  gap: 22px;
  padding: 20px 12px;
  overflow: auto;
  border-right: 1px solid var(--dp-line);
}

.logs-facet h2 {
  margin: 0 0 4px;
  padding: 0 10px;
  color: var(--dp-text-2);
  font-size: 11px;
  font-weight: 600;
}

.logs-facet__list {
  display: grid;
  gap: 1px;
}

.logs-facet__list:not(:last-child) {
  margin-bottom: 16px;
}

.logs-facet button {
  display: flex;
  min-height: 32px;
  align-items: center;
  gap: 9px;
  padding: 0 10px;
  border: 0;
  border-radius: 8px;
  background: transparent;
  color: var(--dp-text-2);
  font: inherit;
  font-size: 12.5px;
  text-align: left;
  white-space: nowrap;
  cursor: pointer;
  transition:
    background 0.12s ease,
    color 0.12s ease;
}

.logs-facet button:hover {
  background: var(--dp-panel-2);
  color: var(--dp-text);
}

.logs-facet button[aria-pressed='true'] {
  background: var(--dp-accent-soft);
  color: var(--dp-text);
  font-weight: 600;
}

.logs-facet button[aria-pressed='true'] .iconify {
  color: var(--dp-accent);
}

.logs-facet__label {
  flex: 1;
}

.logs-facet button small {
  color: var(--dp-text-2);
  font-size: 11px;
  font-weight: 500;
  font-variant-numeric: tabular-nums;
}

.logs-page button:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: -2px;
}

.logs-main {
  display: flex;
  min-width: 0;
  min-height: 0;
  flex-direction: column;
}

.logs-head {
  display: flex;
  flex: none;
  align-items: center;
  gap: 10px;
  padding: 14px 24px;
  border-bottom: 1px solid var(--dp-line);
}

.logs-head__title {
  display: flex;
  align-items: baseline;
  gap: 10px;
  margin-right: auto;
  white-space: nowrap;
}

.logs-head h1 {
  margin: 0;
  color: var(--dp-text);
  font-size: 16px;
  font-weight: 650;
}

.logs-count {
  color: var(--dp-text-2);
  font-size: 12px;
  font-variant-numeric: tabular-nums;
}

.logs-filters {
  display: flex;
  flex: none;
  flex-wrap: wrap;
  gap: 8px;
  padding: 10px 24px;
  border-bottom: 1px solid var(--dp-line);
}

.logs-field {
  display: flex;
  min-height: 34px;
  align-items: center;
  gap: 8px;
  padding: 0 11px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  background: var(--dp-panel);
  color: var(--dp-text-2);
}

.logs-field:focus-within {
  border-color: var(--dp-accent);
}

.logs-field input {
  width: 100%;
  min-width: 0;
  border: 0;
  outline: 0;
  background: transparent;
  color: var(--dp-text);
  font: inherit;
  font-size: 12.5px;
  color-scheme: dark;
}

.logs-field--search {
  width: min(360px, 40vw);
}

.logs-feed {
  flex: 1;
  min-height: 0;
  padding-bottom: 24px;
  overflow: auto;
}

.logs-day h2 {
  position: sticky;
  z-index: 1;
  top: 0;
  margin: 0;
  padding: 14px 24px 8px;
  background: var(--dp-bg);
  color: var(--dp-text);
  font-size: 12.5px;
  font-weight: 650;
}

.logs-day h2::first-letter,
.is-first::first-letter {
  text-transform: uppercase;
}

.logs-day ol {
  margin: 0;
  padding: 0 12px;
  list-style: none;
}

.logs-row {
  position: relative;
  display: grid;
  grid-template-columns: 38px 28px minmax(0, 1fr);
  gap: 12px;
  padding: 7px 12px;
  border-radius: 10px;
  font-size: 13px;
}

.logs-row:hover {
  background: var(--dp-panel);
}

/* Le fil qui relie les lignes d'un même jour. */
.logs-row:not(:last-child)::before {
  position: absolute;
  top: 35px;
  bottom: -7px;
  left: 75px;
  width: 1px;
  background: var(--dp-line);
  content: '';
}

.logs-row time {
  color: var(--dp-text-2);
  font-size: 12px;
  font-variant-numeric: tabular-nums;
  line-height: 28px;
}

.logs-row__icon {
  display: grid;
  width: 28px;
  height: 28px;
  border-radius: 50%;
  background: var(--dp-panel-3);
  color: var(--dp-text-2);
  place-items: center;
}

.logs-row__icon.is-accent {
  background: var(--dp-accent-soft);
  color: var(--dp-accent);
}

.logs-row__icon.is-danger {
  background: var(--dp-danger-soft);
  color: var(--dp-danger);
}

.logs-row__icon.is-warn {
  background: var(--dp-warn-soft);
  color: var(--dp-warn);
}

.logs-row__icon.is-info {
  background: var(--dp-info-soft);
  color: var(--dp-info);
}

.logs-row__body {
  display: flex;
  min-width: 0;
  min-height: 28px;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px 14px;
}

.logs-row__body p {
  margin: 0;
  color: var(--dp-text-2);
  overflow-wrap: anywhere;
}

.logs-row__body strong {
  color: var(--dp-text);
  font-weight: 600;
}

.logs-row__body .is-first {
  display: inline-block;
}

.logs-row__body small {
  color: var(--dp-text-2);
  font-size: 12px;
}

/* « Automatique » ou « ×3 ». */
.logs-auto {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  margin-left: 4px;
  padding: 1px 7px;
  border-radius: 999px;
  background: var(--dp-panel-3);
  color: var(--dp-text);
  font-size: 11px;
  font-variant-numeric: tabular-nums;
}

.logs-change {
  display: inline-flex;
  min-width: 0;
  max-width: 100%;
  align-items: center;
  gap: 6px;
  color: var(--dp-text-2);
}

.logs-change > small,
.logs-change > .iconify {
  flex: none;
}

.logs-place {
  max-width: 260px;
  padding: 2px 8px;
  overflow: hidden;
  border: 1px solid var(--dp-line);
  border-radius: 6px;
  background: var(--dp-panel-2);
  color: var(--dp-text);
  font: inherit;
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.logs-place.is-off {
  border-style: dashed;
  background: transparent;
  color: var(--dp-text-2);
}

.logs-swatch {
  display: block;
  width: 12px;
  height: 12px;
  margin: 2px 0;
  border-radius: 50%;
}

.logs-more {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  cursor: pointer;
}

.logs-more:hover {
  border-color: var(--dp-line-strong);
}

.logs-row__body .logs-people {
  flex-basis: 100%;
  font-size: 12px;
  line-height: 1.6;
}

/* La suite : au milieu d'un trait qui ferme la liste. */
.logs-next {
  display: flex;
  align-items: center;
  gap: 14px;
  padding: 20px 24px 0;
}

.logs-next::before,
.logs-next::after {
  height: 1px;
  flex: 1;
  background: var(--dp-line);
  content: '';
}

.logs-next button {
  display: inline-flex;
  min-height: 36px;
  align-items: center;
  gap: 8px;
  padding: 0 14px 0 16px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  background: var(--dp-panel);
  color: var(--dp-text);
  font: inherit;
  font-size: 12.5px;
  font-weight: 600;
  cursor: pointer;
  transition:
    border-color 0.12s ease,
    background 0.12s ease;
}

.logs-next button:hover {
  border-color: var(--dp-accent-line);
  background: var(--dp-accent-soft);
}

.logs-next small {
  color: var(--dp-text-2);
  font-size: 11.5px;
  font-weight: 500;
  font-variant-numeric: tabular-nums;
}

.logs-excluded {
  display: inline-flex;
  min-height: 34px;
  max-width: 220px;
  align-items: center;
  gap: 7px;
  padding: 0 10px 0 12px;
  border: 1px solid var(--dp-danger-line);
  border-radius: 9px;
  background: var(--dp-danger-soft);
  color: var(--dp-text);
  font: inherit;
  font-size: 12.5px;
  cursor: pointer;
}

.logs-excluded > span:not(.iconify) {
  overflow: hidden;
  text-decoration: line-through;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.logs-excluded:hover {
  border-color: var(--dp-danger);
}

.logs-empty {
  display: grid;
  min-height: 70%;
  align-content: center;
  gap: 6px;
  padding: 48px 24px;
  color: var(--dp-text-2);
  justify-items: center;
  text-align: center;
}

.logs-empty__icon {
  display: grid;
  width: 52px;
  height: 52px;
  margin-bottom: 8px;
  border-radius: 14px;
  background: var(--dp-panel-2);
  place-items: center;
}

.logs-empty strong {
  color: var(--dp-text);
  font-size: 15px;
}

.logs-empty p {
  margin: 0;
  font-size: 13px;
}

.logs-button {
  display: inline-flex;
  min-height: 34px;
  align-items: center;
  gap: 6px;
  padding: 0 12px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  background: var(--dp-panel);
  color: var(--dp-text-2);
  font: inherit;
  font-size: 12px;
  font-weight: 600;
  white-space: nowrap;
  cursor: pointer;
}

.logs-button:hover:not(:disabled) {
  border-color: var(--dp-line-strong);
  color: var(--dp-text);
}

.logs-button--clear:hover:not(:disabled) {
  border-color: var(--dp-danger-line);
  background: var(--dp-danger-soft);
  color: var(--dp-danger);
}

.logs-button:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

@media (width <= 900px) {
  .logs-page {
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: auto minmax(0, 1fr);
  }

  .logs-side {
    gap: 8px;
    padding: 10px 12px;
    border-right: 0;
    border-bottom: 1px solid var(--dp-line);
  }

  .logs-facet h2 {
    display: none;
  }

  .logs-facet--kinds {
    display: flex;
    overflow-x: auto;
    scrollbar-width: none;
  }

  .logs-facet__list {
    display: flex;
    flex: none;
  }

  .logs-facet__list:not(:last-child) {
    margin-bottom: 0;
  }

  .logs-filters {
    padding: 10px 12px;
  }

  .logs-facet button {
    min-height: 36px;
    flex: none;
  }

  .logs-head {
    flex-wrap: wrap;
    padding: 12px;
  }

  .logs-field--search {
    width: 100%;
    order: 1;
  }

  .logs-day h2 {
    padding-inline: 12px;
  }

  .logs-day ol {
    padding: 0;
  }
}

.logs-clear__kind {
  margin-bottom: 8px;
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
</style>
