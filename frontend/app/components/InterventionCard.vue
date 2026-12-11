<script setup lang="ts">
import { useTouchDropZone } from "~/composables/useTouchDrag";
import type { DispatchSlot } from "~/composables/useDispatchStore";
import type { Agent } from "~/utils/agent";
import { sortAgentsByGradeAndArrival } from "~/utils/agent";
import {
  assignUser,
  deleteSlot,
  updateSlot,
} from "~/composables/useDispatchApi";
import { findStatus, STATUS_KINDS } from "~/utils/statuses";
import StatusPicker from "~/components/StatusPicker.vue";

const props = defineProps<{
  slot: DispatchSlot;
  agents: Agent[];
  hospitalSlotId?: number;
  fixed?: boolean;
  compact?: boolean;
  /** Titre fixe (« Centrale ») ; sinon il suit le type du statut. */
  label?: string;
  /** Numéro dans sa catégorie : « Inter 1 », « RDV 2 »… */
  number?: number;
}>();

const emit = defineEmits<{
  removed: [slotId: number];
  "employee-drop": [employeeId: number, slotId: number];
  "employee-remove": [employeeId: number, slotId: number];
}>();

const toast = useAppToast();
// Droits du grade : déplacer les tuiles, et gérer l'intervention (statut, ZIP, suppression).
const rights = useDispatchRights();
const canMoveTiles = rights.tiles;
const canManage = rights.interventions;
const { snapshot } = useDispatchStore();
/** Couleur du statut de l'intervention, choisie dans Administration (aucune par défaut). */
const statusColor = computed(
  () => findStatus(snapshot.value.statuses, props.slot.status)?.color ?? null,
);
const currentStatus = computed(() =>
  findStatus(snapshot.value.statuses, props.slot.status),
);
/** Statut de type « Consultation » : le ZIP laisse la place à la salle. */
const isConsultation = computed(
  () => currentStatus.value?.kind === "consultation",
);
/** Titre de la carte : « Inter » (statut ou lieu), « Consult », « RDV » ou « Forma », suivi de son numéro. */
const title = computed(() => {
  if (props.label) return props.label;
  const kind = currentStatus.value?.kind ?? "status";
  const name =
    STATUS_KINDS.find((item) => item.value === kind)?.short ?? "Inter.";
  return props.number ? `${name} ${props.number}` : name;
});
const statusPickerOpen = ref(false);
const dropOver = ref<boolean>(false);
const removing = ref<boolean>(false);

function setStatus(statusId: string | null) {
  statusPickerOpen.value = false;
  updateSlot(props.slot.id, { status: statusId, location: null }).catch(() => {
    toast.error("Mise à jour impossible.");
  });
}

function setZip(zip: string | null) {
  updateSlot(props.slot.id, { zip_code: zip }).catch(() => {
    toast.error("Mise à jour impossible.");
  });
}

function setConsultationRoom(room: string | null) {
  updateSlot(props.slot.id, { consultation_room: room }).catch(() => {
    toast.error("Mise à jour impossible.");
  });
}

async function remove() {
  if (props.fixed || removing.value) return;

  const assignedEmployeeIds = props.slot.assignments.map(
    (assignment) => assignment.employee_id,
  );
  if (assignedEmployeeIds.length && props.hospitalSlotId === undefined) {
    toast.error("Suppression impossible : l’hôpital est indisponible.");
    return;
  }

  removing.value = true;
  try {
    if (props.hospitalSlotId !== undefined) {
      for (const employeeId of assignedEmployeeIds) {
        await assignUser(props.hospitalSlotId, employeeId);
      }
    }
    await deleteSlot(props.slot.id);
    emit("removed", props.slot.id);
  } catch {
    toast.error(
      "Suppression impossible. Les agents restants sont toujours assignés.",
    );
  } finally {
    removing.value = false;
  }
}

const assigned = computed(() => {
  const assignments = [...props.slot.assignments];
  if (props.slot.kind === "centrale") {
    assignments.sort(
      (a, b) =>
        a.order - b.order ||
        a.created_at.localeCompare(b.created_at) ||
        a.id - b.id,
    );
    return assignments
      .map((assignment) =>
        props.agents.find((agent) => agent.id === assignment.employee_id),
      )
      .filter((agent): agent is Agent => Boolean(agent));
  }

  return sortAgentsByGradeAndArrival(
    assignments
      .map((assignment) =>
        props.agents.find((agent) => agent.id === assignment.employee_id),
      )
      .filter((agent): agent is Agent => Boolean(agent)),
  );
});

function onDragOver(e: DragEvent) {
  if (!canMoveTiles.value) return;
  e.preventDefault();
  if (e.dataTransfer) e.dataTransfer.dropEffect = "move";
  dropOver.value = true;
}

function onDragLeave() {
  dropOver.value = false;
}

