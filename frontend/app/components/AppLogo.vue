<script setup lang="ts">
const { logoUrl, siteName } = useBranding();
defineProps<{
  size?: number;
}>();
</script>

<template>
  <NuxtLink to="/" class="bces-brand" :aria-label="`${siteName} Dispatch - Accueil`">
    <img
      :src="logoUrl"
      :alt="`${siteName} Dispatch`"
      :width="size ?? 44"
      :height="size ?? 44"
    />
    <span class="bces-brand__name">{{ siteName }}</span>
  </NuxtLink>
</template>

<style scoped>
.bces-brand {
  display: inline-flex;
  max-width: 100%;
  min-width: 0;
  align-items: center;
  gap: 12px;
  color: var(--bces-accent);
}

.bces-brand:hover {
  color: var(--bces-accent-hover);
}

.bces-brand img {
  display: block;
  flex: none;
  height: auto;
  filter: drop-shadow(0 2px 6px rgba(70, 153, 109, 0.35));
}

.bces-brand__name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 18px;
  font-weight: 700;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
</style>
