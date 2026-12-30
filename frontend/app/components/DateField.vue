<script setup lang="ts">
/**
 * Champ de date, d'heure ou des deux, à la place de ceux du navigateur. On peut
 * taper la valeur (`16112026` suffit) ou la choisir dans le panneau. Mêmes
 * valeurs que les champs natifs : `AAAA-MM-JJ`, `HH:MM`, `AAAA-MM-JJTHH:MM`.
 *
 * Taille et fond se règlent autour avec --field-height, --field-bg,
 * --field-radius et --field-font.
 */
const props = withDefaults(
  defineProps<{
    label: string
    type?: DateFieldType
    min?: string
    max?: string
    required?: boolean
    disabled?: boolean
  }>(),
  { type: 'date', min: '', max: '', required: false, disabled: false },
)
const model = defineModel<string>({ required: true })

const WEEKDAY_INITIALS = ['lu', 'ma', 'me', 'je', 've', 'sa', 'di']
const YEARS_SHOWN = 12
const PLACEHOLDERS: Record<DateFieldType, string> = {
  date: 'jj/mm/aaaa',
  time: 'hh:mm',
  datetime: 'jj/mm/aaaa hh:mm',
}
const intl = (options: Intl.DateTimeFormatOptions) =>
  new Intl.DateTimeFormat('fr-FR', { ...options, timeZone: 'UTC' })