/* Au doigt : même dépôt que le glisser natif, voir useTouchDrag. */
const dropRef = ref<HTMLElement | null>(null);
useTouchDropZone(dropRef, {
  onOver: (over) => (dropOver.value = over && canMoveTiles.value),
  onDrop: (employeeId) => emitDrop(employeeId),
});

function onDrop(e: DragEvent) {
  if (!canMoveTiles.value) return;
  e.preventDefault();
  e.stopPropagation();
  dropOver.value = false;
  const transfer = e.dataTransfer;
  if (!transfer) return;
  let employeeId: number | null = null;
  try {
    const raw = transfer.getData("application/json");
    if (raw) {
      const payload = JSON.parse(raw) as { employeeId?: number };
      if (typeof payload.employeeId === "number")
        employeeId = payload.employeeId;
    }
  } catch {
    employeeId = null;
  }
  if (employeeId === null) {
    const plainTextId = Number(transfer.getData("text/plain"));
    if (Number.isInteger(plainTextId) && plainTextId > 0)
      employeeId = plainTextId;
  }
  if (employeeId !== null) emitDrop(employeeId);
}

function emitDrop(employeeId: number) {
  if (!canMoveTiles.value) return;
  emit("employee-drop", employeeId, props.slot.id);
}

function unassign(agentId: number) {
  emit("employee-remove", agentId, props.slot.id);
}
</script>

<template>
  <div
    ref="dropRef"
    class="iv"
    :data-tour="fixed ? 'centrale-card' : 'intervention-card'"
    :class="{
      'iv--compact': compact || !fixed,
      'iv--colored': statusColor,
      'iv--unassigned': !fixed && !assigned.length && !dropOver,
    }"
    :style="statusColor ? { '--status-color': statusColor } : undefined"
    :data-drop-over="dropOver ? '1' : '0'"
    @dragover="onDragOver"
    @dragleave="onDragLeave"
    @drop="onDrop"
  >
    <div class="iv__bar">
      <span class="iv__label">{{ title }}</span>
      <div class="iv__controls" :data-tour="fixed ? undefined : 'intervention-place'">
        <ConsultationRoomPicker
          v-if="isConsultation"
          :model-value="slot.consultation_room"
          @update:model-value="setConsultationRoom"
        />
        <ZipPicker
          v-else
          :model-value="slot.zip_code"
          @update:model-value="setZip"
        />
        <div class="iv__status-popup">
          <div
            v-if="!canManage"
            class="iv__status-trigger iv__status-trigger--readonly"
            :class="{ 'iv__status-trigger--set': currentStatus }"
            :style="statusColor ? { '--status-color': statusColor } : undefined"
            :title="currentStatus ? `Statut : ${currentStatus.label}` : undefined"
          >
            <span class="iv__status-dot" />
            <span class="iv__status-value">{{
              currentStatus
                ? `${currentStatus.emoji} ${currentStatus.label}`
                : "Statut"
            }}</span>
          </div>
          <button
            v-else
            type="button"
            class="iv__status-trigger"
            :data-tour="fixed ? undefined : 'intervention-status'"
            :class="{ 'iv__status-trigger--set': currentStatus }"
            :style="statusColor ? { '--status-color': statusColor } : undefined"
            :title="
              currentStatus
                ? `Statut : ${currentStatus.label}`
                : 'Choisir un statut'
            "
            aria-label="Afficher ou modifier le statut"
            @click="statusPickerOpen = true"
          >
            <span class="iv__status-dot" />
            <span class="iv__status-value">{{
              currentStatus
                ? `${currentStatus.emoji} ${currentStatus.label}`
                : "Statut"
            }}</span>
            <Icon name="lucide:chevron-down" size="12" />
          </button>
        </div>
      </div>
      <button
        v-if="!fixed && canManage"
        type="button"
        class="iv__x"
        data-tour="intervention-delete"
        :disabled="removing"
        aria-label="Supprimer"
        title="Supprimer"
        @click="remove"
      >
        <Icon name="lucide:x" size="12" />
      </button>
    </div>

    <StatusPicker
      v-if="statusPickerOpen && canManage"
      :model-value="slot.status ?? slot.location"
      @update:model-value="setStatus"
      @close="statusPickerOpen = false"
    />

    <div class="iv__drop" :data-tour="fixed ? undefined : 'intervention-drop'">
      <AgentTile
        v-for="a in assigned"
        :key="a.id"
        :agent="a"
        :agents="agents"
        tone="assigned"
        :draggable="canMoveTiles"
      />
      <div
        v-if="!assigned.length && !fixed"
        class="iv__hint iv__hint--unassigned"
      >
        À PRENDRE
      </div>
      <div v-else-if="!assigned.length && canMoveTiles" class="iv__hint">
        <Icon name="lucide:mouse-pointer-click" size="11" />
        Glissez votre tuile ici
      </div>
    </div>
  </div>
</template>

