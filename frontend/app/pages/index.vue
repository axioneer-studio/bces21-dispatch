<script setup lang="ts">
const { logoUrl, siteName } = useBranding();
useHead({ title: "Connexion" });

const config = useRuntimeConfig();
const toast = useAppToast();

onMounted(async () => {
  const query = new URLSearchParams(window.location.search);
  const code = query.get("error");
  if (code) {
    const message = query.get("error_description") || useErrorMessage(code);
    toast.error(message ?? "La connexion a échoué.");
    window.history.replaceState({}, "", window.location.pathname);
  }
  if (query.get("status") === "pending") {
    await navigateTo("/attente", { replace: true });
  }
});
</script>

<template>
  <main class="bces-card bces-card--wide">
    <div class="bces-card__brand">
      <img
        :src="logoUrl"
        :alt="siteName"
        width="72"
        height="72"
        fetchpriority="high"
      />
      <span class="bces-card__brand-name">{{ siteName }} Dispatch</span>
    </div>

    <h1 class="bces-card__title">{{ siteName }} Connexion</h1>
    <p class="bces-card__subtitle">
      Connecte-toi avec Discord pour accéder à ton espace.
    </p>

    <DiscordButton :url="config.public.discordAuthUrl" />

    <p class="bces-card__hint">
      Première connexion ? Ton compte est créé automatiquement.
    </p>
  </main>
</template>
