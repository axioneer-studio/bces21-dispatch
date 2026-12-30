<script setup lang="ts">
import type { AgendaCalendar, AgendaEvent } from '~/types/agenda'

/**
 * Agenda du téléphone, comme une appli de calendrier : le mois (ou la semaine)
 * avec des points de couleur, et dessous les événements du jour choisi. On glisse
 * de côté pour changer de mois, vers le haut ou le bas pour replier le mois.
 * Les données, les fiches et le formulaire restent dans la page Agenda.
 */
const props = defineProps<{
  eventsFor: (date: Date) => AgendaEvent[]
  /** Jours à venir qui ont des événements (affichage « Planning »). */
  upcoming: { date: Date; events: AgendaEvent[] }[]
  relativeDay: (date: Date) => string
  todayKey: string
  calendars: AgendaCalendar[]
  hiddenCalendars: number[]
  canManageEvents: boolean
  canManageCalendars: boolean
  loading: boolean
  error: string
  authRequired: boolean
}>()
const emit = defineEmits<{
  open: [event: AgendaEvent]
  create: [date: Date]
  retry: []
  toggleCalendar: [id: number]
  editCalendar: [item?: AgendaCalendar]
  deleteCalendar: [item: AgendaCalendar]
}>()

/** Jour choisi. */
const cursor = defineModel<Date>({ required: true })
const birthdays = defineModel<boolean>('birthdays', { required: true })

const mode = ref<'calendar' | 'list'>('calendar')
const collapsed = ref(false)
const pickerOpen = ref(false)
const pickerYear = ref(cursor.value.getFullYear())
const filtersOpen = ref(false)

const WEEKDAYS = ['L', 'M', 'M', 'J', 'V', 'S', 'D']
const MONTHS = Array.from({ length: 12 }, (_, month) =>
  new Intl.DateTimeFormat('fr-FR', { month: 'short' }).format(new Date(2026, month, 1)),
)
const monthName = new Intl.DateTimeFormat('fr-FR', { month: 'long' })
/** « Vendredi 8 janvier », avec l'année si ce n'est pas la nôtre. */
function dayName(date: Date) {
  const text = date.toLocaleDateString('fr-FR', {
    weekday: 'long',
    day: 'numeric',
    month: 'long',
    year: date.getFullYear() === new Date().getFullYear() ? undefined : 'numeric',
  })
  return capitalize(text)
}
const capitalize = (text: string) => text.charAt(0).toUpperCase() + text.slice(1)

const keyOf = (date: Date) =>
  [date.getFullYear(), date.getMonth() + 1, date.getDate()]
    .map((part) => String(part).padStart(2, '0'))
    .join('-')
const addDays = (date: Date, days: number) =>
  new Date(date.getFullYear(), date.getMonth(), date.getDate() + days)
const weekStart = (date: Date) => addDays(date, -((date.getDay() + 6) % 7))

const selectedKey = computed(() => keyOf(cursor.value))
const selectedEvents = computed(() => props.eventsFor(cursor.value))
const hasFilter = computed(() => props.hiddenCalendars.length > 0 || !birthdays.value)

function selectToday() {
  cursor.value = new Date()
  pickerOpen.value = false
  mode.value = 'calendar'
}

/** Mois affiché : aujourd'hui s'il en fait partie, sinon le 1er. */
function monthDay(year: number, month: number) {
  const now = new Date()
  const first = new Date(year, month, 1)
  return first.getFullYear() === now.getFullYear() && first.getMonth() === now.getMonth()
    ? now
    : first
}

// --- Mois précédent, affiché et suivant côte à côte ---