<style scoped>
.iv {
  /* Largeur = 1 tuile (96px) + marges internes + bordure gauche.
     Les interventions défilent donc horizontalement, comme sur la Sheet. */
  width: 106px;
  min-width: 106px;
  flex: 0 0 106px;
  display: flex;
  flex-direction: column;
  min-height: 0;
  height: 100%;
  background: var(--dp-panel);
  border: 1px solid var(--dp-line);
  border-left: 3px solid var(--dp-accent-line);
  transition:
    background 0.12s ease,
    border-color 0.12s ease;
}

/* Statut coloré dans Administration : bordure et fond teintés.
   « À prendre » et le survol d'un glisser-déposer restent prioritaires. */
.iv--colored {
  border-color: color-mix(in srgb, var(--status-color) 55%, var(--dp-line));
  border-left-color: var(--status-color);
  background: color-mix(in srgb, var(--status-color) 12%, var(--dp-panel));
}

.iv[data-drop-over="1"] {
  background: var(--dp-accent-soft);
  border-color: var(--dp-accent);
  border-left-color: var(--dp-accent);
}

.iv--unassigned {
  border-color: var(--dp-danger-line);
  border-left-color: var(--dp-danger);
}

.iv--unassigned .iv__label {
  color: var(--dp-danger);
}

.iv__bar {
  display: flex;
  flex-direction: column;
  align-items: stretch;
  gap: 4px;
  padding: 3px;
  border-bottom: 1px solid var(--dp-line);
  flex-shrink: 0;
}

.iv__controls {
  display: grid;
  gap: 4px;
}

.iv__status-popup {
  position: relative;
  width: 100%;
}

.iv__status-trigger {
  width: 100%;
  box-sizing: border-box;
  min-height: 27px;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 4px 6px;
  border: 1px solid var(--dp-line-strong);
  border-radius: 2px;
  background: var(--dp-panel-2);
  color: var(--dp-text-2);
  font-size: 10px;
  font-weight: 650;
  cursor: pointer;
  list-style: none;
}

.iv__status-trigger--readonly {
  cursor: default;
}

.iv__status-trigger::-webkit-details-marker {
  display: none;
}
.iv__status-trigger--set {
  border-color: var(--status-color);
  color: var(--dp-text);
  background: color-mix(in srgb, var(--status-color) 22%, var(--dp-panel-2));
}

.iv__status-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--status-color, var(--dp-text-dim));
  flex: 0 0 auto;
}

.iv__status-value {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-align: left;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.iv__label {
  min-height: 14px;
  font-size: 9.5px;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.06em;
  color: var(--dp-accent);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.iv__bar > :deep(*) {
  box-sizing: border-box;
  width: 100%;
  max-width: 100%;
}

.iv__x {
  position: absolute;
  top: 2px;
  right: 2px;
  width: 16px;
  height: 16px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  background: var(--dp-panel-3);
  border: 1px solid var(--dp-line);
  border-radius: 2px;
  color: var(--dp-text-dim);
  cursor: pointer;
  flex-shrink: 0;
  z-index: 1;
}

.iv {
  position: relative;
}

.iv--compact {
  flex-direction: column;
  min-height: 126px;
  height: auto;
}

.iv--compact .iv__bar {
  flex: 0 0 auto;
  gap: 2px;
  border-right: 0;
  border-bottom: 1px solid var(--dp-line);
}

.iv--compact .iv__label {
  min-height: 12px;
  padding-right: 14px;
}

.iv--compact .iv__controls :deep(.zp__input) {
  height: 27px;
  padding: 3px 6px;
  font-size: 12px;
}

.iv__x:hover {
  background: var(--dp-danger-soft);
  border-color: var(--dp-danger-line);
  color: var(--dp-danger);
}

.iv__drop {
  flex: 0 0 auto;
  height: auto;
  min-height: 64px;
  min-width: 0;
  overflow: visible;
  padding: 3px;
  display: flex;
  flex-direction: row;
  flex-wrap: wrap;
  align-content: flex-start;
  align-items: flex-start;
  justify-content: flex-start;
  gap: 3px;
}

/* Colonne étroite : les tuiles rétrécissent un peu pour rester 2 par ligne. */
.iv__drop > :deep(.at) {
  width: min(var(--at-width, 96px), calc((100% - 3px) / 2));
  flex: 0 0 auto;
}
.iv__drop > :deep(.at--compact) {
  --at-width: 84px;
}

.iv--compact .iv__drop {
  flex: 0 0 auto;
  height: auto;
  min-height: 64px;
  align-content: flex-start;
}

.iv__hint {
  flex: 1;
  width: 100%;
  height: 100%;
  box-sizing: border-box;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 4px;
  padding: 8px 4px;
  color: var(--dp-text-dim);
  font-size: 9px;
  font-style: italic;
  text-align: center;
}

.iv__hint--unassigned {
  flex: 1;
  width: 100%;
  height: 100%;
  box-sizing: border-box;
  background: var(--dp-danger-soft);
  border: 1px dashed var(--dp-danger-line);
  color: var(--dp-danger);
  font-size: 12px;
  font-weight: 800;
  letter-spacing: 0.08em;
}
</style>
