<script setup lang="ts">
import type { TutorialStep } from '~/utils/tutorials/types'

/**
 * Visite guidée en cours : ouvre la page de l'étape, met en évidence l'élément
 * `data-tour` et affiche la bulle. Le calque bloque les clics sur la page :
 * pendant une visite, on regarde sans rien modifier.
 */
const { run, tutorial, step, next, previous, stop } = useTutorial()
const router = useRouter()
const nuxtApp = useNuxtApp()

const PAD = 8
const GAP = 14
const MARGIN = 12

const rect = ref<{ top: number; left: number; width: number; height: number } | null>(
  null,
)
const missing = ref(false)
const ready = ref(false)
const popover = ref<HTMLElement | null>(null)
const popoverSize = ref({ width: 360, height: 200 })
const viewport = ref({ width: 1280, height: 800 })

let target: HTMLElement | null = null
let frame = 0
let token = 0
let leaveStep: (() => void) | undefined

const index = computed(() => run.value?.index ?? 0)
const total = computed(() => run.value?.steps.length ?? 0)
const isLast = computed(() => index.value >= total.value - 1)

/** `**gras**` dans les textes des tutoriels, sans HTML. */
function parts(text: string) {
  return text
    .split(/\*\*(.+?)\*\*/)
    .map((value, position) => ({ value, bold: position % 2 === 1 }))
    .filter((part) => part.value)
}

function isVisible(element: HTMLElement) {
  const box = element.getBoundingClientRect()
  return box.width > 0 && box.height > 0 && element.checkVisibility?.() !== false
}

function findTarget(name: string) {
  const elements = document.querySelectorAll<HTMLElement>(
    `[data-tour="${CSS.escape(name)}"]`,
  )
  return [...elements].find(isVisible) ?? null
}

/** L'élément peut arriver après la page (données chargées, onglet ouvert…). */
async function waitForTarget(name: string, current: number) {
  const until = Date.now() + 4000
  while (Date.now() < until) {
    if (current !== token) return null
    const found = findTarget(name)
    if (found) return found
    await new Promise((resolve) => setTimeout(resolve, 100))
  }
  return null
}

function measure() {
  viewport.value = { width: window.innerWidth, height: window.innerHeight }
  if (popover.value)
    popoverSize.value = {
      width: popover.value.offsetWidth,
      height: popover.value.offsetHeight,
    }
  if (target && !target.isConnected && step.value?.target)
    target = findTarget(step.value.target)
  if (target) {
    const box = target.getBoundingClientRect()
    const previousRect = rect.value
    if (
      !previousRect ||
      previousRect.top !== box.top ||
      previousRect.left !== box.left ||
      previousRect.width !== box.width ||
      previousRect.height !== box.height
    )
      rect.value = { top: box.top, left: box.left, width: box.width, height: box.height }
  }
  frame = requestAnimationFrame(measure)
}

function routeParts(value: string) {
  const [path = '/', hash] = value.split('#')
  return { path, hash: hash ? `#${hash}` : '' }
}

async function show(current: TutorialStep | null) {
  const mine = ++token
  leaveStep?.()
  leaveStep = undefined
  target = null
  rect.value = null
  missing.value = false
  ready.value = false
  if (!current) return

  const { path, hash } = routeParts(current.route)
  // La route du routeur : celle de useRoute() suit la page affichée, en retard
  // pendant la navigation.
  const here = router.currentRoute.value
  if (here.path !== path || (hash && here.hash !== hash)) {
    try {
      await router.push(current.route)
    } catch {
      // Navigation refusée : l'élément sera simplement absent.
    }
  }
  if (mine !== token) return
  await nuxtApp.runWithContext(() => current.enter?.())
  leaveStep = current.leave
  if (current.target) {
    const found =
      router.currentRoute.value.path === path
        ? await waitForTarget(current.target, mine)
        : null
    if (mine !== token) return
    if (found) {
      found.scrollIntoView({ block: 'center', inline: 'nearest' })
      target = found
    } else missing.value = true
  }
  ready.value = true
  await nextTick()
  popover.value?.focus()
}

watch(step, (current) => void show(current))

watch(
  () => Boolean(run.value),
  (active) => {
    if (!import.meta.client) return
    cancelAnimationFrame(frame)
    if (active) frame = requestAnimationFrame(measure)
  },
)

function onKeydown(event: KeyboardEvent) {
  if (!run.value) return
  const actions: Record<string, () => void> = {
    Escape: stop,
    ArrowRight: next,
    ArrowLeft: previous,
  }
  const action = actions[event.key]
  if (!action) return
  event.preventDefault()
  event.stopPropagation()
  action()
}

