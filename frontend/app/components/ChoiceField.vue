<script setup lang="ts">
/**
 * Liste de choix non exhaustive : une valeur de la liste, ou « Autre… » pour en
 * saisir une à la main. La valeur est émise quand on choisit dans la liste, ou à
 * la validation de la saisie (Entrée ou sortie du champ).
 */
const props = withDefaults(
  defineProps<{
    modelValue: string
    options: string[]
    placeholder?: string
    label: string
    disabled?: boolean
    maxlength?: number
    /** Couleur de chaque choix (ex. celle du groupe) : la liste passe en tuiles teintées. */
    colorOf?: (choice: string) => string | null
  }>(),
  {
    placeholder: '—',
    disabled: false,
    maxlength: 120,
    colorOf: undefined,
  },
)

const emit = defineEmits<{ (e: 'update:modelValue', value: string): void }>()

const OTHER = '__other__'
const typing = ref(false)
const draft = ref('')
const input = ref<HTMLInputElement | null>(null)

/** Les choix de la liste, plus la valeur actuelle si elle a été saisie à la main. */
const choices = computed(() => {
  const list = [...new Set(props.options.filter(Boolean))]
  if (props.modelValue && !list.includes(props.modelValue)) list.unshift(props.modelValue)
  return list
})

const groups = computed(() => {
  const none = { value: '', label: props.placeholder }
  const other = { value: OTHER, label: 'Autre…', icon: 'lucide:pencil' }
  const list = choices.value.map((choice) => ({
    value: choice,
    label: choice,
    color: props.colorOf?.(choice) ?? undefined,
  }))
  return props.colorOf
    ? [{ options: list }, { options: [none, other] }]
    : [{ options: [none, ...list, other] }]
})

function onSelect(value: string) {
  if (value === OTHER) {
    draft.value = ''
    typing.value = true
    nextTick(() => input.value?.focus())
    return
  }
  if (value !== props.modelValue) emit('update:modelValue', value)
}

function commit() {
  if (!typing.value) return
  typing.value = false
  const value = draft.value.trim()
  if (value && value !== props.modelValue) emit('update:modelValue', value)
}

function cancel() {
  typing.value = false
}
</script>

<template>
  <input
    v-if="typing"
    ref="input"
    v-model="draft"
    class="choice-field"
    type="text"
    :maxlength="maxlength"
    :aria-label="label"
    placeholder="Saisir…"
    @blur="commit"
    @keydown.enter.prevent="commit"
    @keydown.esc.prevent="cancel"
  />
  <SelectMenu
    v-else
    :model-value="modelValue"
    :label="label"
    :disabled="disabled"
    :groups="groups"
    :tiles="Boolean(colorOf)"
    @update:model-value="onSelect"
  />
</template>

<style scoped>
.choice-field {
  width: 100%;
  min-width: 0;
  min-height: 32px;
  padding: 0 8px;
  border: 1px solid var(--dp-line);
  border-radius: 7px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 11px;
}
.choice-field:focus-visible {
  border-color: var(--dp-accent-line);
  outline: 2px solid color-mix(in srgb, var(--dp-accent) 24%, transparent);
  outline-offset: 1px;
}
</style>
