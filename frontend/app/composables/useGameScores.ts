/** Ligne du classement d'un jeu caché. */
export interface GameScore {
  rank: number
  name: string
  /** Points, ou secondes au Démineur. */
  score: number
  is_me: boolean
}

/** Classement d'un jeu, partagé entre les comptes. */
export function useGameScores(game: MaybeRefOrGetter<string>) {
  /** `null` : pas encore chargé. */
  const scores = ref<GameScore[] | null>(null)
  const failed = ref(false)
  /** Record du compte connecté (0 : aucun). */
  const best = computed(() => scores.value?.find((line) => line.is_me)?.score ?? 0)

  async function request(score?: number) {
    const key = toValue(game)
    try {
      const lines = await $fetch<GameScore[]>(`/api/games/${key}/scores`, {
        credentials: 'include',
        ...(score ? { method: 'PUT', body: { score } } : {}),
      })
      // Niveau changé entre-temps : cette réponse n'est plus la bonne.
      if (key !== toValue(game)) return
      scores.value = lines
      failed.value = false
    } catch {
      if (key === toValue(game)) failed.value = true
    }
  }

  onMounted(() => request())
  watch(
    () => toValue(game),
    () => {
      scores.value = null
      failed.value = false
      void request()
    },
  )

  return { scores, failed, best, submit: (score: number) => request(score) }
}