onMounted(() => window.addEventListener('keydown', onKeydown, true))
onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown, true)
  cancelAnimationFrame(frame)
  leaveStep?.()
  token += 1
})

/** Zone mise en évidence, gardée dans l'écran (un grand panneau déborde). */
const spot = computed(() => {
  const box = rect.value
  if (!box) return null
  const top = Math.max(box.top - PAD, 4)
  const left = Math.max(box.left - PAD, 4)
  const bottom = Math.min(box.top + box.height + PAD, viewport.value.height - 4)
  const right = Math.min(box.left + box.width + PAD, viewport.value.width - 4)
  return {
    top,
    left,
    width: Math.max(right - left, 0),
    height: Math.max(bottom - top, 0),
  }
})

const clamp = (value: number, min: number, max: number) =>
  Math.min(Math.max(value, min), Math.max(min, max))

/** Bulle sous l'élément, sinon au-dessus, à droite, à gauche, ou en bas de l'écran. */
const popoverStyle = computed(() => {
  const area = spot.value
  const { width, height } = popoverSize.value
  const view = viewport.value
  if (!area)
    return {
      top: `${(view.height - height) / 2}px`,
      left: `${(view.width - width) / 2}px`,
    }
  const centeredLeft = clamp(
    area.left + area.width / 2 - width / 2,
    MARGIN,
    view.width - width - MARGIN,
  )
  const centeredTop = clamp(
    area.top + area.height / 2 - height / 2,
    MARGIN,
    view.height - height - MARGIN,
  )
  const below = area.top + area.height + GAP
  if (below + height <= view.height - MARGIN)
    return { top: `${below}px`, left: `${centeredLeft}px` }
  const above = area.top - GAP - height
  if (above >= MARGIN) return { top: `${above}px`, left: `${centeredLeft}px` }
  const right = area.left + area.width + GAP
  if (right + width <= view.width - MARGIN)
    return { top: `${centeredTop}px`, left: `${right}px` }
  const left = area.left - GAP - width
  if (left >= MARGIN) return { top: `${centeredTop}px`, left: `${left}px` }
  return { top: `${view.height - height - MARGIN}px`, left: `${centeredLeft}px` }
})
</script>

<template>
  <Teleport to="body">
    <div v-if="run && tutorial && step" class="tour" @click.stop @pointerdown.stop>
      <div class="tour__blocker" :class="{ 'tour__blocker--dim': !spot }" />
      <div
        v-if="spot"
        class="tour__spot"
        :style="{
          top: `${spot.top}px`,
          left: `${spot.left}px`,
          width: `${spot.width}px`,
          height: `${spot.height}px`,
        }"
      />
      <section
        v-show="ready"
        ref="popover"
        class="tour__pop"
        :style="popoverStyle"
        role="dialog"
        aria-modal="true"
        aria-labelledby="tour-title"
        tabindex="-1"
      >
        <header class="tour__head">
          <span class="tour__badge" aria-hidden="true"
            ><Icon :name="tutorial.icon" size="13"
          /></span>
          <span class="tour__name">{{ tutorial.title }}</span>
          <span class="tour__count">{{ index + 1 }} / {{ total }}</span>
          <button
            type="button"
            class="tour__close"
            aria-label="Quitter le tutoriel"
            title="Quitter (Échap)"
            @click="stop"
          >
            <Icon name="lucide:x" size="14" />
          </button>
        </header>
        <h3 id="tour-title">{{ step.title }}</h3>
        <p v-for="(paragraph, position) in step.text" :key="position">
          <template v-for="(part, partIndex) in parts(paragraph)" :key="partIndex"
            ><strong v-if="part.bold">{{ part.value }}</strong
            ><template v-else>{{ part.value }}</template></template
          >
        </p>
        <p v-if="missing" class="tour__missing">
          <Icon name="lucide:eye-off" size="13" />
          <span
            ><template
              v-for="(part, partIndex) in parts(
                step.missing || 'Cet élément n’est pas affiché pour le moment.',
              )"
              :key="partIndex"
              ><strong v-if="part.bold">{{ part.value }}</strong
              ><template v-else>{{ part.value }}</template></template
            ></span
          >
        </p>
        <div class="tour__dots" aria-hidden="true">
          <span
            v-for="dot in total"
            :key="dot"
            :class="{ 'is-active': dot - 1 === index, 'is-done': dot - 1 < index }"
          />
        </div>
        <footer class="tour__actions">
          <button type="button" class="tour__button tour__button--ghost" @click="stop">
            Quitter
          </button>
          <span class="tour__spacer" />
          <button v-if="index > 0" type="button" class="tour__button" @click="previous">
            <Icon name="lucide:arrow-left" size="13" /> Précédent
          </button>
          <button type="button" class="tour__button tour__button--primary" @click="next">
            {{ isLast ? 'Terminer' : 'Suivant' }}
            <Icon :name="isLast ? 'lucide:check' : 'lucide:arrow-right'" size="13" />
          </button>
        </footer>
      </section>
    </div>
  </Teleport>
