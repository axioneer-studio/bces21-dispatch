<script setup lang="ts">
/**
 * Hero des pages de gestion, au style de Ressources humaines : surtitre avec
 * point vert (« BCES / ÉQUIPE »), grand titre, phrase d'intro et chiffres
 * (<PageHeroStat>) à droite, qui passent dessous quand la place manque.
 * Slot par défaut : contenu sous le titre (ex. répartition par grade).
 */
defineProps<{
  /** Surtitre, ex. « ORGANISATION » : affiché après « BCES / ». */
  eyebrow: string
  title: string
  description?: string
  /** Libellé accessible du groupe de chiffres. */
  statsLabel?: string
}>()
</script>

<template>
  <header class="page-hero">
    <div class="page-hero__top">
      <div class="page-hero__intro">
        <p class="page-hero__eyebrow"><span></span> BCES <b>/</b> {{ eyebrow }}</p>
        <h1>{{ title }}</h1>
        <p v-if="description" class="page-hero__description">{{ description }}</p>
      </div>
      <div v-if="$slots.stats" class="page-hero__stats" :aria-label="statsLabel">
        <slot name="stats" />
      </div>
    </div>
    <slot />
  </header>
</template>

<style scoped>
.page-hero {
  display: grid;
  width: 100%;
  gap: 20px;
  margin: 0 0 22px;
  padding: clamp(24px, 2.5vw, 38px);
  border: 1px solid var(--dp-line);
  border-radius: 24px;
  background:
    radial-gradient(
      ellipse at 100% 0,
      color-mix(in srgb, var(--dp-accent) 8%, transparent),
      transparent 46%
    ),
    linear-gradient(
      145deg,
      color-mix(in srgb, var(--dp-lift) 2.5%, transparent),
      transparent 60%
    ),
    var(--dp-panel);
  box-shadow: 0 18px 48px rgba(0, 0, 0, 0.16);
}
/* Titre et chiffres côte à côte s'il y a la place, sinon les chiffres passent dessous. */
.page-hero__top {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 18px clamp(24px, 3vw, 46px);
}
.page-hero__intro {
  flex: 1 0 auto;
  max-width: 100%;
}
.page-hero__eyebrow {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0 0 12px;
  color: var(--dp-accent);
  font-size: 9px;
  font-weight: 800;
  letter-spacing: 0.16em;
  text-transform: uppercase;
}
.page-hero__eyebrow span {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--dp-accent);
  box-shadow: 0 0 0 4px var(--dp-accent-soft);
}
.page-hero__eyebrow b {
  color: var(--dp-text-dim);
  font-weight: 500;
}
.page-hero h1 {
  margin: 0;
  font-size: clamp(30px, 3vw, 42px);
  letter-spacing: -0.045em;
  white-space: nowrap;
}
.page-hero__description {
  max-width: 480px;
  margin: 10px 0 0;
  color: var(--dp-text-2);
  font-size: 13px;
  line-height: 1.6;
}
.page-hero__stats {
  display: grid;
  flex: 999 1 640px;
  grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
  gap: 9px;
  min-width: 0;
}
</style>
