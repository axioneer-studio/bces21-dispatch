<script setup lang="ts">
/** Un chiffre du hero (<PageHero>) : icône teintée, valeur, libellé. */
const props = withDefaults(
  defineProps<{
    icon: string
    value: string | number
    label: string
    /** Teinte de l'icône et du survol. */
    tone?: 'blue' | 'teal' | 'pink' | 'violet' | 'amber' | 'green' | 'red'
  }>(),
  { tone: 'green' },
)

/** Teintes éclaircies vers --dp-lift : pastel sur fond sombre, foncées sur fond clair. */
const TONES: Record<NonNullable<typeof props.tone>, string> = {
  blue: 'color-mix(in srgb, #077be1 50%, var(--dp-lift))',
  teal: 'color-mix(in srgb, #129db2 60%, var(--dp-lift))',
  pink: 'color-mix(in srgb, #b33b77 50%, var(--dp-lift))',
  violet: 'color-mix(in srgb, #6945ef 50%, var(--dp-lift))',
  amber: 'color-mix(in srgb, #d3971d 70%, var(--dp-lift))',
  green: 'var(--dp-accent)',
  red: 'var(--dp-danger)',
}
</script>

<template>
  <article class="page-hero-stat" :style="{ '--stat-color': TONES[props.tone] }">
    <span class="page-hero-stat__icon"><Icon :name="props.icon" size="18" /></span>
    <span class="page-hero-stat__value"
      ><strong>{{ props.value }}</strong
      ><small>{{ props.label }}</small></span
    >
  </article>
</template>

<style scoped>
.page-hero-stat {
  display: flex;
  min-width: 0;
  min-height: 82px;
  align-items: center;
  gap: 11px;
  padding: 13px;
  border: 1px solid var(--dp-line);
  border-radius: 15px;
  color: var(--stat-color);
  background:
    linear-gradient(
      145deg,
      color-mix(in srgb, var(--dp-lift) 3.5%, transparent),
      transparent 70%
    ),
    color-mix(in srgb, var(--dp-bg) 55%, transparent);
  transition:
    border-color 0.16s ease,
    transform 0.16s ease,
    background 0.16s ease;
}
.page-hero-stat:hover {
  transform: translateY(-2px);
  border-color: color-mix(in srgb, var(--stat-color) 40%, var(--dp-line));
  background:
    linear-gradient(
      145deg,
      color-mix(in srgb, var(--stat-color) 8%, transparent),
      transparent 78%
    ),
    var(--dp-panel);
}
.page-hero-stat__icon {
  display: grid;
  width: 38px;
  height: 38px;
  flex: 0 0 38px;
  place-items: center;
  border: 1px solid color-mix(in srgb, var(--stat-color) 28%, transparent);
  border-radius: 12px;
  color: var(--stat-color);
  background: color-mix(in srgb, var(--stat-color) 12%, transparent);
}
.page-hero-stat__value {
  display: grid;
  min-width: 0;
  gap: 3px;
}
.page-hero-stat__value strong {
  overflow: hidden;
  color: var(--dp-text);
  font-size: clamp(17px, 1.3vw, 22px);
  font-variant-numeric: tabular-nums;
  letter-spacing: -0.03em;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.page-hero-stat__value small {
  color: var(--dp-text-dim);
  font-size: 9px;
  line-height: 1.2;
}
</style>
