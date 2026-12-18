<script setup lang="ts">
/** Démineur : trouver les zones contaminées sans marcher dessus. */
const LEVELS = [
  { key: 'small', label: 'Facile', cols: 9, rows: 9, mines: 11 },
  { key: 'medium', label: 'Moyen', cols: 13, rows: 11, mines: 24 },
  { key: 'large', label: 'Difficile', cols: 17, rows: 13, mines: 44 },
] as const
type Level = (typeof LEVELS)[number]

interface Zone {
  mine: boolean
  open: boolean
  flag: boolean
  near: number
}

const level = ref<Level>(LEVELS[0])
const zones = ref<Zone[]>([])
const state = ref<'ready' | 'playing' | 'won' | 'lost'>('ready')
const seconds = ref(0)
/** Un classement par niveau, en secondes. */
const { scores, failed, best, submit } = useGameScores(() => `mines-${level.value.key}`)
/** Le clic pose un drapeau (écran tactile, ou sans clic droit). */
const flagging = ref(false)
let timer: ReturnType<typeof setInterval> | undefined

const left = computed(
  () => level.value.mines - zones.value.filter((zone) => zone.flag).length,
)
const ended = computed(() => state.value === 'won' || state.value === 'lost')

function restart(next: Level = level.value) {
  clearInterval(timer)
  level.value = next
  zones.value = Array.from({ length: next.cols * next.rows }, () => ({
    mine: false,
    open: false,
    flag: false,
    near: 0,
  }))
  seconds.value = 0
  state.value = 'ready'
}

function around(index: number) {
  const { cols, rows } = level.value
  const x = index % cols
  const y = Math.floor(index / cols)
  const found: number[] = []
  for (let dy = -1; dy <= 1; dy++)
    for (let dx = -1; dx <= 1; dx++) {
      const nx = x + dx
      const ny = y + dy
      if ((dx || dy) && nx >= 0 && ny >= 0 && nx < cols && ny < rows)
        found.push(ny * cols + nx)
    }
  return found
}

/** Zones placées au premier clic : lui et ses voisines sont toujours sûrs. */
function begin(first: number) {
  const safe = new Set([first, ...around(first)])
  const spots = zones.value.map((_, index) => index).filter((index) => !safe.has(index))
  for (let placed = 0; placed < level.value.mines; placed++) {
    const [spot] = spots.splice(Math.floor(Math.random() * spots.length), 1)
    zones.value[spot!]!.mine = true
  }
  zones.value.forEach((zone, index) => {
    zone.near = around(index).filter((other) => zones.value[other]!.mine).length
  })
  state.value = 'playing'
  timer = setInterval(() => (seconds.value += 1), 1000)
}

function open(index: number) {
  if (ended.value) return
  const zone = zones.value[index]!
  if (zone.open) {
    // Chiffre dont tous les drapeaux sont posés : on ouvre le reste autour.
    const near = around(index)
    const flags = near.filter((other) => zones.value[other]!.flag).length
    if (zone.near && flags === zone.near) reveal(near)
    return
  }
  if (flagging.value) return flag(index)
  if (zone.flag) return
  if (state.value === 'ready') begin(index)
  reveal([index])
}

function reveal(queue: number[]) {
  while (queue.length) {
    const index = queue.pop()!
    const zone = zones.value[index]!
    if (zone.open || zone.flag) continue
    zone.open = true
    if (zone.mine) return end('lost')
    if (!zone.near) queue.push(...around(index))
  }
  if (zones.value.every((zone) => zone.mine || zone.open)) end('won')
}

function flag(index: number) {
  const zone = zones.value[index]!
  if (!ended.value && !zone.open) zone.flag = !zone.flag
}

function end(result: 'won' | 'lost') {
  clearInterval(timer)
  state.value = result
  if (result === 'lost') return
  const time = Math.max(1, seconds.value)
  if (!best.value || time < best.value) void submit(time)
}

const clock = (value: number) =>
  `${Math.floor(value / 60)}:${String(value % 60).padStart(2, '0')}`

function describe(zone: Zone) {
  if (zone.flag) return 'Drapeau'
  if (!zone.open) return 'Zone fermée'
  return zone.mine ? 'Zone contaminée' : `${zone.near} autour`
}

restart()
onBeforeUnmount(() => clearInterval(timer))
</script>

