<script setup lang="ts">
/**
 * Pastille de couleur, à la place de celle du navigateur : dégradé, teinte,
 * couleurs prêtes à l'emploi, code hexadécimal et pipette si le navigateur en
 * a une. Sans couleur, la pastille est en pointillés.
 *
 * `update:modelValue` suit chaque geste ; `change` n'arrive qu'à la fermeture
 * du panneau (pour enregistrer une seule fois). Taille et arrondi se règlent
 * avec --swatch-size et --swatch-radius.
 */
const props = withDefaults(
  defineProps<{ label: string; fallback?: string; disabled?: boolean }>(),
  { fallback: '#46996d', disabled: false },
)
const model = defineModel<string | null>({ required: true })
const emit = defineEmits<{ change: [color: string] }>()

const SWATCHES = [
  '#d9534f',
  '#e67e22',
  '#f1c40f',
  '#8bc34a',
  '#46996d',
  '#1abc9c',
  '#3498db',
  '#3d5afe',
  '#9b59b6',
  '#e84393',
  '#8d6e63',
  '#94a3b8',
]
const KEY_STEP = 0.02

interface EyeDropperApi {
  open: () => Promise<{ sRGBHex: string }>
}

const id = useId()
const trigger = useTemplateRef<HTMLButtonElement>('trigger')
const panel = useTemplateRef<HTMLElement>('panel')
const area = useTemplateRef<HTMLElement>('area')
const { open, position, place, close, onBeforeToggle, onPanelClick } = useFieldPopover(
  trigger,
  panel,
)
const canPickOnScreen = ref(false)
onMounted(() => {
  canPickOnScreen.value = 'EyeDropper' in window
})

const current = computed(() => normalizeHex(model.value ?? ''))
const color = ref(current.value ?? normalizeHex(props.fallback) ?? '#46996d')
// Gardée à part : un gris ou un noir n'a plus de teinte à relire.
const hsv = ref(hexToHsv(color.value))
const hexText = ref(color.value)
let colorAtOpen: string | null = null

function sync(next: string) {
  if (next === color.value) return
  color.value = next
  hsv.value = hexToHsv(next)
  hexText.value = next
}
watch(current, (next) => sync(next ?? normalizeHex(props.fallback) ?? color.value))

function setHsv(next: Partial<Hsv>) {
  hsv.value = { ...hsv.value, ...next }
  color.value = hsvToHex(hsv.value)
  hexText.value = color.value
  model.value = color.value
}
function setHex(next: string) {
  sync(next)
  model.value = next
}

const clamp = (value: number) => Math.max(0, Math.min(1, value))
function onAreaPointer(event: PointerEvent) {
  const box = area.value?.getBoundingClientRect()
  if (!box) return
  if (event.type === 'pointerdown') area.value?.setPointerCapture(event.pointerId)
  else if (!area.value?.hasPointerCapture(event.pointerId)) return
  setHsv({
    s: clamp((event.clientX - box.left) / box.width),
    v: 1 - clamp((event.clientY - box.top) / box.height),
  })
}
function onAreaKeydown(event: KeyboardEvent) {
  const step = event.shiftKey ? KEY_STEP * 5 : KEY_STEP
  const { s, v } = hsv.value
  const moves: Record<string, Partial<Hsv>> = {
    ArrowLeft: { s: clamp(s - step) },
    ArrowRight: { s: clamp(s + step) },
    ArrowUp: { v: clamp(v + step) },
    ArrowDown: { v: clamp(v - step) },
  }
  const move = moves[event.key]
  if (!move) return
  event.preventDefault()
  setHsv(move)
}

function onHexInput(event: Event) {
  hexText.value = (event.target as HTMLInputElement).value
  // Trois chiffres peuvent être le début de six : lus en quittant le champ.
  const next = hexText.value.replace('#', '').length === 6 && normalizeHex(hexText.value)
  if (next) setHex(next)
}
function finishHex() {
  const next = normalizeHex(hexText.value)
  if (next && next !== color.value) setHex(next)
  hexText.value = color.value
}

async function pickOnScreen() {
  const EyeDropper = (window as unknown as { EyeDropper: new () => EyeDropperApi })
    .EyeDropper
  try {
    const { sRGBHex } = await new EyeDropper().open()
    const next = normalizeHex(sRGBHex)
    if (!next) return
    setHex(next)
    // La pipette a pu fermer le panneau avant de rendre sa couleur.
    if (!open.value) emit('change', next)
  } catch {
    // Pipette annulée avec Échap.
  }
}