interface DayCell {
  date: Date
  key: string
  outside: boolean
  colors: string[]
  count: number
}
/** Période affichée, décalée de -1, 0 ou +1 (mois, ou semaine une fois replié). */
function shifted(offset: number) {
  const date = cursor.value
  if (!offset) return date
  return collapsed.value
    ? addDays(date, offset * 7)
    : monthDay(date.getFullYear(), date.getMonth() + offset)
}
const panes = computed(() =>
  [-1, 0, 1].map((offset) => {
    const base = shifted(offset)
    const start = weekStart(
      collapsed.value ? base : new Date(base.getFullYear(), base.getMonth(), 1),
    )
    // Toujours 6 semaines : la hauteur ne saute pas d'un mois à l'autre.
    const days = Array.from({ length: collapsed.value ? 7 : 42 }, (_, index): DayCell => {
      const date = addDays(start, index)
      const events = props.eventsFor(date)
      return {
        date,
        key: keyOf(date),
        outside: !collapsed.value && date.getMonth() !== base.getMonth(),
        colors: [...new Set(events.map((event) => event.color || '#58ad7b'))].slice(0, 3),
        count: events.length,
      }
    })
    return { offset, days }
  }),
)

const dayLabel = (day: DayCell) =>
  day.count
    ? `${dayName(day.date)}, ${day.count} événement${day.count > 1 ? 's' : ''}`
    : dayName(day.date)

// --- Glisser : de côté pour changer de période, en hauteur pour replier ---

const viewport = ref<HTMLElement | null>(null)
const dragX = ref(0)
const animating = ref(false)
let start: { x: number; y: number; axis: 'x' | 'y' | null } | null = null
/** Un glissement ne doit pas choisir le jour sous le doigt. */
let dragged = false
let settle: ReturnType<typeof setTimeout> | undefined

function onPointerDown(event: PointerEvent) {
  if (animating.value || !event.isPrimary) return
  start = { x: event.clientX, y: event.clientY, axis: null }
  dragged = false
}
function onPointerMove(event: PointerEvent) {
  if (!start) return
  const dx = event.clientX - start.x
  const dy = event.clientY - start.y
  if (!start.axis) {
    if (Math.hypot(dx, dy) < 8) return
    start.axis = Math.abs(dx) > Math.abs(dy) ? 'x' : 'y'
    dragged = true
    viewport.value?.setPointerCapture(event.pointerId)
  }
  if (start.axis === 'x') dragX.value = dx
}
function onPointerUp(event: PointerEvent) {
  if (!start) return
  const { axis, x, y } = start
  start = null
  if (axis === 'y') {
    const dy = event.clientY - y
    if (Math.abs(dy) > 30) collapsed.value = dy < 0
  } else if (axis === 'x') {
    const dx = event.clientX - x
    slide(Math.abs(dx) > 50 ? (dx < 0 ? 1 : -1) : 0)
  }
}
function onPointerCancel() {
  if (start?.axis === 'x') slide(0)
  start = null
}

/** Termine le mouvement, puis change vraiment de période. */
function slide(step: number) {
  const width = viewport.value?.clientWidth ?? 0
  const target = shifted(step)
  animating.value = true
  dragX.value = -step * width
  clearTimeout(settle)
  settle = setTimeout(() => {
    animating.value = false
    dragX.value = 0
    if (step) cursor.value = target
  }, 220)
}
onBeforeUnmount(() => clearTimeout(settle))

function selectDay(day: DayCell) {
  if (dragged) {
    dragged = false
    return
  }
  cursor.value = day.date
}

function togglePicker() {
  pickerYear.value = cursor.value.getFullYear()
  pickerOpen.value = !pickerOpen.value
}
function pickMonth(month: number) {
  cursor.value = monthDay(pickerYear.value, month)
  pickerOpen.value = false
  mode.value = 'calendar'
}

/** Heures d'un événement sur deux lignes, comme dans une appli de calendrier. */
function times(event: AgendaEvent, date: Date) {
  if (event.all_day) return ['Journée']
  const hour = (value: string) =>
    new Date(value).toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })
  const startsToday = keyOf(new Date(event.starts_at)) === keyOf(date)
  if (!event.ends_at) return [hour(event.starts_at)]
  const endsToday = keyOf(new Date(event.ends_at)) === keyOf(date)
  if (startsToday && endsToday) return [hour(event.starts_at), hour(event.ends_at)]
  if (startsToday) return [hour(event.starts_at), 'à suivre']
  return endsToday ? ['Jusqu’à', hour(event.ends_at)] : ['Journée']
}

