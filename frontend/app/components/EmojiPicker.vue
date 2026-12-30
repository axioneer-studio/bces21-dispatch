<script setup lang="ts">
/**
 * Bouton qui ouvre le sélecteur d'emojis : tous les emojis par catégorie,
 * récents, recherche en français, teinte de peau. Coller un emoji dans la
 * recherche marche aussi. Avec `multiple`, chaque choix est émis et le panneau
 * reste ouvert : la page tient la liste.
 * Le bouton se règle avec --emoji-size, --emoji-width, --emoji-radius,
 * --emoji-border et --emoji-bg.
 */
import { emojisIn } from '~/utils/agent'
import {
  SKIN_TONES,
  emojiKey,
  normalizeEmojiSearch,
  useEmojiList,
  type EmojiItem,
} from '~/composables/useEmojiList'

const props = withDefaults(
  defineProps<{
    modelValue?: string
    label?: string
    disabled?: boolean
    clearable?: boolean
    multiple?: boolean
  }>(),
  { modelValue: '', label: 'Emoji' },
)
const emit = defineEmits<{ 'update:modelValue': [emoji: string] }>()

const RECENT_KEY = 'bces:emoji:recent'
const TONE_KEY = 'bces:emoji:tone'
const MAX_RECENT = 18
const ICONS = [
  'lucide:hospital',
  'lucide:smile',
  'lucide:hand',
  'lucide:paw-print',
  'lucide:utensils',
  'lucide:car',
  'lucide:trophy',
  'lucide:lightbulb',
  'lucide:shapes',
  'lucide:flag',
]

const id = useId()
const trigger = useTemplateRef<HTMLButtonElement>('trigger')
const panel = useTemplateRef<HTMLElement>('panel')
const searchInput = useTemplateRef<HTMLInputElement>('searchInput')
const scroller = useTemplateRef<HTMLElement>('scroller')
const { open, position, close, onBeforeToggle, onPanelClick } = useFieldPopover(
  trigger,
  panel,
)
const { groups, load } = useEmojiList()

const failed = ref(false)
const search = ref('')
const recent = ref<string[]>([])
const tone = ref(0)
const section = ref(0)
/** Emoji sous la souris ou sous les flèches : son nom s'affiche en bas. */
const active = shallowRef<{ item: EmojiItem; key: string } | null>(null)

const byKey = computed(() => {
  const map = new Map<string, EmojiItem>()
  for (const group of groups.value)
    for (const item of group.items)
      for (const emoji of [item.emoji, ...item.tones]) map.set(emojiKey(emoji), item)
  return map
})
const unknown = (emoji: string): EmojiItem => ({
  emoji,
  name: 'Emoji collé',
  search: '',
  tones: [],
})
const exact = (emoji: string): EmojiItem => ({
  ...(byKey.value.get(emojiKey(emoji)) ?? unknown(emoji)),
  emoji,
  tones: [],
})

const pasted = computed(() => emojisIn(search.value))
const sections = computed(() => {
  if (pasted.value.length)
    return [{ label: 'Emojis collés', items: pasted.value.map(exact) }]
  const words = normalizeEmojiSearch(search.value).split(/\s+/).filter(Boolean)
  if (words.length) {
    // Le début d'un mot d'abord : « os » donne l'os avant « position ».
    const starts: EmojiItem[] = []
    const inside: EmojiItem[] = []
    for (const group of groups.value.slice(1))
      for (const item of group.items) {
        if (!words.every((word) => item.search.includes(word))) continue
        const first = words.every((word) => ` ${item.search}`.includes(` ${word}`))
        ;(first ? starts : inside).push(item)
      }
    return [{ label: 'Résultats', items: [...starts, ...inside] }]
  }
  return recent.value.length
    ? [{ label: 'Récents', items: recent.value.map(exact) }, ...groups.value]
    : groups.value
})
const browsing = computed(() => !search.value.trim())
const tabs = computed(() =>
  sections.value.map((entry, index) => ({
    label: entry.label,
    icon:
      entry.label === 'Récents'
        ? 'lucide:clock'
        : ICONS[index - (recent.value.length ? 1 : 0)]!,
  })),
)

