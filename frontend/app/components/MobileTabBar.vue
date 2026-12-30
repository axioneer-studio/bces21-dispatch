<script setup lang="ts">
/**
 * Onglets en bas de l'écran sur téléphone, à la place de la barre latérale :
 * une entrée par page utilisable sur petit écran (cf. utils/smallScreen).
 */
const spectator = useSpectator()

const tabs = computed(() => [
  { to: '/en-service', label: 'En service', icon: 'lucide:users' },
  // Un spectateur n'a pas accès à l'Agenda.
  ...(spectator.value
    ? []
    : [{ to: '/agenda', label: 'Agenda', icon: 'lucide:calendar-days' }]),
])
</script>

<template>
  <nav v-if="tabs.length > 1" class="mobile-tabs" aria-label="Pages">
    <NuxtLink
      v-for="tab in tabs"
      :key="tab.to"
      :to="tab.to"
      class="mobile-tabs__link"
      active-class="is-active"
    >
      <Icon :name="tab.icon" size="20" />
      <span>{{ tab.label }}</span>
    </NuxtLink>
  </nav>
</template>

<style scoped>
.mobile-tabs {
  display: none;
}

/* Même règle que SMALL_SCREEN_QUERY. */
@media (max-width: 1023px), (orientation: portrait) and (pointer: coarse) {
  .mobile-tabs {
    display: flex;
    flex: none;
    /* Appli installée : au-dessus de la barre du bas du téléphone. */
    padding: 0 env(safe-area-inset-right) env(safe-area-inset-bottom)
      env(safe-area-inset-left);
    border-top: 1px solid var(--dp-header-line);
    background: var(--dp-panel);
  }
}

.mobile-tabs__link {
  display: flex;
  flex: 1;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 3px;
  min-height: 54px;
  color: var(--dp-text-2);
  font-size: 11px;
  font-weight: 600;
}
.mobile-tabs__link.is-active {
  color: var(--dp-accent);
}
.mobile-tabs__link:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: -3px;
}
@media (max-height: 500px) {
  .mobile-tabs__link {
    flex-direction: row;
    gap: 7px;
    min-height: 40px;
  }
}
</style>
