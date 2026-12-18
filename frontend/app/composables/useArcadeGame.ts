/** État commun des petits jeux cachés : boucle, pause, score et classement. */
export type ArcadeState = 'ready' | 'playing' | 'paused' | 'over'

interface ArcadeOptions {
  /** Clé du jeu dans le classement. */
  key: string
  reset: () => void
  tick: () => void
  /** Délai entre deux `tick`, relu à chaque tour (ms). */
  delay: () => number
  /** Renvoie `true` si la touche sert au jeu. */
  onKey: (key: string) => boolean
}

export function useArcadeGame(options: ArcadeOptions) {
  const state = ref<ArcadeState>('ready')
  const score = ref(0)
  const { scores, failed, best, submit } = useGameScores(options.key)
  let timer: ReturnType<typeof setTimeout> | undefined

  function schedule() {
    clearTimeout(timer)
    if (state.value !== 'playing') return
    timer = setTimeout(() => {
      options.tick()
      schedule()
    }, options.delay())
  }

  function start() {
    score.value = 0
    options.reset()
    state.value = 'playing'
    schedule()
  }

  function pause() {
    if (state.value !== 'playing') return
    state.value = 'paused'
    clearTimeout(timer)
  }

  function resume() {
    if (state.value !== 'paused') return
    state.value = 'playing'
    schedule()
  }

  function finish() {
    state.value = 'over'
    clearTimeout(timer)
    if (score.value > best.value) void submit(score.value)
  }

  /** Bouton posé sur le plateau : commencer, reprendre ou rejouer. */
  function play() {
    if (state.value === 'paused') resume()
    else start()
  }

  function press(key: string) {
    return state.value === 'playing' && options.onKey(key)
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.ctrlKey || event.metaKey || event.altKey) return
    let used = true
    if (event.key.toLowerCase() === 'p') {
      if (state.value === 'paused') resume()
      else pause()
    } else if (event.key === ' ' && state.value !== 'playing') {
      // Une touche restée enfoncée ne relance pas une partie à peine perdue.
      if (!event.repeat) play()
    } else {
      used = press(event.key)
    }
    if (used) {
      event.preventDefault()
      event.stopPropagation()
    }
  }

  function onVisibility() {
    if (document.hidden) pause()
  }

  onMounted(() => {
    window.addEventListener('keydown', onKeydown, true)
    document.addEventListener('visibilitychange', onVisibility)
  })
  onBeforeUnmount(() => {
    clearTimeout(timer)
    window.removeEventListener('keydown', onKeydown, true)
    document.removeEventListener('visibilitychange', onVisibility)
  })

  return { state, score, best, scores, failed, play, finish, press }
}
