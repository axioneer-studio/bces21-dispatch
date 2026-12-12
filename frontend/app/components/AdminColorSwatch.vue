<script setup lang="ts">
/**
 * Pastille de couleur facultative (Administration) : un clic ouvre le sélecteur
 * du navigateur, la petite croix retire la couleur. Sans couleur, la pastille
 * est en pointillés.
 */
const props = withDefaults(
  defineProps<{ label: string; fallback?: string; disabled?: boolean }>(),
  { fallback: '#46996d', disabled: false },
)
const color = defineModel<string | null>({ required: true })

function onInput(event: Event) {
  color.value = (event.target as HTMLInputElement).value
}
</script>

<template>
  <span class="color-swatch" :class="{ 'is-empty': !color }">
    <label
      class="color-swatch__dot"
      :style="color ? { '--swatch': color } : undefined"
      :title="
        color ? `${label} : ${color}` : `${label} : aucune (cliquez pour en choisir une)`
      "
    >
      <input
        type="color"
        :value="color ?? props.fallback"
        :aria-label="label"
        :disabled="disabled"
        @input="onInput"
      />
      <Icon v-if="!color" name="lucide:palette" size="13" />
    </label>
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
  position: relative;
  display: inline-grid;
  flex: none;
  width: 30px;
  height: 30px;
}
.color-swatch__dot {
  display: grid;
  width: 30px;
  height: 30px;
  place-items: center;
  border: 2px solid color-mix(in srgb, var(--swatch, transparent) 55%, var(--dp-line));
  border-radius: 50%;
  color: var(--dp-text-dim);
  background: var(--swatch, transparent);
  box-shadow: inset 0 0 0 2px var(--dp-panel-2);
  cursor: pointer;
  transition:
    transform 0.15s,
    border-color 0.15s;
}
.color-swatch.is-empty .color-swatch__dot {
  border-style: dashed;
  border-color: var(--dp-line-strong);
  box-shadow: none;
}
.color-swatch__dot:hover {
  transform: scale(1.08);
}
.color-swatch__dot:focus-within {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}
.color-swatch__dot input {
  position: absolute;
  width: 0;
  height: 0;
  padding: 0;
  border: 0;
  opacity: 0;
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
