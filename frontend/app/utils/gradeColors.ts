/**
 * Couleurs de grade pour les daltoniens : réglées à la main dans Direction, ou
 * calculées ici. Le calcul simule la vision, puis écarte les couleurs qui se
 * confondent en restant au plus près de celles choisies.
 */
import type { ColorVision } from '~/utils/appearance'
import { hsvToHex, normalizeHex } from '~/utils/color'

export interface GradeColors {
  name: string
  color: string
  /** null : automatique. */
  color_protanopia: string | null
  /** null : automatique. */
  color_deuteranopia: string | null
  /** null : automatique. */
  color_tritanopia: string | null
}

export type GradeVision = Exclude<ColorVision, 'none'>

type Vector = [number, number, number]
type Matrix = [Vector, Vector, Vector]

const IDENTITY: Matrix = [
  [1, 0, 0],
  [0, 1, 0],
  [0, 0, 1],
]
/** Simulation complète de chaque daltonisme, en RVB linéaire (Machado et al., 2009). */
const SIMULATIONS: Record<GradeVision, Matrix> = {
  protanopia: [
    [0.152286, 1.052583, -0.204868],
    [0.114503, 0.786281, 0.099216],
    [-0.003882, -0.048116, 1.051998],
  ],
  deuteranopia: [
    [0.367322, 0.860646, -0.227968],
    [0.280085, 0.672501, 0.047413],
    [-0.01182, 0.04294, 0.968881],
  ],
  tritanopia: [
    [1.255528, -0.076749, -0.178779],
    [-0.078411, 0.930809, 0.147602],
    [0.004733, 0.691367, 0.3039],
  ],
}
/** Écart (OKLab) visé entre deux grades : ils se distinguent d'un coup d'œil. */
const TARGET_DISTANCE = 0.155
/** Écart en dessous duquel deux grades risquent d'être confondus. */
const MIN_DISTANCE = 0.12
/**
 * Prix d'une confusion, face à celui de s'éloigner de la couleur choisie. Le
 * premier respecte le mieux les teintes ; les suivants ne servent que si des
 * grades se confondent encore.
 */
const CONFUSION_COSTS = [0.5, 4, 32, 256]
/** Prix d'un changement, même petit : pas de retouche sans vrai gain. */
const CHANGE_COST = 0.02
/** Éclaircir garde la teinte reconnaissable : ça coûte moins que d'en changer. */
const LIGHTER_WEIGHT = 0.45
/** Assombrir la rend moins lisible, surtout sur fond sombre. */
const DARKER_WEIGHT = 1.2
/** Changer de famille de couleur (orange devenu rose) coûte cher. */
const HUE_COST = 0.6
/** Ternir aussi : un vert ne doit pas devenir gris. */
const FADE_COST = 0.25
/** Vivacité (OKLab) en dessous de laquelle une couleur est un gris. */
const GREY = 0.03
const MAX_PASSES = 8
const FALLBACK = '#46996d'

function linearRgb(hex: string): Vector {
  const value = Number.parseInt(hex.slice(1), 16)
  return [value >> 16, (value >> 8) & 255, value & 255].map((channel) => {
    const c = channel / 255
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
  }) as Vector
}

function transform(matrix: Matrix, [x, y, z]: Vector): Vector {
  return matrix.map((row) =>
    Math.min(1, Math.max(0, row[0] * x + row[1] * y + row[2] * z)),
  ) as Vector
}

function oklab([r, g, b]: Vector): Vector {
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b)
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b)
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b)
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ]
}

// Sans Math.hypot, bien plus lent : cette fonction est appelée des milliers de fois.
const length = (x: number, y: number, z: number) => Math.sqrt(x * x + y * y + z * z)
const distance = (a: Vector, b: Vector) => length(a[0] - b[0], a[1] - b[1], a[2] - b[2])

/** Une couleur telle que la montre cette simulation. */
const seen = (hex: string, matrix: Matrix) => oklab(transform(matrix, linearRgb(hex)))

interface Candidate {
  hex: string
  normal: Vector
  seen: Vector
}

const candidates = new Map<GradeVision, Candidate[]>()

function candidate(hex: string, vision: GradeVision): Candidate {
  return {
    hex,
    normal: seen(hex, IDENTITY),
    seen: seen(hex, SIMULATIONS[vision]),
  }
}

/** Couleurs de remplacement possibles : ni trop sombres, ni trop ternes. */
function candidatesFor(vision: GradeVision): Candidate[] {
  let list = candidates.get(vision)
  if (!list) {
    list = []
    for (let h = 0; h < 360; h += 12)
      for (const s of [0.15, 0.35, 0.55, 0.75, 1])
        for (const v of [0.4, 0.5, 0.6, 0.75, 0.88, 1])
          list.push(candidate(hsvToHex({ h, s, v }), vision))
    candidates.set(vision, list)
  }
  return list
}

/** Écart de teinte, de 0 à 1 (couleur opposée) ; nul pour un gris, qui n'en a pas. */
function hueChange([, a1, b1]: Vector, [, a2, b2]: Vector): number {
  if (Math.min(length(a1, b1, 0), length(a2, b2, 0)) < GREY) return 0
  return Math.abs(Math.atan2(a1 * b2 - b1 * a2, a1 * a2 + b1 * b2)) / Math.PI
}

/** Éloignement de la couleur choisie dans Direction, 0 si elle est gardée. */
function changeCost(option: Candidate, own: Candidate): number {
  if (option.hex === own.hex) return 0
  const [l, a, b] = own.normal
  const lighter = option.normal[0] - l
  const shift = length(
    lighter * (lighter > 0 ? LIGHTER_WEIGHT : DARKER_WEIGHT),
    option.normal[1] - a,
    option.normal[2] - b,
  )
  const vividness = length(0, a, b)
  const faded =
    vividness < GREY ? 0 : 1 - length(0, option.normal[1], option.normal[2]) / vividness
  return (
    CHANGE_COST +
    shift ** 2 +
    HUE_COST * hueChange(option.normal, own.normal) ** 2 +
    FADE_COST * Math.max(0, faded) ** 2
  )
}

