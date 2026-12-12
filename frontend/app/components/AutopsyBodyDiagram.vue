<script setup lang="ts">
/**
 * Schéma du corps du rapport d'autopsie. Une blessure a un ou plusieurs points
 * qui portent tous son numéro, reliés par un trait à un point central : un clic
 * sur l'image crée une blessure, « + point »
 * (ou Maj+clic sur la blessure sélectionnée) lui ajoute des points. Une pastille
 * se déplace en la glissant (souris ou doigt) ; Suppr retire ce point. Positions
 * relatives à l'image entière (face à gauche, dos à droite), de 0 à 1 depuis le
 * coin haut gauche.
 */
export interface AutopsyPoint {
  x: number
  y: number
}

export interface AutopsyWound {
  points: AutopsyPoint[]
  description: string
}

export type AutopsyBody = 'male' | 'female'

const MAX_WOUNDS = 30
/**
 * Blessure toujours présente, en dernier et sans point : traces de la
 * réanimation. Ajoutée d'office au PDF (modèle `report.typ`), pas aux données.
 */
const FIXED_WOUND = 'Brûlures légères défibrillateur. Injection d’adrénaline'
const MAX_POINTS = 10
/** Au-delà de ce déplacement (en pixels), un appui sur une pastille est un glissé. */
const DRAG_THRESHOLD = 4
/** Pas des flèches du clavier sur une pastille sélectionnée. */
const KEY_STEP = 0.005

const props = defineProps<{ disabled?: boolean }>()

const body = defineModel<AutopsyBody>('body', { required: true })
const wounds = defineModel<AutopsyWound[]>('wounds', { required: true })

const BODIES: { value: AutopsyBody; label: string }[] = [
  { value: 'male', label: 'Homme' },
  { value: 'female', label: 'Femme' },
]

const image = ref<HTMLImageElement | null>(null)
/** Blessure sélectionnée : toutes ses pastilles sont mises en avant. */
const selected = ref<number | null>(null)
/** Blessure à laquelle un clic sur le schéma ajoute un point (mode « + point »). */
const adding = ref<number | null>(null)
const descriptions = ref<(HTMLTextAreaElement | null)[]>([])

const imageUrl = computed(
  () => `/assets/img/autopsy/body-${body.value === 'female' ? 'female' : 'male'}.png`,
)
const full = computed(() => wounds.value.length >= MAX_WOUNDS)
const addingFull = computed(
  () =>
    adding.value !== null &&
    (wounds.value[adding.value]?.points.length ?? 0) >= MAX_POINTS,
)
/** Le schéma n'accepte plus de clic (rien à créer ni à compléter). */
const locked = computed(
  () => props.disabled || (adding.value === null ? full.value : addingFull.value),
)

/**
 * Blessures à plusieurs points : chaque point est relié par un trait à un point
 * central, au milieu de ses points (barycentre).
 */
const links = computed(() =>
  wounds.value.flatMap((wound, woundIndex) => {
    const count = wound.points.length
    if (count < 2) return []
    const hub = {
      x: wound.points.reduce((sum, point) => sum + point.x, 0) / count,
      y: wound.points.reduce((sum, point) => sum + point.y, 0) / count,
    }
    return [{ woundIndex, hub, points: wound.points }]
  }),
)

/** Toutes les pastilles, à plat, avec la blessure et le point qu'elles représentent. */
const markers = computed(() =>
  wounds.value.flatMap((wound, woundIndex) =>
    wound.points.map((point, pointIndex) => ({ woundIndex, pointIndex, ...point })),
  ),
)

const clamp = (value: number) =>
  Math.round(Math.min(1, Math.max(0, value)) * 10000) / 10000

/** Position relative (0..1) d'un point de l'écran dans l'image. */
function relativePosition(clientX: number, clientY: number): AutopsyPoint | null {
  const rect = image.value?.getBoundingClientRect()
  if (!rect || !rect.width || !rect.height) return null
  return {
    x: clamp((clientX - rect.left) / rect.width),
    y: clamp((clientY - rect.top) / rect.height),
  }
}

