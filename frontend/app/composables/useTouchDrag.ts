import { onBeforeUnmount, onMounted, ref, type Ref } from 'vue'

/**
 * Glisser-déposer au doigt (et au stylet) pour le Dispatch.
 *
 * La souris garde le glisser-déposer natif du navigateur ; sur écran tactile
 * celui-ci est absent ou peu fiable selon les appareils. Ici :
 * - un appui long (LONG_PRESS_MS) sur une tuile l'attrape ; bouger le doigt
 *   avant fait défiler la page normalement ;
 * - une copie de la tuile suit le doigt, la zone survolée est signalée ;
 * - en lâchant sur une zone, celle-ci reçoit l'identifiant de l'employé ;
 * - près des bords, la zone qui défile (ou la page) défile toute seule.
 */

export const LONG_PRESS_MS = 280
/** Au-delà, le doigt fait défiler la page : pas de glisser. */
export const MOVE_TOLERANCE_PX = 10
const EDGE_PX = 56
const MAX_SCROLL_STEP = 18

interface DropZone {
  onOver: (over: boolean) => void
  onDrop: (employeeId: number) => void
}

const zones = new Map<HTMLElement, DropZone>()

interface DragState {
  employeeId: number
  source: HTMLElement
  ghost: HTMLElement
  offsetX: number
  offsetY: number
  x: number
  y: number
  zone: HTMLElement | null
  frame: number | null
}

let pending: {
  pointerId: number
  startX: number
  startY: number
  timer: ReturnType<typeof setTimeout>
} | null = null
let drag: DragState | null = null
let listening = false

/** Glisser tactile en cours (pour couper d'autres gestes pendant ce temps). */
export const touchDragging = ref(false)

function zoneAt(x: number, y: number): HTMLElement | null {
  let element = document.elementFromPoint(x, y) as HTMLElement | null
  while (element) {
    if (zones.has(element)) return element
    element = element.parentElement
  }
  return null
}

function setZone(zone: HTMLElement | null) {
  if (!drag || drag.zone === zone) return
  if (drag.zone) zones.get(drag.zone)?.onOver(false)
  drag.zone = zone
  if (zone) zones.get(zone)?.onOver(true)
}

function scrollableAncestor(element: HTMLElement | null, vertical: boolean) {
  while (element && element !== document.body) {
    const style = getComputedStyle(element)
    const overflow = vertical ? style.overflowY : style.overflowX
    const scrollable = vertical
      ? element.scrollHeight > element.clientHeight
      : element.scrollWidth > element.clientWidth
    if (scrollable && /(auto|scroll)/.test(overflow)) return element
    element = element.parentElement
  }
  return (document.scrollingElement as HTMLElement | null) ?? document.documentElement
}

/** Vitesse de défilement près d'un bord (0 au milieu de l'écran). */
function edgeStep(position: number, size: number) {
  if (position < EDGE_PX)
    return -Math.ceil(((EDGE_PX - position) / EDGE_PX) * MAX_SCROLL_STEP)
  if (position > size - EDGE_PX)
    return Math.ceil(((position - (size - EDGE_PX)) / EDGE_PX) * MAX_SCROLL_STEP)
  return 0
}

/**
 * Fait défiler d'un cran la zone sous le doigt s'il est près d'un bord.
 * Renvoie vrai si quelque chose a pu bouger.
 */
export function scrollNearEdges(x: number, y: number) {
  const under = document.elementFromPoint(x, y) as HTMLElement | null
  const dy = edgeStep(y, window.innerHeight)
  const dx = edgeStep(x, window.innerWidth)
  if (dy) scrollableAncestor(under, true)?.scrollBy(0, dy)
  if (dx) scrollableAncestor(under, false)?.scrollBy(dx, 0)
  return Boolean(dx || dy)
}

function autoScroll() {
  if (!drag) return
  if (scrollNearEdges(drag.x, drag.y)) setZone(zoneAt(drag.x, drag.y))
  drag.frame = requestAnimationFrame(autoScroll)
}

function moveGhost() {
  if (!drag) return
  drag.ghost.style.transform = `translate(${drag.x - drag.offsetX}px, ${drag.y - drag.offsetY}px)`
}

function startDrag(tile: HTMLElement, employeeId: number, x: number, y: number) {
  const rect = tile.getBoundingClientRect()
  const ghost = tile.cloneNode(true) as HTMLElement
  ghost.classList.add('touch-drag-ghost')
  Object.assign(ghost.style, {
    position: 'fixed',
    left: '0',
    top: '0',
    width: `${rect.width}px`,
    height: `${rect.height}px`,
    margin: '0',
    zIndex: '10000',
    pointerEvents: 'none',
    opacity: '0.92',
    boxShadow: '0 12px 28px rgba(0, 0, 0, 0.45)',
    scale: '1.06',
  } satisfies Partial<CSSStyleDeclaration>)
  document.body.appendChild(ghost)
  tile.classList.add('touch-drag-source')
  drag = {
    employeeId,
    source: tile,
    ghost,
    offsetX: x - rect.left,
    offsetY: y - rect.top,
    x,
    y,
    zone: null,
    frame: null,
  }
  touchDragging.value = true
  document.documentElement.classList.add('is-touch-dragging')
  navigator.vibrate?.(15)
  moveGhost()
  setZone(zoneAt(x, y))
  drag.frame = requestAnimationFrame(autoScroll)
}