const monthTitle = intl({ month: 'long', year: 'numeric' })
const monthShort = intl({ month: 'short' })
const dayTitle = intl({ weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' })
const utc = (iso: string) => new Date(`${iso}T00:00:00Z`)
const pad = (value: number) => String(value).padStart(2, '0')

const id = useId()
const root = useTemplateRef<HTMLElement>('root')
const input = useTemplateRef<HTMLInputElement>('input')
const panel = useTemplateRef<HTMLElement>('panel')
const { open, position, place, show, close, onBeforeToggle, onPanelClick } =
  useFieldPopover(root, panel)
/** Au doigt, le clavier de l'écran cacherait le panneau : on choisit dedans. */
const touch = useMediaQuery('(pointer: coarse)')
const today = useToday()

const hasDate = computed(() => props.type !== 'time')
const hasTime = computed(() => props.type !== 'date')

const text = ref(formatDateValue(model.value, props.type))
/** Dernière valeur connue ici : la page peut mettre un temps à la renvoyer. */
const value = ref(model.value)
const selected = computed(() => splitDateValue(value.value))

watch([model, () => props.type], ([next, type], [, previousType]) => {
  if (next === value.value && type === previousType) return
  value.value = next
  text.value = formatDateValue(next, type)
})

const allowed = (date: string) =>
  (!props.min || date >= props.min.slice(0, 10)) &&
  (!props.max || date <= props.max.slice(0, 10))

function commit(next: string) {
  if (next === value.value) return
  value.value = next
  model.value = next
}
function choose(next: string) {
  commit(next)
  text.value = formatDateValue(next, props.type)
}

/** Heure proposée avec une date seule : maintenant, à 5 minutes près. */
function defaultTime() {
  const now = new Date()
  return `${pad(now.getHours())}:${pad(Math.floor(now.getMinutes() / 5) * 5)}`
}

// Saisie au clavier
function onInput(event: Event) {
  const field = event.target as HTMLInputElement
  const deleting = (event as InputEvent).inputType?.startsWith('delete')
  // Correction au milieu du texte : on n'y touche pas, le curseur sauterait.
  if (!deleting && field.selectionStart === field.value.length) {
    field.value = maskDateText(field.value, props.type)
  }
  text.value = field.value
  if (!text.value) return commit('')
  if (text.value.length < PLACEHOLDERS[props.type].length) return
  const parsed = parseDateText(text.value, props.type)
  if (!parsed || !isAllowedValue(parsed)) return
  commit(parsed)
  showSelected()
}
const isAllowedValue = (next: string) =>
  !hasDate.value || allowed(splitDateValue(next).date)

/** Fin de saisie : « 3/4/2026 » est complété, une date impossible est annulée. */
function finishTyping() {
  const parsed = text.value.trim()
    ? parseDateText(text.value, props.type, selected.value.time || defaultTime())
    : ''
  if (parsed !== null && (!parsed || isAllowedValue(parsed))) commit(parsed)
  text.value = formatDateValue(value.value, props.type)
}

let openAtPress = false
function onInputPress() {
  openAtPress = open.value
}
function onInputClick() {
  if (!openAtPress) show()
}
function openWithArrow() {
  show()
  nextTick(focusPanel)
}
function onEscape(event: KeyboardEvent) {
  if (!open.value) return
  // Échap ferme le panneau, pas la fenêtre derrière.
  event.stopPropagation()
  event.preventDefault()
  close()
}

// Calendrier
type View = 'days' | 'months' | 'years'
const view = ref<View>('days')
/** Jour visé par le clavier ; son mois est celui affiché. */
const cursor = ref('2026-01-01')

const year = computed(() => Number(cursor.value.slice(0, 4)))
const month = computed(() => Number(cursor.value.slice(5, 7)))
const firstYear = computed(() => year.value - (year.value % YEARS_SHOWN))
const title = computed(() => {
  if (view.value === 'days') return monthTitle.format(utc(cursor.value))
  if (view.value === 'months') return String(year.value)
  return `${firstYear.value} – ${firstYear.value + YEARS_SHOWN - 1}`
})
const weeks = computed(() => {
  const first = `${cursor.value.slice(0, 7)}-01`
  const start = addDaysIso(first, -weekdayIndex(first))
  return Array.from({ length: 6 }, (_, week) =>
    Array.from({ length: 7 }, (_, day) => addDaysIso(start, week * 7 + day)),
  )
})
const months = computed(() =>
  Array.from({ length: 12 }, (_, index) => ({
    month: index + 1,
    label: monthShort.format(utc(isoDate(2026, index + 1, 1))),
    disabled:
      !allowed(isoDate(year.value, index + 1, 1)) &&
      !allowed(isoDate(year.value, index + 1, daysInMonth(year.value, index + 1))),
  })),
)
const years = computed(() =>
  Array.from({ length: YEARS_SHOWN }, (_, index) => {
    const shown = firstYear.value + index
    return {
      year: shown,
      disabled: !allowed(isoDate(shown, 1, 1)) && !allowed(isoDate(shown, 12, 31)),
    }
  }),
)

function moveCursor(next: string) {
  const shown = Number(next.slice(0, 4))
  if (shown >= 1900 && shown <= 2199) cursor.value = next
}
function turnPage(direction: 1 | -1) {
  const step = { days: 1, months: 12, years: 12 * YEARS_SHOWN }[view.value]
  moveCursor(addMonthsIso(cursor.value, direction * step))
}
function nextView() {
  view.value = view.value === 'days' ? 'months' : 'years'
}
function goTo(target: string, nextView: View) {
  const last = daysInMonth(Number(target.slice(0, 4)), Number(target.slice(5, 7)))
  const day = Math.min(Number(cursor.value.slice(8)), last)
  moveCursor(`${target}-${pad(day)}`)
  view.value = nextView
  nextTick(focusPanel)
}

function showSelected() {
  view.value = 'days'
  if (!hasDate.value) return
  const start = selected.value.date || today.value
  if (allowed(start)) cursor.value = start
  else
    cursor.value = (props.max && start > props.max ? props.max : props.min).slice(0, 10)
}

function pickDay(date: string) {
  if (!allowed(date)) return
  cursor.value = date
  if (!hasTime.value) {
    choose(date)
    close()
    return
  }
  choose(`${date}T${selected.value.time || defaultTime()}`)
}

function onDaysKeydown(event: KeyboardEvent) {
  const weekday = weekdayIndex(cursor.value)
  const moves: Record<string, () => string> = {
    ArrowLeft: () => addDaysIso(cursor.value, -1),
    ArrowRight: () => addDaysIso(cursor.value, 1),
    ArrowUp: () => addDaysIso(cursor.value, -7),
    ArrowDown: () => addDaysIso(cursor.value, 7),
    Home: () => addDaysIso(cursor.value, -weekday),
    End: () => addDaysIso(cursor.value, 6 - weekday),
    PageUp: () => addMonthsIso(cursor.value, event.shiftKey ? -12 : -1),
    PageDown: () => addMonthsIso(cursor.value, event.shiftKey ? 12 : 1),
  }
  const next = moves[event.key]
  if (!next) return
  event.preventDefault()
  moveCursor(next())
  nextTick(focusPanel)
}

/** Flèches dans une grille de boutons (mois, années). */
function onGridKeydown(event: KeyboardEvent, columns: number) {
  const buttons = [
    ...(event.currentTarget as HTMLElement).querySelectorAll<HTMLElement>('button'),
  ]
  const index = buttons.indexOf(event.target as HTMLElement)
  const targets: Record<string, number> = {
    ArrowLeft: index - 1,
    ArrowRight: index + 1,
    ArrowUp: index - columns,
    ArrowDown: index + columns,
    Home: 0,
    End: buttons.length - 1,
  }
  const target = targets[event.key]
  if (index < 0 || target === undefined) return
  event.preventDefault()
  buttons[target]?.focus()
}

// Heure
const hour = computed(() =>
  selected.value.time ? Number(selected.value.time.slice(0, 2)) : null,
)
const minute = computed(() =>
  selected.value.time ? Number(selected.value.time.slice(3)) : null,
)
function setTime(nextHour: number, nextMinute: number) {
  const time = `${pad(nextHour)}:${pad(nextMinute)}`
  if (!hasDate.value) return choose(time)
  const start = selected.value.date || (allowed(today.value) ? today.value : cursor.value)
  choose(`${start}T${time}`)
}
function chooseNow() {
  const now = new Date()
  const time = `${pad(now.getHours())}:${pad(now.getMinutes())}`
  if (props.type === 'time') choose(time)
  else if (props.type === 'date') choose(today.value)
  else choose(`${today.value}T${time}`)
  showSelected()
  if (props.type === 'date') close()
}
function clear() {
  choose('')
  close()
}

function focusPanel() {
  panel.value
    ?.querySelector<HTMLElement>('[data-grid] [tabindex="0"]')
    ?.focus({ preventScroll: true })
}
function onToggle() {
  if (!open.value) return
  place()
  // Ouvert depuis le texte : on peut continuer à taper.
  if (document.activeElement !== input.value) focusPanel()
}
function beforeToggle(event: Event) {
  if ((event as ToggleEvent).newState === 'open') showSelected()
  onBeforeToggle(event)
}
watch(
  () => props.disabled,
  (disabled) => disabled && close(),
)
</script>

<template>
  <div
    ref="root"
    class="date-field"
    :class="{ 'is-open': open, 'is-disabled': disabled }"
    @keydown.esc="onEscape"
  >
    <input
      ref="input"
      class="date-field__input"
      type="text"
      :value="text"
      :placeholder="PLACEHOLDERS[type]"
      :maxlength="PLACEHOLDERS[type].length"
      :inputmode="touch ? 'none' : 'numeric'"
      :aria-label="label"
      :required="required"
      :disabled="disabled"
      autocomplete="off"
      spellcheck="false"
      @input="onInput"
      @blur="finishTyping"
      @pointerdown="onInputPress"
      @click="onInputClick"
      @keydown.enter="finishTyping"
      @keydown.down.prevent="openWithArrow"
    />
    <button
      type="button"
      class="date-field__open"
      :popovertarget="`${id}-panel`"
      :disabled="disabled"
      aria-haspopup="dialog"
      :aria-expanded="open"
      :aria-label="`${label} : choisir`"
    >
      <Icon :name="hasDate ? 'lucide:calendar-days' : 'lucide:clock'" size="15" />
    </button>

    <div
      :id="`${id}-panel`"
      ref="panel"
      popover="auto"
      class="date-panel"
      role="dialog"
      :aria-label="label"
      :style="position"
      @beforetoggle="beforeToggle"
      @toggle="onToggle"
      @click="onPanelClick"
      @keydown.enter.stop
    >
      <!-- Téléphone seulement : le panneau cache le champ, on rappelle lequel. -->
      <p class="date-panel__label" aria-hidden="true">{{ label }}</p>
      <div class="date-panel__body">
        <section v-if="hasDate" class="date-panel__calendar">
          <header>
            <button type="button" aria-label="Précédent" @click="turnPage(-1)">
              <Icon name="lucide:chevron-left" size="16" />
            </button>
            <button
              type="button"
              class="date-panel__title"
              :disabled="view === 'years'"
              :title="view === 'days' ? 'Choisir le mois' : 'Choisir l’année'"
              @click="nextView"
            >
              <span aria-live="polite">{{ title }}</span>
              <Icon v-if="view !== 'years'" name="lucide:chevron-down" size="13" />
            </button>
            <button type="button" aria-label="Suivant" @click="turnPage(1)">
              <Icon name="lucide:chevron-right" size="16" />
            </button>
          </header>

          <div v-if="view === 'days'" class="date-panel__days" role="grid" data-grid>
            <div role="row">
              <span v-for="name in WEEKDAY_INITIALS" :key="name" role="columnheader">
                {{ name }}
              </span>
            </div>
            <div v-for="week in weeks" :key="week[0]" role="row" @keydown="onDaysKeydown">
              <button
                v-for="date in week"
                :key="date"
                type="button"
                role="gridcell"
                :tabindex="date === cursor ? 0 : -1"
                :class="{
                  'is-outside': date.slice(0, 7) !== cursor.slice(0, 7),
                  'is-today': date === today,
                }"
                :aria-selected="date === selected.date"
                :aria-disabled="!allowed(date)"
                :aria-label="dayTitle.format(utc(date))"
                @click="pickDay(date)"
              >
                {{ Number(date.slice(8)) }}
              </button>
            </div>
          </div>

          <div
            v-else-if="view === 'months'"
            class="date-panel__choices"
            data-grid
            @keydown="onGridKeydown($event, 3)"
          >
            <button
              v-for="item in months"
              :key="item.month"
              type="button"
              :tabindex="item.month === month ? 0 : -1"
              :class="{ 'is-selected': item.month === month }"
              :disabled="item.disabled"
              @click="goTo(`${cursor.slice(0, 4)}-${pad(item.month)}`, 'days')"
            >
              {{ item.label }}
            </button>
          </div>

          <div
            v-else
            class="date-panel__choices"
            data-grid
            @keydown="onGridKeydown($event, 3)"
          >
            <button
              v-for="item in years"
              :key="item.year"
              type="button"
              :tabindex="item.year === year ? 0 : -1"
              :class="{ 'is-selected': item.year === year }"
              :disabled="item.disabled"
              @click="goTo(`${item.year}-${pad(month)}`, 'months')"
            >
              {{ item.year }}
            </button>
          </div>
        </section>

        <section
          v-if="hasTime"
          class="date-panel__time"
          :data-grid="hasDate ? undefined : ''"
        >
          <TimeWheel
            :model-value="hour"
            label="Heures"
            :count="24"
            :start="new Date().getHours()"
            @update:model-value="setTime($event ?? 0, minute ?? 0)"
          />
          <span aria-hidden="true">:</span>
          <TimeWheel
            :model-value="minute"
            label="Minutes"
            :count="60"
            :start="0"
            :step="5"
            @update:model-value="setTime(hour ?? new Date().getHours(), $event ?? 0)"
          />
        </section>
      </div>

      <footer>
        <button type="button" :disabled="hasDate && !allowed(today)" @click="chooseNow">
          {{ type === 'date' ? 'Aujourd’hui' : 'Maintenant' }}
        </button>
        <button v-if="!required && value" type="button" @click="clear">Effacer</button>
        <button v-if="hasTime" type="button" class="is-primary" @click="close">OK</button>
      </footer>
    </div>
  </div>
</template>

<style scoped>
.date-field {
  display: flex;
  width: 100%;
  min-width: 0;
  height: var(--field-height, 40px);
  align-items: center;
  border: 1px solid var(--dp-line);
  border-radius: var(--field-radius, 9px);
  color: var(--dp-text);
  background: var(--field-bg, var(--dp-bg));
  font-size: var(--field-font, 12px);
  font-weight: 450;
  transition:
    border-color 0.15s ease,
    box-shadow 0.15s ease;
}
.date-field:hover {
  border-color: var(--dp-line-strong);
}
.date-field.is-open,
.date-field:has(.date-field__input:focus-visible) {
  border-color: var(--dp-accent);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--dp-accent) 16%, transparent);
}
.date-field.is-disabled {
  opacity: 0.55;
}
/* Trois classes : passe devant les styles des formulaires (stock.css). */
.date-field .date-field__input.date-field__input {
  width: 100%;
  min-width: 0;
  height: 100%;
  min-height: 0;
  flex: 1;
  padding: 0 0 0 11px;
  border: 0;
  outline: 0;
  color: inherit;
  background: transparent;
  box-shadow: none;
  font: inherit;
  font-variant-numeric: tabular-nums;
}
.date-field__input::placeholder {
  color: var(--dp-text-dim);
}
.date-field__open {
  display: grid;
  width: 32px;
  height: 100%;
  flex: none;
  place-items: center;
  padding: 0;
  border-radius: inherit;
  color: var(--dp-text-dim);
}
.date-field__open:hover:not(:disabled),
.is-open .date-field__open {
  color: var(--dp-accent);
}
.date-field__open:focus-visible {
  color: var(--dp-accent);
  outline: 2px solid var(--dp-accent);
  outline-offset: -3px;
}
.date-field__open:disabled,
.date-field__input:disabled {
  cursor: not-allowed;
}

