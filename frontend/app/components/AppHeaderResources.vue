<!--
  Informations propres à une page, affichées dans le header commun (AppHeader),
  après le titre. La page les écrit dans son propre gabarit, avec accès à tout
  son état :

    <AppHeaderResources>
      <span class="ma-page__chip">…</span>
    </AppHeaderResources>

  Elles s'affichent une fois la page chargée dans le navigateur : Nuxt ne rend
  côté serveur que les Teleport vers #teleports.
-->
<template>
  <ClientOnly>
    <Teleport defer to="#app-header-resources">
      <slot />
    </Teleport>
  </ClientOnly>
</template>
