<script setup lang="ts">
definePageMeta({ layout: 'dispatch' })
useHead({ title: 'Formation' })
</script>

<template>
  <main class="formation-page">
    <FormationPanel />
  </main>
</template>

<style scoped>
/* Page à plat, comme l'Hôpital : plus de grand cadre ni de titre (déjà dans le header). */
.formation-page {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 16px;
  background: var(--dp-bg);
}
</style>
