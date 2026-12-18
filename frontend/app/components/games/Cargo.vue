<script setup lang="ts">
/**
 * Cargaison : ranger les caisses qui tombent dans l'ambulance. Une rangée pleine
 * part, puis les caisses du dessus retombent (d'où des enchaînements). Une caisse
 * « trousse » emporte aussi ses voisines.
 */
const COLS = 10
const ROWS = 20

interface Crate {
  color: number
  kit: boolean
}
type Cell = Crate | null
type Point = [x: number, y: number]
interface Load {
  cells: Point[]
  crates: Crate[]
  x: number
  y: number
}

/** Les sept formes de quatre caisses : I, O, T, S, Z, J, L. */
// prettier-ignore
const SHAPES: Point[][] = [
  [[0, 0], [1, 0], [2, 0], [3, 0]],
  [[0, 0], [1, 0], [0, 1], [1, 1]],
  [[1, 0], [0, 1], [1, 1], [2, 1]],
  [[1, 0], [2, 0], [0, 1], [1, 1]],
  [[0, 0], [1, 0], [1, 1], [2, 1]],
  [[0, 0], [0, 1], [1, 1], [2, 1]],
  [[2, 0], [0, 1], [1, 1], [2, 1]],
]
const KIT_CHANCE = 0.18

const emptyGrid = () => Array.from({ length: ROWS }, () => Array<Cell>(COLS).fill(null))

const grid = shallowRef<Cell[][]>(emptyGrid())
const load = shallowRef<Load | null>(null)
const next = shallowRef<Load>(randomLoad())
const cleared = ref(0)
const level = computed(() => Math.floor(cleared.value / 6) + 1)

const { state, score, best, scores, failed, play, finish, press } = useArcadeGame({
  key: 'cargo',
  reset() {
    grid.value = emptyGrid()
    cleared.value = 0
    next.value = randomLoad()
    spawn()
  },
  tick: fall,
  delay: () => Math.max(130, 720 - level.value * 55),
  onKey(key) {
    if (key === 'ArrowLeft') move(-1, 0)
    else if (key === 'ArrowRight') move(1, 0)
    else if (key === 'ArrowDown') fall()
    else if (key === 'ArrowUp') turn()
    else if (key === ' ') drop()
    else return false
    return true
  },
})

function randomLoad(): Load {
  const color = Math.floor(Math.random() * SHAPES.length)
  const cells = SHAPES[color]!
  const kit = Math.random() < KIT_CHANCE ? Math.floor(Math.random() * cells.length) : -1
  const width = Math.max(...cells.map(([x]) => x)) + 1
  return {
    cells,
    crates: cells.map((_, index) => ({ color, kit: index === kit })),
    x: Math.floor((COLS - width) / 2),
    y: 0,
  }
}

function fits({ cells, x, y }: Load) {
  return cells.every(([cx, cy]) => grid.value[y + cy]?.[x + cx] === null)
}

function spawn() {
  const incoming = next.value
  next.value = randomLoad()
  load.value = incoming
  if (!fits(incoming)) finish()
}

function move(dx: number, dy: number) {
  if (!load.value) return false
  const moved = { ...load.value, x: load.value.x + dx, y: load.value.y + dy }
  if (!fits(moved)) return false
  load.value = moved
  return true
}

function turn() {
  if (!load.value) return
  const width = Math.max(...load.value.cells.map(([x]) => x))
  const height = Math.max(...load.value.cells.map(([, y]) => y))
  // Reste centré en tournant (surtout la barre de quatre).
  const x = load.value.x + Math.trunc((width - height) / 2)
  const cells = load.value.cells.map(([cx, cy]): Point => [height - cy, cx])
  // Contre un bord ou une pile : on décale d'une ou deux cases.
  for (const shift of [0, -1, 1, -2, 2]) {
    const turned = { ...load.value, cells, x: x + shift }
    if (fits(turned)) {
      load.value = turned
      return
    }
  }
}

function fall() {
  if (!move(0, 1)) settle()
}

function drop() {
  while (move(0, 1)) score.value += 1
  settle()
}

function settle() {
  const landed = load.value
  if (!landed) return
  const rows = grid.value.map((row) => [...row])
  landed.cells.forEach(([x, y], index) => {
    rows[landed.y + y]![landed.x + x] = landed.crates[index]!
  })
  load.value = null
  grid.value = clearRows(rows)
  spawn()
}

