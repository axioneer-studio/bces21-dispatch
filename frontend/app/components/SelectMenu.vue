<script setup lang="ts" generic="T extends string">
/**
 * Menu de choix à la place d'un `<select>` : icônes, groupes, coche, et une
 * recherche quand la liste est longue. La liste s'ouvre au-dessus de tout
 * (API popover), même dans une fenêtre, et du côté où il y a de la place.
 * Le bouton se règle depuis la page avec les variables --select-* (hauteur,
 * marge, arrondi, bordure, fond, texte).
 *
 * Choix multiple : avec `selected`, chaque clic émet `toggle` et le menu reste
 * ouvert ; `v-model` ne sert alors pas. Avec `chips`, le bouton montre tous
 * les choix cochés et s'agrandit.
 */
interface Option {
  value: T
  label: string
  icon?: string
  /** À la place de l'icône. */
  emoji?: string
  /** Pastille devant le nom (couleur d'un grade). */
  color?: string
  /** Précision à droite du nom (grade d'un médecin). */
  note?: string
  /** Nom court, dans les pastilles du bouton. */
  short?: string
  /** Visible mais pas modifiable ; `title` dit pourquoi. */
  disabled?: boolean
  title?: string
}
const props = withDefaults(
  defineProps<{
    label: string
    groups: readonly { label?: string; options: readonly Option[] }[]
    icon?: string
    placeholder?: string
    disabled?: boolean
    /** Largeur minimum de la liste, en pixels. */
    menuWidth?: number
    /** Valeurs cochées : passe le menu en choix multiple. */
    selected?: readonly string[]
    /** Choix multiple : une pastille par choix sur le bouton. */
    chips?: boolean
    /** Choix unique et colorés : une tuile teintée par ligne, bouton teinté. */
    tiles?: boolean
  }>(),
  { icon: undefined, placeholder: undefined, menuWidth: 220, selected: undefined },
)
const model = defineModel<T | ''>({ default: '' })
const emit = defineEmits<{ toggle: [value: T]; openChange: [open: boolean] }>()

const SEARCH_FROM = 9
/** Les couleurs suffisent à se repérer un peu plus longtemps. */
const SEARCH_FROM_TILES = 13
const MARGIN = 8

const id = useId()
const trigger = useTemplateRef<HTMLButtonElement>('trigger')
const menu = useTemplateRef<HTMLElement>('menu')
const input = useTemplateRef<HTMLInputElement>('input')
const list = useTemplateRef<HTMLElement>('list')
const open = ref(false)
/** La liste n'est créée qu'à la première ouverture : une page peut avoir cent menus. */
const opened = ref(false)
const search = ref('')
const activeIndex = ref(0)
const position = ref<Record<string, string>>({})

const all = computed(() => props.groups.flatMap((group) => group.options))
const multiple = computed(() => props.selected !== undefined)
const isSelected = (option: Option) =>
  props.selected?.includes(option.value) ?? option.value === model.value
const chosen = computed(() => all.value.filter(isSelected))
const current = computed(() => chosen.value[0])
const searchable = computed(
  () => all.value.length >= (props.tiles ? SEARCH_FROM_TILES : SEARCH_FROM),
)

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
        .filter((option) =>
          normalize(`${option.label} ${option.note ?? ''}`).includes(wanted),
        )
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

/** Au doigt, chercher ouvre un clavier qui change la taille de l'écran. */
const touch = useMediaQuery('(pointer: coarse)')
/** Téléphone : la liste monte du bas (même règle que dans les styles). */
const phone = useMediaQuery(
  '(max-width: 760px), (max-width: 1023px) and (max-height: 500px)',
)

