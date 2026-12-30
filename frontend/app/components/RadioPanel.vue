<script setup lang="ts">
import type { DispatchRadio } from '~/composables/useDispatchStore'
import type { RealtimeAgendaEvent } from '~/composables/useRealtimeData'
import type { Agent } from '~/utils/agent'
import { agentRealName, sortAgentsByGradeAndArrival } from '~/utils/agent'
import { isDirectionRadio, radioStatus, splitRadios } from '~/utils/radios'
import type { RadioStatus } from '~/utils/radios'
import { updateRadio } from '~/composables/useDispatchApi'

const props = defineProps<{
  radios: DispatchRadio[]
  agents: Agent[]
  /** Employés dans la réserve « Hors service BCES » : leurs radios sont verrouillées OFF. */
  pool: Agent[]
}>()

const toast = useAppToast()
const spectator = useSpectator()
// Droit du grade « Affecter les radios ».
const canManageRadios = useDispatchRights().radios
const { agendaEvents, agendaLoaded } = useRealtimeData()
/** Change à minuit : la fenêtre des 7 jours avance toute seule. */
const today = useToday()
const selectedAgendaEvent = ref<RealtimeAgendaEvent | null>(null)
const agendaTimeFormatter = new Intl.DateTimeFormat('fr-FR', {
  hour: '2-digit',
  minute: '2-digit',
})
const agendaDateTimeFormatter = new Intl.DateTimeFormat('fr-FR', {
  weekday: 'long',
  day: 'numeric',
  month: 'long',
  year: 'numeric',
})
const agendaShortDateTimeFormatter = new Intl.DateTimeFormat('fr-FR', {
  weekday: 'short',
  day: 'numeric',
  month: 'short',
})

function openAgendaEvent(event: RealtimeAgendaEvent) {
  selectedAgendaEvent.value = event
}

function closeAgendaEvent() {
  selectedAgendaEvent.value = null
}

function agendaEventTime(event: RealtimeAgendaEvent) {
  const startsAt = new Date(event.starts_at)
  if (!event.ends_at) return agendaTimeFormatter.format(startsAt)

  const endsAt = new Date(event.ends_at)
  const sameDay =
    startsAt.getFullYear() === endsAt.getFullYear() &&
    startsAt.getMonth() === endsAt.getMonth() &&
    startsAt.getDate() === endsAt.getDate()
  if (sameDay) {
    return `${agendaTimeFormatter.format(startsAt)} à ${agendaTimeFormatter.format(endsAt)}`
  }

  const today = new Date()
  today.setHours(0, 0, 0, 0)
  const tomorrow = new Date(today)
  tomorrow.setDate(tomorrow.getDate() + 1)
  if (startsAt < today) {
    return endsAt < tomorrow
      ? `Jusqu’à ${agendaTimeFormatter.format(endsAt)}`
      : 'En cours'
  }
  return `${agendaTimeFormatter.format(startsAt)} → ${agendaShortDateTimeFormatter.format(endsAt)} à ${agendaTimeFormatter.format(endsAt)}`
}

function agendaEventDateRange(event: RealtimeAgendaEvent) {
  const startsAt = new Date(event.starts_at)
  const startDate = agendaDateTimeFormatter.format(startsAt)
  const startTime = agendaTimeFormatter.format(startsAt)
  if (event.all_day) {
    if (
      !event.ends_at ||
      startsAt.toDateString() === new Date(event.ends_at).toDateString()
    ) {
      return `Toute la journée - ${startDate}`
    }
    return `Toute la journée - du ${startDate} au ${agendaDateTimeFormatter.format(new Date(event.ends_at))}`
  }
  if (!event.ends_at) return `${startDate} à ${startTime}`

  const endsAt = new Date(event.ends_at)
  const endDate = agendaDateTimeFormatter.format(endsAt)
  const endTime = agendaTimeFormatter.format(endsAt)
  if (startsAt.toDateString() === endsAt.toDateString()) {
    return `${startDate} de ${startTime} à ${endTime}`
  }
  return `Du ${startDate} à ${startTime} au ${endDate} à ${endTime}`
}

const agendaDays = computed(() => {
  const [year, month, day] = today.value.split('-').map(Number)
  const start = new Date(year!, month! - 1, day!)
  const end = new Date(start)
  end.setDate(end.getDate() + 7)

  const dayKey = (date: Date) =>
    `${date.getFullYear()}-${date.getMonth()}-${date.getDate()}`
  const groups = new Map<
    string,
    { key: string; label: string; events: RealtimeAgendaEvent[] }
  >()
  for (let offset = 0; offset < 7; offset += 1) {
    const date = new Date(start)
    date.setDate(date.getDate() + offset)
    groups.set(dayKey(date), {
      key: dayKey(date),
      label:
        offset === 0
          ? "Aujourd'hui"
          : offset === 1
            ? 'Demain'
            : new Intl.DateTimeFormat('fr-FR', {
                weekday: 'short',
                day: 'numeric',
                month: 'short',
              }).format(date),
      events: [],
    })
  }

  for (const event of agendaEvents.value) {
    const eventStart = new Date(event.starts_at)
    const eventEnd = event.ends_at ? new Date(event.ends_at) : null
    const overlapsWindow = eventEnd
      ? eventStart < end && eventEnd > start
      : eventStart >= start && eventStart < end
    if (!overlapsWindow) continue

    // Un événement qui a commencé avant aujourd'hui mais continue est listé aujourd'hui.
    const displayDate = eventStart < start ? start : eventStart
    groups.get(dayKey(displayDate))?.events.push(event)
  }

  return [...groups.values()]
    .filter((group) => group.events.length > 0)
    .map((group) => ({
      ...group,
      events: group.events.sort(
        (a, b) => Date.parse(a.starts_at) - Date.parse(b.starts_at),
      ),
    }))
})
const agendaEventCount = computed(() =>
  agendaDays.value.reduce((count, day) => count + day.events.length, 0),
)