/** Vide les rangées pleines, fait retomber les colonnes et recommence. */
function clearRows(rows: Cell[][]): Cell[][] {
  for (let chain = 1; ; chain++) {
    const full = rows.flatMap((row, y) => (row.every(Boolean) ? [y] : []))
    if (!full.length) return rows
    const gone = new Set<string>()
    for (const y of full) {
      for (let x = 0; x < COLS; x++) {
        const reach = rows[y]![x]!.kit ? 1 : 0
        for (let dy = -reach; dy <= reach; dy++)
          for (let dx = -reach; dx <= reach; dx++)
            if (rows[y + dy]?.[x + dx]) gone.add(`${x + dx},${y + dy}`)
      }
    }
    cleared.value += full.length
    score.value += (gone.size * 10 + (full.length - 1) * 60) * chain
    const fallen = emptyGrid()
    for (let x = 0; x < COLS; x++) {
      let floor = ROWS - 1
      for (let y = ROWS - 1; y >= 0; y--) {
        const cell = rows[y]![x]!
        if (cell && !gone.has(`${x},${y}`)) fallen[floor--]![x] = cell
      }
    }
    rows = fallen
  }
}

const shown = computed(() => {
  const rows = grid.value.map((row) => [...row])
  const falling = load.value
  falling?.cells.forEach(([x, y], index) => {
    const row = rows[falling.y + y]
    if (row) row[falling.x + x] = falling.crates[index]!
  })
  return rows.flat()
})
/** Cases où le chargement va se poser. */
const landing = computed(() => {
  const target = load.value
  if (!target) return new Set<number>()
  let y = target.y
  while (fits({ ...target, y: y + 1 })) y++
  return new Set(target.cells.map(([cx, cy]) => (y + cy) * COLS + target.x + cx))
})
const nextCells = computed(() =>
  next.value.cells.map(([x, y], index) => ({ x, y, crate: next.value.crates[index]! })),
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
      [['lucide:arrow-left', 'lucide:arrow-right'], 'Déplacer'],
      [['lucide:arrow-up'], 'Tourner'],
      [['lucide:arrow-down'], 'Descendre'],
      [['Espace'], 'Lâcher'],
      [['P'], 'Pause'],
    ]"
    :pad="[
      ['lucide:arrow-left', 'ArrowLeft', 'Gauche'],
      ['lucide:rotate-cw', 'ArrowUp', 'Tourner'],
      ['lucide:arrow-right', 'ArrowRight', 'Droite'],
      ['lucide:arrow-down-to-line', ' ', 'Lâcher'],
    ]"
    @play="play"
    @press="press"
  >
    <span
      v-for="(crate, index) in shown"
      :key="index"
      class="cargo-cell"
      :class="
        crate
          ? ['is-crate', `is-color-${crate.color}`]
          : landing.has(index) && ['is-landing', `is-color-${load!.crates[0]!.color}`]
      "
    >
      <Icon v-if="crate?.kit" name="lucide:briefcase-medical" size="1.3em" />
    </span>
    <template #stats>
      <div>
        <dt>Niveau</dt>
        <dd>{{ level }}</dd>
      </div>
      <div>
        <dt>Ensuite</dt>
        <dd class="cargo-next">
          <span
            v-for="({ x, y, crate }, index) in nextCells"
            :key="index"
            class="cargo-cell is-crate"
            :class="`is-color-${crate.color}`"
            :style="{ gridColumn: x + 1, gridRow: y + 1 }"
          >
            <Icon v-if="crate.kit" name="lucide:briefcase-medical" size="14" />
          </span>
        </dd>
      </div>
    </template>
    <template #rule>
      Remplissez une rangée pour l’expédier. Une trousse emporte aussi les caisses autour
      d’elle.
    </template>
  </GamesBoard>
</template>

<style scoped>
.cargo-cell {
  display: grid;
  overflow: hidden;
  place-items: center;
  border-radius: 4px;
  background: color-mix(in srgb, var(--dp-lift) 2%, transparent);
}

/* Caisse : une sangle plus foncée au milieu. */
.cargo-cell.is-crate {
  border: 1px solid color-mix(in srgb, var(--crate) 75%, #fff);
  color: #fff;
  background: linear-gradient(
    180deg,
    var(--crate) 0 38%,
    color-mix(in srgb, var(--crate) 70%, #000) 38% 62%,
    var(--crate) 62%
  );
}

.cargo-cell.is-landing {
  border: 2px dashed var(--crate);
  background: color-mix(in srgb, var(--crate) 16%, transparent);
}

.is-color-0 {
  --crate: #b98a4e;
}
.is-color-1 {
  --crate: #3d7fb8;
}
.is-color-2 {
  --crate: #46996d;
}
.is-color-3 {
  --crate: #b85c5c;
}
.is-color-4 {
  --crate: #8468ad;
}
.is-color-5 {
  --crate: #7d8793;
}
.is-color-6 {
  --crate: #3f9a9a;
}

.cargo-next {
  display: grid;
  grid-template: repeat(2, 22px) / repeat(4, 22px);
  gap: 2px;
  margin-top: 4px;
}
</style>
