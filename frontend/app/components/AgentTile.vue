<script setup lang="ts">
import type { Agent } from '~/utils/agent'
import { agentTileParts } from '~/utils/agent'
import { computed } from 'vue'
import { useTileDetail } from '~/composables/useTileDetail'
import { useTouchDragSource } from '~/composables/useTouchDrag'

const props = withDefaults(
  defineProps<{
    agent: Agent
    agents?: Agent[]
    draggable?: boolean
    tone?: 'default' | 'assigned' | 'pool'
    compact?: boolean
    /** Double-clic : fenêtre « Détail » de l'employé (faux pour un simple aperçu). */
    detail?: boolean
    /** Kind du slot où se trouve l'agent (ex: "astreinte") pour afficher une icône d'état. */
    slotKind?: string
    assignmentCreatedAt?: string
    alertDelayMinutes?: number
    alertEnabled?: boolean
  }>(),
  {
    agents: () => [],
    draggable: false,
    tone: 'default',
    compact: false,
    detail: true,
    slotKind: undefined,
    assignmentCreatedAt: undefined,
    alertDelayMinutes: 15,
    alertEnabled: true,
  },
)

const tileDetail = useTileDetail()
const temporaryTile = useTemporaryTile()
// Droits du grade : déplacer les tuiles ; modifier une tuile temporaire.
const rights = useDispatchRights()
const canMoveTiles = rights.tiles
const canEditTemporary = rights.temporary

const now = ref(Date.now())
let astreinteTimer: ReturnType<typeof setInterval> | undefined

onMounted(() => {
  if (props.slotKind === 'astreinte' || props.slotKind === 'astreinte-fin') {
    astreinteTimer = setInterval(() => (now.value = Date.now()), 1000)
  }
})

onBeforeUnmount(() => {
  if (astreinteTimer !== undefined) clearInterval(astreinteTimer)
})

const alertPending = computed(
  () =>
    props.alertEnabled &&
    (props.slotKind === 'astreinte-fin' ||
      (props.slotKind === 'astreinte' && !props.agent.astreinte_validated)),
)

const alertExpired = computed(() => {
  if (!alertPending.value) return false
  const startedAt = Date.parse(props.assignmentCreatedAt ?? '')
  return (
    Number.isFinite(startedAt) &&
    now.value - startedAt >= props.alertDelayMinutes * 60_000
  )
})

const alertAriaLabel = computed(() => {
  const service =
    props.slotKind === 'astreinte-fin' ? 'Astreinte fin de service' : 'Astreinte'
  return alertExpired.value
    ? `${service} : délai d’alerte dépassé`
    : `${service} en attente`
})

function onDoubleClick() {
  if (!props.detail) return
  // Tuile temporaire : pas de fiche, son formulaire (nom, téléphone, emojis),
  // que le spectateur n'ouvre pas.
  if (props.agent.is_temporary) {
    if (canEditTemporary.value) temporaryTile.edit(props.agent)
  } else tileDetail.open(props.agent.id, props.slotKind)
}

const emit = defineEmits<{
  dragstart: []
}>()

const { gradeColor } = useGradeColors()
const shownGradeColor = computed(() =>
  gradeColor(props.agent.grade_name, props.agent.grade_color),
)

