import { onBeforeUnmount, onMounted, type Ref } from "vue";
import {
  LONG_PRESS_MS,
  MOVE_TOLERANCE_PX,
  scrollNearEdges,
} from "./useTouchDrag";

/**
 * Tri d'une liste au doigt (et au stylet), en complément du glisser natif
 * de la souris.
 *
 * Dans le conteneur, chaque ligne porte `data-sort-id="<id>"` et sa poignée
 * `data-sort-handle`. Un appui long sur la poignée attrape la ligne : une
 * copie suit le doigt, `onOver` reçoit la ligne survolée (et si le doigt est
 * dans sa moitié basse), et en lâchant `onDrop` range la ligne. Ailleurs que
 * sur la poignée, le doigt fait défiler la page comme d'habitude.
 */
export interface TouchSortOptions {
  /** La ligne peut-elle être attrapée maintenant ? */
  canStart: (id: number) => boolean;
  onStart: (id: number) => void;
  /** Ligne survolée, ou null hors de la liste. */
  onOver: (id: number | null, after: boolean) => void;
  onDrop: () => void;
  onCancel: () => void;
}

interface SortDrag {
  row: HTMLElement;
  ghost: HTMLElement;
  offsetX: number;
  offsetY: number;
  x: number;
  y: number;
  frame: number | null;
}

/** Copie de la ligne ; une ligne de tableau garde sa table et ses largeurs. */
function makeGhost(row: HTMLElement, rect: DOMRect) {
  let ghost: HTMLElement;
  const clone = row.cloneNode(true) as HTMLElement;
  if (row instanceof HTMLTableRowElement) {
    const table = row.closest("table");
    const wrapper = document.createElement("table");
    if (table) {
      wrapper.className = table.className;
      for (const attr of Array.from(table.attributes))
        if (attr.name.startsWith("data-v-")) wrapper.setAttribute(attr.name, "");
    }
    wrapper.style.borderCollapse = "collapse";
    const cells = Array.from(row.cells);
    Array.from((clone as HTMLTableRowElement).cells).forEach((cell, index) => {
      const width = cells[index]?.getBoundingClientRect().width;
      if (width) cell.style.width = `${width}px`;
    });
    const body = document.createElement("tbody");
    body.appendChild(clone);
    wrapper.appendChild(body);
    ghost = wrapper;
  } else {
    ghost = clone;
  }
  ghost.classList.add("touch-drag-ghost");
  Object.assign(ghost.style, {
    position: "fixed",
    left: "0",
    top: "0",
    width: `${rect.width}px`,
    margin: "0",
    zIndex: "10000",
    pointerEvents: "none",
    opacity: "0.92",
    background: "var(--dp-surface, #1b2129)",
    borderRadius: "10px",
    boxShadow: "0 12px 28px rgba(0, 0, 0, 0.45)",
  } satisfies Partial<CSSStyleDeclaration>);
  document.body.appendChild(ghost);
  return ghost;
}