function beforeToggle(event: Event) {
  onBeforeToggle(event)
  if (open.value) {
    colorAtOpen = current.value
    return
  }
  finishHex()
  if (current.value && current.value !== colorAtOpen) emit('change', current.value)
}
function onToggle() {
  if (!open.value) return
  place()
  area.value?.focus({ preventScroll: true })
}
function onEscape(event: KeyboardEvent) {
  if (!open.value) return
  // Échap ferme le panneau, pas la fenêtre derrière.
  event.stopPropagation()
  event.preventDefault()
  close()
}
</script>

<template>
  <span class="color-field" @keydown.esc="onEscape">
    <button
      ref="trigger"
      type="button"
      class="color-field__trigger"
      :class="{ 'is-empty': !current, 'is-open': open }"
      :style="current ? { '--swatch': current } : undefined"
      :popovertarget="`${id}-panel`"
      :disabled="disabled"
      aria-haspopup="dialog"
      :aria-expanded="open"
      :aria-label="`${label} : ${current ?? 'aucune'}`"
      :title="current ? `${label} : ${current}` : `${label} : aucune`"
    >
      <Icon v-if="!current" name="lucide:palette" size="13" />
    </button>

    <div
      :id="`${id}-panel`"
      ref="panel"
      popover="auto"
      class="color-panel"
      role="dialog"
      :aria-label="label"
      :style="position"
      @beforetoggle="beforeToggle"
      @toggle="onToggle"
      @click="onPanelClick"
    >
      <div
        ref="area"
        class="color-panel__area"
        :style="{ '--hue': `hsl(${hsv.h} 100% 50%)` }"
        role="slider"
        tabindex="0"
        aria-label="Saturation et luminosité"
        aria-valuemin="0"
        aria-valuemax="100"
        :aria-valuenow="Math.round(hsv.s * 100)"
        :aria-valuetext="`Saturation ${Math.round(hsv.s * 100)} %, luminosité ${Math.round(hsv.v * 100)} %`"
        @pointerdown="onAreaPointer"
        @pointermove="onAreaPointer"
        @keydown="onAreaKeydown"
      >
        <span
          :style="{
            left: `${hsv.s * 100}%`,
            top: `${(1 - hsv.v) * 100}%`,
            background: color,
          }"
        />
      </div>
      <input
        class="color-panel__hue"
        type="range"
        min="0"
        max="359"
        :value="Math.round(hsv.h)"
        aria-label="Teinte"
        @input="setHsv({ h: Number(($event.target as HTMLInputElement).value) })"
      />
      <div class="color-panel__swatches" role="group" aria-label="Couleurs proposées">
        <button
          v-for="swatch in SWATCHES"
          :key="swatch"
          type="button"
          :style="{ background: swatch }"
          :class="{ 'is-selected': swatch === current }"
          :aria-pressed="swatch === current"
          :aria-label="swatch"
          @click="setHex(swatch)"
        />
      </div>
      <footer>
        <span class="color-panel__preview" :style="{ background: color }" />
        <input
          class="color-panel__hex"
          type="text"
          :value="hexText"
          maxlength="7"
          autocomplete="off"
          spellcheck="false"
          aria-label="Code hexadécimal"
          @input="onHexInput"
          @blur="finishHex"
          @keydown.enter.prevent.stop="close"
        />
        <button
          v-if="canPickOnScreen"
          type="button"
          class="color-panel__pick"
          title="Prendre une couleur à l’écran"
          aria-label="Prendre une couleur à l’écran"
          @click="pickOnScreen"
        >
          <Icon name="lucide:pipette" size="15" />
        </button>
        <button type="button" class="color-panel__ok" @click="close">OK</button>
      </footer>
    </div>
  </span>
</template>

<style scoped>
.color-field {
  display: inline-grid;
  flex: none;
}
.color-field__trigger {
  display: grid;
  width: var(--swatch-size, 34px);
  height: var(--swatch-size, 34px);
  place-items: center;
  padding: 0;
  border: 2px solid color-mix(in srgb, var(--swatch, transparent) 55%, var(--dp-line));
  border-radius: var(--swatch-radius, 10px);
  color: var(--dp-text-dim);
  background: var(--swatch, transparent);
  box-shadow: inset 0 0 0 2px var(--dp-panel-2);
  transition:
    transform 0.15s,
    border-color 0.15s;
}
.color-field__trigger.is-empty {
  border-style: dashed;
  border-color: var(--dp-line-strong);
  box-shadow: none;
}
.color-field__trigger:hover:not(:disabled) {
  transform: scale(1.08);
}
.color-field__trigger:focus-visible,
.color-field__trigger.is-open {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}
.color-field__trigger:disabled {
  cursor: not-allowed;
  opacity: 0.55;
}

