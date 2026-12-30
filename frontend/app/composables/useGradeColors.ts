import { gradeColorsFor, type GradeColors, type GradeVision } from '~/utils/gradeColors'

/** Un seul calcul par liste reçue, partagé par toutes les tuiles. */
const adapted = new WeakMap<
  readonly GradeColors[],
  Partial<Record<GradeVision, Map<string, string>>>
>()

function adaptedColors(grades: readonly GradeColors[], vision: GradeVision) {
  let byVision = adapted.get(grades)
  if (!byVision) adapted.set(grades, (byVision = {}))
  if (!byVision[vision]) {
    const colors = gradeColorsFor(grades, vision)
    byVision[vision] = new Map(grades.map((grade, index) => [grade.name, colors[index]!]))
  }
  return byVision[vision]
}

/**
 * Couleur à afficher pour un grade, selon le mode daltonien choisi dans
 * Apparence. Sans mode, ou pour un grade inconnu, sa couleur normale.
 */
export function useGradeColors() {
  const grades = useState<GradeColors[]>('grade-colors', () => [])
  const { vision } = useAppearance()

  /** Chargées par app.vue ; en cas d'échec, les précédentes restent. */
  async function load() {
    try {
      grades.value = await $fetch<GradeColors[]>('/api/grade-colors', {
        credentials: 'include',
      })
    } catch {
      /* Pas de session, ou API injoignable. */
    }
  }

  function gradeColor<T extends string | null | undefined>(
    name: string | null | undefined,
    color: T,
  ): T | string {
    if (vision.value === 'none' || !name || !color) return color
    return adaptedColors(toRaw(grades.value), vision.value).get(name) ?? color
  }

  return { gradeColor, load }
}
