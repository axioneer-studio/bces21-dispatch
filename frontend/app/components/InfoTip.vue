<script setup lang="ts">
/**
 * Petit « i » qui explique un réglage : au survol, au clavier ou au toucher. La
 * bulle est au premier plan (API popover), même dans une fenêtre qui défile.
 */
defineProps<{ label: string; text: string }>()

const id = useId()
const trigger = useTemplateRef<HTMLButtonElement>('trigger')
const bubble = useTemplateRef<HTMLElement>('bubble')
const MARGIN = 8

function show() {
  const button = trigger.value
  const tip = bubble.value
  if (!button || !tip) return
  if (!tip.matches(':popover-open')) tip.showPopover()
  const box = button.getBoundingClientRect()
  const left = box.left + box.width / 2 - tip.offsetWidth / 2
  const maxLeft = window.innerWidth - tip.offsetWidth - MARGIN
  tip.style.left = `${Math.max(MARGIN, Math.min(left, maxLeft))}px`
  const above = box.top - tip.offsetHeight - 6
  tip.style.top = `${above >= MARGIN ? above : box.bottom + 6}px`
  // La bulle ne suit pas le défilement : elle se ferme.
  window.addEventListener('scroll', hide, { capture: true, once: true })
}
function hide() {
  window.removeEventListener('scroll', hide, { capture: true })
  if (bubble.value?.matches(':popover-open')) bubble.value.hidePopover()
}
onBeforeUnmount(hide)
</script>

<template>
  <span class="info-tip" @mouseenter="show" @mouseleave="hide">
    <button
      ref="trigger"
      type="button"
      :aria-label="`Explication : ${label}`"
      :aria-describedby="id"
      @focus="show"
      @blur="hide"
      @click="show"
      @keydown.esc.stop="hide"
    >
      <Icon name="lucide:info" size="14" />
    </button>
    <span :id="id" ref="bubble" popover="manual" role="tooltip" class="info-tip__bubble">
      {{ text }}
    </span>
  </span>
</template>

<style scoped>
.info-tip {
  display: inline-flex;
  flex: none;
}

.info-tip button {
  display: grid;
  width: 26px;
  height: 26px;
  padding: 0;
  border: 0;
  border-radius: 6px;
  background: none;
  color: var(--dp-text-2);
  cursor: help;
  opacity: 0.7;
  place-items: center;
}

.info-tip button:hover,
.info-tip button:focus-visible {
  color: var(--dp-text);
  opacity: 1;
}

.info-tip button:focus-visible {
  outline: 2px solid var(--dp-accent);
}

.info-tip__bubble {
  position: fixed;
  width: max-content;
  max-width: min(280px, calc(100vw - 16px));
  margin: 0;
  padding: 8px 11px;
  border: 1px solid var(--dp-line-strong);
  border-radius: 8px;
  background: var(--dp-panel-3);
  box-shadow: 0 8px 24px rgb(0 0 0 / 35%);
  color: var(--dp-text);
  font-size: 12px;
  font-weight: 400;
  line-height: 1.45;
  inset: auto;
  pointer-events: none;
}
</style>
