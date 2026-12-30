<script setup lang="ts">
/** Champ de formulaire : un libellé et le sélecteur d'emojis (EmojiPicker). */
withDefaults(
  defineProps<{
    modelValue: string
    label?: string
    /** Emoji facultatif : un bouton « Retirer » à côté. */
    clearable?: boolean
  }>(),
  { label: 'Emoji' },
)
const emit = defineEmits<{ 'update:modelValue': [emoji: string] }>()
</script>

<template>
  <div class="emoji-field">
    <span class="emoji-field__label">{{ label }}</span>
    <div class="emoji-field__controls">
      <EmojiPicker
        :model-value="modelValue"
        :label="label"
        :clearable="clearable"
        @update:model-value="emit('update:modelValue', $event)"
      />
      <button
        v-if="clearable && modelValue"
        type="button"
        class="emoji-field__clear"
        aria-label="Retirer l’emoji"
        title="Retirer l’emoji"
        @click="emit('update:modelValue', '')"
      >
        <Icon name="lucide:x" size="14" />
      </button>
    </div>
  </div>
</template>

<style scoped>
.emoji-field {
  display: grid;
  gap: 5px;
}
.emoji-field__label {
  color: var(--dp-text-2);
  font-size: 10px;
}
.emoji-field__controls {
  display: flex;
  gap: 4px;
}
.emoji-field__controls > .emoji-picker {
  flex: 1;
}
.emoji-field__clear {
  display: grid;
  width: 26px;
  min-height: 36px;
  place-items: center;
  padding: 0;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  color: var(--dp-text-dim);
  background: var(--dp-bg);
  cursor: pointer;
}
.emoji-field__clear:hover {
  border-color: color-mix(in srgb, var(--dp-danger) 55%, transparent);
  color: var(--dp-danger);
}
</style>