const toned = (item: EmojiItem) =>
  tone.value ? (item.tones[tone.value - 1] ?? item.emoji) : item.emoji

function readStorage() {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(RECENT_KEY) ?? '[]')
    recent.value = Array.isArray(saved)
      ? saved.filter((entry) => typeof entry === 'string').slice(0, MAX_RECENT)
      : []
    const savedTone = Number(localStorage.getItem(TONE_KEY))
    tone.value = SKIN_TONES[savedTone] === undefined ? 0 : savedTone
  } catch {
    recent.value = []
  }
}
function remember(emoji: string) {
  try {
    const saved = JSON.parse(localStorage.getItem(RECENT_KEY) ?? '[]') as string[]
    const next = [emoji, ...saved.filter((entry) => entry !== emoji)]
    localStorage.setItem(RECENT_KEY, JSON.stringify(next.slice(0, MAX_RECENT)))
  } catch {
    /* Stockage bloqué : pas de récents. */
  }
}
function chooseTone(index: number) {
  tone.value = index
  try {
    localStorage.setItem(TONE_KEY, String(index))
  } catch {
    /* Stockage bloqué : la teinte vaut pour cette ouverture. */
  }
}

async function loadList() {
  failed.value = false
  try {
    await load()
  } catch {
    failed.value = true
  }
}

function beforeToggle(event: Event) {
  if ((event as ToggleEvent).newState === 'open') {
    search.value = ''
    active.value = null
    section.value = 0
    readStorage()
    void loadList()
  }
  onBeforeToggle(event)
}
function onToggle() {
  if (open.value) searchInput.value?.focus()
}

function choose(emoji: string) {
  if (!emoji) return
  remember(emoji)
  emit('update:modelValue', emoji)
  if (props.multiple) return
  close()
  trigger.value?.focus()
}
function clear() {
  emit('update:modelValue', '')
  close()
  trigger.value?.focus()
}

const isChosen = (item: EmojiItem) =>
  !props.multiple &&
  Boolean(props.modelValue) &&
  [item.emoji, ...item.tones].some(
    (emoji) => emojiKey(emoji) === emojiKey(props.modelValue),
  )

// Un seul écouteur pour les 1 900 boutons de la grille.
function cellOf(target: EventTarget | null) {
  return (target as Element | null)?.closest<HTMLButtonElement>('[data-cell]') ?? null
}
function itemOf(cell: HTMLElement) {
  const [group = 0, index = 0] = cell.dataset.cell!.split('-').map(Number)
  return sections.value[group]?.items[index]
}
function onGridClick(event: MouseEvent) {
  const cell = cellOf(event.target)
  const item = cell && itemOf(cell)
  if (item) choose(toned(item))
}
function setActive(cell: HTMLElement | null) {
  const item = cell && itemOf(cell)
  if (item) active.value = { item, key: cell.dataset.cell! }
}

function onScroll() {
  const box = scroller.value
  if (!box || !browsing.value) return
  const heads = [...box.querySelectorAll<HTMLElement>('section')]
  const current = heads.findLastIndex((head) => head.offsetTop <= box.scrollTop + 8)
  section.value = Math.max(0, current)
}
function goTo(index: number) {
  search.value = ''
  void nextTick(() => {
    const target = scroller.value?.querySelectorAll<HTMLElement>('section')[index]
    if (target) scroller.value!.scrollTop = target.offsetTop
    section.value = index
  })
}
watch(search, () => {
  active.value = null
  if (scroller.value) scroller.value.scrollTop = 0
})

