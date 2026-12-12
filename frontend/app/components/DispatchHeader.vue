<script setup lang="ts">
import { resetAssignments, updateState } from "~/composables/useDispatchApi";
import type { FrequencyKind } from "~/composables/useDispatchStore";
import FrequencyPicker from "~/components/FrequencyPicker.vue";
import ConfirmDialog from "~/components/ConfirmDialog.vue";

const props = defineProps<{
  canResetAssignments: boolean;
  canDeleteInterventions: boolean;
  canManageFrequencies?: boolean;
  allEmployeesOffDuty?: boolean;
}>();

const { state, snapshot, applyResetSnapshot } = useDispatchStore();
const toast = useAppToast();
const spectator = useSpectator();
// Droits du grade : statut de l'hôpital et fréquences radio, chacun le sien.
const rights = useDispatchRights();
const canManageHospital = rights.hospital;
const canManageFrequencies = rights.frequencies;

const hospitalOpen = ref<boolean>(true);
const hospitalMenu = ref<boolean>(false);
const resettingAssignments = ref(false);
const confirmVisible = ref(false);
const deleteInterventions = ref(false);

const dynamicInterventions = computed(() =>
  snapshot.value.slots.filter(
    (slot) => slot.kind === "intervention" || slot.kind === "consultation",
  ),
);
const hasAssignments = computed(() =>
  snapshot.value.slots.some((slot) => slot.assignments.length > 0),
);
const hasCentraleData = computed(() => {
  const centrale = snapshot.value.slots.find((slot) => slot.kind === "centrale");
  return Boolean(
    centrale?.status ||
      centrale?.location ||
      centrale?.zip_code ||
      centrale?.consultation_room,
  );
});
const resetExtraLabel = computed(() => {
  if (dynamicInterventions.value.length > 0 && hasCentraleData.value) {
    return `Supprimer aussi ${dynamicInterventions.value.length === 1 ? "l’intervention" : `les ${dynamicInterventions.value.length} interventions`} et vider la Centrale`;
  }
  if (dynamicInterventions.value.length > 0) {
    return `Supprimer aussi ${dynamicInterventions.value.length === 1 ? "l’intervention" : `les ${dynamicInterventions.value.length} interventions`}`;
  }
  return hasCentraleData.value ? "Vider aussi la Centrale" : undefined;
});
const canResetDispatch = computed(
  () =>
    hasAssignments.value ||
    hasCentraleData.value ||
    state.value.hospital_status !== "ferme" ||
    (props.canDeleteInterventions && dynamicInterventions.value.length > 0),
);

const effectiveHospitalStatus = computed<"ouvert" | "ferme" | "nuit">(() =>
  props.allEmployeesOffDuty ? "ferme" : state.value.hospital_status,
);

// --- Fréquences : double-clic pour ouvrir le popup de saisie / tirage aléatoire ---

/** « 147 MHz », ou « Aucune » tant que la fréquence n'est pas enregistrée en base. */
const frequencyText = (value: string | null) => {
  const digits = value?.replace(/\s*MHz$/i, "").trim();
  return digits ? `${digits} MHz` : "Aucune";
};

const frequencies = computed(() => [
  {
    kind: "radio" as const,
    label: "Radio",
    value: frequencyText(state.value.freq_bces),
  },
  {
    kind: "shared" as const,
    label: "Radio commune",
    value: frequencyText(state.value.freq_shared),
  },
]);

/** Popup de fréquence : quel type est en cours d'édition. */
const editingFrequencyKind = ref<FrequencyKind | null>(null);

/** Bornes pour le type de fréquence en cours d'édition. */
const editingBounds = computed(() => {
  if (!editingFrequencyKind.value) return { min: null, max: null };
  return (
    snapshot.value.frequency_bounds[editingFrequencyKind.value] ?? {
      min: null,
      max: null,
    }
  );
});

/** Fréquence actuelle pour le type en cours d'édition. */
const editingCurrent = computed(() => {
  if (!editingFrequencyKind.value) return null;
  return editingFrequencyKind.value === "radio"
    ? state.value.freq_bces
    : state.value.freq_shared;
});

