<script setup lang="ts" generic="T extends string">
/**
 * Menu de choix à la place d'un `<select>` : icônes, groupes, coche, et une
 * recherche quand la liste est longue. La liste s'ouvre au-dessus de tout
 * (API popover), même dans une fenêtre, et du côté où il y a de la place.
 */
interface Option {
  value: T
  label: string
  icon?: string
}
const props = defineProps<{
  label: string
  groups: readonly { label?: string; options: readonly Option[] }[]
  icon?: string
  placeholder?: string
}>()
const model = defineModel<T | ''>({ required: true })

const SEARCH_FROM = 9
const MARGIN = 8

const id = useId()
const trigger = useTemplateRef<HTMLButtonElement>('trigger')
const menu = useTemplateRef<HTMLElement>('menu')
const input = useTemplateRef<HTMLInputElement>('input')
const list = useTemplateRef<HTMLElement>('list')
const open = ref(false)
const search = ref('')
const activeIndex = ref(0)
const position = ref<Record<string, string>>({})

const all = computed(() => props.groups.flatMap((group) => group.options))
const current = computed(() => all.value.find((option) => option.value === model.value))
const searchable = computed(() => all.value.length >= SEARCH_FROM)

const normalize = (text: string) =>
  text
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()

/** Groupes affichés ; `index` = place dans la liste, tous groupes confondus. */
const shownGroups = computed(() => {
  const wanted = normalize(search.value.trim())
  let index = 0
  return props.groups
    .map((group) => ({
      label: group.label,
      options: group.options
        .filter((option) => normalize(option.label).includes(wanted))
        .map((option) => ({ ...option, index: index++ })),
    }))
    .filter((group) => group.options.length)
})
const shown = computed(() => shownGroups.value.flatMap((group) => group.options))

watch(search, () => {
  activeIndex.value = 0
})

function showActive() {
  nextTick(() =>
    list.value?.querySelector('.is-active')?.scrollIntoView({ block: 'nearest' }),
  )
}

function place() {
  const box = trigger.value?.getBoundingClientRect()
  if (!box) return
  const below = innerHeight - box.bottom - MARGIN * 2
  const above = box.top - MARGIN * 2
  const upward = below < 240 && above > below
  position.value = {
    left: `${Math.max(MARGIN, Math.min(box.left, innerWidth - Math.max(box.width, 220) - MARGIN))}px`,
    minWidth: `${Math.max(box.width, 220)}px`,
    maxHeight: `${Math.min(360, upward ? above : below)}px`,
    ...(upward
      ? { bottom: `${innerHeight - box.top + 6}px` }
      : { top: `${box.bottom + 6}px` }),
  }
}

function onBeforeToggle(event: Event) {
  if ((event as ToggleEvent).newState !== 'open') return
  search.value = ''
  place()
}

function onToggle(event: Event) {
  open.value = (event as ToggleEvent).newState === 'open'
  if (!open.value) return
  activeIndex.value = Math.max(
    0,
    shown.value.findIndex((option) => option.value === model.value),
  )
  ;(input.value ?? list.value)?.focus()
  showActive()
}

function close() {
  menu.value?.hidePopover()
}

function choose(option?: Option) {
  if (!option) return
  model.value = option.value
  close()
  trigger.value?.focus()
}

function move(to: number) {
  const count = shown.value.length
  if (!count) return
  activeIndex.value = (to + count) % count
  showActive()
}

function onKeydown(event: KeyboardEvent) {
  const actions: Record<string, () => void> = {
    ArrowDown: () => move(activeIndex.value + 1),
    ArrowUp: () => move(activeIndex.value - 1),
    Enter: () => choose(shown.value[activeIndex.value]),
    Escape: () => {
      close()
      trigger.value?.focus()
    },
    Tab: close,
  }
  if (!searchable.value) {
    actions.Home = () => move(0)
    actions.End = () => move(-1)
    actions[' '] = actions.Enter!
  }
  const action = actions[event.key]
  if (!action) return
  // Échap ferme le menu, pas la fenêtre derrière.
  event.stopPropagation()
  if (event.key !== 'Tab') event.preventDefault()
  action()
}

function openWithArrow() {
  if (!open.value) menu.value?.showPopover()
}

// La liste ne suit pas son bouton : elle se ferme si la page bouge.
useEventListener('resize', () => open.value && close())
useEventListener(
  'scroll',
  (event: Event) => {
    if (open.value && !menu.value?.contains(event.target as Node)) close()
  },
  { capture: true, passive: true },
)
</script>