interface Choice {
  own: Candidate
  shown: Candidate
  /** Réglée à la main : les autres s'y adaptent. */
  fixed: boolean
}

/** Seuls deux grades de même couleur ont le droit de se ressembler. */
const mustDiffer = (one: Choice, other: Choice) => one.own.hex !== other.own.hex

/** Écart entre les deux grades les plus proches. */
function smallestDistance(choices: readonly Choice[]): number {
  let smallest = Infinity
  choices.forEach((one, index) => {
    for (const other of choices.slice(index + 1))
      if (mustDiffer(one, other))
        smallest = Math.min(smallest, distance(one.shown.seen, other.shown.seen))
  })
  return smallest
}

/**
 * Améliore les couleurs une à une, en tenant compte de toutes les autres,
 * jusqu'à ce que plus aucune ne gagne à changer. Renvoie le coût restant.
 */
function settle(
  choices: Choice[],
  order: readonly number[],
  options: readonly Candidate[],
  confusionCost: number,
): number {
  // Calculés une fois : ils ne dépendent pas des autres grades.
  const changes = choices.map((choice) =>
    choice.fixed ? [] : options.map((option) => changeCost(option, choice.own)),
  )
  const confusion = (index: number, option: Candidate, limit: number) => {
    let cost = 0
    for (let other = 0; other < choices.length && cost < limit; other += 1) {
      if (other === index || !mustDiffer(choices[index]!, choices[other]!)) continue
      const missing =
        1 - distance(option.seen, choices[other]!.shown.seen) / TARGET_DISTANCE
      if (missing > 0) cost += confusionCost * missing ** 2
    }
    return cost
  }
  const costNow = (index: number) => {
    const { own, shown, fixed } = choices[index]!
    return (fixed ? 0 : changeCost(shown, own)) + confusion(index, shown, Infinity)
  }
  for (let pass = 0; pass < MAX_PASSES; pass += 1) {
    let changed = false
    for (const index of order) {
      const choice = choices[index]!
      if (choice.fixed) continue
      let best = choice.shown
      let bestCost = costNow(index)
      const consider = (option: Candidate, change: number) => {
        if (change >= bestCost - 1e-9) return
        const cost = change + confusion(index, option, bestCost - change)
        if (cost >= bestCost - 1e-9) return
        best = option
        bestCost = cost
      }
      consider(choice.own, 0)
      options.forEach((option, at) => consider(option, changes[index]![at]!))
      if (best === choice.shown) continue
      choice.shown = best
      changed = true
    }
    if (!changed) break
  }
  return choices.reduce((total, _, index) => total + costNow(index), 0)
}

/**
 * Couleurs choisies ensemble, dans l'ordre reçu : deux grades de couleurs
 * différentes se distinguent, deux grades de même couleur en gardent une
 * commune. Les réglages à la main sont respectés, les autres s'y adaptent.
 */
function chooseColors(grades: readonly GradeColors[], vision: GradeVision): Choice[] {
  const manualKey = `color_${vision}` as const
  const rows = grades.map((grade) => {
    const base = normalizeHex(grade.color) ?? FALLBACK
    const manual = normalizeHex(grade[manualKey] ?? '')
    return { base, manual, key: `${base}/${manual ?? ''}` }
  })
  const keys = [...new Set(rows.map((row) => row.key))]
  const start = keys.map((key): Choice => {
    const { base, manual } = rows.find((row) => row.key === key)!
    const own = candidate(base, vision)
    return { own, shown: manual ? candidate(manual, vision) : own, fixed: !!manual }
  })

  const forward = keys.map((_, index) => index)
  let best = start
  let bestDistance = -1
  for (const confusionCost of CONFUSION_COSTS) {
    // Le résultat dépend de l'ordre des essais : on garde le meilleur des deux sens.
    const attempts = [forward, [...forward].reverse()].map((order) => {
      const choices = start.map((choice) => ({ ...choice }))
      const cost = settle(choices, order, candidatesFor(vision), confusionCost)
      return { choices, cost, distance: smallestDistance(choices) }
    })
    attempts.sort(
      (one, other) =>
        Math.min(other.distance, MIN_DISTANCE) - Math.min(one.distance, MIN_DISTANCE) ||
        one.cost - other.cost,
    )
    const attempt = attempts[0]!
    if (attempt.distance > bestDistance) {
      best = attempt.choices
      bestDistance = attempt.distance
    }
    if (bestDistance >= MIN_DISTANCE) break
  }
  return rows.map((row) => best[keys.indexOf(row.key)]!)
}

/** Couleur de chaque grade pour cette vision, dans l'ordre reçu. */
export function gradeColorsFor(
  grades: readonly GradeColors[],
  vision: GradeVision,
): string[] {
  return chooseColors(grades, vision).map((choice) => choice.shown.hex)
}

/** Le grade avec lequel celui-ci risque d'être confondu, s'il y en a un. */
export function confusedGrade<T extends GradeColors>(
  grades: readonly T[],
  vision: GradeVision,
  index: number,
): T | null {
  const choices = chooseColors(grades, vision)
  const choice = choices[index]!
  let closest: T | null = null
  let limit = MIN_DISTANCE
  choices.forEach((other, at) => {
    if (at === index || !mustDiffer(choice, other)) return
    const gap = distance(choice.shown.seen, other.shown.seen)
    if (gap >= limit) return
    closest = grades[at]!
    limit = gap
  })
  return closest
}
