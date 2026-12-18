<script setup lang="ts">
/** Salle de jeux cachée : dix clics sur le logo de la barre latérale. */
const emit = defineEmits<{ close: [] }>()

const GAMES = [
  { key: 'cargo', label: 'Cargaison', icon: 'lucide:package' },
  { key: 'snake', label: 'Snake', icon: 'lucide:worm' },
  { key: 'mines', label: 'Démineur', icon: 'lucide:biohazard' },
] as const
const active = ref<(typeof GAMES)[number]['key']>('cargo')
const panel = ref<HTMLElement | null>(null)

function onKeydown(event: KeyboardEvent) {
  if (event.key !== 'Escape') return
  event.preventDefault()
  event.stopPropagation()
  emit('close')
}

onMounted(() => {
  window.addEventListener('keydown', onKeydown, true)
  panel.value?.focus()
})
onBeforeUnmount(() => window.removeEventListener('keydown', onKeydown, true))
</script>

<template>
  <Teleport to="body">
    <div class="games-overlay">
      <section
        ref="panel"
        class="games-panel"
        role="dialog"
        aria-modal="true"
        aria-label="Salle de jeux"
        tabindex="-1"
      >
        <header class="games-head">
          <nav class="games-tabs" aria-label="Jeux">
            <button
              v-for="game in GAMES"
              :key="game.key"
              type="button"
              :aria-pressed="active === game.key"
              @click="active = game.key"
            >
              <Icon :name="game.icon" size="15" /> {{ game.label }}
            </button>
          </nav>
          <button
            type="button"
            class="games-close"
            aria-label="Fermer"
            @click="emit('close')"
          >
            <Icon name="lucide:x" size="16" />
          </button>
        </header>
        <GamesCargo v-if="active === 'cargo'" />
        <GamesSnake v-else-if="active === 'snake'" />
        <GamesMines v-else />
      </section>
    </div>
  </Teleport>
</template>

<!-- Non « scoped » : styles partagés par les jeux (préfixe games-). -->
<style>
.games-overlay {
  position: fixed;
  inset: 0;
  z-index: 1000;
  display: grid;
  padding: 24px;
  place-items: center;
  background: rgba(5, 8, 11, 0.72);
  backdrop-filter: blur(8px);
}

.games-panel {
  --board: min(740px, calc(94vh - 110px));
  width: min(1200px, 100%);
  max-height: 94vh;
  overflow: auto;
  border: 1px solid var(--dp-line-strong);
  border-radius: 16px;
  outline: none;
  color: var(--dp-text);
  background: var(--dp-panel);
  box-shadow: 0 24px 80px rgba(0, 0, 0, 0.55);
}

.games-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 12px 16px;
  border-bottom: 1px solid var(--dp-line);
  background: var(--dp-panel-2);
}

.games-tabs {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}

.games-tabs button {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  min-height: 36px;
  padding: 0 13px;
  border: 1px solid transparent;
  border-radius: 9px;
  color: var(--dp-text-2);
  background: transparent;
  font: inherit;
  font-size: 13px;
  font-weight: 650;
  cursor: pointer;
}

.games-tabs button:hover {
  color: var(--dp-text);
}

.games-tabs button[aria-pressed='true'] {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}

.games-close {
  display: grid;
  flex: none;
  width: 34px;
  height: 34px;
  place-items: center;
  border: 1px solid var(--dp-line);
  border-radius: 8px;
  color: var(--dp-text-2);
  background: transparent;
  cursor: pointer;
}

.games-close:hover {
  color: var(--dp-text);
  background: var(--dp-panel-3);
}

/* Même hauteur pour les trois jeux : la popup ne change pas de taille. */
.games-layout {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 220px;
  gap: 24px;
  min-height: calc(var(--board) + 40px);
  padding: 20px;
}

.games-board {
  position: relative;
  display: grid;
  grid-template: repeat(var(--rows), minmax(0, 1fr)) / repeat(
      var(--cols),
      minmax(0, 1fr)
    );
  gap: 2px;
  box-sizing: border-box;
  width: min(100%, calc(var(--board) * var(--cols) / var(--rows)));
  padding: 6px;
  place-self: center;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-bg);
  user-select: none;
  container-type: inline-size;
}

/* Chiffres et icônes suivent la taille des cases. */
.games-board > * {
  font-size: calc(100cqw / var(--cols) * 0.42);
}

.games-veil {
  position: absolute;
  inset: 0;
  z-index: 2;
  display: grid;
  align-content: center;
  justify-items: center;
  gap: 10px;
  border-radius: 11px;
  background: color-mix(in srgb, var(--dp-bg) 78%, transparent);
}

.games-veil strong {
  font-size: 17px;
}

.games-veil small {
  color: var(--dp-text-2);
  font-size: 13px;
}

.games-button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 7px;
  min-height: 36px;
  padding: 0 14px;
  border: 1px solid transparent;
  border-radius: 9px;
  color: var(--dp-on-accent);
  background: var(--dp-accent);
  font: inherit;
  font-size: 12px;
  font-weight: 700;
  cursor: pointer;
}

.games-button:hover {
  filter: brightness(1.08);
}

.games-button--quiet {
  border-color: var(--dp-line);
  color: var(--dp-text-2);
  background: transparent;
}

.games-button--quiet[aria-pressed='true'] {
  border-color: var(--dp-warn-line);
  color: var(--dp-warn);
  background: var(--dp-warn-soft);
}

.games-side {
  display: flex;
  flex-direction: column;
  gap: 18px;
  min-width: 0;
}

.games-stats {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 14px 12px;
  margin: 0;
}

.games-stats dt {
  color: var(--dp-text-dim);
  font-size: 11px;
}

.games-stats dd {
  margin: 2px 0 0;
  font-size: 18px;
  font-weight: 750;
  font-variant-numeric: tabular-nums;
}

.games-rule {
  margin: 0;
  color: var(--dp-text-2);
  font-size: 12px;
  line-height: 1.5;
}

.games-keys {
  margin: 0;
  padding: 4px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
}

.games-keys div {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  min-height: 42px;
}

.games-keys div + div {
  border-top: 1px solid var(--dp-line);
}

.games-keys dt {
  color: var(--dp-text-2);
  font-size: 13px;
}

.games-keys dd {
  display: flex;
  gap: 4px;
  margin: 0;
}

/* Touche de clavier : bord bas plus épais. */
.games-keys kbd {
  display: grid;
  min-width: 26px;
  height: 26px;
  box-sizing: border-box;
  padding: 0 6px;
  place-items: center;
  border: 1px solid var(--dp-line-strong);
  border-bottom-width: 3px;
  border-radius: 6px;
  color: var(--dp-text);
  background: var(--dp-panel-3);
  font: inherit;
  font-size: 11px;
  font-weight: 700;
  line-height: 1;
}

/* Boutons de jeu : écrans tactiles seulement. */
.games-pad {
  display: none;
  grid-template-columns: repeat(4, 1fr);
  gap: 6px;
}

.games-pad button {
  display: grid;
  height: 44px;
  place-items: center;
  border: 1px solid var(--dp-line-strong);
  border-radius: 9px;
  color: var(--dp-text);
  background: var(--dp-panel-3);
  touch-action: manipulation;
}

@media (pointer: coarse) {
  .games-pad {
    display: grid;
  }
  .games-keys {
    display: none;
  }
}

@media (max-width: 680px) {
  .games-layout {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