<template>
  <div class="select-menu">
    <button
      ref="trigger"
      type="button"
      class="select-menu__trigger"
      :class="{ 'is-open': open }"
      :popovertarget="`${id}-menu`"
      aria-haspopup="listbox"
      :aria-expanded="open"
      :aria-label="`${label} : ${current?.label ?? placeholder ?? ''}`"
      @keydown.down.prevent="openWithArrow"
      @keydown.up.prevent="openWithArrow"
    >
      <Icon v-if="current?.icon ?? icon" :name="(current?.icon ?? icon)!" size="14" />
      <span :class="{ 'is-placeholder': !current }">
        {{ current?.label ?? placeholder }}
      </span>
      <Icon name="lucide:chevron-down" size="14" class="select-menu__chevron" />
    </button>

    <div
      :id="`${id}-menu`"
      ref="menu"
      popover="auto"
      class="select-menu__panel"
      :style="position"
      @beforetoggle="onBeforeToggle"
      @toggle="onToggle"
      @keydown="onKeydown"
    >
      <label v-if="searchable" class="select-menu__search">
        <Icon name="lucide:search" size="14" />
        <input
          ref="input"
          v-model="search"
          type="text"
          placeholder="Rechercher…"
          role="combobox"
          aria-autocomplete="list"
          :aria-label="`Rechercher : ${label}`"
          :aria-expanded="open"
          :aria-controls="`${id}-list`"
          :aria-activedescendant="shown.length ? `${id}-${activeIndex}` : undefined"
        />
      </label>
      <div
        :id="`${id}-list`"
        ref="list"
        class="select-menu__list"
        role="listbox"
        :aria-label="label"
        tabindex="-1"
        :aria-activedescendant="shown.length ? `${id}-${activeIndex}` : undefined"
      >
        <div
          v-for="(group, groupIndex) in shownGroups"
          :key="groupIndex"
          role="group"
          :aria-label="group.label"
        >
          <p v-if="group.label" aria-hidden="true">{{ group.label }}</p>
          <div
            v-for="option in group.options"
            :id="`${id}-${option.index}`"
            :key="option.value"
            class="select-menu__option"
            :class="{ 'is-active': option.index === activeIndex }"
            role="option"
            :aria-selected="option.value === model"
            @pointermove="activeIndex = option.index"
            @click="choose(option)"
          >
            <Icon v-if="option.icon" :name="option.icon" size="15" />
            <span>{{ option.label }}</span>
            <Icon
              v-if="option.value === model"
              name="lucide:check"
              size="14"
              class="select-menu__check"
            />
          </div>
        </div>
        <p v-if="!shown.length">Aucun résultat</p>
      </div>
    </div>
  </div>
</template>

<style scoped>
.select-menu__trigger {
  display: flex;
  width: 100%;
  min-height: 34px;
  align-items: center;
  gap: 8px;
  padding: 0 10px 0 11px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  background: var(--dp-panel);
  color: var(--dp-text-2);
  font: inherit;
  font-size: 12.5px;
  cursor: pointer;
  transition: border-color 0.12s ease;
}

.select-menu__trigger:hover {
  border-color: var(--dp-line-strong);
}

.select-menu__trigger.is-open,
.select-menu__trigger:focus-visible {
  border-color: var(--dp-accent);
  outline: 0;
}

.select-menu__trigger > span:not(.iconify) {
  flex: 1;
  overflow: hidden;
  color: var(--dp-text);
  text-align: left;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.select-menu__trigger > .is-placeholder:not(.iconify) {
  color: var(--dp-text-2);
}

.select-menu__chevron {
  transition: transform 0.15s ease;
}

.is-open .select-menu__chevron {
  transform: rotate(180deg);
}

.select-menu__panel {
  position: fixed;
  max-width: calc(100vw - 16px);
  flex-direction: column;
  margin: 0;
  padding: 0;
  overflow: hidden;
  border: 1px solid var(--dp-line-strong);
  border-radius: 12px;
  background: var(--dp-panel);
  box-shadow: 0 12px 32px rgb(0 0 0 / 35%);
  color: var(--dp-text);
  inset: auto;
}

.select-menu__panel:popover-open {
  display: flex;
  animation: select-menu-in 0.12s ease-out;
}

@keyframes select-menu-in {
  from {
    opacity: 0;
    transform: translateY(-4px);
  }
}

.select-menu__search {
  display: flex;
  flex: none;
  align-items: center;
  gap: 9px;
  padding: 0 15px;
  border-bottom: 1px solid var(--dp-line);
  color: var(--dp-text-2);
}

.select-menu__search input {
  width: 100%;
  min-width: 0;
  height: 40px;
  border: 0;
  outline: 0;
  background: transparent;
  color: var(--dp-text);
  font: inherit;
  font-size: 13px;
}

.select-menu__list {
  min-height: 0;
  padding: 5px;
  outline: 0;
  overflow-y: auto;
  overscroll-behavior: contain;
}

.select-menu__list p {
  margin: 0;
  padding: 8px 10px 4px;
  color: var(--dp-text-2);
  font-size: 11px;
  font-weight: 600;
}

.select-menu__option {
  display: flex;
  min-height: 34px;
  align-items: center;
  gap: 10px;
  padding: 0 10px;
  border-radius: 8px;
  color: var(--dp-text-2);
  font-size: 13px;
  white-space: nowrap;
  cursor: pointer;
}

.select-menu__option > span:not(.iconify) {
  flex: 1;
  overflow: hidden;
  color: var(--dp-text);
  text-overflow: ellipsis;
}

.select-menu__option.is-active {
  background: var(--dp-panel-3);
}

.select-menu__option[aria-selected='true'] > span:not(.iconify) {
  font-weight: 600;
}

.select-menu__check {
  color: var(--dp-accent);
}

@media (pointer: coarse) {
  .select-menu__trigger,
  .select-menu__option {
    min-height: 42px;
  }
}

@media (prefers-reduced-motion: reduce) {
  .select-menu__panel:popover-open {
    animation: none;
  }
}
</style>
