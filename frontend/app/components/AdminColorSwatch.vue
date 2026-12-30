<script setup lang="ts">
/**
 * Pastille de couleur facultative (Administration) : un clic ouvre le sélecteur
 * de couleur, la petite croix retire la couleur.
 */
withDefaults(defineProps<{ label: string; fallback?: string; disabled?: boolean }>(), {
  fallback: '#46996d',
  disabled: false,
})
const color = defineModel<string | null>({ required: true })
</script>

<template>
  <span class="color-swatch">
    <ColorField
      v-model="color"
      :label="label"
      :fallback="fallback"
      :disabled="disabled"
    />
    <button
      v-if="color"
      type="button"
      class="color-swatch__clear"
      :disabled="disabled"
      :aria-label="`Retirer la couleur (${label})`"
      title="Retirer la couleur"
      @click="color = null"
    >
      <Icon name="lucide:x" size="10" />
    </button>
  </span>
</template>

<style scoped>
.color-swatch {
  --swatch-size: 30px;
  --swatch-radius: 50%;
  position: relative;
  display: inline-grid;
  flex: none;
  width: 30px;
  height: 30px;
}
.color-swatch__clear {
  position: absolute;
  top: -5px;
  right: -5px;
  display: grid;
  width: 16px;
  height: 16px;
  place-items: center;
  padding: 0;
  border: 1px solid var(--dp-line);
  border-radius: 50%;
  color: var(--dp-text-2);
  background: var(--dp-panel);
  cursor: pointer;
  opacity: 0;
  transition: opacity 0.15s;
}
.color-swatch:hover .color-swatch__clear,
.color-swatch:focus-within .color-swatch__clear {
  opacity: 1;
}
.color-swatch__clear:hover {
  color: var(--dp-danger);
}
@media (hover: none) {
  .color-swatch__clear {
    opacity: 1;
  }
}
</style>
