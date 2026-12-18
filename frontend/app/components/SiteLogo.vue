<script setup lang="ts">
/** Logo d'un site ; un globe s'il n'en a pas. */
const props = defineProps<{ src: string | null }>()
const failed = ref(false)
watch(
  () => props.src,
  () => (failed.value = false),
)
</script>

<template>
  <span class="site-logo" aria-hidden="true">
    <img v-if="src && !failed" :src="src" alt="" @error="failed = true" />
    <Icon v-else name="lucide:globe" size="16" />
  </span>
</template>

<style scoped>
.site-logo {
  display: grid;
  width: 30px;
  height: 30px;
  flex-shrink: 0;
  place-items: center;
  color: var(--dp-info);
}

.site-logo img {
  width: 24px;
  height: 24px;
  border-radius: 5px;
  object-fit: contain;
  /* Fin contour : un logo noir reste visible sur un thème sombre (et l'inverse). */
  filter: drop-shadow(0 0 0.6px var(--dp-text)) drop-shadow(0 0 0.6px var(--dp-text));
}
</style>
