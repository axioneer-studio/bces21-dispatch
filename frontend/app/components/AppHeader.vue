<script setup lang="ts">
import { NAV_ITEMS } from '~/utils/navigation'

/**
 * Header commun à toutes les pages du layout de l'application, comme la barre
 * latérale. Il affiche le titre de la page et le menu du compte ; chaque page y
 * ajoute ses propres informations avec <AppHeaderResources>.
 */
const route = useRoute()

/** `definePageMeta({ title })`, sinon le libellé de la page dans la barre latérale. */
const title = computed(() => {
  if (typeof route.meta.title === 'string') return route.meta.title
  return NAV_ITEMS.find((item) => item.to === route.path)?.label ?? ''
})
</script>

<template>
  <header class="app-header">
    <div class="app-header__bar">
      <div v-if="title" class="app-header__brand">
        <span class="app-header__title">{{ title }}</span>
      </div>
      <div id="app-header-resources" class="app-header__resources" />
    </div>
    <AccountMenu />
  </header>
</template>

<style scoped>
/* Le compte occupe toute la hauteur du header, collé au bord droit, même
   quand le reste passe sur plusieurs lignes. */
.app-header {
  display: flex;
  flex: 0 0 auto;
  align-items: stretch;
  min-height: var(--dp-header-height);
  /* Appli installée : sous la barre d'état et à l'écart de l'encoche (0 ailleurs). */
  padding: env(safe-area-inset-top) env(safe-area-inset-right) 0 env(safe-area-inset-left);
  border-bottom: 1px solid var(--dp-header-line);
  background: var(--dp-panel);
}

.app-header__bar {
  display: flex;
  flex: 1;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  min-width: 0;
  padding: 8px 14px;
}

/* Les informations de la page se rangent dans la même ligne que le titre. */
.app-header__resources {
  display: contents;
}

.app-header__brand {
  display: flex;
  align-items: center;
  align-self: stretch;
  margin: -8px 4px -8px -14px;
  padding: 0 16px 0 18px;
  border-right: 1px solid var(--dp-header-line);
}

.app-header__title {
  color: var(--dp-text);
  font-size: 15px;
  font-weight: 750;
  letter-spacing: -0.01em;
  white-space: nowrap;
}
</style>