// --- Menu (porteur ou état) : un seul ouvert, rendu dans <body> pour pouvoir
// dépasser de la case, positionné sous la ligne de la radio (ou au-dessus
// s'il manque de place en bas).

type MenuKind = 'holder' | 'status'
const MENU_MIN_WIDTH = 220
const MENU_MAX_HEIGHT: Record<MenuKind, number> = { holder: 320, status: 170 }
/** Au-delà, la liste des employés a un champ de recherche. */
const SEARCH_FROM = 8
const VIEWPORT_MARGIN = 8

const openMenu = ref<{
  radioId: number
  kind: MenuKind
  style: Record<string, string>
} | null>(null)
const menuEl = ref<HTMLElement | null>(null)
const menuRadio = computed(() =>
  openMenu.value
    ? (props.radios.find((radio) => radio.id === openMenu.value!.radioId) ?? null)
    : null,
)

const isMenuOpen = (radio: DispatchRadio, kind: MenuKind) =>
  openMenu.value?.radioId === radio.id && openMenu.value.kind === kind

function menuStyle(row: HTMLElement, kind: MenuKind): Record<string, string> {
  const rect = row.getBoundingClientRect()
  const width = Math.min(
    Math.max(rect.width, MENU_MIN_WIDTH),
    window.innerWidth - 2 * VIEWPORT_MARGIN,
  )
  const left = Math.max(
    VIEWPORT_MARGIN,
    Math.min(rect.left, window.innerWidth - width - VIEWPORT_MARGIN),
  )
  const spaceBelow = window.innerHeight - rect.bottom - VIEWPORT_MARGIN
  const spaceAbove = rect.top - VIEWPORT_MARGIN
  const above = spaceBelow < MENU_MAX_HEIGHT[kind] && spaceAbove > spaceBelow
  const maxHeight = Math.min(MENU_MAX_HEIGHT[kind], above ? spaceAbove : spaceBelow)
  return {
    left: `${left}px`,
    width: `${width}px`,
    maxHeight: `${maxHeight}px`,
    ...(above
      ? { bottom: `${window.innerHeight - rect.top + 2}px` }
      : { top: `${rect.bottom + 2}px` }),
  }
}

function toggleMenu(radio: DispatchRadio, kind: MenuKind, event: MouseEvent) {
  if (!canManageRadios.value) return
  if (isMenuOpen(radio, kind)) return closeMenu()
  const trigger = event.currentTarget as HTMLElement
  const row = trigger.closest<HTMLElement>('.rp__row')
  if (!row) return
  menuTrigger = trigger
  search.value = ''
  openMenu.value = { radioId: radio.id, kind, style: menuStyle(row, kind) }
  void nextTick(() => {
    // Jamais « Retirer » d'office : un second appui sur Entrée retirerait la radio.
    const first = menuEl.value?.querySelector<HTMLElement>(
      'input, [aria-checked="true"], [data-choice]',
    )
    ;(first ?? menuEl.value)?.focus({ preventScroll: true })
  })
}

const search = ref('')
/** Bouton qui a ouvert le menu : il reprend le focus à la fermeture au clavier. */
let menuTrigger: HTMLElement | null = null

const closeMenu = () => {
  openMenu.value = null
}

function closeAndRefocus() {
  closeMenu()
  menuTrigger?.focus({ preventScroll: true })
}

const menuItems = () => [
  ...(menuEl.value?.querySelectorAll<HTMLElement>('.rp__menu-item:not(:disabled)') ?? []),
]

/** Flèches, Début et Fin parcourent les choix ; Échap ferme, Tab aussi. */
function onMenuKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape' || event.key === 'Tab') {
    event.preventDefault()
    event.stopPropagation()
    return closeAndRefocus()
  }
  const items = menuItems()
  if (!items.length) return
  const inSearch = event.target instanceof HTMLInputElement
  if (inSearch && event.key === 'Enter') {
    event.preventDefault()
    // Entrée ne choisit que s'il n'y a plus de doute.
    const choices = items.filter((item) => item.dataset.choice !== undefined)
    if (choices.length === 1) choices[0]!.click()
    return
  }
  const current = items.indexOf(document.activeElement as HTMLElement)
  let next: number
  if (event.key === 'ArrowDown') next = (current + 1) % items.length
  else if (event.key === 'ArrowUp') next = current <= 0 ? items.length - 1 : current - 1
  else if (event.key === 'Home' && !inSearch) next = 0
  else if (event.key === 'End' && !inSearch) next = items.length - 1
  else return
  event.preventDefault()
  items[next]!.focus()
}