/** « Planning » : les jours à venir ; sinon le jour choisi. */
const groups = computed(() =>
  mode.value === 'list'
    ? props.upcoming
    : [{ date: cursor.value, events: selectedEvents.value }],
)
const listEl = ref<HTMLElement | null>(null)
watch([selectedKey, mode], () => listEl.value?.scrollTo({ top: 0 }))
</script>

<template>
  <div class="ap">
    <header class="ap__head">
      <button
        type="button"
        class="ap__title"
        :aria-expanded="pickerOpen"
        aria-label="Choisir un mois"
        @click="togglePicker"
      >
        <strong v-if="mode === 'list'">À venir</strong>
        <template v-else>
          <strong>{{ capitalize(monthName.format(cursor)) }}</strong>
          <span>{{ cursor.getFullYear() }}</span>
        </template>
        <Icon
          name="lucide:chevron-down"
          size="18"
          class="ap__caret"
          :class="{ 'is-open': pickerOpen }"
        />
      </button>
      <span v-if="loading" class="ap__loading" role="status" aria-label="Chargement" />
      <button type="button" class="ap__today" @click="selectToday">Aujourd’hui</button>
      <button
        type="button"
        class="ap__icon"
        :class="{ 'is-on': hasFilter }"
        aria-label="Choisir les agendas affichés"
        @click="filtersOpen = true"
      >
        <Icon name="lucide:list-filter" size="19" />
      </button>
    </header>

    <section v-if="pickerOpen" class="ap__picker" aria-label="Choisir un mois">
      <div class="ap__picker-year">
        <button type="button" aria-label="Année précédente" @click="pickerYear--">
          <Icon name="lucide:chevron-left" size="20" />
        </button>
        <strong>{{ pickerYear }}</strong>
        <button type="button" aria-label="Année suivante" @click="pickerYear++">
          <Icon name="lucide:chevron-right" size="20" />
        </button>
      </div>
      <div class="ap__picker-months">
        <button
          v-for="(name, month) in MONTHS"
          :key="name"
          type="button"
          :class="{
            'is-on': month === cursor.getMonth() && pickerYear === cursor.getFullYear(),
          }"
          @click="pickMonth(month)"
        >
          {{ name }}
        </button>
      </div>
    </section>

    <div class="ap__modes" role="group" aria-label="Affichage">
      <button
        type="button"
        :aria-pressed="mode === 'calendar'"
        @click="mode = 'calendar'"
      >
        Calendrier
      </button>
      <button type="button" :aria-pressed="mode === 'list'" @click="mode = 'list'">
        Planning
      </button>
    </div>

    <section v-if="mode === 'calendar'" class="ap__calendar" aria-label="Calendrier">
      <div class="ap__weekdays" aria-hidden="true">
        <span v-for="(name, index) in WEEKDAYS" :key="index">{{ name }}</span>
      </div>
      <div
        ref="viewport"
        class="ap__viewport"
        @pointerdown="onPointerDown"
        @pointermove="onPointerMove"
        @pointerup="onPointerUp"
        @pointercancel="onPointerCancel"
      >
        <div
          class="ap__track"
          :class="{ 'is-animating': animating }"
          :style="{ transform: `translateX(calc(-100% / 3 + ${dragX}px))` }"
        >
          <div
            v-for="pane in panes"
            :key="pane.offset"
            class="ap__pane"
            :inert="pane.offset !== 0"
          >
            <button
              v-for="day in pane.days"
              :key="day.key"
              type="button"
              class="ap__day"
              :class="{
                'is-outside': day.outside,
                'is-today': day.key === todayKey,
                'is-selected': pane.offset === 0 && day.key === selectedKey,
              }"
              :aria-label="dayLabel(day)"
              :aria-pressed="day.key === selectedKey"
              @click="selectDay(day)"
            >
              <span>{{ day.date.getDate() }}</span>
              <i aria-hidden="true">
                <b v-for="color in day.colors" :key="color" :style="{ color }" />
              </i>
            </button>
          </div>
        </div>
      </div>
      <button
        type="button"
        class="ap__handle"
        :aria-label="collapsed ? 'Afficher le mois entier' : 'Afficher une semaine'"
        @click="collapsed = !collapsed"
      >
        <span />
      </button>
    </section>

    <div ref="listEl" class="ap__list">
      <div v-if="error" class="ap__empty" role="alert">
        <Icon
          :name="authRequired ? 'lucide:lock-keyhole' : 'lucide:cloud-off'"
          size="26"
        />
        <p>{{ error }}</p>
        <NuxtLink v-if="authRequired" to="/" class="ap__action">Se connecter</NuxtLink>
        <button v-else type="button" class="ap__action" @click="emit('retry')">
          Réessayer
        </button>
      </div>
      <template v-else>
        <section v-for="group in groups" :key="keyOf(group.date)" class="ap__group">
          <h2 :class="{ 'is-today': keyOf(group.date) === todayKey }">
            {{ dayName(group.date) }}
            <small v-if="keyOf(group.date) >= todayKey">{{
              relativeDay(group.date)
            }}</small>
          </h2>
          <button
            v-for="event in group.events"
            :key="event.id"
            type="button"
            class="ap__event"
            :style="{ '--event-color': event.color || '#58ad7b' }"
            @click="emit('open', event)"
          >
            <span class="ap__event-time">
              <span v-for="(line, index) in times(event, group.date)" :key="index">{{
                line
              }}</span>
            </span>
            <span class="ap__event-body">
              <strong>
                <Icon v-if="event.is_automatic" name="lucide:cake" size="15" />
                {{ event.title }}
              </strong>
              <small v-if="event.location?.trim()">
                <Icon name="lucide:map-pin" size="13" /> {{ event.location }}
              </small>
            </span>
          </button>
          <p v-if="!group.events.length && !loading" class="ap__none">
            Aucun événement ce jour-là.
          </p>
        </section>
        <div v-if="mode === 'list' && !groups.length && !loading" class="ap__empty">
          <Icon name="lucide:calendar-heart" size="26" />
          <p>Aucun événement à venir.</p>
        </div>
      </template>
    </div>

    <button
      v-if="canManageEvents"
      type="button"
      class="ap__add"
      aria-label="Créer un événement"
      @click="emit('create', mode === 'list' ? new Date() : cursor)"
    >
      <Icon name="lucide:plus" size="27" />
    </button>

    <Transition name="ap-sheet">
      <div v-if="filtersOpen" class="ap__sheet" @click.self="filtersOpen = false">
        <section role="dialog" aria-modal="true" aria-labelledby="ap-filters-title">
          <header>
            <h2 id="ap-filters-title">Agendas affichés</h2>
            <button type="button" class="ap__action" @click="filtersOpen = false">
              OK
            </button>
          </header>
          <div
            v-for="item in calendars"
            :key="item.id"
            class="ap__filter"
            :style="{ '--cal-color': item.color }"
          >
            <label>
              <input
                type="checkbox"
                :checked="!hiddenCalendars.includes(item.id)"
                @change="emit('toggleCalendar', item.id)"
              />
              <span>{{ item.name }}</span>
            </label>
            <template v-if="canManageCalendars">
              <button
                type="button"
                class="ap__icon"
                :aria-label="`Modifier l’agenda ${item.name}`"
                @click="emit('editCalendar', item)"
              >
                <Icon name="lucide:pencil" size="16" />
              </button>
              <button
                v-if="!item.is_leave && calendars.length > 1"
                type="button"
                class="ap__icon"
                :aria-label="`Supprimer l’agenda ${item.name}`"
                @click="emit('deleteCalendar', item)"
              >
                <Icon name="lucide:trash-2" size="16" />
              </button>
            </template>
          </div>
          <div class="ap__filter" style="--cal-color: #d69e38">
            <label>
              <input v-model="birthdays" type="checkbox" />
              <span>Anniversaires</span>
            </label>
          </div>
          <button
            v-if="canManageCalendars"
            type="button"
            class="ap__new-calendar"
            @click="emit('editCalendar')"
          >
            <Icon name="lucide:plus" size="17" /> Ajouter un agenda
          </button>
        </section>
      </div>
    </Transition>
  </div>
