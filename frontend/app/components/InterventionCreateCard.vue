<script setup lang="ts">
import {
  droppedEmployeeId,
  leftDropZone,
  useTouchDropZone,
} from '~/composables/useTouchDrag'

/** « Créer » : un clic ouvre une intervention vide, une tuile lâchée dessus y est mise. */
const props = defineProps<{ disabled: boolean; droppable: boolean }>()
const emit = defineEmits<{ create: []; 'employee-drop': [employeeId: number] }>()

const dropOver = ref(false)
const canDrop = computed(() => props.droppable && !props.disabled)

function onDragOver(e: DragEvent) {
  if (!canDrop.value) return
  e.preventDefault()
  if (e.dataTransfer) e.dataTransfer.dropEffect = 'move'
  dropOver.value = true
}

function onDragLeave(e: DragEvent) {
  if (leftDropZone(e)) dropOver.value = false
}

function onDrop(e: DragEvent) {
  dropOver.value = false
  if (!canDrop.value) return
  e.preventDefault()
  e.stopPropagation()
  const employeeId = droppedEmployeeId(e)
  if (employeeId !== null) emit('employee-drop', employeeId)
}

/* Au doigt : même dépôt que le glisser natif, voir useTouchDrag. */
const dropRef = ref<HTMLElement | null>(null)
useTouchDropZone(dropRef, {
  onOver: (over) => (dropOver.value = over && canDrop.value),
  onDrop: (employeeId) => {
    if (canDrop.value) emit('employee-drop', employeeId)
  },
})
</script>

<template>
  <button
    ref="dropRef"
    type="button"
    :disabled="disabled"
    :data-drop-over="dropOver ? '1' : '0'"
    :title="
      droppable
        ? 'Créer une intervention (ou glisser quelqu’un ici)'
        : 'Créer une intervention'
    "
    @click="emit('create')"
    @dragover="onDragOver"
    @dragleave="onDragLeave"
    @drop="onDrop"
  >
    <Icon name="lucide:plus" size="16" />
    <span>{{ dropOver ? 'Créer avec cette personne' : 'Créer' }}</span>
  </button>
</template>

<style scoped>
/* L'icône et le texte changent pendant le survol : ils ne captent pas la souris. */
button > * {
  pointer-events: none;
}
</style>
