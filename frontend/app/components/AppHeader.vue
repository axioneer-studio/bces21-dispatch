<script setup lang="ts">
import { NAV_ITEMS } from "~/utils/navigation";

/**
 * Header commun à toutes les pages du layout de l'application, comme la barre
 * latérale. Il affiche le titre de la page et le menu du compte ; chaque page y
 * ajoute ses propres informations avec <AppHeaderResources>.
 */
const route = useRoute();

/** `definePageMeta({ title })`, sinon le libellé de la page dans la barre latérale. */
const title = computed(() => {
  if (typeof route.meta.title === "string") return route.meta.title;
  return NAV_ITEMS.find((item) => item.to === route.path)?.label ?? "";
});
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
  min-height: 52px;
  border-bottom: 1px solid color-mix(in srgb, var(--dp-lift) 6%, transparent);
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
  padding-right: 8px;
  border-right: 1px solid color-mix(in srgb, var(--dp-lift) 8%, transparent);
}

.app-header__title {
  color: var(--dp-accent);
  font-size: 13px;
  font-weight: 700;
  letter-spacing: 0.04em;
  text-transform: uppercase;
  white-space: nowrap;
}
</style>