function place() {
  if (phone.value) {
    // Partie visible : la liste reste au-dessus du clavier.
    const view = window.visualViewport
    const height = view?.height ?? innerHeight
    const hidden = innerHeight - height - (view?.offsetTop ?? 0)
    position.value = {
      left: '0',
      right: '0',
      bottom: `${Math.max(0, hidden)}px`,
      maxHeight: `${Math.round(height * 0.85)}px`,
    }
    return
  }
  const box = trigger.value?.getBoundingClientRect()
  if (!box) return
  const below = innerHeight - box.bottom - MARGIN * 2
  const above = box.top - MARGIN * 2
  const upward = below < 240 && above > below
  const minWidth = Math.max(box.width, props.menuWidth)
  // Une fois affichée, la liste peut être plus large que son minimum.
  const width = Math.max(minWidth, menu.value?.offsetWidth ?? 0)
  position.value = {
    left: `${Math.max(MARGIN, Math.min(box.left, innerWidth - width - MARGIN))}px`,
    minWidth: `${minWidth}px`,
    maxHeight: `${Math.min(props.tiles ? 520 : 360, upward ? above : below)}px`,
    ...(upward
      ? { bottom: `${innerHeight - box.top + 6}px` }
      : { top: `${box.bottom + 6}px` }),
  }
}

function onBeforeToggle(event: Event) {
  if ((event as ToggleEvent).newState !== 'open') return
  opened.value = true
  search.value = ''
  place()
}

function onToggle(event: Event) {
  open.value = (event as ToggleEvent).newState === 'open'
  emit('openChange', open.value)
  if (!open.value) return
  place()
  activeIndex.value = Math.max(0, shown.value.findIndex(isSelected))
  // Au doigt, le clavier ne sort que si l'on touche la recherche.
  const target = touch.value ? list.value : (input.value ?? list.value)
  target?.focus({ preventScroll: true })
  showActive()
}

// Les pastilles peuvent agrandir le bouton : la liste ouverte se replace.
watch(
  () => props.selected?.length,
  () => open.value && nextTick(place),
)

function close() {
  menu.value?.hidePopover()
}

/** Dans un `<label>` : un clic dans la liste ne doit pas rouvrir le menu. */
function onPanelClick(event: MouseEvent) {
  if (!(event.target as Element).closest('input')) event.preventDefault()
}

function choose(option?: Option) {
  if (!option || option.disabled) return
  if (multiple.value) return emit('toggle', option.value)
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

// À la souris, la liste se ferme si la page bouge. Au doigt elle se replace : la
// fermer empêcherait de chercher, le clavier faisant lui-même bouger la page.
function onPageMove() {
  if (!open.value) return
  if (touch.value || phone.value) place()
  else close()
}
useEventListener('resize', onPageMove)
useEventListener(
  () => (import.meta.client ? window.visualViewport : null),
  'resize',
  onPageMove,
)
useEventListener(
  'scroll',
  (event: Event) => {
    if (!menu.value?.contains(event.target as Node)) onPageMove()
  },
  { capture: true, passive: true },
)
</script>

<template>
  <div class="select-menu" :class="{ 'is-empty': !current?.value }">
    <button
      ref="trigger"
      type="button"
      class="select-menu__trigger"
      :class="{ 'is-open': open, 'is-tinted': tiles && current?.color }"
      :style="tiles && current?.color ? { '--tint': current.color } : undefined"
      :disabled="disabled"
      :popovertarget="`${id}-menu`"
      aria-haspopup="listbox"
      :aria-expanded="open"
      :aria-label="`${label} : ${chosen.map((option) => option.label).join(', ') || placeholder || ''}`"
      @keydown.down.prevent="openWithArrow"
      @keydown.up.prevent="openWithArrow"
    >
      <span v-if="chips && chosen.length" class="select-menu__chips">
        <i
          v-for="option in chosen"
          :key="option.value"
          class="select-menu__chip"
          :style="option.color ? { '--chip': option.color } : undefined"
        >
          {{ option.emoji }} {{ option.short ?? option.label }}
        </i>
      </span>
      <template v-else>
        <i v-if="current?.emoji" class="select-menu__emoji">{{ current.emoji }}</i>
        <Icon
          v-else-if="current?.icon ?? icon"
          :name="(current?.icon ?? icon)!"
          size="14"
        />
        <span :class="{ 'is-placeholder': !current }">
          {{ current?.label ?? placeholder }}
        </span>
        <b v-if="chosen.length > 1" class="select-menu__more">+{{ chosen.length - 1 }}</b>
      </template>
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
      @click="onPanelClick"
      @keydown="onKeydown"
    >
      <p class="select-menu__title" aria-hidden="true">{{ label }}</p>
      <label v-if="opened && searchable" class="select-menu__search">
        <Icon name="lucide:search" size="14" />
        <input
          ref="input"
          v-model="search"
          class="select-menu__field"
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
        v-if="opened"
        :id="`${id}-list`"
        ref="list"
        class="select-menu__list"
        :class="{ 'is-tiles': tiles }"
        role="listbox"
        :aria-label="label"
        :aria-multiselectable="multiple || undefined"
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
            :class="{
              'is-active': option.index === activeIndex,
              'is-disabled': option.disabled,
            }"
            :style="tiles && option.color ? { '--tint': option.color } : undefined"
            role="option"
            :aria-selected="isSelected(option)"
            :aria-disabled="option.disabled || undefined"
            :title="option.title"
            @pointermove="activeIndex = option.index"
            @click="choose(option)"
          >
            <span v-if="multiple" class="select-menu__box" aria-hidden="true">
              <Icon v-if="isSelected(option)" name="lucide:check" size="12" />
            </span>
            <i v-if="option.emoji" class="select-menu__emoji">{{ option.emoji }}</i>
            <Icon v-else-if="option.icon" :name="option.icon" size="15" />
            <i
              v-if="option.color && !tiles"
              class="select-menu__dot"
              :style="{ background: option.color }"
            />
            <span>{{ option.label }}</span>
            <small v-if="option.note" class="select-menu__note">{{ option.note }}</small>
            <Icon
              v-if="!multiple && isSelected(option)"
              name="lucide:check"
              size="14"
              class="select-menu__check"
            />
          </div>
        </div>
        <p v-if="!shown.length">{{ all.length ? 'Aucun résultat' : 'Aucun choix' }}</p>
      </div>
    </div>
  </div>
