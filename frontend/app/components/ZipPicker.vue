<script setup lang="ts">
const props = defineProps<{
  modelValue: string | null;
}>();

const emit = defineEmits<{
  "update:modelValue": [value: string | null];
}>();

// Lecture seule sans le droit du grade « gérer les interventions » (ou en spectateur).
const locked = computed(() => !useDispatchRights().interventions.value);
const draft = ref<string>(props.modelValue ?? "");
const editing = ref(false);

// Les changements reçus (WebSocket) n'écrasent jamais la saisie en cours :
// on les prend dès que le champ n'a plus le focus.
watch(
  () => props.modelValue,
  (v) => {
    if (!editing.value) draft.value = v ?? "";
  },
);

/** Envoie le ZIP seulement quand la saisie est finie (sortie du champ ou Entrée). */
function commit() {
  editing.value = false;
  const v = draft.value.trim();
  const next = v === "" ? null : v;
  if (next !== (props.modelValue ?? null)) emit("update:modelValue", next);
  else draft.value = props.modelValue ?? "";
}

function onEnter(event: KeyboardEvent) {
  (event.target as HTMLInputElement).blur();
}

function onEscape(event: KeyboardEvent) {
  draft.value = props.modelValue ?? "";
  (event.target as HTMLInputElement).blur();
}
</script>

<template>
  <label class="zp">
    <span class="zp__label">ZIP</span>
    <span class="zp__separator" aria-hidden="true">|</span>
    <span v-if="locked" class="zp__input zp__input--readonly">{{
      modelValue ?? ""
    }}</span>
    <input
      v-else
      v-model="draft"
      type="text"
      class="zp__input"
      maxlength="12"
      @focus="editing = true"
      @blur="commit"
      @keydown.enter.prevent="onEnter"
      @keydown.esc.prevent="onEscape"
    />
  </label>
</template>

<style scoped>
.zp {
  display: flex;
  align-items: center;
  gap: 4px;
}

.zp__label {
  flex: 0 0 24px;
  color: var(--dp-text-2);
  font-size: 9px;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.05em;
}

.zp__separator {
  color: var(--dp-line-strong);
  font-size: 10px;
}

.zp__input {
  flex: 1;
  min-width: 0;
  box-sizing: border-box;
  background: color-mix(in srgb, var(--dp-sink) 30%, transparent);
  border: 1px solid var(--bces-border);
  color: var(--bces-text);
  font-size: 11px;
  font-weight: 600;
  font-family: ui-monospace, monospace;
  padding: 3px 6px;
  width: 100%;
  height: 26px;
  outline: none;
}

.zp__input--readonly {
  display: flex;
  align-items: center;
  overflow: hidden;
  white-space: nowrap;
}

.zp__input:focus {
  border-color: var(--bces-accent);
}

.zp__input::placeholder {
  color: var(--bces-text-dim);
  font-weight: 500;
}
</style>
