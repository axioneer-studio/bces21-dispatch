<script setup lang="ts">
/** Classement d'un jeu : les dix premiers, plus la place du joueur. */
defineProps<{
  scores: GameScore[] | null
  failed: boolean
  format?: (score: number) => string
}>()
</script>

<template>
  <section class="games-scores">
    <h3><Icon name="lucide:trophy" size="13" /> Classement</h3>
    <p v-if="failed && !scores">Classement indisponible.</p>
    <p v-else-if="scores && !scores.length">Aucun score. À vous de jouer !</p>
    <ol v-else-if="scores">
      <li
        v-for="line in scores"
        :key="line.rank"
        :class="[line.is_me && 'is-me', line.rank <= 3 && `is-rank-${line.rank}`]"
      >
        <span class="games-scores__rank">{{ line.rank }}</span>
        <span class="games-scores__name" :title="line.name">{{ line.name }}</span>
        <strong>{{ format ? format(line.score) : line.score }}</strong>
      </li>
    </ol>
    <p v-if="failed && scores">Score non enregistré.</p>
  </section>
</template>

<style scoped>
/* Prend la place libre du panneau ; défile si elle manque. */
.games-scores {
  display: flex;
  flex: 1 1 0;
  flex-direction: column;
  min-height: 132px;
  overflow: hidden;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
}

h3 {
  display: flex;
  align-items: center;
  gap: 7px;
  margin: 0;
  padding: 9px 12px;
  border-bottom: 1px solid var(--dp-line);
  font-size: 12px;
  font-weight: 700;
}

p {
  margin: 0;
  padding: 10px 12px;
  color: var(--dp-text-dim);
  font-size: 12px;
}

ol {
  flex: 1;
  margin: 0;
  padding: 4px;
  overflow-y: auto;
  list-style: none;
}

li {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 5px 8px;
  border-radius: 7px;
  color: var(--dp-text-2);
  font-size: 12px;
}

li.is-me {
  color: var(--dp-text);
  background: var(--dp-accent-soft);
}

.games-scores__rank {
  width: 16px;
  flex: none;
  color: var(--dp-text-dim);
  font-weight: 700;
  text-align: center;
}

.is-rank-1 .games-scores__rank {
  color: #e0b341;
}
.is-rank-2 .games-scores__rank {
  color: #aeb8c4;
}
.is-rank-3 .games-scores__rank {
  color: #c08552;
}

.games-scores__name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

strong {
  font-variant-numeric: tabular-nums;
}
</style>