/** Le menu est positionné une fois : on le ferme si la page ou la liste défile. */
function closeOnScroll(event: Event) {
  if (openMenu.value && !menuEl.value?.contains(event.target as Node)) closeMenu()
}

onMounted(() => {
  document.addEventListener('click', closeMenu)
  document.addEventListener('scroll', closeOnScroll, true)
  window.addEventListener('resize', closeMenu)
})

onBeforeUnmount(() => {
  document.removeEventListener('click', closeMenu)
  document.removeEventListener('scroll', closeOnScroll, true)
  window.removeEventListener('resize', closeMenu)
})

const sections = computed(() => {
  const split = splitRadios(props.radios, props.agents)
  const { direction } = split
  // Radios des employés en service (sur le Dispatch, pas « Hors service BCES »)
  // en tête ; le reste garde son ordre. La Direction garde l'ordre des grades.
  const normal = [...split.normal].sort(
    (a, b) => Number(!holderOnDuty(a)) - Number(!holderOnDuty(b)),
  )
  return [
    {
      key: 'direction',
      title: 'Radio Direction',
      icon: 'lucide:radio-tower',
      radios: direction,
      empty: 'Aucune radio direction',
    },
    {
      key: 'normal',
      title: 'Radio',
      icon: 'lucide:radio',
      radios: normal,
      empty: 'Aucune radio',
    },
  ] as const
})

/** Employés actifs sans radio, dans l'ordre de la réserve. */
const agentsWithoutRadio = computed(() => {
  const equipped = new Set(
    props.radios.flatMap((radio) =>
      radio.employee_id === null ? [] : [radio.employee_id],
    ),
  )
  return sortAgentsByGradeAndArrival(
    props.agents.filter((agent) => agent.is_active && !equipped.has(agent.id)),
  )
})

const hasDirectionMembers = computed(() =>
  props.agents.some((agent) => agent.is_active && agent.grade_is_direction),
)

const agentsById = computed(() => new Map(props.agents.map((agent) => [agent.id, agent])))
const inDirection = (radio: DispatchRadio) => isDirectionRadio(radio, agentsById.value)

/** Proposés à l'affectation : une radio Direction ne passe qu'à un autre membre de la Direction. */
const candidatesFor = (radio: DispatchRadio) =>
  inDirection(radio)
    ? agentsWithoutRadio.value.filter((agent) => agent.grade_is_direction)
    : agentsWithoutRadio.value

const { gradeColor } = useGradeColors()
const agentColor = (agent: Agent) =>
  gradeColor(agent.grade_name, agent.grade_color) || 'var(--dp-text-dim)'

const menuCandidates = computed(() =>
  menuRadio.value ? candidatesFor(menuRadio.value) : [],
)
/** Sans accents ni majuscules, pour la recherche. */
const plain = (text: string) => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()
const shownCandidates = computed(() => {
  const words = plain(search.value).split(/\s+/).filter(Boolean)
  return menuCandidates.value.filter((agent) => {
    const text = plain(`${agentRealName(agent, props.agents)} ${agent.grade_name ?? ''}`)
    return words.every((word) => text.includes(word))
  })
})

function noCandidateMessage(radio: DispatchRadio): string {
  if (!inDirection(radio)) return 'Tous les employés actifs ont une radio.'
  return hasDirectionMembers.value
    ? 'Tous les membres de la Direction ont une radio.'
    : 'Aucun membre de la Direction : cochez « Fait partie de la Direction » sur un grade.'
}

const isAssigned = (r: DispatchRadio) => r.employee_id !== null

const poolIds = computed(() => new Set(props.pool.map((agent) => agent.id)))
const employeeInPool = (radio: DispatchRadio) =>
  radio.employee_id !== null && poolIds.value.has(radio.employee_id)
/** Porteur placé sur le Dispatch (pas dans « Hors service BCES »). */
const holderOnDuty = (radio: DispatchRadio) =>
  radio.employee_id !== null && !poolIds.value.has(radio.employee_id)

const STATUS_OPTIONS: {
  value: RadioStatus
  label: string
  icon: string
  hint: string
}[] = [
  { value: 'on', label: 'ON', icon: 'lucide:check', hint: 'Radio allumée' },
  {
    value: 'standby',
    label: 'Indisponible',
    icon: 'lucide:hourglass',
    hint: 'En service, mais injoignable',
  },
  { value: 'off', label: 'OFF', icon: 'lucide:x', hint: 'Radio éteinte' },
]
const statusLabel = (r: DispatchRadio) =>
  STATUS_OPTIONS.find((option) => option.value === radioStatus(r))!.label

/** Message d'erreur renvoyé par l'API (`detail`), sinon le message par défaut. */
function apiError(error: unknown, fallback: string): string {
  const detail = (error as { data?: { detail?: unknown } } | null)?.data?.detail
  return typeof detail === 'string' && detail ? detail : fallback
}

