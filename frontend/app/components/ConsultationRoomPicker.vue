<script setup lang="ts">
/**
 * Salle d'une intervention en consultation, à la place du champ ZIP : chambres
 * et lits cochés « Lieu de consultation » dans la page Hôpital.
 */
const props = defineProps<{ modelValue: string | null | undefined }>();

const emit = defineEmits<{
  "update:modelValue": [value: string | null];
}>();

const { snapshot } = useDispatchStore();
const rooms = computed(() => snapshot.value.consultation_rooms ?? []);
// Lecture seule sans le droit du grade « gérer les interventions » (ou en spectateur).
const locked = computed(() => !useDispatchRights().interventions.value);
/** Lecture seule (spectateur) : ce que le menu afficherait. */
const currentLabel = computed(() => {
  if (!props.modelValue) return rooms.value.length ? "—" : "Aucune salle";
  return (
    rooms.value.find((room) => room.key === props.modelValue)?.label ??
    props.modelValue
  );
});

function onChange(event: Event) {
  const value = (event.target as HTMLSelectElement).value;
  emit("update:modelValue", value || null);
}
</script>

<template>
  <label class="crp">
    <span class="crp__label">Salle</span>
    <span class="crp__separator" aria-hidden="true">|</span>
    <span v-if="locked" class="crp__select crp__select--readonly">{{
      currentLabel
    }}</span>
    <select
      v-else
      class="crp__select"
      :value="props.modelValue ?? ''"
      :title="
        rooms.length
          ? 'Salle de la consultation'
          : 'Aucune chambre ni aucun lit coché « Lieu de consultation » dans la page Hôpital'
      "
      @change="onChange"
    >
      <option value="">{{ rooms.length ? "—" : "Aucune salle" }}</option>
      <option v-for="room in rooms" :key="room.key" :value="room.key">
        {{ room.label }}
      </option>
    </select>
  </label>
</template>

<style scoped>
.crp {
  display: flex;
  align-items: center;
  gap: 4px;
  min-width: 0;
}

.crp__label {
  flex: 0 0 auto;
  color: var(--dp-text-2);
  font-size: 9px;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.05em;
}

.crp__separator {
  color: var(--dp-line-strong);
  font-size: 10px;
}

.crp__select {
  flex: 1;
  min-width: 0;
  box-sizing: border-box;
  width: 100%;
  height: 26px;
  padding: 0 4px;
  border: 1px solid var(--bces-border);
  color: var(--bces-text);
  background: color-mix(in srgb, var(--dp-sink) 30%, transparent);
  font-size: 11px;
  font-weight: 600;
  outline: none;
  cursor: pointer;
}

.crp__select--readonly {
  display: flex;
  align-items: center;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
  cursor: default;
}

.crp__select:focus {
  border-color: var(--bces-accent);
}

.crp__select option {
  color: var(--dp-text);
  background: var(--dp-panel);
}
</style>