export function useTouchSort(
  container: Ref<HTMLElement | null>,
  options: TouchSortOptions,
) {
  let pending: {
    pointerId: number;
    startX: number;
    startY: number;
    timer: ReturnType<typeof setTimeout>;
  } | null = null;
  let drag: SortDrag | null = null;

  function rowAt(x: number, y: number) {
    const element = document.elementFromPoint(x, y) as HTMLElement | null;
    const row = element?.closest<HTMLElement>("[data-sort-id]");
    return row && container.value?.contains(row) ? row : null;
  }

  function report() {
    if (!drag) return;
    const row = rowAt(drag.x, drag.y);
    if (!row) {
      options.onOver(null, false);
      return;
    }
    const box = row.getBoundingClientRect();
    options.onOver(Number(row.dataset.sortId), drag.y > box.top + box.height / 2);
  }

  function moveGhost() {
    if (!drag) return;
    drag.ghost.style.transform = `translate(${drag.x - drag.offsetX}px, ${drag.y - drag.offsetY}px)`;
  }

  function tick() {
    if (!drag) return;
    if (scrollNearEdges(drag.x, drag.y)) report();
    drag.frame = requestAnimationFrame(tick);
  }

  function start(row: HTMLElement, x: number, y: number) {
    const rect = row.getBoundingClientRect();
    drag = {
      row,
      ghost: makeGhost(row, rect),
      offsetX: x - rect.left,
      offsetY: y - rect.top,
      x,
      y,
      frame: null,
    };
    document.documentElement.classList.add("is-touch-dragging");
    navigator.vibrate?.(15);
    options.onStart(Number(row.dataset.sortId));
    moveGhost();
    report();
    drag.frame = requestAnimationFrame(tick);
    addListeners();
  }

  function finish(dropIt: boolean) {
    cancelPending();
    if (!drag) {
      removeListeners();
      return;
    }
    const current = drag;
    drag = null;
    if (current.frame !== null) cancelAnimationFrame(current.frame);
    current.ghost.remove();
    document.documentElement.classList.remove("is-touch-dragging");
    removeListeners();
    if (dropIt) options.onDrop();
    else options.onCancel();
  }

  function cancelPending() {
    if (pending) clearTimeout(pending.timer);
    pending = null;
  }

  function onPointerMove(event: PointerEvent) {
    if (pending && event.pointerId === pending.pointerId) {
      const moved = Math.hypot(
        event.clientX - pending.startX,
        event.clientY - pending.startY,
      );
      if (moved > MOVE_TOLERANCE_PX) finish(false);
      return;
    }
    if (!drag) return;
    drag.x = event.clientX;
    drag.y = event.clientY;
    moveGhost();
    report();
  }
  const onPointerUp = () => finish(true);
  const onPointerCancel = () => finish(false);
  /** Pendant le glisser, le doigt ne fait plus défiler la page. */
  function onTouchMove(event: TouchEvent) {
    if (drag && event.cancelable) event.preventDefault();
  }
  /** L'appui long ne doit pas ouvrir le menu du navigateur. */
  function onContextMenu(event: Event) {
    if (pending || drag) event.preventDefault();
  }

  let listening = false;
  function addListeners() {
    if (listening) return;
    listening = true;
    window.addEventListener("pointermove", onPointerMove, { passive: true });
    window.addEventListener("pointerup", onPointerUp);
    window.addEventListener("pointercancel", onPointerCancel);
    window.addEventListener("touchmove", onTouchMove, { passive: false });
    window.addEventListener("contextmenu", onContextMenu);
  }
  function removeListeners() {
    if (!listening) return;
    listening = false;
    window.removeEventListener("pointermove", onPointerMove);
    window.removeEventListener("pointerup", onPointerUp);
    window.removeEventListener("pointercancel", onPointerCancel);
    window.removeEventListener("touchmove", onTouchMove);
    window.removeEventListener("contextmenu", onContextMenu);
  }

  function onPointerDown(event: PointerEvent) {
    // La souris garde le glisser-déposer natif.
    if (event.pointerType === "mouse" || drag || pending) return;
    const target = event.target as HTMLElement | null;
    if (!target?.closest("[data-sort-handle]")) return;
    const row = target.closest<HTMLElement>("[data-sort-id]");
    if (!row || !container.value?.contains(row)) return;
    if (!options.canStart(Number(row.dataset.sortId))) return;
    const { clientX, clientY } = event;
    pending = {
      pointerId: event.pointerId,
      startX: clientX,
      startY: clientY,
      timer: setTimeout(() => {
        pending = null;
        if (row.isConnected) start(row, clientX, clientY);
        else removeListeners();
      }, LONG_PRESS_MS),
    };
    addListeners();
  }

  // Le conteneur peut apparaître après coup (v-if) : écoute sur le document.
  onMounted(() => document.addEventListener("pointerdown", onPointerDown));
  onBeforeUnmount(() => {
    document.removeEventListener("pointerdown", onPointerDown);
    finish(false);
  });
}
