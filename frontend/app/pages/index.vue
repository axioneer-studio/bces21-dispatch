<script setup lang="ts">
const { logoUrl, siteName } = useBranding();
useHead({ title: "Connexion" });

const config = useRuntimeConfig();
const toast = useAppToast();

/** Nombre de personnes en service (tout le Dispatch sauf « Hors service BCES »).
 * Le détail (qui est où) est réservé aux comptes connectés. */
const { data: onDuty, refresh: refreshOnDuty } = await useAsyncData(
  "on-duty",
  () => $fetch<{ count: number }>("/api/on-duty"),
  { default: () => ({ count: 0 }) },
);
let onDutyTimer: ReturnType<typeof setInterval> | undefined;
onMounted(() => {
  onDutyTimer = setInterval(() => void refreshOnDuty(), 30_000);
});
onBeforeUnmount(() => clearInterval(onDutyTimer));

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

    <section class="on-duty" aria-live="polite">
      <div class="on-duty__summary">
        <span class="on-duty__pulse" :class="{ 'is-empty': !onDuty.count }"></span>
        <p>
          <strong>{{ onDuty.count }}</strong>
          {{ onDuty.count > 1 ? "personnes sont" : "personne est" }} en service
        </p>
      </div>
    </section>
  </main>
</template>

<style scoped>
.on-duty {
  margin-top: 22px;
  padding-top: 18px;
  border-top: 1px solid var(--bces-border);
}
.on-duty__summary {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: center;
  gap: 8px 10px;
}
.on-duty__summary p {
  margin: 0;
  color: var(--bces-text);
  font-size: 14px;
}
.on-duty__summary strong {
  color: var(--bces-accent);
  font-size: 18px;
}
.on-duty__pulse {
  width: 9px;
  height: 9px;
  border-radius: 50%;
  background: var(--bces-accent);
  box-shadow: 0 0 0 0 rgba(70, 153, 109, 0.6);
  animation: on-duty-pulse 2s infinite;
}
.on-duty__pulse.is-empty {
  background: var(--bces-text-dim);
  animation: none;
}
@keyframes on-duty-pulse {
  70% {
    box-shadow: 0 0 0 8px rgba(70, 153, 109, 0);
  }
  100% {
    box-shadow: 0 0 0 0 rgba(70, 153, 109, 0);
  }
}
</style>