.color-panel {
  position: fixed;
  inset: auto;
  width: 244px;
  max-width: calc(100vw - 16px);
  margin: 0;
  padding: 12px;
  border: 1px solid var(--dp-line-strong);
  border-radius: 14px;
  overflow-y: auto;
  color: var(--dp-text);
  background: var(--dp-panel);
  box-shadow: 0 12px 32px rgb(0 0 0 / 35%);
  cursor: default;
}
.color-panel:popover-open {
  animation: color-panel-in 0.12s ease-out;
}
@keyframes color-panel-in {
  from {
    opacity: 0;
    transform: translateY(-4px);
  }
}
.color-panel__area {
  position: relative;
  height: 140px;
  border-radius: 9px;
  background:
    linear-gradient(to top, #000, transparent),
    linear-gradient(to right, #fff, var(--hue));
  cursor: crosshair;
  touch-action: none;
}
.color-panel__area:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}
.color-panel__area span {
  position: absolute;
  width: 16px;
  height: 16px;
  border: 2px solid #fff;
  border-radius: 50%;
  box-shadow: 0 0 0 1px rgb(0 0 0 / 45%);
  pointer-events: none;
  transform: translate(-50%, -50%);
}
.color-panel__hue {
  display: block;
  width: 100%;
  height: 12px;
  margin: 14px 0;
  border-radius: 999px;
  outline: 0;
  appearance: none;
  background: linear-gradient(
    to right,
    #f00,
    #ff0 16.6%,
    #0f0 33.3%,
    #0ff 50%,
    #00f 66.6%,
    #f0f 83.3%,
    #f00
  );
  cursor: pointer;
}
.color-panel__hue::-webkit-slider-thumb {
  width: 18px;
  height: 18px;
  border: 3px solid #fff;
  border-radius: 50%;
  appearance: none;
  background: transparent;
  box-shadow: 0 0 0 1px rgb(0 0 0 / 45%);
}
.color-panel__hue::-moz-range-thumb {
  width: 12px;
  height: 12px;
  border: 3px solid #fff;
  border-radius: 50%;
  background: transparent;
  box-shadow: 0 0 0 1px rgb(0 0 0 / 45%);
}
.color-panel__hue:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 3px;
}
.color-panel__swatches {
  display: grid;
  grid-template-columns: repeat(6, 1fr);
  gap: 7px;
}
.color-panel__swatches button {
  height: 26px;
  padding: 0;
  border-radius: 7px;
  transition: transform 0.12s ease;
}
.color-panel__swatches button:hover {
  transform: scale(1.08);
}
.color-panel__swatches .is-selected,
.color-panel__swatches button:focus-visible {
  outline: 2px solid var(--dp-text);
  outline-offset: 2px;
}
.color-panel footer {
  display: flex;
  align-items: center;
  gap: 7px;
  margin-top: 12px;
  padding-top: 12px;
  border-top: 1px solid var(--dp-line);
}
.color-panel__preview {
  width: 30px;
  height: 30px;
  flex: none;
  border-radius: 8px;
}
.color-panel__hex {
  width: 100%;
  min-width: 0;
  height: 30px;
  flex: 1;
  padding: 0 8px;
  border: 1px solid var(--dp-line);
  border-radius: 8px;
  outline: 0;
  color: var(--dp-text);
  background: var(--dp-bg);
  font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  font-size: 12px;
}
.color-panel__hex:focus {
  border-color: var(--dp-accent);
}
.color-panel__pick,
.color-panel__ok {
  display: grid;
  height: 30px;
  flex: none;
  place-items: center;
  padding: 0 8px;
  border-radius: 8px;
  color: var(--dp-text-2);
  font-size: 12px;
  font-weight: 650;
}
.color-panel__pick:hover {
  color: var(--dp-text);
  background: var(--dp-panel-3);
}
.color-panel__ok {
  color: var(--dp-on-accent);
  background: var(--dp-accent);
}
.color-panel__pick:focus-visible,
.color-panel__ok:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}
@media (prefers-reduced-motion: reduce) {
  .color-panel:popover-open {
    animation: none;
  }
}
</style>