function openFrequencyPicker(kind: FrequencyKind) {
  if (!canManageFrequencies.value) return;
  editingFrequencyKind.value = kind;
}

function closeFrequencyPicker() {
  editingFrequencyKind.value = null;
}

async function onFrequencyUpdated() {
  // La mise à jour est gérée par le composant FrequencyPicker via l'API Direction.
  // On recharge le snapshot via le WebSocket (broadcast) ou on attend la prochaine réception.
  closeFrequencyPicker();
}

watch(
  () => effectiveHospitalStatus.value,
  (v) => {
    hospitalOpen.value = v !== "ferme";
  },
  { immediate: true },
);

async function setHospital(s: "ouvert" | "ferme" | "nuit") {
  if (!canManageHospital.value) return;
  if (props.allEmployeesOffDuty && s !== "ferme") return;
  try {
    await updateState({ hospital_status: s });
    hospitalMenu.value = false;
  } catch {
    toast.error("Mise à jour impossible.");
  }
}

watch(
  () => props.allEmployeesOffDuty,
  (allEmployeesOffDuty) => {
    if (allEmployeesOffDuty) {
      hospitalMenu.value = false;
      if (state.value.hospital_status !== "ferme" && canManageHospital.value)
        void setHospital("ferme");
    }
  },
  { immediate: true },
);

async function resetDispatchAssignments() {
  if (resettingAssignments.value || !canResetDispatch.value) return;

  resettingAssignments.value = true;
  try {
    const updatedSnapshot = await resetAssignments(deleteInterventions.value);
    applyResetSnapshot(updatedSnapshot);
    toast.success(
      deleteInterventions.value
        ? "Dispatch réinitialisé : hôpital fermé, affectations retirées, radios éteintes, interventions supprimées et centrale vidée."
        : "Dispatch réinitialisé : hôpital fermé, radios éteintes et employés remis hors service BCES.",
    );
    confirmVisible.value = false;
    deleteInterventions.value = false;
  } catch {
    toast.error("Réinitialisation du Dispatch impossible.");
  } finally {
    resettingAssignments.value = false;
  }
}

// LSES / SAFD : statuts synchronisés depuis le Google Sheet (lecture seule)
const lsesLabel = computed(() => {
  switch (state.value.lses_status) {
    case "ouvert":
      return "Ouvert";
    case "ferme":
      return "Fermé";
    case "nuit":
      return "Nuit";
    default:
      return "C'est bugué";
  }
});

const lsesClass = computed(() => {
  switch (state.value.lses_status) {
    case "ouvert":
      return "dh__chip--on";
    case "nuit":
      return "dh__chip--nuit";
    case "ferme":
      return "dh__chip--off";
    default:
      return "dh__chip--bug";
  }
});

/** Centrale du LSES : seulement quand le LSES est ouvert ou de nuit, et connue. */
const lsesCentral = computed(() =>
  ["ouvert", "nuit"].includes(state.value.lses_status)
    ? (state.value.lses_central ?? "").trim()
    : "",
);

const safdLabel = computed(() => {
  switch (state.value.safd_status) {
    case "disponible":
      return "Disponibles";
    case "indisponible":
      return "Indisponibles";
    default:
      return "C'est bugué";
  }
});

const safdClass = computed(() => {
  switch (state.value.safd_status) {
    case "disponible":
      return "dh__chip--on";
    case "indisponible":
      return "dh__chip--off";
    default:
      return "dh__chip--bug";
  }
});
</script>

