<script setup lang="ts">
/**
 * Schéma du corps du rapport d'autopsie : un clic sur l'image place une
 * blessure, une pastille se déplace en la glissant (souris ou doigt) et un
 * clic dessus met le focus sur sa description. Positions relatives à l'image
 * entière (face à gauche, dos à droite), de 0 à 1 depuis le coin haut gauche.
 */
export interface AutopsyWound {
  x: number;
  y: number;
  description: string;
}

export type AutopsyBody = "male" | "female";

const MAX_WOUNDS = 30;
/** Au-delà de ce déplacement (en pixels), un appui sur une pastille est un glissé. */
const DRAG_THRESHOLD = 4;
/** Pas des flèches du clavier sur une pastille sélectionnée. */
const KEY_STEP = 0.005;

const props = defineProps<{ disabled?: boolean }>();

const body = defineModel<AutopsyBody>("body", { required: true });
const wounds = defineModel<AutopsyWound[]>("wounds", { required: true });

const BODIES: { value: AutopsyBody; label: string }[] = [
  { value: "male", label: "Homme" },
  { value: "female", label: "Femme" },
];

const image = ref<HTMLImageElement | null>(null);
const selected = ref<number | null>(null);
const descriptions = ref<(HTMLTextAreaElement | null)[]>([]);

const imageUrl = computed(
  () => `/assets/img/autopsy/body-${body.value === "female" ? "female" : "male"}.png`,
);
const full = computed(() => wounds.value.length >= MAX_WOUNDS);

const clamp = (value: number) =>
  Math.round(Math.min(1, Math.max(0, value)) * 10000) / 10000;

/** Position relative (0..1) d'un point de l'écran dans l'image. */
function relativePosition(clientX: number, clientY: number) {
  const rect = image.value?.getBoundingClientRect();
  if (!rect || !rect.width || !rect.height) return null;
  return {
    x: clamp((clientX - rect.left) / rect.width),
    y: clamp((clientY - rect.top) / rect.height),
  };
}

function setWound(index: number, patch: Partial<AutopsyWound>) {
  wounds.value = wounds.value.map((wound, i) =>
    i === index ? { ...wound, ...patch } : wound,
  );
}

function focusDescription(index: number) {
  selected.value = index;
  void nextTick(() => descriptions.value[index]?.focus());
}

function addWound(event: MouseEvent) {
  if (props.disabled || full.value) return;
  const position = relativePosition(event.clientX, event.clientY);
  if (!position) return;
  wounds.value = [...wounds.value, { ...position, description: "" }];
  focusDescription(wounds.value.length - 1);
}

function removeWound(index: number) {
  if (props.disabled) return;
  wounds.value = wounds.value.filter((_, i) => i !== index);
  if (selected.value === index) selected.value = null;
  else if (selected.value !== null && selected.value > index) selected.value -= 1;
}

/* Glisser une pastille : pointer events, pour la souris comme pour le tactile. */
let drag: { index: number; pointerId: number; startX: number; startY: number; moved: boolean } | null =
  null;

function onMarkerPointerDown(index: number, event: PointerEvent) {
  if (props.disabled || event.button !== 0) return;
  drag = {
    index,
    pointerId: event.pointerId,
    startX: event.clientX,
    startY: event.clientY,
    moved: false,
  };
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  selected.value = index;
}

function onMarkerPointerMove(event: PointerEvent) {
  if (!drag || event.pointerId !== drag.pointerId) return;
  if (
    !drag.moved &&
    Math.hypot(event.clientX - drag.startX, event.clientY - drag.startY) < DRAG_THRESHOLD
  )
    return;
  drag.moved = true;
  event.preventDefault();
  const position = relativePosition(event.clientX, event.clientY);
  if (position) setWound(drag.index, position);
}

/** Vrai juste après un glissé : le clic qui suit ne sélectionne pas la pastille. */
let justDragged = false;

function onMarkerPointerUp(event: PointerEvent) {
  if (!drag || event.pointerId !== drag.pointerId) return;
  justDragged = drag.moved;
  drag = null;
}

function onMarkerClick(index: number) {
  if (justDragged) {
    justDragged = false;
    return;
  }
  focusDescription(index);
}