function setWound(index: number, patch: Partial<AutopsyWound>) {
  wounds.value = wounds.value.map((wound, i) =>
    i === index ? { ...wound, ...patch } : wound,
  )
}

function setPoint(woundIndex: number, pointIndex: number, point: AutopsyPoint) {
  const wound = wounds.value[woundIndex]
  if (!wound) return
  setWound(woundIndex, {
    points: wound.points.map((current, i) => (i === pointIndex ? point : current)),
  })
}

function focusDescription(index: number) {
  selected.value = index
  void nextTick(() => descriptions.value[index]?.focus())
}

function addPoint(index: number, point: AutopsyPoint) {
  const wound = wounds.value[index]
  if (!wound || wound.points.length >= MAX_POINTS) return
  setWound(index, { points: [...wound.points, point] })
  selected.value = index
}

function onImageClick(event: MouseEvent) {
  if (props.disabled) return
  const position = relativePosition(event.clientX, event.clientY)
  if (!position) return
  // Mode « + point », ou Maj+clic : un point de plus pour la blessure en cours.
  const target = adding.value ?? (event.shiftKey ? selected.value : null)
  if (target !== null && wounds.value[target]) {
    addPoint(target, position)
    return
  }
  if (full.value) return
  // Indice calculé avant : le modèle n'est relu qu'au rendu suivant.
  const index = wounds.value.length
  wounds.value = [...wounds.value, { points: [position], description: '' }]
  focusDescription(index)
}

function toggleAdding(index: number) {
  if (props.disabled) return
  adding.value = adding.value === index ? null : index
  if (adding.value !== null) selected.value = index
}

/** Décale un indice de blessure après la suppression de la blessure `removed`. */
function shifted(value: number | null, removed: number) {
  if (value === null || value === removed) return null
  return value > removed ? value - 1 : value
}

function removeWound(index: number) {
  if (props.disabled) return
  wounds.value = wounds.value.filter((_, i) => i !== index)
  descriptions.value.splice(index, 1)
  selected.value = shifted(selected.value, index)
  adding.value = shifted(adding.value, index)
}

/** Retire un point ; la blessure disparaît avec son dernier point. */
function removePoint(woundIndex: number, pointIndex: number) {
  if (props.disabled) return
  const wound = wounds.value[woundIndex]
  if (!wound) return
  if (wound.points.length <= 1) {
    removeWound(woundIndex)
    return
  }
  setWound(woundIndex, { points: wound.points.filter((_, i) => i !== pointIndex) })
}

/* Glisser une pastille : pointer events, pour la souris comme pour le tactile. */
let drag: {
  woundIndex: number
  pointIndex: number
  pointerId: number
  startX: number
  startY: number
  moved: boolean
} | null = null

