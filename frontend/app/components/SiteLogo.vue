<script setup lang="ts">
/** Logo d'un site ; un globe s'il n'en a pas. `lightSrc` : celui des thèmes clairs. */
const props = defineProps<{ src: string | null; lightSrc?: string | null }>()
const failed = ref(false)
watch(
  () => [props.src, props.lightSrc],
  () => (failed.value = false),
)
</script>

<template>
  <span class="site-logo" :class="{ 'has-light': lightSrc }" aria-hidden="true">
    <template v-if="src && !failed">
      <img :src="src" alt="" class="site-logo__dark" @error="failed = true" />
      <img
        v-if="lightSrc"
        :src="lightSrc"
        alt=""
        class="site-logo__light"
        @error="failed = true"
      />
    </template>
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
}

/* `data-scheme` : thème clair ou sombre de l'application (useAppearance). */
.site-logo__light,
:root[data-scheme='light'] .has-light .site-logo__dark {
  display: none;
}

:root[data-scheme='light'] .site-logo__light {
  display: block;
}
</style>