.date-panel {
  position: fixed;
  inset: auto;
  max-width: calc(100vw - 16px);
  margin: 0;
  padding: 12px;
  border: 1px solid var(--dp-line-strong);
  border-radius: 14px;
  overflow-y: auto;
  overscroll-behavior: contain;
  color: var(--dp-text);
  background: var(--dp-panel);
  box-shadow: 0 12px 32px rgb(0 0 0 / 35%);
  font-size: 12.5px;
  font-weight: 500;
  letter-spacing: normal;
  text-align: center;
  text-transform: none;
  cursor: default;
}
.date-panel:popover-open {
  animation: date-panel-in 0.12s ease-out;
}
@keyframes date-panel-in {
  from {
    opacity: 0;
    transform: translateY(-4px);
  }
}
.date-panel button {
  padding: 0;
  border-radius: 8px;
  color: var(--dp-text);
  font-size: 12.5px;
  font-variant-numeric: tabular-nums;
  transition: background 0.12s ease;
}
.date-panel button:hover:not(:disabled, [aria-disabled='true']) {
  background: var(--dp-panel-3);
}
.date-panel button:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 1px;
}
.date-panel button:disabled,
.date-panel button[aria-disabled='true'] {
  cursor: not-allowed;
  opacity: 0.35;
}
.date-panel__title:disabled.date-panel__title {
  cursor: default;
  opacity: 1;
}
.date-panel__body {
  display: flex;
  gap: 14px;
}