<template>
  <AppHeaderResources>
    <div v-if="!canManageFrequencies" class="dh__group dh__freqs">
      <span
        v-for="frequency in frequencies"
        :key="frequency.kind"
        class="dh__chip dh__chip--freq dh__chip--readonly"
      >
        <Icon name="lucide:radio" size="14" />
        {{ frequency.label }} : <strong>{{ frequency.value }}</strong>
      </span>
    </div>
    <div v-else class="dh__group dh__freqs">
      <button
        v-for="frequency in frequencies"
        :key="frequency.kind"
        type="button"
        class="dh__chip dh__chip--freq"
        :disabled="editingFrequencyKind !== null"
        :aria-busy="editingFrequencyKind === frequency.kind"
        :title="`Double-cliquer pour choisir ou générer une nouvelle ${frequency.label.toLowerCase()}`"
        @dblclick="openFrequencyPicker(frequency.kind)"
      >
        <Icon
          :name="
            editingFrequencyKind === frequency.kind
              ? 'lucide:loader-circle'
              : 'lucide:radio'
          "
          size="14"
          :class="{ dh__spin: editingFrequencyKind === frequency.kind }"
        />
        {{ frequency.label }} : <strong>{{ frequency.value }}</strong>
      </button>
    </div>

    <div class="dh__group">
      <span
        v-if="!canManageHospital"
        class="dh__chip dh__chip--readonly"
        :class="`dh__chip--${effectiveHospitalStatus}`"
      >
        <Icon name="lucide:heart-pulse" size="14" />
        Hôpital :
        <strong>{{
          effectiveHospitalStatus === "ouvert"
            ? "Ouvert"
            : effectiveHospitalStatus === "ferme"
              ? "Fermé"
              : "Nuit"
        }}</strong>
      </span>
      <div v-else class="dh__dropdown" @click.stop>
        <button
          type="button"
          class="dh__chip"
          :class="`dh__chip--${effectiveHospitalStatus}`"
          :disabled="allEmployeesOffDuty"
          :title="
            allEmployeesOffDuty
              ? 'Fermé automatiquement : tous les employés sont hors service BCES.'
              : undefined
          "
          @click="hospitalMenu = !hospitalMenu"
        >
          <Icon name="lucide:heart-pulse" size="14" />
          Hôpital :
          <strong>{{
            effectiveHospitalStatus === "ouvert"
              ? "Ouvert"
              : effectiveHospitalStatus === "ferme"
                ? "Fermé"
                : "Nuit"
          }}</strong>
          <Icon
            v-if="!allEmployeesOffDuty"
            name="lucide:chevron-down"
            size="12"
          />
        </button>
        <div v-if="hospitalMenu && !allEmployeesOffDuty" class="dh__menu">
          <button
            type="button"
            class="dh__menu-item"
            @click="setHospital('ouvert')"
          >
            <Icon name="lucide:check" size="14" /> Ouvert
          </button>
          <button
            type="button"
            class="dh__menu-item"
            @click="setHospital('ferme')"
          >
            <Icon name="lucide:x" size="14" /> Fermé
          </button>
          <button
            type="button"
            class="dh__menu-item"
            @click="setHospital('nuit')"
          >
            <Icon name="lucide:moon" size="14" /> Nuit
          </button>
        </div>
      </div>
    </div>

    <div class="dh__group">
      <span
        class="dh__chip dh__chip--readonly"
        :class="[lsesClass, { 'dh__chip--central': lsesCentral }]"
        :title="lsesCentral ? `Centrale LSES : ${lsesCentral}` : undefined"
      >
        <Icon name="lucide:hospital" size="14" />
        LSES : <strong>{{ lsesLabel }}</strong>
        <template v-if="lsesCentral">
          <span class="dh__chip-separator" aria-hidden="true"></span>
          <Icon name="lucide:headset" size="14" />
          <span class="dh__chip-central">{{ lsesCentral }}</span>
        </template>
      </span>
    </div>

    <div class="dh__group">
      <span class="dh__chip dh__chip--readonly" :class="safdClass">
        <Icon name="lucide:fire-extinguisher" size="14" />
        SAFD : <strong>{{ safdLabel }}</strong>
      </span>
    </div>

    <div
      v-if="props.canResetAssignments && !spectator"
      class="dh__group dh__reset"
      data-tour="dispatch-storm"
    >
      <button
        type="button"
        class="dh__reset-button"
        :disabled="resettingAssignments || !canResetDispatch"
        @click="confirmVisible = true"
      >
        <Icon name="lucide:tornado" size="14" />
        {{ resettingAssignments ? "Réinitialisation…" : "Tempête" }}
      </button>
    </div>
  </AppHeaderResources>
  <Teleport to="body">
    <ConfirmDialog
      v-model:visible="confirmVisible"
      title="Réinitialiser le Dispatch ?"
      message="Les affectations seront retirées, les radios éteintes et l’hôpital fermé."
      confirm-label="Confirmer"
      cancel-label="Annuler"
      danger
      :checkbox-label="resetExtraLabel"
      :checkbox-checked="deleteInterventions"
      @confirm="resetDispatchAssignments"
      @cancel="confirmVisible = false"
      @update:checkboxChecked="deleteInterventions = $event"
    />

    <FrequencyPicker
      v-if="editingFrequencyKind && canManageFrequencies"
      :kind="editingFrequencyKind"
      :label="editingFrequencyKind === 'radio' ? 'Radio' : 'Radio commune'"
      :current="editingCurrent"
      :min="editingBounds.min"
      :max="editingBounds.max"
      :can-manage-frequencies="props.canManageFrequencies"
      @update:current="onFrequencyUpdated"
      @close="closeFrequencyPicker"
    />
  </Teleport>