/** Flèches du clavier : déplacer la pastille qui a le focus (Maj : plus vite). */
function onMarkerKeydown(index: number, event: KeyboardEvent) {
  if (props.disabled) return;
  const step = event.shiftKey ? KEY_STEP * 5 : KEY_STEP;
  const wound = wounds.value[index];
  if (!wound) return;
  const moves: Record<string, [number, number]> = {
    ArrowLeft: [-step, 0],
    ArrowRight: [step, 0],
    ArrowUp: [0, -step],
    ArrowDown: [0, step],
  };
  const move = moves[event.key];
  if (move) {
    event.preventDefault();
    setWound(index, { x: clamp(wound.x + move[0]), y: clamp(wound.y + move[1]) });
  } else if (event.key === "Delete" || event.key === "Backspace") {
    event.preventDefault();
    removeWound(index);
  }
}

function setDescriptionRef(index: number, element: unknown) {
  descriptions.value[index] = element as HTMLTextAreaElement | null;
}

function woundLabel(index: number, wound: AutopsyWound) {
  const text = wound.description.trim();
  return `Blessure ${index + 1}${text ? ` : ${text}` : ""}. Glisser pour déplacer, flèches du clavier pour ajuster.`;
}
</script>

<template>
  <div class="body-diagram">
    <div class="body-diagram__toolbar">
      <div class="body-diagram__switch" role="radiogroup" aria-label="Schéma du corps">
        <button
          v-for="option in BODIES"
          :key="option.value"
          type="button"
          role="radio"
          class="body-diagram__switch-button"
          :class="{ 'is-active': body === option.value }"
          :aria-checked="body === option.value"
          :disabled="disabled"
          @click="body = option.value"
        >
          {{ option.label }}
        </button>
      </div>
      <p class="body-diagram__hint">
        <Icon name="lucide:mouse-pointer-click" size="13" aria-hidden="true" />
        <template v-if="full">Limite de {{ MAX_WOUNDS }} blessures atteinte.</template>
        <template v-else
          >Cliquez sur le schéma pour placer une blessure, glissez une pastille pour la
          déplacer.</template
        >
      </p>
    </div>

    <div class="body-diagram__stage">
      <div class="body-diagram__frame">
        <img
          ref="image"
          :src="imageUrl"
          :alt="`Schéma du corps (${body === 'female' ? 'femme' : 'homme'}) : face à gauche, dos à droite`"
          class="body-diagram__image"
          :class="{ 'is-full': full || disabled }"
          draggable="false"
          @click="addWound"
        />
        <button
          v-for="(wound, index) in wounds"
          :key="index"
          type="button"
          class="body-diagram__marker"
          :class="{ 'is-selected': selected === index }"
          :style="{ left: `${wound.x * 100}%`, top: `${wound.y * 100}%` }"
          :aria-label="woundLabel(index, wound)"
          :title="wound.description || `Blessure ${index + 1}`"
          :disabled="disabled"
          @pointerdown="onMarkerPointerDown(index, $event)"
          @pointermove="onMarkerPointerMove"
          @pointerup="onMarkerPointerUp"
          @pointercancel="onMarkerPointerUp"
          @click="onMarkerClick(index)"
          @keydown="onMarkerKeydown(index, $event)"
        >
          {{ index + 1 }}
        </button>
      </div>
    </div>

    <ol v-if="wounds.length" class="body-diagram__list">
      <li
        v-for="(wound, index) in wounds"
        :key="index"
        class="body-diagram__item"
        :class="{ 'is-selected': selected === index }"
      >
        <label :for="`autopsy-wound-${index}`" class="body-diagram__item-label">
          <span class="body-diagram__dot" aria-hidden="true">{{ index + 1 }}</span>
          Blessure {{ index + 1 }}
        </label>
        <textarea
          :id="`autopsy-wound-${index}`"
          :ref="(element) => setDescriptionRef(index, element)"
          :value="wound.description"
          rows="2"
          maxlength="4000"
          placeholder="Description de la blessure"
          :disabled="disabled"
          @focus="selected = index"
          @input="setWound(index, { description: ($event.target as HTMLTextAreaElement).value })"
        ></textarea>
        <button
          type="button"
          class="body-diagram__remove"
          :aria-label="`Supprimer la blessure ${index + 1}`"
          title="Supprimer"
          :disabled="disabled"
          @click="removeWound(index)"
        >
          <Icon name="lucide:trash-2" size="14" />
        </button>
      </li>
    </ol>
    <p v-else class="body-diagram__empty">Aucune blessure placée sur le schéma.</p>
  </div>