<template>
  <div class="games-layout">
    <div
      class="games-board"
      :style="{
        '--cols': level.cols,
        '--rows': level.rows,
        aspectRatio: `${level.cols} / ${level.rows}`,
      }"
      @contextmenu.prevent
    >
      <button
        v-for="(zone, index) in zones"
        :key="index"
        type="button"
        class="mines-zone"
        :class="{
          'is-open': zone.open,
          [`is-near-${zone.near}`]: zone.open && !zone.mine,
          'is-hit': zone.open && zone.mine,
          'is-wrong': ended && zone.flag && !zone.mine,
        }"
        :aria-label="describe(zone)"
        @click="open(index)"
        @contextmenu.prevent="flag(index)"
      >
        <Icon v-if="zone.flag" name="lucide:flag" size="1.1em" />
        <Icon
          v-else-if="zone.mine && (zone.open || ended)"
          name="lucide:biohazard"
          size="1.3em"
        />
        <template v-else-if="zone.open && zone.near">{{ zone.near }}</template>
      </button>
    </div>
    <div class="games-side">
      <dl class="games-stats">
        <div>
          <dt>Temps</dt>
          <dd>{{ clock(seconds) }}</dd>
        </div>
        <div>
          <dt>Record</dt>
          <dd>{{ best ? clock(best) : '—' }}</dd>
        </div>
        <div>
          <dt>Restantes</dt>
          <dd>{{ left }}</dd>
        </div>
      </dl>
      <div class="mines-levels" role="group" aria-label="Difficulté">
        <button
          v-for="item in LEVELS"
          :key="item.key"
          type="button"
          :aria-pressed="item.key === level.key"
          @click="restart(item)"
        >
          {{ item.label }}
        </button>
      </div>
      <p v-if="ended" class="mines-result" :class="`is-${state}`" role="status">
        {{ state === 'won' ? 'Secteur sécurisé !' : 'Zone contaminée…' }}
      </p>
      <p v-else class="games-rule">
        Un chiffre compte les zones contaminées autour. Clic droit : drapeau.
      </p>
      <GamesScores :scores="scores" :failed="failed" :format="clock" />
      <div class="mines-actions">
        <button
          type="button"
          class="games-button games-button--quiet"
          :aria-pressed="flagging"
          @click="flagging = !flagging"
        >
          <Icon name="lucide:flag" size="14" /> Poser des drapeaux
        </button>
        <button type="button" class="games-button" @click="restart()">
          <Icon name="lucide:rotate-ccw" size="14" /> Nouvelle partie
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.mines-zone {
  display: grid;
  min-width: 0;
  padding: 0;
  place-items: center;
  border: 1px solid var(--dp-line-strong);
  border-radius: 5px;
  color: var(--dp-text-2);
  background: var(--dp-panel-3);
  font: inherit;
  font-size: calc(100cqw / var(--cols) * 0.42);
  font-weight: 800;
  line-height: 1;
  cursor: pointer;
}

.mines-zone:hover:not(.is-open) {
  border-color: var(--dp-accent-line);
  background: var(--dp-accent-soft);
}

.mines-zone.is-open {
  border-color: transparent;
  background: color-mix(in srgb, var(--dp-lift) 2%, transparent);
  cursor: default;
}

.mines-zone.is-hit {
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}

.mines-zone.is-wrong {
  border-color: var(--dp-danger);
}

.mines-zone.is-near-1 {
  color: var(--dp-info);
}
.mines-zone.is-near-2 {
  color: var(--dp-accent);
}
.mines-zone.is-near-3 {
  color: var(--dp-warn);
}
.mines-zone:is(.is-near-4, .is-near-5, .is-near-6, .is-near-7, .is-near-8) {
  color: var(--dp-danger);
}

.mines-levels {
  display: flex;
  gap: 4px;
  padding: 3px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
}

.mines-levels button {
  flex: 1;
  padding: 6px 2px;
  border: 0;
  border-radius: 7px;
  color: var(--dp-text-2);
  background: transparent;
  font: inherit;
  font-size: 11px;
  font-weight: 650;
  cursor: pointer;
}

.mines-levels button[aria-pressed='true'] {
  color: var(--dp-text);
  background: var(--dp-accent-soft);
}

.mines-result {
  margin: 0;
  color: var(--dp-danger);
  font-size: 13px;
  font-weight: 700;
}

.mines-result.is-won {
  color: var(--dp-accent);
}

.mines-actions {
  display: grid;
  gap: 8px;
  margin-top: auto;
}
</style>