.date-panel__calendar {
  width: 252px;
}
.date-panel__calendar header {
  display: flex;
  align-items: center;
  gap: 4px;
  margin-bottom: 8px;
}
.date-panel__calendar header button {
  display: flex;
  width: 32px;
  height: 32px;
  align-items: center;
  justify-content: center;
  color: var(--dp-text-2);
}
.date-panel__calendar header .date-panel__title {
  flex: 1;
  gap: 5px;
  color: var(--dp-text);
  font-size: 13px;
  font-weight: 650;
}
.date-panel__title span::first-letter {
  text-transform: uppercase;
}
.date-panel__title > span:first-child {
  display: inline-block;
}
.date-panel__days [role='row'] {
  display: grid;
  grid-template-columns: repeat(7, 36px);
}
.date-panel__days [role='columnheader'] {
  padding: 4px 0 6px;
  color: var(--dp-text-dim);
  font-size: 11px;
  font-weight: 600;
}
.date-panel__days button {
  height: 34px;
}
.date-panel__days .is-outside {
  color: var(--dp-text-dim);
}
.date-panel__days .is-today {
  color: var(--dp-accent);
  font-weight: 700;
  box-shadow: inset 0 0 0 1px var(--dp-accent-line);
}
.date-panel__choices {
  display: grid;
  height: 231px;
  grid-template-columns: repeat(3, 1fr);
  gap: 6px;
}