</template>

<style scoped>
.ap {
  position: relative;
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 0;
  padding: 0 env(safe-area-inset-right) 0 env(safe-area-inset-left);
  color: var(--dp-text);
  background: var(--dp-bg);
}
.ap button {
  -webkit-user-select: none;
  user-select: none;
}
.ap button:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: -2px;
}

/* En-tête : mois affiché, aujourd'hui, agendas. */
.ap__head {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  padding: 8px 10px 4px 16px;
}
.ap__title {
  display: flex;
  align-items: baseline;
  gap: 7px;
  min-width: 0;
  min-height: 44px;
  margin-right: auto;
  padding: 0;
  font-size: 23px;
  letter-spacing: -0.02em;
  line-height: 44px;
}
.ap__title strong {
  font-weight: 750;
}
.ap__title span:not(.iconify) {
  color: var(--dp-text-2);
  font-weight: 450;
}
.ap__caret {
  align-self: center;
  color: var(--dp-accent);
  transition: transform 0.2s;
}
.ap__caret.is-open {
  transform: rotate(180deg);
}
.ap__today {
  flex: none;
  min-height: 36px;
  padding: 0 12px;
  border-radius: 999px;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
  font-size: 13.5px;
  font-weight: 650;
}
.ap__icon {
  display: grid;
  flex: none;
  width: 42px;
  height: 42px;
  place-items: center;
  border-radius: 50%;
  color: var(--dp-text-2);
}
.ap__icon.is-on {
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.ap__loading {
  width: 16px;
  height: 16px;
  flex: none;
  border: 2px solid var(--dp-line-strong);
  border-top-color: var(--dp-accent);
  border-radius: 50%;
  animation: ap-spin 0.8s linear infinite;
}
@keyframes ap-spin {
  to {
    transform: rotate(360deg);
  }
}

/* Choix rapide d'un mois. */
.ap__picker {
  flex: none;
  padding: 4px 16px 12px;
}
.ap__picker-year {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 17px;
}
.ap__picker-year button {
  display: grid;
  width: 44px;
  height: 44px;
  place-items: center;
  color: var(--dp-accent);
}
.ap__picker-months {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 6px;
}
.ap__picker-months button {
  min-height: 42px;
  border-radius: 11px;
  background: var(--dp-panel);
  font-size: 14px;
  font-weight: 600;
}
.ap__picker-months button.is-on {
  color: var(--dp-on-accent);
  background: var(--dp-accent);
}

.ap__modes {
  display: grid;
  flex: none;
  grid-template-columns: 1fr 1fr;
  margin: 2px 16px 10px;
  padding: 3px;
  border-radius: 11px;
  background: var(--dp-panel-2);
}
.ap__modes button {
  min-height: 34px;
  border-radius: 9px;
  color: var(--dp-text-2);
  font-size: 13.5px;
  font-weight: 600;
}
.ap__modes button[aria-pressed='true'] {
  color: var(--dp-text);
  background: var(--dp-bg);
  box-shadow: 0 1px 4px rgb(0 0 0 / 0.3);
}

/* Mois. */
.ap__calendar {
  flex: none;
  border-bottom: 1px solid var(--dp-line);
}
.ap__weekdays,
.ap__pane {
  display: grid;
  grid-template-columns: repeat(7, 1fr);
  padding: 0 8px;
}
.ap__weekdays span {
  padding-bottom: 4px;
  color: var(--dp-text-dim);
  font-size: 12px;
  font-weight: 600;
  text-align: center;
}
.ap__viewport {
  overflow: hidden;
  /* Les gestes sont gérés ici : de côté et en hauteur. */
  touch-action: none;
}
.ap__track {
  display: grid;
  width: 300%;
  grid-template-columns: repeat(3, 1fr);
}
.ap__track.is-animating {
  transition: transform 0.22s ease-out;
}
.ap__day {
  display: flex;
  flex-direction: column;
  align-items: center;
  height: 46px;
  padding: 1px 0 0;
}
.ap__day > span {
  display: grid;
  width: 34px;
  height: 34px;
  place-items: center;
  border-radius: 50%;
  font-size: 17px;
  font-variant-numeric: tabular-nums;
}
.ap__day.is-outside > span {
  color: var(--dp-text-dim);
  opacity: 0.6;
}
.ap__day.is-outside > i {
  opacity: 0.4;
}
.ap__day.is-today > span {
  color: var(--dp-accent);
  font-weight: 750;
}
.ap__day.is-selected > span {
  color: var(--dp-bg);
  background: var(--dp-text);
  font-weight: 700;
}
.ap__day.is-selected.is-today > span {
  color: var(--dp-on-accent);
  background: var(--dp-accent);
}
.ap__day > i {
  display: flex;
  gap: 3px;
  height: 6px;
  margin-top: 2px;
}
.ap__day b {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: currentColor;
}
.ap__handle {
  display: grid;
  width: 100%;
  height: 22px;
  place-items: center;
}
.ap__handle span {
  width: 38px;
  height: 4px;
  border-radius: 4px;
  background: var(--dp-line-strong);
}

/* Événements. */
.ap__list {
  flex: 1;
  min-height: 0;
  padding: 0 16px 88px; /* La place du bouton +. */
  overflow-y: auto;
  overscroll-behavior: contain;
  -webkit-overflow-scrolling: touch;
}
.ap__group h2 {
  position: sticky;
  z-index: 1;
  top: 0;
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 10px;
  padding: 13px 0 9px;
  background: var(--dp-bg);
  color: var(--dp-text);
  font-size: 15px;
  font-weight: 700;
}
.ap__group h2 small {
  color: var(--dp-text-dim);
  font-size: 12.5px;
  font-weight: 550;
}
.ap__group h2.is-today,
.ap__group h2.is-today small {
  color: var(--dp-accent);
}
.ap__event {
  display: flex;
  width: 100%;
  min-height: 58px;
  align-items: stretch;
  margin-bottom: 8px;
  padding: 10px 12px 10px 0;
  border-radius: 13px;
  background: var(--dp-panel);
  text-align: left;
}
.ap__event:active {
  background: var(--dp-panel-2);
}
.ap__event-time {
  display: flex;
  width: 72px;
  flex: none;
  flex-direction: column;
  justify-content: center;
  gap: 2px;
  font-size: 13.5px;
  font-variant-numeric: tabular-nums;
  text-align: center;
}
.ap__event-time span:first-child {
  font-weight: 650;
}
.ap__event-time span + span {
  color: var(--dp-text-dim);
}
.ap__event-body {
  display: flex;
  flex: 1;
  min-width: 0;
  flex-direction: column;
  justify-content: center;
  gap: 3px;
  padding-left: 12px;
  border-left: 4px solid var(--event-color);
}
.ap__event-body strong {
  font-size: 15.5px;
  font-weight: 650;
  line-height: 1.3;
  overflow-wrap: anywhere;
}
.ap__event-body strong .iconify {
  color: var(--event-color);
  vertical-align: -2px;
}
.ap__event-body small {
  overflow: hidden;
  color: var(--dp-text-2);
  font-size: 13px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.ap__event-body small .iconify {
  vertical-align: -2px;
}
.ap__none {
  padding: 14px 0;
  color: var(--dp-text-dim);
  font-size: 14.5px;
}
.ap__empty {
  display: grid;
  justify-items: center;
  gap: 10px;
  padding: 44px 0;
  color: var(--dp-text-dim);
  font-size: 14.5px;
  text-align: center;
}
.ap__action {
  min-height: 40px;
  padding: 0 8px;
  color: var(--dp-accent);
  font-size: 15.5px;
  font-weight: 700;
  line-height: 40px;
}

.ap__add {
  position: absolute;
  right: calc(16px + env(safe-area-inset-right));
  bottom: 16px;
  z-index: 3;
  display: grid;
  width: 56px;
  height: 56px;
  place-items: center;
  border-radius: 18px;
  color: var(--dp-on-accent);
  background: var(--dp-accent);
  box-shadow: 0 8px 24px rgb(0 0 0 / 0.45);
}
.ap__add:active {
  transform: scale(0.95);
}

/* Agendas affichés : panneau qui monte du bas. */
.ap__sheet {
  position: fixed;
  z-index: 900;
  inset: 0;
  display: flex;
  align-items: flex-end;
  background: rgb(5 8 11 / 0.6);
}
.ap__sheet > section {
  width: 100%;
  max-height: 80dvh;
  padding: 10px 16px calc(16px + env(safe-area-inset-bottom));
  overflow-y: auto;
  overscroll-behavior: contain;
  border-radius: 20px 20px 0 0;
  background: var(--dp-panel);
}
.ap__sheet header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding-bottom: 4px;
}
.ap__sheet h2 {
  color: var(--dp-text);
  font-size: 18px;
  font-weight: 700;
}
.ap__filter {
  display: flex;
  align-items: center;
  min-height: 50px;
  border-top: 1px solid var(--dp-line);
}
.ap__filter label {
  display: flex;
  flex: 1;
  align-items: center;
  gap: 12px;
  min-width: 0;
  min-height: 50px;
  font-size: 16px;
}
.ap__filter input {
  width: 22px;
  height: 22px;
  flex: none;
  accent-color: var(--cal-color);
}
.ap__new-calendar {
  display: flex;
  width: 100%;
  min-height: 50px;
  align-items: center;
  gap: 10px;
  border-top: 1px solid var(--dp-line);
  color: var(--dp-accent);
  font-size: 16px;
  font-weight: 600;
}
.ap-sheet-enter-active,
.ap-sheet-leave-active {
  transition: opacity 0.2s;
}
.ap-sheet-enter-active > section,
.ap-sheet-leave-active > section {
  transition: transform 0.2s ease-out;
}
.ap-sheet-enter-from,
.ap-sheet-leave-to {
  opacity: 0;
}
.ap-sheet-enter-from > section,
.ap-sheet-leave-to > section {
  transform: translateY(100%);
}

/* Téléphone à l'horizontale : le calendrier à gauche, le jour à droite. */
@media (max-height: 500px) {
  .ap {
    display: grid;
    grid-template-columns: minmax(300px, 46%) 1fr;
    grid-template-rows: auto auto auto 1fr;
  }
  .ap__head,
  .ap__picker,
  .ap__modes,
  .ap__calendar {
    grid-column: 1;
  }
  .ap__calendar {
    min-height: 0;
    overflow-y: auto;
    border-bottom: 0;
  }
  .ap__list {
    grid-row: 1 / -1;
    grid-column: 2;
    border-left: 1px solid var(--dp-line);
  }
  .ap__day {
    height: 34px;
  }
  .ap__day > span {
    width: 26px;
    height: 26px;
    font-size: 14px;
  }
  .ap__viewport {
    touch-action: pan-y;
  }
}
@media (prefers-reduced-motion: reduce) {
  .ap__track.is-animating,
  .ap-sheet-enter-active > section,
  .ap-sheet-leave-active > section {
    transition: none;
  }
}
</style>