function endDrag(dropIt: boolean) {
  if (!drag) return
  const current = drag
  drag = null
  if (current.frame !== null) cancelAnimationFrame(current.frame)
  current.ghost.remove()
  current.source.classList.remove('touch-drag-source')
  touchDragging.value = false
  document.documentElement.classList.remove('is-touch-dragging')
  const zone = current.zone
  if (zone) zones.get(zone)?.onOver(false)
  if (dropIt && zone) zones.get(zone)?.onDrop(current.employeeId)
}

function cancelPending() {
  if (pending) clearTimeout(pending.timer)
  pending = null
}

function onPointerMove(event: PointerEvent) {
  if (pending && event.pointerId === pending.pointerId) {
    const moved = Math.hypot(
      event.clientX - pending.startX,
      event.clientY - pending.startY,
    )
    if (moved > MOVE_TOLERANCE_PX) cancelPending()
    return
  }
  if (!drag) return
  drag.x = event.clientX
  drag.y = event.clientY
  moveGhost()
  setZone(zoneAt(drag.x, drag.y))
}

function onPointerUp() {
  cancelPending()
  endDrag(true)
}

function onPointerCancel() {
  cancelPending()
  endDrag(false)
}

/** Pendant le glisser, le doigt ne fait plus défiler la page. */
function onTouchMove(event: TouchEvent) {
  if (drag && event.cancelable) event.preventDefault()
}

/** L'appui long ne doit pas ouvrir le menu (copier, enregistrer l'image…). */
function onContextMenu(event: Event) {
  if (pending || drag) event.preventDefault()
}

function listen() {
  if (listening || typeof window === 'undefined') return
  listening = true
  window.addEventListener('pointermove', onPointerMove, { passive: true })
  window.addEventListener('pointerup', onPointerUp)
  window.addEventListener('pointercancel', onPointerCancel)
  window.addEventListener('touchmove', onTouchMove, { passive: false })
  window.addEventListener('contextmenu', onContextMenu)
}

/**
 * Tuile glissable au doigt. `enabled` et `employeeId` sont relus à chaque
 * appui : la tuile peut changer d'agent ou de mode sans se réinscrire.
 */
export function useTouchDragSource(
  element: Ref<HTMLElement | null>,
  options: { enabled: () => boolean; employeeId: () => number },
) {
  function onPointerDown(event: PointerEvent) {
    // La souris garde le glisser-déposer natif.
    if (event.pointerType === 'mouse' || !options.enabled() || drag) return
    const tile = element.value
    if (!tile) return
    listen()
    cancelPending()
    const { clientX, clientY } = event
    pending = {
      pointerId: event.pointerId,
      startX: clientX,
      startY: clientY,
      timer: setTimeout(() => {
        pending = null
        startDrag(tile, options.employeeId(), clientX, clientY)
      }, LONG_PRESS_MS),
    }
  }
  onMounted(() => element.value?.addEventListener('pointerdown', onPointerDown))
  onBeforeUnmount(() => {
    element.value?.removeEventListener('pointerdown', onPointerDown)
    // La tuile disparaît en plein glisser (agent déplacé ailleurs) : on lâche.
    if (drag && drag.source === element.value) endDrag(false)
  })
}

/** Employé de la tuile lâchée à la souris (glisser natif), ou `null`. */
export function droppedEmployeeId(event: DragEvent): number | null {
  const transfer = event.dataTransfer
  if (!transfer) return null
  try {
    const raw = transfer.getData('application/json')
    if (raw) {
      const payload = JSON.parse(raw) as { employeeId?: number }
      if (typeof payload.employeeId === 'number') return payload.employeeId
    }
  } catch {
    // Contenu illisible : on tente le texte simple.
  }
  const id = Number(transfer.getData('text/plain'))
  return Number.isInteger(id) && id > 0 ? id : null
}

/** Vrai si la souris sort de la zone, pas si elle passe sur un élément dedans. */
export function leftDropZone(event: DragEvent) {
  const zone = event.currentTarget as HTMLElement
  return !zone.contains(event.relatedTarget as Node | null)
}

/** Zone où l'on peut lâcher une tuile au doigt. */
export function useTouchDropZone(element: Ref<HTMLElement | null>, zone: DropZone) {
  onMounted(() => {
    if (element.value) zones.set(element.value, zone)
  })
  onBeforeUnmount(() => {
    if (element.value) zones.delete(element.value)
  })
}
