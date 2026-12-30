import type { Ref } from 'vue'

/**
 * Panneau d'un champ (date, heure, couleur), ouvert au-dessus de tout avec
 * l'API popover, même dans une fenêtre. Il se met sous son champ, ou au-dessus
 * s'il manque de place, et le suit quand la page bouge.
 */
const MARGIN = 8
const GAP = 6

export function useFieldPopover(
  anchor: Readonly<Ref<HTMLElement | null>>,
  panel: Readonly<Ref<HTMLElement | null>>,
) {
  const open = ref(false)
  const position = ref<Record<string, string>>({})

  function place() {
    const box = anchor.value?.getBoundingClientRect()
    if (!box || !panel.value) return
    const width = panel.value.offsetWidth
    const height = panel.value.scrollHeight + 2
    const below = innerHeight - box.bottom - GAP - MARGIN
    const above = box.top - GAP - MARGIN
    const room = innerHeight - MARGIN * 2
    const left = Math.max(MARGIN, Math.min(box.left, innerWidth - width - MARGIN))
    // Ni dessous ni dessus : le panneau recouvre le champ plutôt que de rétrécir.
    let top = Math.max(MARGIN, innerHeight - MARGIN - Math.min(height, room))
    if (height <= below) top = box.bottom + GAP
    else if (height <= above) top = box.top - GAP - height
    position.value = { left: `${left}px`, top: `${top}px`, maxHeight: `${room}px` }
  }

  function onBeforeToggle(event: Event) {
    open.value = (event as ToggleEvent).newState === 'open'
    // Mesuré une fois affiché, avant que l'écran ne soit dessiné.
    if (open.value) requestAnimationFrame(place)
  }

  function show() {
    if (!open.value) panel.value?.showPopover()
  }
  function close() {
    if (open.value) panel.value?.hidePopover()
  }

  /** Champ dans un `<label>` : un clic dans le vide du panneau n'active rien. */
  function onPanelClick(event: MouseEvent) {
    if (!(event.target as Element).closest('button, input')) event.preventDefault()
  }

  const follow = (event: Event) => {
    if (!open.value) return
    if (event.type === 'scroll' && panel.value?.contains(event.target as Node)) return
    place()
  }
  useEventListener('resize', follow)
  useEventListener('scroll', follow, { capture: true, passive: true })

  return { open, position, place, show, close, onBeforeToggle, onPanelClick }
}