const gradeTextColor = computed(() => {
  const hex = shownGradeColor.value
  if (!hex || !/^#[0-9a-f]{6}$/i.test(hex)) return '#ffffff'

  const linearize = (index: number) => {
    const channel = parseInt(hex.slice(index, index + 2), 16) / 255
    return channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4
  }
  const luminance = linearize(1) * 0.2126 + linearize(3) * 0.7152 + linearize(5) * 0.0722

  return luminance > 0.179 ? '#111111' : '#ffffff'
})

/** Emojis du titulaire : au-delà, « +4 » sur la tuile, tous dans son détail. */
const MAX_VISIBLE_EMOJIS = 12
const shownName = computed(() => {
  const { name, emojis } = agentTileParts(props.agent, props.agents)
  const shown =
    emojis.length > MAX_VISIBLE_EMOJIS ? emojis.slice(0, MAX_VISIBLE_EMOJIS - 1) : emojis
  return { name, emojis: shown.join(''), more: emojis.length - shown.length }
})

const MAX_VISIBLE_COMPETENCIES = 11
const MAX_TOTAL_BEFORE_COLLAPSE = 12

const hiddenCompetencyCount = computed(() => {
  const total = props.agent.competencies.length
  if (total <= MAX_TOTAL_BEFORE_COLLAPSE) return 0
  return total - MAX_VISIBLE_COMPETENCIES
})

const competencyRows = computed(() => {
  const total = props.agent.competencies.length
  const visibleCount =
    total <= MAX_TOTAL_BEFORE_COLLAPSE ? total : MAX_VISIBLE_COMPETENCIES
  const visible = props.agent.competencies.slice(0, visibleCount)
  const rows: string[][] = []
  for (let index = 0; index < visible.length; index += 6) {
    rows.push(visible.slice(index, index + 6))
  }
  const more = hiddenCompetencyCount.value
  if (more > 0) {
    const last = rows[rows.length - 1]
    if (last) last.push(`+${more}`)
    else rows.push([`+${more}`])
  }
  return rows
})

/* Au doigt : glisser tactile (appui long), voir useTouchDrag. */
const tileRef = ref<HTMLElement | null>(null)
useTouchDragSource(tileRef, {
  enabled: () => props.draggable && canMoveTiles.value,
  employeeId: () => props.agent.id,
})
/** Le glisser natif ne sert qu'à la souris : au doigt, il entrerait en conflit. */
let lastPointerType = 'mouse'
function onPointerDown(e: PointerEvent) {
  lastPointerType = e.pointerType
}

function onDragStart(e: DragEvent) {
  if (lastPointerType !== 'mouse') {
    e.preventDefault()
    return
  }
  if (e.dataTransfer) {
    e.dataTransfer.effectAllowed = 'move'
    e.dataTransfer.setData(
      'application/json',
      JSON.stringify({ employeeId: props.agent.id }),
    )
    e.dataTransfer.setData('text/plain', String(props.agent.id))
  }
  emit('dragstart')
}
</script>

<template>
  <div
    ref="tileRef"
    class="at"
    :data-tour="agent.is_temporary ? 'agent-tile-temporary' : 'agent-tile'"
    :class="[
      `at--${tone}`,
      {
        'at--compact': compact,
        'at--graded': agent.grade_color,
        'at--temporary': agent.is_temporary,
        'at--readonly': !canMoveTiles,
      },
    ]"
    :style="
      shownGradeColor
        ? {
            '--at-grade-color': shownGradeColor,
            '--at-grade-text': gradeTextColor,
          }
        : undefined
    "
    :draggable="draggable && canMoveTiles"
    :title="
      !detail || (agent.is_temporary && !canEditTemporary)
        ? ''
        : agent.is_temporary
          ? 'Tuile temporaire : double-cliquez pour la modifier'
          : 'Double-cliquez pour voir les détails'
    "
    @pointerdown="onPointerDown"
    @dragstart="onDragStart"
    @dblclick="onDoubleClick"
  >
    <span v-if="agent.is_temporary" class="at__temp" aria-label="Tuile temporaire"
      >LSES</span
    >
    <span class="at__name"
      >{{ shownName.name }} {{ shownName.emojis
      }}<small v-if="shownName.more" class="at__name-more"
        >+{{ shownName.more }}</small
      ></span
    >
    <span
      v-if="alertPending"
      class="at__badge"
      :class="{
        'at__badge--astreinte': !alertExpired,
        'at__badge--astreinte-expired': alertExpired,
      }"
      :aria-label="alertAriaLabel"
    >
      <Icon
        :name="
          slotKind === 'astreinte-fin'
            ? 'lucide:moon-star'
            : alertExpired
              ? 'lucide:triangle-alert'
              : 'lucide:shield-alert'
        "
        size="10"
      />
    </span>
    <span class="at__skills">
      <span v-if="!competencyRows.length" class="at__skills-empty">·</span>
      <span
        v-for="(row, rowIndex) in competencyRows"
        :key="rowIndex"
        class="at__skills-row"
      >
        <span
          v-for="(competency, index) in row"
          :key="`${competency}-${index}`"
          :class="['at__skill', { 'at__skills-more': competency.startsWith('+') }]"
          >{{ competency }}</span
        >
      </span>
    </span>
    <span class="at__num">{{ agent.phone || '—' }}</span>
  </div>
</template>