.date-panel__time {
  display: flex;
  flex: 1;
  align-items: center;
  justify-content: center;
  gap: 6px;
  color: var(--dp-text-2);
  font-size: 18px;
  font-weight: 700;
}
.date-panel__calendar + .date-panel__time {
  padding-left: 14px;
  border-left: 1px solid var(--dp-line);
}

.date-panel button[aria-selected='true'],
.date-panel button.is-selected,
.date-panel button.is-selected:hover:not(:disabled),
.date-panel button[aria-selected='true']:hover:not(:disabled, [aria-disabled='true']) {
  color: var(--dp-on-accent);
  background: var(--dp-accent);
  font-weight: 700;
}

.date-panel footer {
  display: flex;
  gap: 6px;
  margin-top: 10px;
  padding-top: 10px;
  border-top: 1px solid var(--dp-line);
}
.date-panel footer button {
  min-height: 30px;
  padding: 0 12px;
  color: var(--dp-accent);
  font-weight: 600;
}
.date-panel footer button + button {
  color: var(--dp-text-2);
}
.date-panel footer .is-primary.is-primary {
  margin-left: auto;
  color: var(--dp-on-accent);
  background: var(--dp-accent);
}

@media (max-width: 560px) {
  .date-panel__body {
    flex-direction: column;
    align-items: center;
  }
  .date-panel__calendar + .date-panel__time {
    padding: 10px 0 0;
    border-top: 1px solid var(--dp-line);
    border-left: 0;
  }
}
.date-panel__label {
  display: none;
}
/* Téléphone : le panneau monte du bas, sur toute la largeur, à la taille du
   doigt. `!important` : la position près du champ est posée sur l'élément. */
