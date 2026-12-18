<script setup lang="ts">
/** Cadre commun d'un jeu : plateau, voile (début, pause, fin), score et touches. */
defineProps<{
  state: ArcadeState
  score: number
  best: number
  scores: GameScore[] | null
  failed: boolean
  cols: number
  rows: number
  /** Touches (texte ou icône `lucide:`) et leur action. */
  help: [keys: string[], action: string][]
  pad: [icon: string, key: string, label: string][]
}>()
defineEmits<{ play: []; press: [key: string] }>()
</script>

<template>
  <div class="games-layout">
    <div
      class="games-board"
      :style="{ '--cols': cols, '--rows': rows, aspectRatio: `${cols} / ${rows}` }"
    >
      <slot />
      <div v-if="state !== 'playing'" class="games-veil">
        <strong v-if="state === 'over'">Partie terminée</strong>
        <strong v-else-if="state === 'paused'">Pause</strong>
        <small v-if="state === 'over'">{{ score }} points</small>
        <button type="button" class="games-button" @click="$emit('play')">
          <Icon
            :name="state === 'over' ? 'lucide:rotate-ccw' : 'lucide:play'"
            size="14"
          />
          {{ state === 'over' ? 'Rejouer' : state === 'paused' ? 'Reprendre' : 'Jouer' }}
        </button>
      </div>
    </div>
    <div class="games-side">
      <dl class="games-stats">
        <div>
          <dt>Score</dt>
          <dd>{{ score }}</dd>
        </div>
        <div>
          <dt>Record</dt>
          <dd>{{ Math.max(best, score) }}</dd>
        </div>
        <slot name="stats" />
      </dl>
      <p class="games-rule"><slot name="rule" /></p>
      <GamesScores :scores="scores" :failed="failed" />
      <dl class="games-keys">
        <div v-for="[keys, action] in help" :key="action">
          <dt>{{ action }}</dt>
          <dd>
            <kbd v-for="key in keys" :key="key">
              <Icon v-if="key.startsWith('lucide:')" :name="key" size="14" />
              <template v-else>{{ key }}</template>
            </kbd>
          </dd>
        </div>
      </dl>
      <div class="games-pad">
        <button
          v-for="[icon, key, label] in pad"
          :key="key"
          type="button"
          :aria-label="label"
          @pointerdown.prevent="$emit('press', key)"
        >
          <Icon :name="icon" size="18" />
        </button>
      </div>
    </div>
  </div>
</template>