async function setStatus(radio: DispatchRadio, status: RadioStatus) {
  if (openMenu.value) closeAndRefocus()
  if (!canManageRadios.value) return
  if (status === radioStatus(radio)) return
  if (employeeInPool(radio)) {
    toast.warning('Employé hors service BCES : la radio reste éteinte.')
    return
  }
  if (status !== 'off' && !isAssigned(radio)) {
    toast.warning('Affectez la radio à un employé avant de l’allumer.')
    return
  }
  try {
    await updateRadio(radio.id, {
      is_on: status === 'on',
      is_loading: status === 'standby',
    })
  } catch (error) {
    toast.error(apiError(error, 'Mise à jour impossible.'))
  }
}

const doctorOf = (radio: DispatchRadio) =>
  props.agents.find((a) => a.id === radio.employee_id) ?? null

const doctorName = (radio: DispatchRadio) => {
  const d = doctorOf(radio)
  return d ? agentRealName(d, props.agents) : '—'
}

async function setDoctor(radio: DispatchRadio, agentId: number | null) {
  if (openMenu.value) closeAndRefocus()
  if (!canManageRadios.value) return
  if (agentId === radio.employee_id) return
  try {
    await updateRadio(radio.id, { employee_id: agentId })
  } catch (error) {
    toast.error(apiError(error, 'Mise à jour impossible.'))
  }
}
</script>