</template>

<style scoped>
.select-menu {
  min-width: 0;
}

.select-menu__trigger {
  display: flex;
  width: 100%;
  min-width: 0;
  min-height: var(--select-height, 34px);
  align-items: center;
  gap: var(--select-gap, 8px);
  padding: 0 var(--select-pad, 10px);
  border: 1px var(--select-border-style, solid) var(--select-border, var(--dp-line));
  border-radius: var(--select-radius, 9px);
  background: var(--select-bg, var(--dp-panel));
  color: var(--dp-text-2);
  font: inherit;
  font-size: var(--select-font, 12.5px);
  font-weight: var(--select-weight, inherit);
  letter-spacing: normal;
  text-transform: none;
  cursor: pointer;
  transition: border-color 0.12s ease;
}

.select-menu__trigger:disabled {
  opacity: var(--select-disabled-opacity, 0.5);
  cursor: not-allowed;
}

.select-menu__trigger:hover:not(:disabled) {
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
  color: var(--select-color, var(--dp-text));
  text-align: left;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.select-menu__trigger > .is-placeholder:not(.iconify) {
  color: var(--dp-text-2);
}

.select-menu__chevron {
  display: var(--select-chevron, inline-block);
  flex: none;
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
  font-weight: 400;
  letter-spacing: normal;
  text-transform: none;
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

.select-menu__title {
  display: none;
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

.select-menu__option > span:not(.iconify, .select-menu__box) {
  flex: 1;
  overflow: hidden;
  color: var(--dp-text);
  text-overflow: ellipsis;
}

.select-menu__option.is-active {
  background: var(--dp-panel-3);
}

.select-menu__option[aria-selected='true'] > span:not(.iconify, .select-menu__box) {
  font-weight: 600;
}

/* Choix multiple : une case devant chaque nom, « +2 » sur le bouton. */
.select-menu__box {
  display: grid;
  flex: none;
  width: 16px;
  height: 16px;
  place-items: center;
  border: 1.5px solid var(--dp-line-strong);
  border-radius: 5px;
  color: var(--dp-on-accent);
}

.select-menu__option[aria-selected='true'] .select-menu__box {
  border-color: var(--dp-accent);
  background: var(--dp-accent);
}

.select-menu__option.is-disabled {
  opacity: 0.6;
  cursor: not-allowed;
}

.select-menu__trigger > .select-menu__chips:not(.iconify) {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
  padding: 5px 0;
  white-space: normal;
}

.select-menu__chip {
  max-width: 100%;
  overflow: hidden;
  padding: 3px 9px;
  border: 1px solid color-mix(in srgb, var(--chip, var(--dp-text-2)) 55%, transparent);
  border-radius: 999px;
  background: color-mix(in srgb, var(--chip, var(--dp-text-2)) 18%, transparent);
  font-size: 11.5px;
  font-style: normal;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* Une tuile teintée par choix, bouton de la couleur du choix actuel. */
.select-menu__list.is-tiles {
  display: grid;
  gap: 8px;
  padding: 8px;
}

.is-tiles > [role='group'] {
  display: grid;
  gap: 4px;
}

.is-tiles > [role='group'] + [role='group'] {
  padding-top: 8px;
  border-top: 1px solid var(--dp-line);
}

.is-tiles .select-menu__option {
  --tile: var(--tint, var(--dp-text-2));
  min-height: 36px;
  padding: 4px 12px;
  border: 1px solid color-mix(in srgb, var(--tile) 32%, transparent);
  border-radius: 9px;
  background: color-mix(in srgb, var(--tile) 13%, transparent);
  font-weight: 600;
  white-space: normal;
}

.is-tiles .select-menu__option:not([style*='--tint']) {
  background: transparent;
}

.is-tiles .select-menu__option.is-active {
  border-color: var(--tile);
  background: color-mix(in srgb, var(--tile) 26%, transparent);
}

.is-tiles .select-menu__option[aria-selected='true'] {
  border-color: var(--tile);
  box-shadow: inset 0 0 0 1px var(--tile);
}

.is-tiles .select-menu__option > span:not(.iconify, .select-menu__box),
.select-menu__trigger.is-tinted > span:not(.iconify) {
  color: color-mix(in srgb, var(--tint, var(--dp-text)) 60%, var(--dp-text));
}

.is-tiles .select-menu__check {
  color: var(--tint, var(--dp-accent));
}

.select-menu__trigger.is-tinted {
  border-color: color-mix(in srgb, var(--tint) 55%, transparent);
  background: color-mix(in srgb, var(--tint) 20%, var(--dp-bg));
}

.select-menu__trigger.is-tinted:is(:hover, :focus-visible, .is-open) {
  border-color: var(--tint);
}

.select-menu__note {
  flex: none;
  color: var(--dp-text-2);
  font-size: 11px;
}

.select-menu__more {
  flex: none;
  padding: 1px 7px;
  border-radius: 999px;
  background: var(--dp-accent-soft);
  color: var(--dp-accent);
  font-size: 10px;
}

.select-menu__emoji {
  flex: none;
  font-style: normal;
}

.select-menu__dot {
  flex: none;
  width: 8px;
  height: 8px;
  border-radius: 50%;
}

.select-menu__check {
  color: var(--dp-accent);
}

@media (pointer: coarse) {
  .select-menu__trigger {
    min-height: var(--select-height, 42px);
  }
  .select-menu__option {
    min-height: 42px;
  }
}

/* Téléphone : panneau en bas, sur toute la largeur. */
@media (max-width: 760px), (max-width: 1023px) and (max-height: 500px) {
  .select-menu__panel {
    width: 100%;
    max-width: none;
    border-width: 1px 0 0;
    border-radius: 20px 20px 0 0;
  }
  .select-menu__panel::backdrop {
    background: rgb(5 8 11 / 0.6);
  }
  .select-menu__panel:popover-open {
    animation: select-menu-sheet 0.22s ease-out;
  }
  .select-menu__title {
    display: block;
    flex: none;
    padding: 14px 16px 6px;
    color: var(--dp-text-2);
    font-size: 14px;
    font-weight: 650;
    text-align: center;
  }
  .select-menu__search input.select-menu__field {
    height: 48px;
    font-size: 16px; /* Pas de zoom automatique sur iPhone. */
  }
  .select-menu__list {
    padding-bottom: calc(10px + env(safe-area-inset-bottom));
  }
  .select-menu__option {
    min-height: 48px;
    font-size: 16px;
  }
}

@keyframes select-menu-sheet {
  from {
    transform: translateY(100%);
  }
}

@media (prefers-reduced-motion: reduce) {
  .select-menu__panel:popover-open {
    animation: none;
  }
}
</style>