/** Flèches : voisin dans la liste, ou case la plus proche sur l'autre ligne. */
function move(event: KeyboardEvent) {
  const cells = [...(scroller.value?.querySelectorAll<HTMLElement>('[data-cell]') ?? [])]
  const from = cells.findIndex((cell) => cell.dataset.cell === active.value?.key)
  let next = cells[0]
  if (from >= 0) {
    const step = event.key === 'ArrowRight' || event.key === 'ArrowDown' ? 1 : -1
    let to = from + step
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      const { offsetTop: top, offsetLeft: left } = cells[from]!
      while (cells[to]?.offsetTop === top) to += step
      const row = cells[to]?.offsetTop
      const distance = (index: number) => Math.abs(cells[index]!.offsetLeft - left)
      while (
        cells[to + step]?.offsetTop === row &&
        row !== undefined &&
        distance(to + step) < distance(to)
      )
        to += step
    }
    next = cells[to] ?? cells[from]
  }
  setActive(next ?? null)
  next?.scrollIntoView({ block: 'nearest' })
}
function onKeydown(event: KeyboardEvent) {
  if (event.key.startsWith('Arrow')) {
    event.preventDefault()
    move(event)
  } else if (event.key === 'Enter' && event.target === searchInput.value) {
    event.preventDefault()
    // Entrée ajoute d'un coup tous les emojis collés.
    if (props.multiple && pasted.value.length) {
      emit('update:modelValue', pasted.value.join(''))
      search.value = ''
    } else {
      const item =
        active.value?.item ?? (browsing.value ? null : sections.value[0]?.items[0])
      if (item) choose(toned(item))
    }
  } else if (event.key === 'Escape') {
    event.preventDefault()
    close()
    trigger.value?.focus()
  }
  // Rien ne remonte à la fenêtre derrière (Échap la fermerait).
  if (event.key !== 'Tab') event.stopPropagation()
}
</script>

<template>
  <div class="emoji-picker">
    <button
      ref="trigger"
      type="button"
      class="emoji-picker__trigger"
      :class="{ 'is-open': open, 'is-empty': !modelValue }"
      :popovertarget="`${id}-panel`"
      :disabled="disabled"
      aria-haspopup="dialog"
      :aria-expanded="open"
      :aria-label="
        modelValue ? `${label} : ${modelValue}, changer` : `${label} : choisir`
      "
    >
      <span v-if="modelValue">{{ modelValue }}</span>
      <Icon v-else name="lucide:smile-plus" size="17" />
      <slot />
    </button>

    <div
      :id="`${id}-panel`"
      ref="panel"
      popover="auto"
      class="emoji-panel"
      role="dialog"
      :aria-label="`${label} : choisir`"
      :style="position"
      @beforetoggle="beforeToggle"
      @toggle="onToggle"
      @click="onPanelClick"
      @keydown="onKeydown"
    >
      <template v-if="open">
        <div class="emoji-panel__search">
          <Icon name="lucide:search" size="15" />
          <input
            ref="searchInput"
            v-model="search"
            type="text"
            placeholder="Rechercher ou coller un emoji…"
            aria-label="Rechercher ou coller un emoji"
            autocomplete="off"
            spellcheck="false"
          />
          <button
            v-if="search"
            type="button"
            aria-label="Effacer la recherche"
            @click="((search = ''), searchInput?.focus())"
          >
            <Icon name="lucide:x" size="14" />
          </button>
        </div>

        <nav v-if="browsing" class="emoji-panel__tabs" aria-label="Catégories">
          <button
            v-for="(tab, index) in tabs"
            :key="tab.label"
            type="button"
            :class="{ 'is-active': section === index }"
            :title="tab.label"
            :aria-label="tab.label"
            @click="goTo(index)"
          >
            <Icon :name="tab.icon" size="16" />
          </button>
        </nav>

        <div
          ref="scroller"
          class="emoji-panel__scroll"
          @scroll.passive="onScroll"
          @click="onGridClick"
          @pointerover="setActive(cellOf($event.target))"
          @focusin="setActive(cellOf($event.target))"
        >
          <p v-if="failed" class="emoji-panel__note">
            Liste impossible à charger.
            <button type="button" @click="loadList">Réessayer</button>
          </p>
          <p v-else-if="!groups.length" class="emoji-panel__note">Chargement…</p>
          <section
            v-for="(entry, group) in sections"
            :key="entry.label"
            :aria-label="entry.label"
          >
            <h4>{{ entry.label }}</h4>
            <div class="emoji-panel__grid">
              <button
                v-for="(item, index) in entry.items"
                :key="index"
                type="button"
                tabindex="-1"
                :data-cell="`${group}-${index}`"
                :class="{
                  'is-active': active?.key === `${group}-${index}`,
                  'is-chosen': isChosen(item),
                }"
                :aria-label="item.name"
                :title="item.name"
              >
                {{ toned(item) }}
              </button>
            </div>
            <p v-if="!entry.items.length && groups.length" class="emoji-panel__note">
              Aucun emoji trouvé. Vous pouvez aussi en coller un ici.
            </p>
          </section>
        </div>

        <footer class="emoji-panel__foot">
          <span v-if="active" class="emoji-panel__preview">
            <i>{{ toned(active.item) }}</i> {{ active.item.name }}
          </span>
          <button
            v-else-if="clearable && modelValue"
            type="button"
            class="emoji-panel__clear"
            @click="clear"
          >
            <Icon name="lucide:x" size="13" /> Retirer {{ modelValue }}
          </button>
          <span v-else class="emoji-panel__preview">
            {{ multiple ? 'Choisissez-en plusieurs' : 'Choisissez un emoji' }}
          </span>
          <span class="emoji-panel__tones" role="group" aria-label="Teinte de peau">
            <button
              v-for="(entry, index) in SKIN_TONES"
              :key="index"
              type="button"
              :class="{ 'is-active': tone === index }"
              :aria-pressed="tone === index"
              :aria-label="index ? `Teinte de peau ${index}` : 'Sans teinte'"
              title="Teinte de peau"
              @click="chooseTone(index)"
            >
              ✋{{ entry }}
            </button>
          </span>
        </footer>
      </template>
    </div>
  </div>
