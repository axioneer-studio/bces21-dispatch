import type { Ref } from 'vue'
import { onRealtimeMessage } from './useRealtimeBus'

/**
 * Rafraîchissement en direct : plus besoin de F5.
 *
 * Le serveur envoie `data_changed` par WebSocket après chaque modification,
 * avec le chemin de l'API modifiée (`/api/stock/items/3`…). Avec `paths`,
 * seuls les changements sous ces préfixes rechargent la page : déplacer un
 * agent au Dispatch ne recharge pas le Stock. Sans `paths`, tout changement.
 * `realtime-data-revision` (app.vue) recharge tout le monde : reconnexion
 * (messages peut-être manqués), changement de jour, tâche de fond. `refresh`
 * est appelé :
 * - une seule fois pour une rafale de changements ;
 * - jamais pendant la saisie : si un champ a le focus, on attend qu'il le
 *   perde (ou que `isBusy` repasse à faux) ;
 * - au retour sur l'onglet, au cas où.
 */
const DEBOUNCE_MS = 150
const RETRY_WHEN_TYPING_MS = 800

function typing() {
  const element = document.activeElement as HTMLElement | null
  if (!element) return false
  if (element.isContentEditable) return true
  // Menu de choix ouvert : sa liste a le focus.
  if (element.closest('.select-menu__panel')) return true
  if (element instanceof HTMLTextAreaElement || element instanceof HTMLSelectElement)
    return true
  if (element instanceof HTMLInputElement)
    return ![
      'button',
      'submit',
      'reset',
      'checkbox',
      'radio',
      'file',
      'range',
      'color',
    ].includes(element.type)
  return false
}

export function useLiveRefresh(
  refresh: () => unknown,
  options: {
    isBusy?: () => boolean
    onFocus?: boolean
    paths?: string[]
    /** Rafraîchir même pendant une saisie : pour ce qui ne touche à aucun champ (pastilles du menu). */
    whileTyping?: boolean
  } = {},
) {
  const revision = useState<number>('realtime-data-revision', () => 0)
  let timer: ReturnType<typeof setTimeout> | null = null
  let running = false
  let again = false

  async function run() {
    timer = null
    if ((!options.whileTyping && typing()) || options.isBusy?.()) {
      // Réessai plus tard : la saisie en cours n'est jamais écrasée.
      schedule(RETRY_WHEN_TYPING_MS)
      return
    }
    if (running) {
      again = true
      return
    }
    running = true
    try {
      await refresh()
    } catch {
      /* La page garde ses données ; le prochain changement réessaiera. */
    } finally {
      running = false
      if (again) {
        again = false
        schedule()
      }
    }
  }

  function schedule(delay = DEBOUNCE_MS) {
    if (!import.meta.client) return
    if (timer) clearTimeout(timer)
    timer = setTimeout(() => void run(), delay)
  }

  watch(revision, () => schedule())
  if (options.isBusy) watch(options.isBusy, (busy) => !busy && timer && schedule())

  function concerns(path: unknown) {
    if (typeof path !== 'string' || path === '*' || !options.paths) return true
    return options.paths.some((prefix) => path.startsWith(prefix))
  }

  const onWindowFocus = () => schedule()
  let unsubscribe: (() => void) | null = null
  onMounted(() => {
    if (options.onFocus !== false) window.addEventListener('focus', onWindowFocus)
    unsubscribe = onRealtimeMessage((message) => {
      if (message.type !== 'data_changed') return
      if (concerns((message as { path?: unknown }).path)) schedule()
    })
  })
  onBeforeUnmount(() => {
    window.removeEventListener('focus', onWindowFocus)
    unsubscribe?.()
    if (timer) clearTimeout(timer)
  })

  return { schedule }
}

/**
 * Liste modifiable directement dans ses lignes (v-model sur les éléments) :
 * `apply` la remplace par la version du serveur, SAUF les lignes que
 * l'utilisateur a modifiées et pas encore enregistrées, qui restent telles
 * quelles. Une ligne est « modifiée » si elle diffère de la dernière version
 * reçue du serveur.
 */
export function useLiveList<T extends { id: number }>(list: Ref<T[]>) {
  let server = new Map<number, string>()

  function remember(rows: T[]) {
    server = new Map(rows.map((row) => [row.id, JSON.stringify(row)]))
  }
  remember(list.value)

  function isDirty(row: T) {
    const known = server.get(row.id)
    return known !== undefined && known !== JSON.stringify(row)
  }

  function apply(incoming: T[]) {
    const local = new Map(list.value.map((row) => [row.id, row]))
    const nextServer = new Map<number, string>()
    list.value = incoming.map((row) => {
      const mine = local.get(row.id)
      const fresh = JSON.stringify(row)
      if (mine && isDirty(mine) && JSON.stringify(mine) !== fresh) {
        // Garde la saisie, et sa référence serveur d'origine (toujours modifiée).
        nextServer.set(row.id, server.get(row.id)!)
        return mine
      }
      nextServer.set(row.id, fresh)
      return row
    })
    server = nextServer
  }

  return { apply, remember, isDirty }
}