function onMarkerPointerDown(
  woundIndex: number,
  pointIndex: number,
  event: PointerEvent,
) {
  if (props.disabled || event.button !== 0) return
  drag = {
    woundIndex,
    pointIndex,
    pointerId: event.pointerId,
    startX: event.clientX,
    startY: event.clientY,
    moved: false,
  }
  ;(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
  selected.value = woundIndex
}

function onMarkerPointerMove(event: PointerEvent) {
  if (!drag || event.pointerId !== drag.pointerId) return
  if (
    !drag.moved &&
    Math.hypot(event.clientX - drag.startX, event.clientY - drag.startY) < DRAG_THRESHOLD
  )
    return
  drag.moved = true
  event.preventDefault()
  const position = relativePosition(event.clientX, event.clientY)
  if (position) setPoint(drag.woundIndex, drag.pointIndex, position)
}

/** Vrai juste après un glissé : le clic qui suit ne sélectionne pas la pastille. */
let justDragged = false

function onMarkerPointerUp(event: PointerEvent) {
  if (!drag || event.pointerId !== drag.pointerId) return
  justDragged = drag.moved
  drag = null
}

function onMarkerClick(woundIndex: number) {
  if (justDragged) {
    justDragged = false
    return
  }
  focusDescription(woundIndex)
}

/** Flèches du clavier : déplacer la pastille qui a le focus (Maj : plus vite). */
function onMarkerKeydown(woundIndex: number, pointIndex: number, event: KeyboardEvent) {
  if (props.disabled) return
  const step = event.shiftKey ? KEY_STEP * 5 : KEY_STEP
  const point = wounds.value[woundIndex]?.points[pointIndex]
  if (!point) return
  const moves: Record<string, [number, number]> = {
    ArrowLeft: [-step, 0],
    ArrowRight: [step, 0],
    ArrowUp: [0, -step],
    ArrowDown: [0, step],
  }
  const move = moves[event.key]
  if (move) {
    event.preventDefault()
    setPoint(woundIndex, pointIndex, {
      x: clamp(point.x + move[0]),
      y: clamp(point.y + move[1]),
    })
  } else if (event.key === 'Delete' || event.key === 'Backspace') {
    event.preventDefault()
    removePoint(woundIndex, pointIndex)
  }
}

/**
 * Quitte le mode « + point » ; vrai s'il était actif. Appelé par le dialogue
 * parent sur Échap, qu'il écoute à la capture sur `window` (avant ce composant).
 */
function cancelAdding() {
  if (adding.value === null) return false
  adding.value = null
  return true
}

defineExpose({ cancelAdding })

function setDescriptionRef(index: number, element: unknown) {
  descriptions.value[index] = element as HTMLTextAreaElement | null
}

function markerLabel(woundIndex: number, pointIndex: number) {
  const wound = wounds.value[woundIndex]
  if (!wound) return ''
  const text = wound.description.trim()
  const point =
    wound.points.length > 1 ? `, point ${pointIndex + 1} sur ${wound.points.length}` : ''
  return `Blessure ${woundIndex + 1}${point}${text ? ` : ${text}` : ''}. Glisser pour déplacer, flèches du clavier pour ajuster, Suppr pour retirer ce point.`
}

const hint = computed(() => {
  if (adding.value !== null) {
    const number = adding.value + 1
    return addingFull.value
      ? `Limite de ${MAX_POINTS} points atteinte pour la blessure ${number}.`
      : `Cliquez sur le schéma pour ajouter des points à la blessure ${number} (Échap pour terminer).`
  }
  if (full.value) return `Limite de ${MAX_WOUNDS} blessures atteinte.`
  return 'Cliquez sur le schéma pour placer une blessure, « + point » pour lui en ajouter d’autres.'
})
</script>

<template>
  <div class="body-diagram" :class="{ 'is-adding': adding !== null }">
    <!-- Schéma -->
    <div class="body-diagram__canvas">
      <div class="body-diagram__bar">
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
            <Icon
              :name="option.value === 'female' ? 'lucide:venus' : 'lucide:mars'"
              size="13"
              aria-hidden="true"
            />
            {{ option.label }}
          </button>
        </div>
        <span class="body-diagram__counter" :class="{ 'is-full': full }">
          <Icon name="lucide:map-pin" size="12" aria-hidden="true" />
          {{ wounds.length }} / {{ MAX_WOUNDS }}
        </span>
      </div>

      <div v-if="adding !== null" class="body-diagram__banner" role="status">
        <span class="body-diagram__dot" aria-hidden="true">{{ adding + 1 }}</span>
        <span class="body-diagram__banner-text">{{ hint }}</span>
        <button type="button" class="body-diagram__banner-button" @click="adding = null">
          <Icon name="lucide:check" size="13" /> Terminer
        </button>
      </div>

      <div class="body-diagram__stage">
        <div class="body-diagram__frame">
          <img
            ref="image"
            :src="imageUrl"
            :alt="`Schéma du corps (${body === 'female' ? 'femme' : 'homme'}) : face à gauche, dos à droite`"
            class="body-diagram__image"
            :class="{ 'is-full': locked }"
            draggable="false"
            @click="onImageClick"
          />
          <svg
            v-if="links.length"
            class="body-diagram__links"
            viewBox="0 0 100 100"
            preserveAspectRatio="none"
            aria-hidden="true"
          >
            <g
              v-for="link in links"
              :key="link.woundIndex"
              class="body-diagram__link"
              :class="{ 'is-selected': selected === link.woundIndex }"
            >
              <line
                v-for="(point, pointIndex) in link.points"
                :key="pointIndex"
                :x1="point.x * 100"
                :y1="point.y * 100"
                :x2="link.hub.x * 100"
                :y2="link.hub.y * 100"
              />
            </g>
          </svg>
          <span
            v-for="link in links"
            :key="`hub-${link.woundIndex}`"
            class="body-diagram__hub"
            :class="{ 'is-selected': selected === link.woundIndex }"
            :style="{ left: `${link.hub.x * 100}%`, top: `${link.hub.y * 100}%` }"
            aria-hidden="true"
          ></span>
          <button
            v-for="marker in markers"
            :key="`${marker.woundIndex}-${marker.pointIndex}`"
            type="button"
            class="body-diagram__marker"
            :class="{ 'is-selected': selected === marker.woundIndex }"
            :style="{ left: `${marker.x * 100}%`, top: `${marker.y * 100}%` }"
            :aria-label="markerLabel(marker.woundIndex, marker.pointIndex)"
            :title="
              wounds[marker.woundIndex]?.description ||
              `Blessure ${marker.woundIndex + 1}`
            "
            :disabled="disabled"
            @pointerdown="
              onMarkerPointerDown(marker.woundIndex, marker.pointIndex, $event)
            "
            @pointermove="onMarkerPointerMove"
            @pointerup="onMarkerPointerUp"
            @pointercancel="onMarkerPointerUp"
            @click="onMarkerClick(marker.woundIndex)"
            @keydown="onMarkerKeydown(marker.woundIndex, marker.pointIndex, $event)"
          >
            {{ marker.woundIndex + 1 }}
          </button>
        </div>
        <div class="body-diagram__sides" aria-hidden="true">
          <span>Face</span>
          <span>Dos</span>
        </div>
      </div>

      <p v-if="adding === null" class="body-diagram__hint" aria-live="polite">
        <Icon name="lucide:mouse-pointer-click" size="13" aria-hidden="true" />
        {{ hint }}
      </p>
    </div>

    <!-- Liste des blessures -->
    <div class="body-diagram__side">
      <div class="body-diagram__side-head">
        <h4>Blessures</h4>
        <span class="body-diagram__side-count">{{ wounds.length + 1 }}</span>
      </div>

      <ol v-if="wounds.length" class="body-diagram__list">
        <li
          v-for="(wound, index) in wounds"
          :key="index"
          class="body-diagram__item"
          :class="{ 'is-selected': selected === index, 'is-adding': adding === index }"
          @click="selected = index"
        >
          <div class="body-diagram__item-head">
            <span class="body-diagram__dot" aria-hidden="true">{{ index + 1 }}</span>
            <label :for="`autopsy-wound-${index}`" class="body-diagram__item-title">
              Blessure {{ index + 1 }}
            </label>
            <span
              class="body-diagram__points"
              :title="`${wound.points.length} point(s) sur le schéma`"
            >
              <Icon name="lucide:map-pin" size="11" aria-hidden="true" />
              {{ wound.points.length }}
            </span>
            <div class="body-diagram__actions">
              <button
                type="button"
                class="body-diagram__icon-button"
                :class="{ 'is-active': adding === index }"
                :aria-pressed="adding === index"
                :aria-label="
                  adding === index
                    ? `Terminer l’ajout de points à la blessure ${index + 1}`
                    : `Ajouter des points à la blessure ${index + 1}`
                "
                :title="
                  adding === index
                    ? 'Terminer l’ajout de points'
                    : wound.points.length >= MAX_POINTS
                      ? `Limite de ${MAX_POINTS} points`
                      : 'Ajouter des points sur le schéma'
                "
                :disabled="
                  disabled || (adding !== index && wound.points.length >= MAX_POINTS)
                "
                @click.stop="toggleAdding(index)"
              >
                <Icon
                  :name="adding === index ? 'lucide:check' : 'lucide:map-pin-plus'"
                  size="14"
                />
              </button>
              <button
                type="button"
                class="body-diagram__icon-button body-diagram__icon-button--danger"
                :aria-label="`Supprimer la blessure ${index + 1}`"
                title="Supprimer la blessure"
                :disabled="disabled"
                @click.stop="removeWound(index)"
              >
                <Icon name="lucide:trash-2" size="14" />
              </button>
            </div>
          </div>
          <textarea
            :id="`autopsy-wound-${index}`"
            :ref="(element) => setDescriptionRef(index, element)"
            :value="wound.description"
            rows="2"
            maxlength="4000"
            placeholder="Nature, aspect, dimensions…"
            :disabled="disabled"
            @focus="selected = index"
            @input="
              setWound(index, {
                description: ($event.target as HTMLTextAreaElement).value,
              })
            "
          ></textarea>
        </li>
      </ol>
      <div v-else class="body-diagram__empty">
        <span class="body-diagram__empty-icon"
          ><Icon name="lucide:map-pin" size="16"
        /></span>
        <span>Cliquez sur le schéma pour placer une blessure.</span>
      </div>

      <div class="body-diagram__item body-diagram__item--fixed">
        <div class="body-diagram__item-head">
          <span class="body-diagram__dot body-diagram__dot--fixed" aria-hidden="true"
            >X</span
          >
          <span class="body-diagram__item-title">Blessures X</span>
          <span
            class="body-diagram__points"
            title="Ajoutée d’office à la fin du rapport, sans point sur le schéma"
          >
            <Icon name="lucide:lock" size="11" aria-hidden="true" />
            Automatique
          </span>
        </div>
        <p class="body-diagram__fixed-text">{{ FIXED_WOUND }}</p>
      </div>
    </div>
  </div>
</template>

<style scoped>
.body-diagram {
  --wound: #dc2626;
  --wound-soft: color-mix(in srgb, #dc2626 12%, transparent);
  --wound-line: color-mix(in srgb, #dc2626 50%, transparent);
  display: grid;
  grid-template-columns: minmax(0, 1.35fr) minmax(260px, 1fr);
  align-items: start;
  gap: 16px;
  container-type: inline-size;
}

/* ---------- Schéma ---------- */
.body-diagram__canvas {
  display: grid;
  gap: 10px;
  min-width: 0;
}
.body-diagram__bar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.body-diagram__switch {
  display: inline-flex;
  padding: 3px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  background: var(--dp-bg);
}
.body-diagram__switch-button {
  display: inline-flex;
  min-height: 30px;
  align-items: center;
  gap: 6px;
  padding: 0 14px;
  border: 0;
  border-radius: 7px;
  color: var(--dp-text-2);
  background: transparent;
  font: inherit;
  font-size: 12px;
  font-weight: 650;
  cursor: pointer;
  transition:
    background 0.16s ease,
    color 0.16s ease;
}
.body-diagram__switch-button:hover:not(:disabled) {
  color: var(--dp-text);
}
.body-diagram__switch-button.is-active {
  color: var(--dp-text);
  background: var(--dp-panel-3);
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.35);
}
.body-diagram__switch-button:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 1px;
}
.body-diagram__counter {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 4px 9px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  color: var(--dp-text-2);
  background: var(--dp-bg);
  font-size: 11px;
  font-weight: 650;
  font-variant-numeric: tabular-nums;
}
.body-diagram__counter.is-full {
  border-color: var(--wound-line);
  color: var(--wound);
}

.body-diagram__banner {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px 8px 8px 12px;
  border: 1px solid var(--wound-line);
  border-radius: 10px;
  color: var(--dp-text);
  background: var(--wound-soft);
  font-size: 12px;
  font-weight: 600;
  animation: body-diagram-in 0.18s ease-out;
}
.body-diagram__banner-text {
  flex: 1;
  min-width: 0;
}
.body-diagram__banner-button {
  display: inline-flex;
  min-height: 30px;
  align-items: center;
  gap: 5px;
  padding: 0 11px;
  border: 0;
  border-radius: 8px;
  color: #fff;
  background: var(--wound);
  font: inherit;
  font-size: 12px;
  font-weight: 700;
  cursor: pointer;
}
.body-diagram__banner-button:focus-visible {
  outline: 2px solid #fff;
  outline-offset: 2px;
}

.body-diagram__stage {
  display: grid;
  justify-items: center;
  gap: 4px;
  padding: 14px 14px 8px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  /* Les images ont un fond blanc : le cadre reste clair en thème sombre. */
  background: #fff;
  transition:
    border-color 0.16s ease,
    box-shadow 0.16s ease;
}
.body-diagram.is-adding .body-diagram__stage {
  border-color: var(--wound);
  box-shadow: 0 0 0 3px color-mix(in srgb, #dc2626 22%, transparent);
}
.body-diagram__frame {
  position: relative;
  width: min(100%, 560px);
  line-height: 0;
}
.body-diagram__sides {
  display: grid;
  width: min(100%, 560px);
  grid-template-columns: 1fr 1fr;
  color: #6b7280;
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.1em;
  text-align: center;
  text-transform: uppercase;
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
.body-diagram__hint {
  display: flex;
  align-items: center;
  gap: 6px;
  margin: 0;
  color: var(--dp-text-dim);
  font-size: 11px;
}

.body-diagram__links {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  overflow: visible;
  pointer-events: none;
}
.body-diagram__link {
  fill: none;
  stroke: var(--wound);
  stroke-width: 2;
  stroke-linecap: round;
  stroke-linejoin: round;
  stroke-opacity: 0.55;
}
/* Non hérité : à poser sur chaque trait, sinon l'épaisseur suit l'échelle du viewBox. */
.body-diagram__link line {
  vector-effect: non-scaling-stroke;
}
.body-diagram__link.is-selected {
  stroke-width: 3;
  stroke-opacity: 0.9;
}
.body-diagram__hub {
  position: absolute;
  width: 10px;
  height: 10px;
  transform: translate(-50%, -50%);
  border: 2px solid #fff;
  border-radius: 50%;
  background: var(--wound);
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.4);
  pointer-events: none;
}
.body-diagram__hub.is-selected {
  width: 12px;
  height: 12px;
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
  background: var(--wound);
  box-shadow: 0 2px 6px rgba(0, 0, 0, 0.35);
  font: inherit;
  font-size: 11px;
  font-weight: 800;
  line-height: 1;
  cursor: grab;
  touch-action: none;
  user-select: none;
  transition: transform 0.12s ease;
}
.body-diagram__marker:hover:not(:disabled) {
  transform: translate(-50%, -50%) scale(1.12);
}
.body-diagram__marker:active {
  cursor: grabbing;
}
.body-diagram__marker.is-selected,
.body-diagram__marker:focus-visible {
  outline: 3px solid color-mix(in srgb, #dc2626 40%, transparent);
  outline-offset: 2px;
  z-index: 1;
}
.body-diagram__marker:disabled {
  cursor: default;
}

/* ---------- Liste des blessures ---------- */
.body-diagram__side {
  display: grid;
  min-width: 0;
  align-content: start;
  gap: 10px;
}
.body-diagram__side-head {
  display: flex;
  min-height: 38px;
  align-items: center;
  gap: 8px;
}
.body-diagram__side-head h4 {
  margin: 0;
  color: var(--dp-text);
  font-size: 12px;
  font-weight: 700;
}
.body-diagram__side-count {
  display: grid;
  min-width: 20px;
  height: 20px;
  place-items: center;
  padding: 0 6px;
  border-radius: 999px;
  color: var(--dp-text-2);
  background: var(--dp-panel-3);
  font-size: 11px;
  font-weight: 700;
}
.body-diagram__list {
  display: grid;
  max-height: 560px;
  gap: 8px;
  margin: 0;
  padding: 0 2px 0 0;
  overflow-y: auto;
  list-style: none;
  scrollbar-width: thin;
}
.body-diagram__item {
  position: relative;
  display: grid;
  gap: 8px;
  padding: 10px 10px 10px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 11px;
  background: var(--dp-panel-2);
  transition:
    border-color 0.16s ease,
    background 0.16s ease;
}
.body-diagram__item::before {
  position: absolute;
  top: 10px;
  bottom: 10px;
  left: -1px;
  width: 3px;
  border-radius: 0 3px 3px 0;
  background: transparent;
  content: '';
  transition: background 0.16s ease;
}
.body-diagram__item:hover {
  border-color: var(--dp-line-strong);
}
.body-diagram__item.is-selected,
.body-diagram__item.is-adding {
  border-color: var(--wound-line);
  background: color-mix(in srgb, #dc2626 5%, var(--dp-panel-2));
}
.body-diagram__item.is-selected::before,
.body-diagram__item.is-adding::before {
  background: var(--wound);
}
.body-diagram__item-head {
  display: flex;
  align-items: center;
  gap: 8px;
}
.body-diagram__dot {
  display: grid;
  width: 22px;
  height: 22px;
  flex-shrink: 0;
  place-items: center;
  border: 2px solid color-mix(in srgb, #fff 85%, transparent);
  border-radius: 50%;
  color: #fff;
  background: var(--wound);
  font-size: 10px;
  font-weight: 800;
}
.body-diagram__item-title {
  color: var(--dp-text);
  font-size: 12px;
  font-weight: 700;
}
.body-diagram__points {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  padding: 2px 7px;
  border-radius: 999px;
  color: var(--dp-text-2);
  background: var(--dp-bg);
  font-size: 10.5px;
  font-weight: 650;
  font-variant-numeric: tabular-nums;
}
.body-diagram__actions {
  display: flex;
  gap: 4px;
  margin-left: auto;
}
.body-diagram__icon-button {
  display: grid;
  width: 30px;
  height: 30px;
  place-items: center;
  border: 1px solid transparent;
  border-radius: 8px;
  color: var(--dp-text-2);
  background: transparent;
  cursor: pointer;
  transition:
    background 0.16s ease,
    color 0.16s ease,
    border-color 0.16s ease;
}
.body-diagram__icon-button:hover:not(:disabled) {
  border-color: var(--dp-line);
  color: var(--dp-text);
  background: var(--dp-panel-3);
}
.body-diagram__icon-button.is-active {
  border-color: transparent;
  color: #fff;
  background: var(--wound);
}
.body-diagram__icon-button.is-active:hover:not(:disabled) {
  color: #fff;
  background: var(--wound);
}
.body-diagram__icon-button--danger:hover:not(:disabled) {
  border-color: var(--dp-danger-line);
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}
.body-diagram__icon-button:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 1px;
}
.body-diagram__icon-button:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}
.body-diagram__item textarea {
  width: 100%;
  min-height: 56px;
  padding: 8px 10px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 12.5px;
  line-height: 1.45;
  resize: vertical;
}
.body-diagram__item textarea::placeholder {
  color: var(--dp-text-dim);
}
.body-diagram__item textarea:focus-visible {
  border-color: var(--dp-accent);
  outline: none;
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--dp-accent) 18%, transparent);
}

.body-diagram__item--fixed {
  border-style: dashed;
  background: transparent;
}
.body-diagram__item--fixed:hover {
  border-color: var(--dp-line);
}
.body-diagram__dot--fixed {
  border-color: var(--wound-line);
  color: var(--wound);
  background: var(--wound-soft);
}
.body-diagram__fixed-text {
  margin: 0;
  padding: 8px 10px;
  border-radius: 9px;
  color: var(--dp-text-2);
  background: var(--dp-bg);
  font-size: 12.5px;
  line-height: 1.45;
}

.body-diagram__empty {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  padding: 14px 12px;
  border: 1.5px dashed var(--dp-line-strong);
  border-radius: 12px;
  color: var(--dp-text-dim);
  font-size: 11.5px;
  text-align: center;
}
.body-diagram__empty strong {
  color: var(--dp-text-2);
  font-size: 12.5px;
}
.body-diagram__empty-icon {
  display: grid;
  width: 30px;
  height: 30px;
  flex-shrink: 0;
  place-items: center;
  border-radius: 50%;
  color: var(--wound);
  background: var(--wound-soft);
}

@keyframes body-diagram-in {
  from {
    opacity: 0;
    transform: translateY(-4px);
  }
}

/* Section étroite : la liste passe sous le schéma. */
@container (max-width: 760px) {
  .body-diagram__canvas,
  .body-diagram__side {
    grid-column: 1 / -1;
  }
  .body-diagram__list {
    max-height: none;
  }
}
</style>