<template>
  <div class="rp">
    <section
      v-for="section in sections"
      :key="section.key"
      class="rp__group"
      :class="{ 'rp__group--grow': section.key === 'normal' }"
    >
      <header class="rp__head" :class="{ 'rp__head--dir': section.key === 'direction' }">
        <Icon :name="section.icon" size="12" />
        <span>{{ section.title }}</span>
        <span class="rp__count">{{ section.radios.length }}</span>
      </header>
      <div class="rp__rows">
        <div
          v-for="r in section.radios"
          :key="r.id"
          class="rp__row"
          :class="{
            'is-free': !isAssigned(r),
            'is-menu-open': openMenu?.radioId === r.id,
          }"
          :data-status="radioStatus(r)"
        >
          <span class="rp__serial">{{ r.serial || '—' }}</span>
          <div class="rp__doctor" @click.stop>
            <span v-if="!canManageRadios" class="rp__doctor-btn rp__doctor-btn--readonly">
              <span class="rp__doctor-name">{{ doctorName(r) }}</span>
            </span>
            <button
              v-else
              type="button"
              class="rp__doctor-btn"
              aria-haspopup="dialog"
              :aria-expanded="isMenuOpen(r, 'holder')"
              @click="toggleMenu(r, 'holder', $event)"
            >
              <span class="rp__doctor-name">{{ doctorName(r) }}</span>
              <Icon name="lucide:chevron-down" size="11" class="rp__doctor-chevron" />
            </button>
          </div>
          <div class="rp__status" @click.stop>
            <span
              v-if="!canManageRadios"
              class="rp__power rp__power--readonly"
              :data-status="radioStatus(r)"
              :title="`État : ${statusLabel(r)}`"
              :aria-label="`État de la radio : ${statusLabel(r)}`"
            >
              <Icon v-if="radioStatus(r) === 'on'" name="lucide:check" size="11" />
              <Icon v-else-if="radioStatus(r) === 'off'" name="lucide:x" size="11" />
              <Icon v-else name="lucide:hourglass" size="11" />
            </span>
            <button
              v-else
              type="button"
              class="rp__power"
              :data-status="radioStatus(r)"
              :title="
                employeeInPool(r)
                  ? 'Hors service BCES : radio éteinte'
                  : !isAssigned(r)
                    ? 'Radio non attribuée'
                    : `État : ${statusLabel(r)} (double-clic pour l’allumer)`
              "
              :aria-label="`État de la radio : ${statusLabel(r)}`"
              aria-haspopup="menu"
              :aria-expanded="isMenuOpen(r, 'status')"
              :disabled="employeeInPool(r) || !isAssigned(r)"
              @click="toggleMenu(r, 'status', $event)"
              @dblclick="setStatus(r, 'on')"
            >
              <Icon v-if="radioStatus(r) === 'on'" name="lucide:check" size="11" />
              <Icon v-else-if="radioStatus(r) === 'off'" name="lucide:x" size="11" />
              <Icon v-else name="lucide:hourglass" size="11" />
            </button>
          </div>
        </div>
        <div v-if="!section.radios.length" class="rp__empty">
          {{ section.empty }}
        </div>
      </div>
    </section>

    <section v-if="!spectator" class="rp__agenda">
      <header class="rp__head">
        <Icon name="lucide:calendar-days" size="12" />
        <NuxtLink to="/agenda" class="rp__agenda-link">Agenda · 7 jours</NuxtLink>
        <span class="rp__count">{{ agendaEventCount }}</span>
      </header>
      <div class="rp__agenda-events" aria-live="polite">
        <p v-if="!agendaLoaded" class="rp__empty">Connexion à l’agenda…</p>
        <p v-else-if="!agendaDays.length" class="rp__empty">
          Aucun événement cette semaine
        </p>
        <template v-else>
          <section v-for="day in agendaDays" :key="day.key" class="rp__agenda-day">
            <h3>{{ day.label }}</h3>
            <button
              v-for="event in day.events"
              :key="event.id"
              type="button"
              class="rp__agenda-event"
              :title="event.title"
              :aria-label="`Détails de ${event.title}`"
              :style="{ '--event-color': event.color || 'var(--dp-accent)' }"
              @click="openAgendaEvent(event)"
            >
              <span>{{ event.title }}</span>
              <time v-if="!event.all_day">{{ agendaEventTime(event) }}</time>
            </button>
          </section>
        </template>
      </div>
    </section>

    <Teleport to="body">
      <div
        v-if="selectedAgendaEvent"
        class="rp__agenda-detail-overlay"
        @click.self="closeAgendaEvent"
        @keydown.esc="closeAgendaEvent"
      >
        <section
          class="rp__agenda-detail-panel"
          role="dialog"
          aria-modal="true"
          aria-labelledby="agenda-detail-title"
        >
          <header class="rp__agenda-detail-head">
            <div class="rp__agenda-detail-icon">
              <Icon name="lucide:calendar-days" size="18" />
            </div>
            <div class="rp__agenda-detail-heading">
              <h2
                id="agenda-detail-title"
                :title="selectedAgendaEvent.title"
                tabindex="0"
              >
                {{ selectedAgendaEvent.title }}
              </h2>
              <p>Détails de l’événement</p>
            </div>
            <button
              type="button"
              class="rp__agenda-detail-close"
              aria-label="Fermer"
              @click="closeAgendaEvent"
            >
              <Icon name="lucide:x" size="16" />
            </button>
          </header>
          <div class="rp__agenda-detail-body">
            <div class="rp__agenda-detail-time">
              <span class="rp__agenda-detail-label">Date et heure</span>
              <strong>{{ agendaEventDateRange(selectedAgendaEvent) }}</strong>
            </div>
            <div
              v-if="selectedAgendaEvent.location?.trim()"
              class="rp__agenda-detail-description"
            >
              <span class="rp__agenda-detail-label">Lieu</span>
              <p>{{ selectedAgendaEvent.location }}</p>
            </div>
            <div class="rp__agenda-detail-description">
              <span class="rp__agenda-detail-label">Description</span>
              <p>
                {{ selectedAgendaEvent.description?.trim() || 'Aucune description.' }}
              </p>
            </div>
          </div>
          <footer class="rp__agenda-detail-footer">
            <button
              type="button"
              class="rp__agenda-detail-action"
              @click="closeAgendaEvent"
            >
              Fermer
            </button>
          </footer>
        </section>
      </div>
    </Teleport>

    <Teleport to="body">
      <div
        v-if="openMenu && menuRadio && canManageRadios"
        ref="menuEl"
        class="rp__menu"
        tabindex="-1"
        :role="openMenu.kind === 'status' ? 'menu' : 'dialog'"
        :aria-label="
          openMenu.kind === 'status' ? 'État de la radio' : 'Porteur de la radio'
        "
        :style="openMenu.style"
        @click.stop
        @keydown="onMenuKeydown"
      >
        <template v-if="openMenu.kind === 'holder'">
          <div v-if="doctorOf(menuRadio)" class="rp__menu-current">
            <span
              class="rp__menu-dot"
              :style="{ background: agentColor(doctorOf(menuRadio)!) }"
            />
            <span class="rp__menu-name">
              {{ agentRealName(doctorOf(menuRadio)!, agents) }}
            </span>
            <button
              type="button"
              class="rp__menu-item rp__menu-remove"
              @click="setDoctor(menuRadio, null)"
            >
              <Icon name="lucide:user-minus" size="12" /> Retirer
            </button>
          </div>
          <label v-if="menuCandidates.length >= SEARCH_FROM" class="rp__menu-search">
            <Icon name="lucide:search" size="12" />
            <input
              v-model="search"
              type="text"
              placeholder="Rechercher"
              aria-label="Rechercher un employé"
              autocomplete="off"
            />
          </label>
          <p v-if="menuCandidates.length" class="rp__menu-label">
            <span>{{
              inDirection(menuRadio) ? 'Direction sans radio' : 'Sans radio'
            }}</span>
            <span>{{ shownCandidates.length }}</span>
          </p>
          <div v-if="shownCandidates.length" class="rp__menu-list">
            <button
              v-for="a in shownCandidates"
              :key="a.id"
              type="button"
              class="rp__menu-item"
              data-choice
              @click="setDoctor(menuRadio, a.id)"
            >
              <span class="rp__menu-dot" :style="{ background: agentColor(a) }" />
              <span class="rp__menu-name">{{ agentRealName(a, agents) }}</span>
              <span v-if="a.grade_name" class="rp__menu-hint">{{ a.grade_name }}</span>
            </button>
          </div>
          <p v-else class="rp__menu-none">
            {{
              menuCandidates.length
                ? 'Aucun employé trouvé.'
                : noCandidateMessage(menuRadio)
            }}
          </p>
        </template>
        <template v-else>
          <button
            v-for="option in STATUS_OPTIONS"
            :key="option.value"
            type="button"
            class="rp__menu-item rp__menu-status"
            role="menuitemradio"
            :aria-checked="radioStatus(menuRadio) === option.value"
            :data-status="option.value"
            :disabled="
              option.value !== 'off' &&
              (employeeInPool(menuRadio) || !isAssigned(menuRadio))
            "
            @click="setStatus(menuRadio, option.value)"
          >
            <span class="rp__menu-badge"><Icon :name="option.icon" size="12" /></span>
            <span class="rp__menu-text">
              <strong>{{ option.label }}</strong>
              <small>{{ option.hint }}</small>
            </span>
            <Icon
              v-if="radioStatus(menuRadio) === option.value"
              name="lucide:check"
              size="13"
              class="rp__menu-check"
            />
          </button>
          <p v-if="!isAssigned(menuRadio)" class="rp__menu-none">
            Affectez la radio avant de l’allumer.
          </p>
        </template>
      </div>
    </Teleport>
  </div>
