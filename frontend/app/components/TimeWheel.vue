<script setup lang="ts">
/**
 * Molette d'heures ou de minutes (DateField) : la valeur choisie reste au
 * centre. On la change en faisant défiler, en glissant ou en cliquant un autre
 * nombre, de `step` en `step` ; les flèches du clavier vont de un en un.
 */
const props = withDefaults(
  defineProps<{ label: string; count: number; start: number; step?: number }>(),
  { step: 1 },
)
/** `null` : rien de choisi, la molette attend sur `start`. */
const model = defineModel<number | null>({ required: true })

const ITEM_HEIGHT = 33
const OFFSETS = [-3, -2, -1, 0, 1, 2, 3]
const WHEEL_NOTCH = 50

const root = useTemplateRef<HTMLElement>('root')
const current = computed(() => model.value ?? props.start)
const pad = (value: number) => String(value).padStart(2, '0')

/** Nombre situé `offset` crans plus loin : 37 → 40, 45… avec un pas de 5. */
function at(offset: number) {
  if (!offset) return current.value
  const round = offset > 0 ? Math.floor : Math.ceil
  const next = (round(current.value / props.step) + offset) * props.step
  return (next + props.count) % props.count
}
const items = computed(() => OFFSETS.map((offset) => ({ offset, value: at(offset) })))

let scrolled = 0
function onWheel(event: WheelEvent) {
  scrolled += event.deltaMode ? Math.sign(event.deltaY) * WHEEL_NOTCH : event.deltaY
  const notches = Math.trunc(scrolled / WHEEL_NOTCH)
  if (!notches) return
  scrolled = 0
  model.value = at(Math.sign(notches))
}

let pressedAt: number | null = null
let dragged = false
function onPointerdown(event: PointerEvent) {
  pressedAt = event.clientY
  dragged = false
  root.value?.setPointerCapture(event.pointerId)
}
function onPointermove(event: PointerEvent) {
  if (pressedAt === null) return
  const notches = Math.trunc((pressedAt - event.clientY) / ITEM_HEIGHT)
  if (!notches) return
  dragged = true
  pressedAt = event.clientY
  model.value = at(Math.sign(notches))
}
function onPointerup(event: PointerEvent) {
  const box = root.value?.getBoundingClientRect()
  if (pressedAt !== null && !dragged && box) {
    const center = box.top + box.height / 2
    model.value = at(Math.round((event.clientY - center) / ITEM_HEIGHT))
  }
  pressedAt = null
}

function onKeydown(event: KeyboardEvent) {
  const moves: Record<string, () => number> = {
    ArrowUp: () => (current.value - 1 + props.count) % props.count,
    ArrowDown: () => (current.value + 1) % props.count,
    PageUp: () => at(-3),
    PageDown: () => at(3),
    Home: () => 0,
    End: () => props.count - 1,
  }
  const move = moves[event.key]
  if (!move) return
  event.preventDefault()
  model.value = move()
}
</script>

<template>
  <div
    ref="root"
    class="time-wheel"
    :class="{ 'is-empty': model === null }"
    role="spinbutton"
    tabindex="0"
    :aria-label="label"
    aria-valuemin="0"
    :aria-valuemax="count - 1"
    :aria-valuenow="model ?? undefined"
    :aria-valuetext="model === null ? 'Non choisi' : pad(model)"
    @wheel.prevent="onWheel"
    @pointerdown="onPointerdown"
    @pointermove="onPointermove"
    @pointerup="onPointerup"
    @pointercancel="pressedAt = null"
    @keydown="onKeydown"
  >
    <span
      v-for="item in items"
      :key="item.value"
      :class="{ 'is-current': !item.offset }"
      :style="{
        opacity: 1 - Math.abs(item.offset) * 0.27,
        transform: `translateY(${item.offset * ITEM_HEIGHT}px)`,
      }"
      aria-hidden="true"
    >
      {{ pad(item.value) }}
    </span>
  </div>
</template>

<style scoped>
.time-wheel {
  position: relative;
  width: 58px;
  height: 231px;
  overflow: hidden;
  border-radius: 10px;
  outline: 0;
  cursor: ns-resize;
  touch-action: none;
  user-select: none;
}
.time-wheel::before {
  position: absolute;
  inset: 97px 0;
  border-radius: 9px;
  background: var(--dp-accent);
  content: '';
}
.time-wheel.is-empty::before {
  background: var(--dp-panel-3);
}
.time-wheel:focus-visible::before {
  box-shadow:
    0 0 0 2px var(--dp-panel),
    0 0 0 4px var(--dp-accent);
}
.time-wheel span {
  position: absolute;
  inset: 99px 0;
  display: grid;
  place-items: center;
  color: var(--dp-text-2);
  font-size: 14px;
  font-variant-numeric: tabular-nums;
  transition:
    opacity 0.12s ease-out,
    transform 0.12s ease-out;
}
.time-wheel .is-current {
  color: var(--dp-on-accent);
  font-size: 18px;
  font-weight: 700;
}
.time-wheel.is-empty .is-current {
  color: var(--dp-text);
}
@media (prefers-reduced-motion: reduce) {
  .time-wheel span {
    transition: none;
  }
}
</style>