</template>

<style scoped>
.tour__blocker {
  position: fixed;
  inset: 0;
  z-index: 3000;
  background: transparent;
}

.tour__blocker--dim {
  background: rgba(5, 8, 11, 0.62);
}

.tour__spot {
  position: fixed;
  z-index: 3001;
  border-radius: 12px;
  box-shadow:
    0 0 0 2px var(--dp-accent),
    0 0 0 6px var(--dp-accent-soft),
    0 0 0 200vmax rgba(5, 8, 11, 0.62);
  pointer-events: none;
  transition:
    top 0.25s ease,
    left 0.25s ease,
    width 0.25s ease,
    height 0.25s ease;
}

.tour__pop {
  position: fixed;
  z-index: 3002;
  display: grid;
  gap: 10px;
  width: min(360px, calc(100vw - 24px));
  max-height: calc(100vh - 24px);
  overflow-y: auto;
  padding: 14px 16px 12px;
  border: 1px solid var(--dp-line-strong);
  border-radius: 14px;
  background: var(--dp-panel);
  box-shadow: 0 24px 70px rgba(0, 0, 0, 0.55);
  color: var(--dp-text);
}

.tour__pop:focus {
  outline: none;
}

.tour__head {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.tour__badge {
  display: grid;
  place-items: center;
  flex-shrink: 0;
  width: 24px;
  height: 24px;
  border: 1px solid var(--dp-accent-line);
  border-radius: 7px;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}

.tour__name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  color: var(--dp-text-2);
  font-size: 11px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tour__count {
  color: var(--dp-text-dim);
  font-size: 11px;
  font-variant-numeric: tabular-nums;
}

.tour__close {
  display: grid;
  place-items: center;
  width: 26px;
  height: 26px;
  border: 1px solid transparent;
  border-radius: 7px;
  color: var(--dp-text-2);
  background: transparent;
  cursor: pointer;
}

.tour__close:hover {
  border-color: var(--dp-line);
  color: var(--dp-text);
  background: var(--dp-panel-3);
}

.tour__pop h3 {
  margin: 2px 0 0;
  font-size: 15px;
  font-weight: 700;
  letter-spacing: -0.01em;
}

.tour__pop p {
  margin: 0;
  color: var(--dp-text-2);
  font-size: 12.5px;
  line-height: 1.55;
}

.tour__pop p strong {
  color: var(--dp-text);
}

.tour__missing {
  display: flex;
  gap: 7px;
  padding: 8px 10px;
  border: 1px dashed var(--dp-line-strong);
  border-radius: 9px;
  background: var(--dp-panel-2);
}

.tour__missing .iconify {
  flex-shrink: 0;
  margin-top: 3px;
  color: var(--dp-text-dim);
}

.tour__dots {
  display: flex;
  gap: 4px;
  margin-top: 2px;
}

.tour__dots span {
  width: 6px;
  height: 6px;
  border-radius: 999px;
  background: var(--dp-line-strong);
  transition:
    width 0.2s ease,
    background 0.2s ease;
}

.tour__dots .is-done {
  background: var(--dp-accent-line);
}

.tour__dots .is-active {
  width: 16px;
  background: var(--dp-accent);
}

.tour__actions {
  display: flex;
  align-items: center;
  gap: 6px;
}

.tour__spacer {
  flex: 1;
}

.tour__button {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  min-height: 30px;
  padding: 0 11px;
  border: 1px solid var(--dp-line);
  border-radius: 8px;
  color: var(--dp-text);
  background: var(--dp-panel-2);
  font: inherit;
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
}

.tour__button:hover {
  border-color: var(--dp-line-strong);
  background: var(--dp-panel-3);
}

.tour__button--ghost {
  border-color: transparent;
  color: var(--dp-text-2);
  background: transparent;
}

.tour__button--primary {
  border-color: var(--dp-accent);
  color: var(--dp-on-accent);
  background: var(--dp-accent);
}

.tour__button--primary:hover {
  border-color: var(--dp-accent);
  background: color-mix(in srgb, var(--dp-accent) 86%, white);
}

.tour__button:focus-visible,
.tour__close:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}

@media (prefers-reduced-motion: reduce) {
  .tour__spot,
  .tour__dots span {
    transition: none;
  }
}
</style>