<style scoped>
.at {
  position: relative;
  display: grid;
  grid-template-rows: repeat(3, auto);
  align-content: center;
  align-items: center;
  justify-items: center;
  gap: 0;
  width: 96px;
  min-height: 58px;
  flex: 0 0 96px;
  padding: 3px 4px;
  background: var(--dp-tile-bg);
  border: 1px solid var(--dp-tile-border);
  border-radius: 3px;
  font-variant-numeric: tabular-nums;
  user-select: none;
  -webkit-user-select: none;
  /* Appui long : pas de menu « copier / enregistrer » sur mobile. */
  -webkit-touch-callout: none;
}

/* Tuile attrapée au doigt : elle reste à sa place, en transparence. */
.at.touch-drag-source {
  opacity: 0.35;
}

.at--compact {
  width: 84px;
  min-height: 48px;
  flex-basis: 84px;
}

.at--pool {
  cursor: grab;
}

.at--assigned {
  cursor: grab;
}

.at--pool:active,
.at--assigned:active {
  cursor: grabbing;
}

.at.at--readonly {
  cursor: default;
}

.at--assigned {
  background: var(--dp-tile-bg-active);
  border-color: var(--dp-tile-border-active);
}

.at--graded {
  background: color-mix(in srgb, var(--at-grade-color) 20%, var(--dp-tile-bg));
  border-color: color-mix(in srgb, var(--at-grade-color) 45%, var(--dp-tile-border));
}

/* Tuile temporaire (renfort LSES…) : bord en pointillés et petite étiquette. */
.at--temporary {
  border-style: dashed;
  border-color: var(--dp-info-line);
  background: color-mix(in srgb, var(--dp-info) 10%, var(--dp-tile-bg));
}

.at__temp {
  position: absolute;
  top: 1px;
  left: 2px;
  padding: 0 3px;
  border-radius: 2px;
  color: var(--dp-info);
  background: var(--dp-info-soft);
  font-size: 7px;
  font-weight: 800;
  letter-spacing: 0.06em;
  line-height: 1.5;
}

.at__name {
  font-size: 10.5px;
  font-weight: 700;
  line-height: 1.15;
  color: var(--dp-text);
  width: 100%;
  min-width: 0;
  overflow-wrap: anywhere;
  text-align: center;
}

.at__name-more {
  color: var(--dp-text-2);
  font-size: 9px;
}

.at__skills {
  display: flex;
  flex-direction: column;
  align-items: center;
  font-size: 10px;
  line-height: 1.15;
  min-height: 12px;
  width: 100%;
  min-width: 0;
  color: inherit;
  text-align: center;
  filter: saturate(1.1);
}

.at__skill,
.at__skills-empty {
  flex: 0 0 calc(100% / 6);
  display: flex;
  align-items: center;
  justify-content: center;
  overflow-wrap: anywhere;
  text-align: center;
  line-height: 1;
}

.at__skills-more {
  color: #999999;
  font-weight: 700;
  font-size: 10px;
  line-height: 1;
}

.at__badge {
  position: absolute;
  top: 6px;
  right: 6px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 16px;
  height: 16px;
  border-radius: 4px;
  background: var(--dp-warn);
  color: #ffffff;
  font-size: 9px;
  font-weight: 700;
  z-index: 2;
}

.at__badge--astreinte {
  background: var(--dp-warn);
}

.at__badge--astreinte-expired {
  background: var(--dp-danger);
  animation: at-astreinte-alert 1.2s ease-in-out infinite;
}

@keyframes at-astreinte-alert {
  0%,
  100% {
    opacity: 1;
  }
  50% {
    opacity: 0.45;
  }
}

.at__badge--astreinte-validated {
  background: var(--dp-success);
}

.at__skills-row {
  display: flex;
  justify-content: center;
  width: 100%;
}

.at__skills-empty {
  flex: none;
}

.at__num {
  font-family: ui-monospace, 'SFMono-Regular', monospace;
  font-size: 9.5px;
  font-weight: 600;
  line-height: 1.15;
  color: var(--dp-lift);
  text-align: center;
  width: 100%;
  min-width: 0;
  overflow-wrap: anywhere;
}

.at__x {
  position: absolute;
  top: 1px;
  right: 1px;
  width: 13px;
  height: 13px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  background: var(--dp-tile-bg);
  border: none;
  border-radius: 2px;
  color: var(--dp-text-dim);
  opacity: 0;
  cursor: pointer;
  transition:
    opacity 0.12s ease,
    color 0.12s ease;
}

.at:hover .at__x {
  opacity: 1;
}

.at__x:hover {
  color: var(--dp-danger);
}
</style>
