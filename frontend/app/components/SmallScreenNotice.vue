<script setup lang="ts">
/**
 * Écran trop petit : téléphone, tablette à la verticale ou fenêtre étroite.
 * L'application n'y est pas utilisable, on invite à passer sur PC ou sur un
 * écran plus grand (une tablette s'utilise à l'horizontale). Affiché en CSS
 * seulement, sans flash au chargement ; app.vue masque le reste de
 * l'application avec la même règle.
 */
const { branding } = useBranding()
</script>

<template>
  <div class="small-screen" role="alert">
    <span class="small-screen__icon">
      <Icon name="lucide:monitor" size="30" />
    </span>
    <strong class="small-screen__title">Écran trop petit</strong>
    <p class="small-screen__text">
      Le Dispatch {{ branding.name }} n’est pas fait pour un écran de cette taille. Passez
      sur un PC ou un écran plus grand pour l’utiliser.
    </p>
    <p class="small-screen__hint">
      <Icon name="lucide:tablet" size="14" />
      Sur tablette, tournez-la à l’horizontale.
    </p>
    <NuxtLink to="/en-service" class="small-screen__link">
      <Icon name="lucide:users" size="15" />
      Voir qui est en service
    </NuxtLink>
  </div>
</template>

<style scoped>
.small-screen {
  display: none;
}

/* Même règle que .app-shell dans app.vue. */
@media (max-width: 1023px), (orientation: portrait) and (pointer: coarse) {
  .small-screen {
    position: fixed;
    inset: 0;
    z-index: 100000;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    padding: calc(32px + env(safe-area-inset-top)) calc(24px + env(safe-area-inset-right))
      calc(32px + env(safe-area-inset-bottom)) calc(24px + env(safe-area-inset-left));
    background: #0f1318;
    color: #e2e8f0;
    text-align: center;
    overflow-y: auto;
  }
}

.small-screen__icon {
  display: grid;
  place-items: center;
  width: 60px;
  height: 60px;
  margin-bottom: 4px;
  border: 1px solid rgba(70, 153, 109, 0.35);
  border-radius: 18px;
  background: rgba(70, 153, 109, 0.12);
  color: #46996d;
}

.small-screen__title {
  font-size: 19px;
}

.small-screen__text {
  max-width: 320px;
  margin: 0;
  font-size: 14px;
  line-height: 1.55;
  color: #94a3b8;
}

.small-screen__link {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  margin-top: 10px;
  padding: 10px 18px;
  border: 1px solid rgba(70, 153, 109, 0.45);
  border-radius: 999px;
  color: #6fc596;
  background: rgba(70, 153, 109, 0.12);
  font-size: 14px;
  font-weight: 600;
  text-decoration: none;
}

.small-screen__hint {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  margin: 4px 0 0;
  font-size: 12.5px;
  color: #64748b;
}
</style>