</template>

<style scoped>
.dh__group {
  display: flex;
  align-items: center;
  gap: 6px;
}

.dh__chip {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 5px 10px;
  border-radius: 0;
  background: color-mix(in srgb, var(--dp-accent) 10%, transparent);
  border: 1px solid color-mix(in srgb, var(--dp-accent) 40%, transparent);
  color: var(--dp-text);
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
}

.dh__chip strong {
  color: var(--dp-accent);
  font-weight: 700;
}

.dh__chip--ouvert {
  background: color-mix(in srgb, var(--dp-accent) 12%, transparent);
  border-color: color-mix(in srgb, var(--dp-accent) 45%, transparent);
  color: var(--dp-accent);
}

.dh__chip--ouvert strong {
  color: var(--dp-accent);
}

/* Nom et numéro de la centrale : tronqués au besoin (texte complet au survol). */
.dh__chip--central {
  min-width: 0;
  max-width: 440px;
}
.dh__chip-separator {
  align-self: stretch;
  width: 1px;
  margin: 0 2px;
  background: currentColor;
  opacity: 0.35;
}
.dh__chip-central {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.dh__chip--on {
  background: color-mix(in srgb, var(--dp-accent) 12%, transparent);
  border-color: color-mix(in srgb, var(--dp-accent) 45%, transparent);
  color: var(--dp-accent);
}

.dh__chip--on strong {
  color: var(--dp-accent);
}

.dh__chip--off {
  background: color-mix(in srgb, var(--dp-danger) 12%, transparent);
  border-color: color-mix(in srgb, var(--dp-danger) 45%, transparent);
  color: color-mix(in srgb, var(--dp-danger) 65%, var(--dp-lift));
}

.dh__chip--off strong {
  color: color-mix(in srgb, var(--dp-danger) 65%, var(--dp-lift));
}

.dh__chip--ferme {
  background: color-mix(in srgb, var(--dp-danger) 18%, transparent);
  border-color: color-mix(in srgb, var(--dp-danger) 50%, transparent);
  color: color-mix(in srgb, var(--dp-danger) 65%, var(--dp-lift));
}

.dh__chip--ferme strong {
  color: color-mix(in srgb, var(--dp-danger) 65%, var(--dp-lift));
}

.dh__chip--nuit {
  background: rgba(120, 110, 200, 0.18);
  border-color: rgba(120, 110, 200, 0.5);
  color: color-mix(in srgb, #9181e1 50%, var(--dp-lift));
}

.dh__chip--nuit strong {
  color: color-mix(in srgb, #9181e1 50%, var(--dp-lift));
}

.dh__chip--bug {
  background: color-mix(in srgb, var(--dp-warn) 18%, transparent);
  border-color: color-mix(in srgb, var(--dp-warn) 50%, transparent);
  color: oklch(from var(--dp-warn) 0.843 0.106 h);
}

.dh__chip--bug strong {
  color: oklch(from var(--dp-warn) 0.843 0.106 h);
}

.dh__chip--syncing {
  background: oklch(from var(--dp-info) 0.662 0.187 h / 0.15);
  border-color: oklch(from var(--dp-info) 0.662 0.187 h / 0.45);
  color: oklch(from var(--dp-info) 0.755 0.129 h);
}

.dh__chip--success {
  background: color-mix(in srgb, var(--dp-accent) 15%, transparent);
  border-color: color-mix(in srgb, var(--dp-accent) 45%, transparent);
  color: var(--dp-accent);
}

.dh__chip--error {
  background: color-mix(in srgb, var(--dp-danger) 15%, transparent);
  border-color: color-mix(in srgb, var(--dp-danger) 45%, transparent);
  color: color-mix(in srgb, var(--dp-danger) 65%, var(--dp-lift));
}

.dh__chip--readonly {
  cursor: default;
}

.dh__chip--freq {
  background: color-mix(in srgb, var(--dp-sink) 30%, transparent);
  border-color: color-mix(in srgb, var(--dp-lift) 8%, transparent);
  color: var(--dp-text);
  font: inherit;
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
  /* Le double-clic ne sélectionne pas le texte. */
  user-select: none;
}

.dh__chip--freq:hover:not(:disabled) {
  border-color: var(--dp-line-strong);
}

.dh__chip--freq:disabled {
  opacity: 0.6;
  cursor: wait;
}

.dh__chip--freq.dh__chip--readonly {
  border-color: color-mix(in srgb, var(--dp-lift) 8%, transparent);
  cursor: default;
}

.dh__chip--freq strong {
  color: var(--dp-text);
  font-variant-numeric: tabular-nums;
}

.dh__dropdown {
  position: relative;
}

.dh__menu {
  position: absolute;
  top: calc(100% + 4px);
  right: 0;
  z-index: 30;
  display: flex;
  flex-direction: column;
  gap: 1px;
  padding: 4px;
  background: var(--dp-panel-3);
  border: 1px solid var(--dp-line-strong);
  min-width: 140px;
}

.dh__menu-item {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 6px 10px;
  background: transparent;
  color: var(--dp-text);
  font-size: 12px;
  font-weight: 600;
  text-align: left;
  cursor: pointer;
  transition: background 0.12s ease;
}

.dh__menu-item:hover {
  background: var(--dp-accent-soft);
  color: var(--dp-accent);
}

.dh__freqs {
  flex-wrap: wrap;
  margin-left: 6px;
  margin-right: 8px;
}

.dh__reset {
  margin-left: auto;
}

.dh__reset-button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: 30px;
  padding: 5px 10px;
  border: 1px solid color-mix(in srgb, var(--dp-danger) 45%, transparent);
  border-radius: 0;
  color: color-mix(in srgb, var(--dp-danger) 65%, var(--dp-lift));
  background: color-mix(in srgb, var(--dp-danger) 12%, transparent);
  font-size: 11px;
  font-weight: 650;
  white-space: nowrap;
  cursor: pointer;
}

.dh__reset-button:hover:not(:disabled) {
  background: color-mix(in srgb, var(--dp-danger) 20%, transparent);
}

.dh__reset-button:disabled {
  cursor: not-allowed;
  opacity: 0.5;
}

.dh__spin {
  animation: dh-spin 1s linear infinite;
}

@keyframes dh-spin {
  to {
    transform: rotate(360deg);
  }
}

.dh-modal {
  position: fixed;
  inset: 0;
  z-index: 1000;
  display: grid;
  place-items: center;
  padding: 24px;
  background: rgba(5, 8, 11, 0.72);
  backdrop-filter: blur(8px);
  animation: dh-overlay-in 0.22s ease-out;
}

.dh-modal__panel {
  width: min(460px, 94%);
  display: flex;
  flex-direction: column;
  border: 1px solid var(--dp-line-strong);
  background: var(--dp-panel);
  box-shadow: 0 24px 80px rgba(0, 0, 0, 0.55);
  border-radius: 16px;
  overflow: hidden;
  animation: dh-panel-in 0.3s cubic-bezier(0.16, 1, 0.3, 1);
}

.dh-modal__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 20px 24px;
  border-bottom: 1px solid var(--dp-line);
  background: var(--dp-panel-2);
}

.dh-modal__icon {
  display: grid;
  place-items: center;
  width: 40px;
  height: 40px;
  border: 1px solid var(--dp-danger-line);
  border-radius: 10px;
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
  flex-shrink: 0;
}

.dh-modal__header > div {
  min-width: 0;
}

.dh-modal__header h2 {
  margin: 0;
  color: var(--dp-text);
  font-size: 17px;
  font-weight: 700;
  letter-spacing: -0.02em;
}

.dh-modal__header p {
  margin: 3px 0 0;
  color: var(--dp-text-2);
  font-size: 12px;
  line-height: 1.4;
}

.dh-modal__close {
  display: grid;
  place-items: center;
  width: 34px;
  height: 34px;
  border: 1px solid var(--dp-line);
  color: var(--dp-text-2);
  background: transparent;
  border-radius: 8px;
  cursor: pointer;
  flex-shrink: 0;
}

.dh-modal__close:hover {
  color: var(--dp-text);
  background: var(--dp-panel-3);
  border-color: var(--dp-line-strong);
}

.dh-modal__option {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 12px 16px;
  border: 1px solid var(--dp-line);
  color: var(--dp-text);
  background: var(--dp-panel-2);
  cursor: pointer;
}

.dh-modal__option input {
  margin-top: 3px;
  accent-color: var(--dp-danger);
}

.dh-modal__option span {
  display: grid;
  gap: 4px;
  font-size: 12px;
}

.dh-modal__option small {
  color: var(--dp-text-dim);
  font-size: 10px;
}

.dh-modal__actions {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
  padding: 16px 24px;
  border-top: 1px solid var(--dp-line);
  background: var(--dp-panel-2);
}

.dh-modal__actions button {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-height: 40px;
  padding: 0 16px;
  border: 1px solid var(--dp-line);
  color: var(--dp-text-2);
  background: transparent;
  font-size: 13px;
  font-weight: 650;
  cursor: pointer;
  transition: all 0.15s ease;
}

.dh-modal__actions button:hover:not(:disabled) {
  border-color: var(--dp-line-strong);
  color: var(--dp-text);
  background: var(--dp-panel-3);
}

.dh-modal__actions .dh-modal__confirm {
  border-color: var(--dp-danger);
  color: #fff;
  background: var(--dp-danger);
}

.dh-modal__actions .dh-modal__confirm:hover:not(:disabled) {
  filter: brightness(1.08);
  transform: translateY(-1px);
}

.dh-modal__actions button:disabled {
  cursor: not-allowed;
  opacity: 0.55;
}

@keyframes dh-overlay-in {
  from {
    opacity: 0;
  }
  to {
    opacity: 1;
  }
}

@keyframes dh-panel-in {
  from {
    opacity: 0;
    transform: translateY(12px) scale(0.98);
  }
  to {
    opacity: 1;
    transform: translateY(0) scale(1);
  }
}

.dh-reset-option {
  display: flex;
  justify-content: center;
  padding: 12px 24px;
  background: var(--dp-panel-2);
  border-top: 1px solid var(--dp-line);
}

.dh-reset-option__label {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
  color: var(--dp-text);
  cursor: pointer;
}

.dh-reset-option__label input {
  accent-color: var(--dp-danger);
}

.dh-reset-option__label strong {
  color: var(--dp-text);
}

.dh-reset-option__label small {
  color: var(--dp-text-dim);
  font-size: 10px;
}
</style>

<style>
/* Preset à fond clair : les couleurs d'état, assez foncées, à la place des teintes éclaircies. */
:root[data-scheme="light"] .dh__chip--bug,
:root[data-scheme="light"] .dh__chip--bug strong {
  color: var(--dp-warn);
}

:root[data-scheme="light"] .dh__chip--syncing {
  color: var(--dp-info);
}
</style>