</template>

<style scoped>
.emoji-picker {
  min-width: 0;
}
.emoji-picker__trigger {
  display: flex;
  width: var(--emoji-width, 100%);
  height: var(--emoji-size, 36px);
  align-items: center;
  justify-content: center;
  gap: 6px;
  padding: 0;
  border: 1px solid var(--emoji-border, var(--dp-line));
  border-radius: var(--emoji-radius, 9px);
  color: var(--dp-text-2);
  background: var(--emoji-bg, var(--dp-bg));
  font: inherit;
  font-size: 12px;
  line-height: 1;
  cursor: pointer;
  transition: border-color 0.12s ease;
}
.emoji-picker__trigger > span:not(.iconify) {
  color: var(--dp-text);
  font-size: calc(var(--emoji-size, 36px) * 0.52);
}
.emoji-picker__trigger:hover:not(:disabled) {
  border-color: var(--dp-line-strong);
  color: var(--dp-text);
}
.emoji-picker__trigger.is-open,
.emoji-picker__trigger:focus-visible {
  border-color: var(--dp-accent);
  outline: 0;
}
.emoji-picker__trigger:disabled {
  cursor: not-allowed;
  opacity: 0.5;
}

.emoji-panel {
  position: fixed;
  width: min(352px, calc(100vw - 16px));
  height: 400px;
  flex-direction: column;
  margin: 0;
  padding: 0;
  overflow: hidden;
  border: 1px solid var(--dp-line-strong);
  border-radius: 14px;
  color: var(--dp-text);
  background: var(--dp-panel);
  box-shadow: 0 12px 32px rgb(0 0 0 / 35%);
  font-size: 12px;
  font-weight: 500;
  letter-spacing: normal;
  text-align: left;
  text-transform: none;
  cursor: default;
  inset: auto;
}
.emoji-panel:popover-open {
  display: flex;
  animation: emoji-panel-in 0.12s ease-out;
}
@keyframes emoji-panel-in {
  from {
    opacity: 0;
    transform: translateY(-4px);
  }
}
.emoji-panel button {
  padding: 0;
  border: 0;
  color: inherit;
  background: none;
  font: inherit;
  cursor: pointer;
}