</template>

<style scoped>
.rp {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
}

.rp__group {
  display: flex;
  flex-direction: column;
  min-height: 0;
  border-bottom: 1px solid var(--dp-line);
}

.rp__group--grow {
  flex: 1;
  border-bottom: none;
}

.rp__agenda {
  display: flex;
  flex: 0 1 auto;
  flex-direction: column;
  max-height: 200px;
  min-height: 150px;
  border-top: 1px solid var(--dp-line);
}

.rp__agenda-link {
  color: inherit;
  text-decoration: none;
}

.rp__agenda-link:hover {
  color: var(--dp-accent);
}

.rp__agenda-events {
  flex: 0 1 auto;
  min-height: 0;
  overflow-y: auto;
  padding: 3px;
}

.rp__agenda-day h3 {
  margin: 4px 2px 3px;
  color: var(--dp-text-dim);
  font-size: 9px;
  font-weight: 700;
  text-transform: capitalize;
}

.rp__agenda-event {
  display: grid;
  grid-template-columns: minmax(0, 1fr) max-content;
  align-items: center;
  gap: 8px;
  width: 100%;
  margin-bottom: 3px;
  padding: 4px 5px;
  border: 0;
  border-left: 2px solid var(--event-color);
  background: var(--dp-panel-2);
  color: var(--dp-text-2);
  font-size: 10px;
  text-align: left;
  cursor: pointer;
}

.rp__agenda-event:hover,
.rp__agenda-event:focus-visible {
  background: var(--dp-panel-3);
}

.rp__agenda-event:focus-visible {
  outline: 1px solid var(--dp-accent);
  outline-offset: 1px;
}

.rp__agenda-event time {
  flex: 0 0 auto;
  justify-self: end;
  color: var(--dp-text-dim);
  font-family: ui-monospace, monospace;
  font-size: 9px;
  text-align: right;
  white-space: nowrap;
}

