<script setup lang="ts">
/** Snake : manger les pommes pour grandir, sans toucher les murs ni sa queue. */
const COLS = 18
const ROWS = 14
const START_LENGTH = 3
/** Adoucit chaque pas : le dessin rattrape une demi-case en un instant. */
const GLIDE_CELLS = 0.5
const GLIDE_MS = 60

interface Point {
  x: number
  y: number
}
const RIGHT: Point = { x: 1, y: 0 }
const DIRECTIONS: Record<string, Point> = {
  ArrowUp: { x: 0, y: -1 },
  ArrowDown: { x: 0, y: 1 },
  ArrowLeft: { x: -1, y: 0 },
  ArrowRight: RIGHT,
}

const startSnake = () =>
  Array.from({ length: START_LENGTH }, (_, index): Point => ({ x: 5 - index, y: 7 }))

/** Tête en premier. */
const snake = shallowRef<Point[]>(startSnake())
const apple = shallowRef<Point | null>({ x: 12, y: 7 })
const heading = shallowRef<Point>(RIGHT)
/** Dessin seulement : retard sur la case atteinte, de GLIDE_CELLS à 0. */
const lag = ref(0)
const leftCell = shallowRef<Point | null>(null)
let frame = 0
/** Virages tapés plus vite que le serpent n'avance. */
let turns: Point[] = []

const { state, score, best, scores, failed, play, finish, press } = useArcadeGame({
  key: 'snake',
  reset() {
    snake.value = startSnake()
    heading.value = RIGHT
    turns = []
    cancelAnimationFrame(frame)
    lag.value = 0
    apple.value = freeSpot()
  },
  tick: advance,
  delay: () => Math.max(70, 160 - (snake.value.length - START_LENGTH) * 2),
  onKey(key) {
    const wanted = DIRECTIONS[key]
    if (!wanted) return false
    const last = turns.at(-1) ?? heading.value
    // Seulement des virages : ni demi-tour, ni la direction déjà prise.
    const sameAxis = (wanted.x === 0) === (last.x === 0)
    if (!sameAxis && turns.length < 2) turns.push(wanted)
    return true
  },
})

const same = (a: Point, b: Point) => a.x === b.x && a.y === b.y

/** Case libre au hasard ; `null` si le serpent remplit tout. */
function freeSpot(): Point | null {
  const free: Point[] = []
  for (let y = 0; y < ROWS; y++)
    for (let x = 0; x < COLS; x++)
      if (!snake.value.some((part) => same(part, { x, y }))) free.push({ x, y })
  return free[Math.floor(Math.random() * free.length)] ?? null
}

function advance() {
  heading.value = turns.shift() ?? heading.value
  const front = snake.value[0]!
  const head = { x: front.x + heading.value.x, y: front.y + heading.value.y }
  const eaten = apple.value !== null && same(apple.value, head)
  // Le bout de la queue se libère, sauf si le serpent grandit.
  const body = eaten ? snake.value : snake.value.slice(0, -1)
  const outside = head.x < 0 || head.y < 0 || head.x >= COLS || head.y >= ROWS
  if (outside || body.some((part) => same(part, head))) return finish()
  leftCell.value = eaten ? null : snake.value.at(-1)!
  snake.value = [head, ...body]
  glide()
  if (!eaten) return
  score.value += 10
  apple.value = freeSpot()
  if (!apple.value) finish()
}

function glide() {
  cancelAnimationFrame(frame)
  const start = performance.now()
  const draw = (now: number) => {
    const left = Math.min(1, Math.max(0, 1 - (now - start) / GLIDE_MS))
    lag.value = GLIDE_CELLS * left ** 2
    if (left) frame = requestAnimationFrame(draw)
  }
  draw(start)
}
onBeforeUnmount(() => cancelAnimationFrame(frame))

/** Centre de la case, un peu en retard vers la précédente. */
const drawn = (cell: Point, from: Point | null): Point => ({
  x: cell.x + 0.5 + (from ? (from.x - cell.x) * lag.value : 0),
  y: cell.y + 0.5 + (from ? (from.y - cell.y) * lag.value : 0),
})
const head = computed(() => drawn(snake.value[0]!, snake.value[1]!))
const path = computed(() => {
  const body = snake.value.slice(1).map((cell) => drawn(cell, null))
  const tail = drawn(snake.value.at(-1)!, leftCell.value)
  return [head.value, ...body, tail].map(({ x, y }) => `${x},${y}`).join(' ')
})
const angle = computed(
  () => (Math.atan2(heading.value.y, heading.value.x) * 180) / Math.PI,
)
</script>

<template>
  <GamesBoard
    :state="state"
    :score="score"
    :best="best"
    :scores="scores"
    :failed="failed"
    :cols="COLS"
    :rows="ROWS"
    :help="[
      [
        [
          'lucide:arrow-left',
          'lucide:arrow-up',
          'lucide:arrow-down',
          'lucide:arrow-right',
        ],
        'Diriger',
      ],
      [['P'], 'Pause'],
    ]"
    :pad="[
      ['lucide:arrow-left', 'ArrowLeft', 'Gauche'],
      ['lucide:arrow-up', 'ArrowUp', 'Haut'],
      ['lucide:arrow-down', 'ArrowDown', 'Bas'],
      ['lucide:arrow-right', 'ArrowRight', 'Droite'],
    ]"
    @play="play"
    @press="press"
  >
    <svg class="snake" :viewBox="`0 0 ${COLS} ${ROWS}`" aria-hidden="true">
      <template v-for="y in ROWS" :key="y">
        <template v-for="x in COLS" :key="x">
          <rect
            v-if="(x + y) % 2"
            class="snake-tile"
            :x="x - 1"
            :y="y - 1"
            width="1"
            height="1"
          />
        </template>
      </template>
      <g v-if="apple" :transform="`translate(${apple.x + 0.5} ${apple.y + 0.5})`">
        <circle class="snake-apple" cy="0.05" r="0.34" />
        <path class="snake-leaf" d="M0 -0.26 Q0.04 -0.5 0.28 -0.46 Q0.24 -0.24 0 -0.26" />
      </g>
      <polyline class="snake-body" :points="path" />
      <g :transform="`translate(${head.x} ${head.y}) rotate(${angle})`">
        <circle class="snake-head" r="0.44" />
        <circle class="snake-eye" cx="0.14" cy="-0.19" r="0.09" />
        <circle class="snake-eye" cx="0.14" cy="0.19" r="0.09" />
      </g>
    </svg>
    <template #stats>
      <div>
        <dt>Longueur</dt>
        <dd>{{ snake.length }}</dd>
      </div>
    </template>
    <template #rule>
      Mangez les pommes pour grandir, sans toucher les murs ni votre queue.
    </template>
  </GamesBoard>
</template>

<style scoped>
.snake {
  grid-area: 1 / 1 / -1 / -1;
  width: 100%;
  height: 100%;
}

.snake-tile {
  fill: color-mix(in srgb, var(--dp-lift) 3%, transparent);
}

.snake-body {
  fill: none;
  stroke: color-mix(in srgb, var(--dp-accent) 70%, var(--dp-bg));
  stroke-width: 0.72;
  stroke-linecap: round;
  stroke-linejoin: round;
}

.snake-head {
  fill: var(--dp-accent);
}

.snake-eye {
  fill: var(--dp-bg);
}

.snake-apple {
  fill: var(--dp-danger);
}

.snake-leaf {
  fill: var(--dp-accent);
}
</style>