.emoji-panel__search {
  display: flex;
  flex: none;
  align-items: center;
  gap: 9px;
  padding: 0 14px;
  border-bottom: 1px solid var(--dp-line);
  color: var(--dp-text-2);
}
/* Trois classes : passe devant les styles des formulaires. */
.emoji-panel .emoji-panel__search input:not([type='checkbox'], [type='radio']) {
  width: 100%;
  min-width: 0;
  min-height: 0;
  height: 42px;
  padding: 0;
  border: 0;
  outline: 0;
  color: var(--dp-text);
  background: none;
  box-shadow: none;
  font-size: 13px;
  text-align: left;
}

.emoji-panel__tabs {
  display: flex;
  flex: none;
  gap: 2px;
  padding: 5px 8px;
  border-bottom: 1px solid var(--dp-line);
}
.emoji-panel__tabs button {
  display: grid;
  height: 28px;
  flex: 1;
  place-items: center;
  border-radius: 7px;
  color: var(--dp-text-2);
}
.emoji-panel__tabs button:hover {
  color: var(--dp-text);
  background: var(--dp-panel-3);
}
.emoji-panel__tabs button.is-active {
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}

.emoji-panel__scroll {
  position: relative;
  min-height: 0;
  flex: 1;
  padding: 0 8px 8px;
  overflow-y: auto;
  overscroll-behavior: contain;
}
.emoji-panel h4 {
  position: sticky;
  z-index: 1;
  top: 0;
  margin: 0;
  padding: 9px 4px 5px;
  color: var(--dp-text-2);
  background: var(--dp-panel);
  font-size: 11px;
  font-weight: 650;
}
.emoji-panel__grid {
  display: grid;
  grid-template-columns: repeat(8, minmax(0, 1fr));
}
.emoji-panel .emoji-panel__grid button {
  display: grid;
  height: 38px;
  place-items: center;
  border-radius: 9px;
  color: var(--dp-text);
  font-size: 23px;
  line-height: 1;
}
.emoji-panel .emoji-panel__grid button.is-active {
  background: var(--dp-panel-3);
}
.emoji-panel .emoji-panel__grid button.is-chosen {
  background: var(--dp-accent-soft);
  box-shadow: inset 0 0 0 1px var(--dp-accent-line);
}
.emoji-panel__note {
  margin: 0;
  padding: 12px 4px;
  color: var(--dp-text-2);
}
.emoji-panel .emoji-panel__note button {
  color: var(--dp-accent);
}

.emoji-panel__foot {
  display: flex;
  height: 42px;
  flex: none;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 0 10px 0 12px;
  border-top: 1px solid var(--dp-line);
  background: var(--dp-panel-2);
}
.emoji-panel__preview {
  min-width: 0;
  overflow: hidden;
  color: var(--dp-text-2);
  text-overflow: ellipsis;
  white-space: nowrap;
}
.emoji-panel .emoji-panel__preview i {
  margin-right: 5px;
  color: var(--dp-text);
  font-size: 19px;
  font-style: normal;
  vertical-align: -3px;
}
.emoji-panel .emoji-panel__clear {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  color: var(--dp-text-2);
}
.emoji-panel .emoji-panel__clear:hover {
  color: var(--dp-danger);
}
.emoji-panel__tones {
  display: flex;
  flex: none;
}
.emoji-panel .emoji-panel__tones button {
  width: 23px;
  height: 26px;
  border-radius: 6px;
  font-size: 14px;
  line-height: 1;
  opacity: 0.55;
}
.emoji-panel .emoji-panel__tones button:hover {
  opacity: 1;
}
.emoji-panel .emoji-panel__tones button.is-active {
  background: var(--dp-accent-soft);
  opacity: 1;
}

@media (prefers-reduced-motion: reduce) {
  .emoji-panel:popover-open {
    animation: none;
  }
}
</style>