.rp__agenda-event span {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.rp__agenda-detail-overlay {
  position: fixed;
  inset: 0;
  z-index: 1000;
  display: grid;
  place-items: center;
  padding: 24px;
  background: rgba(5, 8, 11, 0.72);
  backdrop-filter: blur(8px);
}

.rp__agenda-detail-panel {
  width: min(520px, 94%);
  max-height: 90vh;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  border: 1px solid var(--dp-line-strong);
  border-radius: 16px;
  background: var(--dp-panel);
  color: var(--dp-text);
  box-shadow: 0 24px 80px rgba(0, 0, 0, 0.55);
}

.rp__agenda-detail-head {
  display: flex;
  align-items: center;
  gap: 16px;
  padding: 20px 24px;
  border-bottom: 1px solid var(--dp-line);
  background: var(--dp-panel-2);
}

.rp__agenda-detail-icon {
  display: grid;
  width: 40px;
  height: 40px;
  flex: 0 0 auto;
  place-items: center;
  border: 1px solid var(--dp-accent-line);
  border-radius: 10px;
  background: var(--dp-accent-soft);
  color: var(--dp-accent);
}

.rp__agenda-detail-heading {
  min-width: 0;
  flex: 1;
}

.rp__agenda-detail-heading h2 {
  overflow: hidden;
  margin: 0;
  color: var(--dp-text);
  font-size: 17px;
  font-weight: 700;
  letter-spacing: -0.02em;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.rp__agenda-detail-heading p {
  margin: 3px 0 0;
  color: var(--dp-text-2);
  font-size: 12px;
  line-height: 1.4;
}

.rp__agenda-detail-close {
  display: grid;
  width: 34px;
  height: 34px;
  flex: 0 0 auto;
  place-items: center;
  border: 1px solid var(--dp-line);
  border-radius: 8px;
  background: transparent;
  color: var(--dp-text-2);
  cursor: pointer;
}

.rp__agenda-detail-close:hover {
  border-color: var(--dp-line-strong);
  background: var(--dp-panel-3);
  color: var(--dp-text);
}

.rp__agenda-detail-body {
  display: flex;
  flex-direction: column;
  gap: 18px;
  overflow-y: auto;
  padding: 20px 24px;
}

.rp__agenda-detail-time,
.rp__agenda-detail-description {
  display: flex;
  flex-direction: column;
  gap: 7px;
  margin: 0;
  padding: 14px 16px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  background: var(--dp-panel-2);
}

.rp__agenda-detail-label {
  color: var(--dp-text-2);
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.04em;
  text-transform: uppercase;
}

.rp__agenda-detail-time strong {
  color: var(--dp-accent);
  font-size: 13px;
  font-weight: 650;
  line-height: 1.5;
  text-transform: capitalize;
}

.rp__agenda-detail-description p {
  margin: 0;
  color: var(--dp-text);
  font-size: 13px;
  line-height: 1.55;
  white-space: pre-wrap;
}

.rp__agenda-detail-footer {
  display: flex;
  justify-content: flex-end;
  padding: 14px 24px;
  border-top: 1px solid var(--dp-line);
}

.rp__agenda-detail-action {
  min-height: 36px;
  padding: 0 16px;
  border: 1px solid var(--dp-line);
  border-radius: 8px;
  background: transparent;
  color: var(--dp-text-2);
  font-size: 12px;
  cursor: pointer;
}

.rp__agenda-detail-action:hover {
  background: var(--dp-panel-3);
  color: var(--dp-text);
}

.rp__head {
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

.rp__head--dir {
  color: var(--dp-info);
  box-shadow: inset 3px 0 0 var(--dp-info-soft);
}

.rp__count {
  margin-left: auto;
  color: var(--dp-text-dim);
  font-variant-numeric: tabular-nums;
}

.rp__rows {
  flex: 1;
  overflow-x: hidden;
  overflow-y: auto;
  padding: 2px;
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-height: 0;
}

.rp__row {
  display: grid;
  /* Numéro, porteur, puis l'état à droite comme sur le Google Sheets. */
  grid-template-columns: minmax(52px, 0.9fr) minmax(64px, 1.3fr) 22px;
  align-items: center;
  gap: 3px;
  padding: 3px 4px;
  background: var(--dp-panel-2);
  border: 1px solid var(--dp-line);
  border-radius: 3px;
}

.rp__row:hover {
  border-color: var(--dp-line-strong);
}

/* Radio allumée : toute la ligne se teinte, on la repère d'un coup d'œil. */
.rp__row[data-status='on'] {
  background: color-mix(in srgb, var(--dp-accent) 13%, var(--dp-panel-2));
  border-color: var(--dp-accent-line);
  border-left: 3px solid var(--dp-accent);
}

.rp__row[data-status='on'] .rp__serial,
.rp__row[data-status='on'] .rp__doctor-name {
  color: var(--dp-text);
}

.rp__row[data-status='standby'] {
  background: color-mix(in srgb, var(--dp-warn) 9%, var(--dp-panel-2));
  border-color: var(--dp-warn-line);
  border-left: 3px solid var(--dp-warn);
}

.rp__row[data-status='off'] {
  border-left: 3px solid var(--dp-line-strong);
}

.rp__power {
  width: 20px;
  height: 20px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  background: var(--dp-panel-3);
  color: var(--dp-text-dim);
  border: 1px solid var(--dp-line);
  border-radius: 2px;
  cursor: pointer;
  font-size: 10px;
}

.rp__power:hover:not(:disabled) {
  border-color: var(--dp-line-strong);
}

/* Porteur « Hors service BCES » ou radio non attribuée : la radio reste
   éteinte, rien à choisir. */
.rp__power:disabled {
  opacity: 0.3;
  cursor: not-allowed;
}

.rp__power--readonly {
  cursor: default;
}

.rp__power--readonly:hover {
  border-color: var(--dp-line);
}

.rp__power[data-status='on'] {
  background: var(--dp-accent);
  border-color: var(--dp-accent);
  color: var(--dp-on-accent);
  box-shadow: 0 0 0 2px var(--dp-accent-soft);
}

.rp__power[data-status='standby'] {
  background: var(--dp-warn-soft);
  border-color: var(--dp-warn-line);
  color: var(--dp-warn);
}

.rp__serial {
  padding: 2px 3px;
  color: var(--dp-text-2);
  font-family: ui-monospace, 'SFMono-Regular', monospace;
  font-size: 9.5px;
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* Radio non attribuée : numéro et tiret en retrait. */
.rp__row.is-free .rp__serial,
.rp__row.is-free .rp__doctor-name {
  color: var(--dp-text-dim);
  opacity: 0.6;
}

.rp__status {
  display: flex;
  justify-content: flex-end;
}

.rp__doctor {
  min-width: 0;
}

.rp__doctor-btn {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 4px;
  width: 100%;
  padding: 2px 4px;
  background: transparent;
  border: 1px solid transparent;
  border-radius: 2px;
  color: var(--dp-text-2);
  font-size: 10px;
  font-weight: 600;
  cursor: pointer;
  min-width: 0;
}

.rp__doctor-btn:hover {
  background: var(--dp-panel-3);
  border-color: var(--dp-line-strong);
  color: var(--dp-text);
}

.rp__doctor-btn--readonly {
  cursor: default;
}

.rp__doctor-btn--readonly:hover {
  background: transparent;
  border-color: transparent;
  color: var(--dp-text-2);
}

.rp__doctor-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* La flèche ne sort qu'au survol ou au clavier : la liste reste lisible. */
.rp__doctor-chevron {
  flex: none;
  color: var(--dp-text-dim);
  opacity: 0;
}
.rp__doctor-btn:hover .rp__doctor-chevron,
.rp__doctor-btn:focus-visible .rp__doctor-chevron,
.rp__doctor-btn[aria-expanded='true'] .rp__doctor-chevron {
  opacity: 1;
}

/* Radio dont le menu est ouvert : on voit laquelle on modifie. */
.rp__row.is-menu-open {
  outline: 1px solid var(--dp-accent);
  outline-offset: -1px;
}

/* Rendu dans <body> : position et taille calculées depuis la ligne (menuStyle). */
.rp__menu {
  position: fixed;
  z-index: 1000;
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 4px;
  background: var(--dp-panel-3);
  border: 1px solid var(--dp-line-strong);
  border-radius: 6px;
  box-shadow: 0 12px 30px rgba(0, 0, 0, 0.45);
  color: var(--dp-text);
  font-size: 12px;
  outline: none;
  overflow: hidden auto;
}

.rp__menu-list {
  display: flex;
  flex: 1 1 auto;
  flex-direction: column;
  min-height: 60px;
  overflow: hidden auto;
  overscroll-behavior: contain;
  scrollbar-width: thin;
}

.rp__menu-item {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  min-height: 30px;
  padding: 4px 8px;
  background: transparent;
  border: none;
  border-radius: 4px;
  color: var(--dp-text);
  font-size: 12px;
  font-weight: 600;
  text-align: left;
  cursor: pointer;
}

.rp__menu-item:hover:not(:disabled),
.rp__menu-item:focus-visible {
  background: color-mix(in srgb, var(--dp-text) 9%, transparent);
}

.rp__menu-item:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: -2px;
}

.rp__menu-item:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}

.rp__menu-dot {
  flex: none;
  width: 8px;
  height: 8px;
  border-radius: 50%;
}

.rp__menu-name {
  flex: 1 1 auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.rp__menu-hint {
  flex: 0 1 auto;
  min-width: 0;
  max-width: 50%;
  overflow: hidden;
  color: var(--dp-text-dim);
  font-size: 10.5px;
  font-weight: 500;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.rp__menu-current {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  padding: 3px 3px 3px 8px;
  background: var(--dp-panel-2);
  border-radius: 4px;
  font-weight: 600;
}

.rp__menu-remove {
  gap: 5px;
  min-height: 26px;
  color: var(--dp-text-2);
  font-size: 11px;
}

.rp__menu-search {
  display: flex;
  flex: none;
  align-items: center;
  gap: 7px;
  height: 30px;
  padding: 0 8px;
  background: var(--dp-panel-2);
  border: 1px solid var(--dp-line);
  border-radius: 4px;
  color: var(--dp-text-dim);
}

.rp__menu-search:focus-within {
  border-color: var(--dp-accent);
}

.rp__menu-search input {
  flex: 1;
  min-width: 0;
  background: transparent;
  border: none;
  outline: none;
  color: var(--dp-text);
  font-size: 12px;
}

.rp__menu-label {
  display: flex;
  flex: none;
  justify-content: space-between;
  margin: 0;
  padding: 6px 8px 3px;
  color: var(--dp-text-dim);
  font-size: 10.5px;
  font-weight: 600;
}

.rp__menu-none {
  margin: 0;
  padding: 7px 8px;
  color: var(--dp-text-dim);
  font-size: 11px;
  line-height: 1.4;
}

/* États : pastille, nom et explication à gauche, coche sur l'état actuel. */
.rp__menu-status {
  --status: var(--dp-text-2);
  gap: 10px;
  min-height: 42px;
}
.rp__menu-status[data-status='on'] {
  --status: var(--dp-accent);
}
.rp__menu-status[data-status='standby'] {
  --status: var(--dp-warn);
}

.rp__menu-status[aria-checked='true'] {
  background: color-mix(in srgb, var(--status) 14%, transparent);
}

.rp__menu-badge {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  background: color-mix(in srgb, var(--status) 18%, transparent);
  border-radius: 4px;
  color: var(--status);
}

.rp__menu-text {
  display: grid;
  flex: 1;
  min-width: 0;
  line-height: 1.3;
}

.rp__menu-text small {
  color: var(--dp-text-dim);
  font-size: 10.5px;
  font-weight: 500;
}

.rp__menu-check {
  flex: none;
  color: var(--status);
}

.rp__empty {
  padding: 12px;
  text-align: center;
  color: var(--dp-text-dim);
  font-size: 10px;
  font-style: italic;
}
</style>