@media (max-width: 760px), (max-width: 1023px) and (max-height: 500px) {
  .date-panel {
    inset: auto 0 0 !important;
    width: 100%;
    max-width: none;
    max-height: calc(100dvh - 16px) !important;
    padding: 14px calc(16px + env(safe-area-inset-right))
      calc(14px + env(safe-area-inset-bottom)) calc(16px + env(safe-area-inset-left));
    border-width: 1px 0 0;
    border-radius: 20px 20px 0 0;
  }
  .date-panel::backdrop {
    background: rgb(5 8 11 / 0.6);
  }
  .date-panel:popover-open {
    animation: date-sheet-in 0.22s ease-out;
  }
  .date-panel__label {
    display: block;
    margin-bottom: 4px;
    color: var(--dp-text-2);
    font-size: 14px;
    font-weight: 650;
  }
  .date-panel__body {
    align-items: stretch;
    gap: 10px;
  }
  .date-panel__calendar {
    width: 100%;
  }
  .date-panel__calendar header {
    margin-bottom: 2px;
  }
  .date-panel__calendar header button {
    width: 44px;
    height: 44px;
  }
  .date-panel__calendar header .date-panel__title {
    font-size: 17px;
  }
  .date-panel__days [role='row'] {
    grid-template-columns: repeat(7, 1fr);
    justify-items: center;
  }
  .date-panel__days [role='columnheader'] {
    font-size: 12.5px;
  }
  .date-panel__days button {
    width: 42px;
    height: 42px;
    border-radius: 50%;
    font-size: 17px;
  }
  .date-panel__choices {
    height: 278px;
  }
  .date-panel__choices button {
    font-size: 16px;
  }
  .date-panel__time {
    --wheel-width: 96px;
    --wheel-height: 165px;
    --wheel-font: 18px;
    gap: 12px;
    font-size: 22px;
  }
  .date-panel__calendar + .date-panel__time {
    padding: 6px 0 0;
  }
  .date-panel footer {
    gap: 8px;
  }
  .date-panel footer button {
    min-height: 46px;
    padding: 0 16px;
    border-radius: 12px;
    font-size: 16px;
  }
  .date-panel footer .is-primary.is-primary {
    min-width: 112px;
  }
}
/* À l'horizontale : le calendrier et l'heure côte à côte. */
@media (min-width: 561px) and (max-width: 1023px) and (max-height: 500px) {
  .date-panel__body {
    flex-direction: row;
  }
  .date-panel {
    padding-top: 6px;
    padding-bottom: calc(8px + env(safe-area-inset-bottom));
  }
  .date-panel__label {
    display: none;
  }
  .date-panel__days button {
    width: 34px;
    height: 32px;
    font-size: 15px;
  }
  .date-panel__choices {
    height: 218px;
  }
  .date-panel footer {
    margin-top: 6px;
    padding-top: 6px;
  }
  .date-panel footer button {
    min-height: 40px;
  }
  .date-panel__calendar + .date-panel__time {
    padding: 0 0 0 14px;
  }
}
@keyframes date-sheet-in {
  from {
    transform: translateY(100%);
  }
}
@media (prefers-reduced-motion: reduce) {
  .date-panel:popover-open {
    animation: none;
  }
}
</style>