</template>

<style scoped>
.body-diagram {
  display: grid;
  gap: 12px;
}
.body-diagram__toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}
.body-diagram__switch {
  display: inline-flex;
  padding: 3px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  background: var(--dp-bg);
}
.body-diagram__switch-button {
  min-height: 30px;
  padding: 0 14px;
  border: 0;
  border-radius: 6px;
  color: var(--dp-text-2);
  background: transparent;
  font: inherit;
  font-size: 11px;
  font-weight: 650;
  cursor: pointer;
}
.body-diagram__switch-button.is-active {
  color: color-mix(in srgb, var(--dp-accent) 15%, var(--dp-on-accent));
  background: var(--dp-accent);
}
.body-diagram__switch-button:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}
.body-diagram__hint {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  margin: 0;
  color: var(--dp-text-dim);
  font-size: 11px;
}

.body-diagram__stage {
  display: flex;
  justify-content: center;
  padding: 10px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  /* Les images ont un fond blanc : un fond clair évite le cadre noir en thème sombre. */
  background: #fff;
}
.body-diagram__frame {
  position: relative;
  width: min(100%, 620px);
  line-height: 0;
}
.body-diagram__image {
  display: block;
  width: 100%;
  height: auto;
  cursor: crosshair;
  user-select: none;
  -webkit-user-drag: none;
}
.body-diagram__image.is-full {
  cursor: default;
}
.body-diagram__marker {
  position: absolute;
  display: grid;
  width: 24px;
  height: 24px;
  place-items: center;
  padding: 0;
  transform: translate(-50%, -50%);
  border: 2px solid #fff;
  border-radius: 50%;
  color: #fff;
  background: #dc2626;
  box-shadow: 0 1px 4px rgba(0, 0, 0, 0.45);
  font: inherit;
  font-size: 11px;
  font-weight: 800;
  line-height: 1;
  cursor: grab;
  touch-action: none;
  user-select: none;
}
.body-diagram__marker:active {
  cursor: grabbing;
}
.body-diagram__marker.is-selected,
.body-diagram__marker:focus-visible {
  outline: 3px solid color-mix(in srgb, #dc2626 45%, transparent);
  outline-offset: 2px;
  z-index: 1;
}
.body-diagram__marker:disabled {
  cursor: default;
}

.body-diagram__list {
  display: grid;
  gap: 8px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.body-diagram__item {
  display: grid;
  grid-template-columns: 120px minmax(0, 1fr) auto;
  align-items: start;
  gap: 10px;
  padding: 8px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  background: var(--dp-panel-2);
}
.body-diagram__item.is-selected {
  border-color: color-mix(in srgb, #dc2626 55%, transparent);
}
.body-diagram__item-label {
  display: inline-flex;
  min-height: 36px;
  align-items: center;
  gap: 8px;
  color: var(--dp-text-2);
  font-size: 11px;
  font-weight: 700;
}
.body-diagram__dot {
  display: grid;
  width: 20px;
  height: 20px;
  flex-shrink: 0;
  place-items: center;
  border-radius: 50%;
  color: #fff;
  background: #dc2626;
  font-size: 10px;
  font-weight: 800;
}
.body-diagram__item textarea {
  width: 100%;
  min-height: 36px;
  padding: 8px 10px;
  border: 1px solid var(--dp-line);
  border-radius: 8px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 12px;
  resize: vertical;
}
.body-diagram__item textarea:focus-visible {
  border-color: var(--dp-accent);
  outline: 2px solid color-mix(in srgb, var(--dp-accent) 14%, transparent);
  outline-offset: 0;
}
.body-diagram__remove {
  display: grid;
  width: 36px;
  height: 36px;
  place-items: center;
  border: 1px solid var(--dp-line);
  border-radius: 8px;
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
  cursor: pointer;
}
.body-diagram__remove:hover:not(:disabled) {
  border-color: var(--dp-danger-line);
}
.body-diagram__remove:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}
.body-diagram__remove:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}
.body-diagram__empty {
  margin: 0;
  color: var(--dp-text-dim);
  font-size: 11px;
  text-align: center;
}

@media (max-width: 640px) {
  .body-diagram__item {
    grid-template-columns: minmax(0, 1fr) auto;
  }
  .body-diagram__item textarea {
    grid-column: 1 / -1;
    grid-row: 2;
  }
}
</style>
