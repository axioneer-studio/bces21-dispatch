<script setup lang="ts">
/**
 * Recherche d'une page, rangée dans le header commun (à placer dans
 * <AppHeaderResources>) : collée à droite, même hauteur que les pastilles.
 * Ctrl+K (ou Cmd+K, ou « / » hors d'un champ) y place le curseur ; Échap la vide.
 * Slot `hint` : aide affichée sous le champ quand il a le curseur et est vide.
 */
const props = withDefaults(
  defineProps<{
    placeholder?: string
    label?: string
    /** Recherche en cours : la loupe devient un indicateur de chargement. */
    busy?: boolean
    /** Largeur maximale du champ. */
    width?: string
  }>(),
  { placeholder: 'Rechercher…', label: 'Rechercher', busy: false, width: '280px' },
)
const model = defineModel<string>({ default: '' })
const input = ref<HTMLInputElement | null>(null)

function focus() {
  input.value?.focus()
  input.value?.select()
}
defineExpose({ focus })

function onShortcut(event: KeyboardEvent) {
  const target = event.target as HTMLElement | null
  const typing =
    target instanceof HTMLInputElement ||
    target instanceof HTMLTextAreaElement ||
    target?.isContentEditable
  if (
    ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') ||
    (event.key === '/' && !typing)
  ) {
    event.preventDefault()
    input.value?.focus()
    input.value?.select()
  }
}
onMounted(() => window.addEventListener('keydown', onShortcut))
onBeforeUnmount(() => window.removeEventListener('keydown', onShortcut))

function onEscape() {
  if (model.value) model.value = ''
  else input.value?.blur()
}
</script>

<template>
  <label
    class="header-search"
    :class="{ 'is-filled': model }"
    :style="{ '--header-search-width': props.width }"
  >
    <Icon
      :name="props.busy ? 'lucide:loader-circle' : 'lucide:search'"
      size="13"
      :class="{ 'header-search__spin': props.busy }"
    />
    <input
      ref="input"
      v-model="model"
      type="search"
      :placeholder="props.placeholder"
      :aria-label="props.label"
      @keydown.escape.prevent="onEscape"
    />
    <button
      v-if="model"
      type="button"
      class="header-search__clear"
      aria-label="Effacer la recherche"
      title="Effacer (Échap)"
      @click="
        () => {
          model = ''
          input?.focus()
        }
      "
    >
      <Icon name="lucide:x" size="12" />
    </button>
    <kbd v-else aria-hidden="true">Ctrl K</kbd>
    <span v-if="$slots.hint && !model" class="header-search__hint" role="note"
      ><slot name="hint"
    /></span>
  </label>
</template>

<style scoped>
.header-search {
  position: relative;
  display: inline-flex;
  width: min(var(--header-search-width, 280px), 100%);
  height: 30px;
  align-items: center;
  gap: 7px;
  margin-left: auto;
  padding: 0 6px 0 11px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  color: var(--dp-text-dim);
  background: var(--dp-panel);
  cursor: text;
  transition:
    border-color 0.15s ease,
    box-shadow 0.15s ease;
}
.header-search:hover {
  border-color: var(--dp-line-strong);
}
.header-search:focus-within {
  border-color: var(--dp-accent-line);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--dp-accent) 16%, transparent);
  color: var(--dp-accent);
}
.header-search input {
  flex: 1;
  min-width: 0;
  border: 0;
  outline: 0;
  color: var(--dp-text);
  background: transparent;
  font: inherit;
  font-size: 12px;
}
.header-search input::placeholder {
  color: var(--dp-text-dim);
}
/* La croix du navigateur fait doublon avec la nôtre. */
.header-search input::-webkit-search-cancel-button {
  appearance: none;
}
.header-search kbd {
  flex-shrink: 0;
  padding: 1px 6px;
  border: 1px solid var(--dp-line);
  border-radius: 6px;
  color: var(--dp-text-dim);
  background: var(--dp-panel-2);
  font: inherit;
  font-size: 9.5px;
  font-weight: 650;
}
.header-search__clear {
  display: grid;
  width: 20px;
  height: 20px;
  flex-shrink: 0;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 999px;
  color: var(--dp-text-2);
  background: var(--dp-panel-2);
  cursor: pointer;
}
.header-search__clear:hover {
  color: var(--dp-text);
  background: var(--dp-line);
}
.header-search__spin {
  animation: header-search-spin 0.8s linear infinite;
}
@keyframes header-search-spin {
  to {
    transform: rotate(360deg);
  }
}
/* Aide sous le champ, le temps de taper. */
.header-search__hint {
  position: absolute;
  z-index: 40;
  top: calc(100% + 8px);
  right: 0;
  left: 0;
  display: none;
  padding: 9px 11px;
  border: 1px solid var(--dp-line-strong);
  border-radius: 12px;
  color: var(--dp-text-2);
  background: var(--dp-panel);
  box-shadow: 0 12px 28px rgb(0 0 0 / 0.35);
  font-size: 11px;
  line-height: 1.5;
  cursor: default;
}
.header-search:focus-within .header-search__hint {
  display: block;
}
</style>
