<script setup lang="ts">
import ConfirmDialog from '~/components/ConfirmDialog.vue'
import {
  BUILT_IN_PRESETS,
  COLOR_FIELDS,
  COLOR_VISIONS,
  DEFAULT_STATES,
  MAX_CUSTOM_PRESETS,
  MAX_PRESET_NAME_LENGTH,
  contrastRatio,
  isHexColor,
  withVision,
  type AppearanceColors,
  type AppearancePreset,
  type AppearanceStates,
  type ColorVision,
} from '~/utils/appearance'

const visible = defineModel<boolean>('visible', { default: false })

const appearance = useAppearance()
const toast = useAppToast()

const panel = ref<HTMLElement | null>(null)
const mode = ref<'list' | 'edit'>('list')
const error = ref('')

interface Draft {
  id?: string
  name: string
  colors: AppearanceColors
  states?: AppearanceStates
  /** Preset dont les couleurs d'état sont reprises (copie d'un preset fourni). */
  statesFrom?: string
}

const draft = reactive<Draft>({
  name: '',
  colors: { ...BUILT_IN_PRESETS[0]!.colors },
})
/** Saisie hexadécimale en cours, champ par champ (valide ou non). */
const hexText = reactive<Record<keyof AppearanceColors, string>>({
  ...BUILT_IN_PRESETS[0]!.colors,
})

const descriptions = new Map(
  BUILT_IN_PRESETS.map((preset) => [preset.id, preset.description]),
)
const builtInIds = new Set(BUILT_IN_PRESETS.map((preset) => preset.id))

const isBuiltIn = (preset: AppearancePreset) => builtInIds.has(preset.id)
const statesOf = (preset: { states?: AppearanceStates }) =>
  preset.states ?? DEFAULT_STATES

/** Les presets avec le mode daltonien appliqué : les vignettes montrent le vrai rendu. */
const cards = computed(() =>
  appearance.presets.value.map((preset) => ({
    preset,
    shown: withVision(preset, appearance.vision.value),
  })),
)
const activeVision = computed(() =>
  COLOR_VISIONS.find(({ value }) => value === appearance.vision.value)!,
)

function setVision(value: ColorVision) {
  if (!appearance.setVision(value)) warnNotStored()
}

const title = computed(() => {
  if (mode.value === 'list') return 'Apparence'
  return draft.id ? `Modifier « ${draft.name || 'preset'} »` : 'Nouveau preset'
})

const textContrast = computed(() =>
  Math.min(
    contrastRatio(draft.colors.text, draft.colors.background),
    contrastRatio(draft.colors.text, draft.colors.panel),
  ),
)

function fillDraft(source: Draft) {
  draft.id = source.id
  draft.name = source.name
  draft.colors = { ...source.colors }
  draft.states = source.states ? { ...source.states } : undefined
  draft.statesFrom = source.statesFrom
  Object.assign(hexText, draft.colors)
  error.value = ''
}

function uniqueName(base: string): string {
  const taken = new Set(
    appearance.presets.value.map((preset) => preset.name.toLocaleLowerCase('fr')),
  )
  for (let index = 1; ; index += 1) {
    const name = (index === 1 ? base : `${base} ${index}`).slice(
      0,
      MAX_PRESET_NAME_LENGTH,
    )
    if (!taken.has(name.toLocaleLowerCase('fr'))) return name
  }
}

/** Nouveau preset, ou copie d'un preset existant (ses couleurs d'état comprises). */
function startCopy(preset: AppearancePreset) {
  fillDraft({
    name: uniqueName(`${preset.name} (copie)`),
    colors: preset.colors,
    states: preset.states,
    statesFrom: preset.states ? preset.name : undefined,
  })
  mode.value = 'edit'
}

function startEdit(preset: AppearancePreset) {
  fillDraft({ ...preset, statesFrom: preset.states ? "son preset d'origine" : undefined })
  mode.value = 'edit'
}

function backToList() {
  appearance.endPreview()
  mode.value = 'list'
  error.value = ''
}

function close() {
  appearance.endPreview()
  visible.value = false
}

function onHexInput(key: keyof AppearanceColors, value: string) {
  const text = value.trim()
  const normalized = text.startsWith('#') ? text : `#${text}`
  hexText[key] = value
  if (isHexColor(normalized)) draft.colors[key] = normalized.toLowerCase()
}

function onColorInput(key: keyof AppearanceColors, value: string) {
  draft.colors[key] = value.toLowerCase()
  hexText[key] = draft.colors[key]
}

// Aperçu en direct sur toute la page pendant l'édition.
watch(
  () => [mode.value, JSON.stringify(draft.colors), JSON.stringify(draft.states)],
  () => {
    if (!visible.value || mode.value !== 'edit') return
    appearance.preview({
      id: draft.id ?? 'apercu',
      name: draft.name,
      colors: { ...draft.colors },
      states: draft.states,
    })
  },
)

function save(activate: boolean) {
  const name = draft.name.trim()
  if (!name) {
    error.value = 'Donnez un nom au preset.'
    return
  }
  const lower = name.toLocaleLowerCase('fr')
  if (
    appearance.presets.value.some(
      (preset) => preset.id !== draft.id && preset.name.toLocaleLowerCase('fr') === lower,
    )
  ) {
    error.value = 'Un preset porte déjà ce nom.'
    return
  }
  const invalid = COLOR_FIELDS.find(
    ({ key }) =>
      !isHexColor(hexText[key].startsWith('#') ? hexText[key] : `#${hexText[key]}`),
  )
  if (invalid) {
    error.value = `Couleur « ${invalid.label} » invalide : format #rrvvbb attendu.`
    return
  }
  const result = appearance.savePreset(
    { id: draft.id, name, colors: draft.colors, states: draft.states },
    { activate },
  )
  if (!result) {
    error.value = `Limite de ${MAX_CUSTOM_PRESETS} presets atteinte : supprimez-en un d'abord.`
    return
  }
  if (!result.stored) warnNotStored()
  mode.value = 'list'
  error.value = ''
  appearance.endPreview()
}

function activate(preset: AppearancePreset) {
  if (!appearance.activate(preset.id)) warnNotStored()
}

function warnNotStored() {
  toast.warning(
    "Le navigateur refuse l'enregistrement : l'apparence ne vaut que jusqu'au rechargement de la page.",
  )
}

// --- Suppression ---

// ConfirmDialog signale sa fermeture avant la confirmation : le preset visé
// reste donc gardé à part jusqu'à la réponse.
const pendingDelete = ref<AppearancePreset | null>(null)
const confirmDeleteVisible = ref(false)

function askDelete(preset: AppearancePreset) {
  pendingDelete.value = preset
  confirmDeleteVisible.value = true
}

function confirmDelete() {
  const preset = pendingDelete.value
  pendingDelete.value = null
  if (preset && !appearance.removePreset(preset.id)) warnNotStored()
}

function cancelDelete() {
  confirmDeleteVisible.value = false
  pendingDelete.value = null
}

/** Échap pendant la confirmation ne ferme que la confirmation. */
function onEscape() {
  if (confirmDeleteVisible.value) cancelDelete()
  else close()
}

watch(visible, async (isVisible) => {
  if (!isVisible) return
  mode.value = 'list'
  error.value = ''
  await nextTick()
  panel.value?.focus()
})

watch(mode, async () => {
  await nextTick()
  panel.value?.focus()
})

onBeforeUnmount(() => {
  if (visible.value) appearance.endPreview()
})
</script>

<template>
  <Teleport to="body">
    <div
      v-if="visible"
      class="appearance-overlay"
      @click.self="close"
      @keydown.esc.stop="onEscape"
    >
      <section
        ref="panel"
        class="appearance-panel"
        role="dialog"
        aria-modal="true"
        aria-labelledby="appearance-title"
        tabindex="-1"
      >
        <header class="appearance-header">
          <div class="appearance-header__start">
            <div class="appearance-header__icon" aria-hidden="true">
              <Icon name="lucide:palette" size="18" />
            </div>
            <div class="appearance-header__info">
              <h2 id="appearance-title">{{ title }}</h2>
              <p>
                {{
                  mode === 'list'
                    ? 'Vos couleurs, sur ce navigateur : les autres utilisateurs gardent les leurs.'
                    : "Aperçu en direct sur la page. Rien n'est gardé avant d'enregistrer."
                }}
              </p>
            </div>
          </div>
          <button
            type="button"
            class="appearance-close"
            aria-label="Fermer"
            @click="close"
          >
            <Icon name="lucide:x" size="16" />
          </button>
        </header>

        <div v-if="mode === 'list'" class="appearance-body">
          <fieldset class="appearance-vision">
            <legend>Mode daltonien</legend>
            <div class="appearance-vision__options">
              <label
                v-for="option in COLOR_VISIONS"
                :key="option.value"
                class="appearance-vision__option"
              >
                <input
                  type="radio"
                  name="appearance-vision"
                  :value="option.value"
                  :checked="option.value === appearance.vision.value"
                  aria-describedby="appearance-vision-hint"
                  @change="setVision(option.value)"
                />
                {{ option.label }}
                <small>{{ option.hint }}</small>
              </label>
            </div>
            <p id="appearance-vision-hint">
              <template v-if="activeVision.value !== 'none'">
                {{ activeVision.explanation }}<br />
              </template>
              {{ activeVision.description }}
            </p>
          </fieldset>

          <h3 class="appearance-subtitle">Apparence</h3>
          <ul class="appearance-list">
            <li
              v-for="{ preset, shown } in cards"
              :key="preset.id"
              class="appearance-card"
              :class="{
                'appearance-card--active': preset.id === appearance.activePreset.value.id,
              }"
            >
              <div
                class="appearance-preview"
                :style="{
                  background: shown.colors.background,
                  borderColor: shown.colors.line,
                }"
                aria-hidden="true"
              >
                <span
                  class="appearance-preview__panel"
                  :style="{
                    background: shown.colors.panel,
                    borderColor: shown.colors.line,
                  }"
                >
                  <span
                    class="appearance-preview__text"
                    :style="{ background: shown.colors.text }"
                  />
                  <span
                    class="appearance-preview__accent"
                    :style="{ background: shown.colors.accent }"
                  />
                </span>
                <span class="appearance-preview__states">
                  <span :style="{ background: shown.colors.accent }" />
                  <span :style="{ background: statesOf(shown).danger }" />
                  <span :style="{ background: statesOf(shown).warn }" />
                  <span :style="{ background: statesOf(shown).info }" />
                </span>
              </div>

              <div class="appearance-card__info">
                <strong>
                  {{ preset.name }}
                  <span
                    v-if="preset.id === appearance.activePreset.value.id"
                    class="appearance-card__badge"
                    >Actif</span
                  >
                </strong>
                <small>{{ descriptions.get(preset.id) ?? 'Preset personnel.' }}</small>
              </div>

              <div class="appearance-card__actions">
                <button
                  v-if="preset.id !== appearance.activePreset.value.id"
                  type="button"
                  class="appearance-button appearance-button--primary"
                  @click="activate(preset)"
                >
                  Activer
                </button>
                <button
                  v-if="appearance.canCreate.value"
                  type="button"
                  class="appearance-icon-button"
                  :aria-label="`Dupliquer « ${preset.name} »`"
                  :title="`Dupliquer « ${preset.name} »`"
                  @click="startCopy(preset)"
                >
                  <Icon name="lucide:copy" size="15" />
                </button>
                <template v-if="!isBuiltIn(preset)">
                  <button
                    type="button"
                    class="appearance-icon-button"
                    :aria-label="`Modifier « ${preset.name} »`"
                    :title="`Modifier « ${preset.name} »`"
                    @click="startEdit(preset)"
                  >
                    <Icon name="lucide:pencil" size="15" />
                  </button>
                  <button
                    type="button"
                    class="appearance-icon-button appearance-icon-button--danger"
                    :aria-label="`Supprimer « ${preset.name} »`"
                    :title="`Supprimer « ${preset.name} »`"
                    @click="askDelete(preset)"
                  >
                    <Icon name="lucide:trash-2" size="15" />
                  </button>
                </template>
              </div>
            </li>
          </ul>
          <p v-if="!appearance.canCreate.value" class="appearance-note">
            Limite de {{ MAX_CUSTOM_PRESETS }} presets personnels atteinte : supprimez-en
            un pour en créer un autre.
          </p>
        </div>

        <form
          v-else
          id="appearance-form"
          class="appearance-body appearance-form"
          novalidate
          @submit.prevent="save(true)"
        >
          <label class="appearance-name">
            <span>Nom</span>
            <input
              v-model="draft.name"
              type="text"
              :maxlength="MAX_PRESET_NAME_LENGTH"
              autocomplete="off"
            />
          </label>

          <div class="appearance-fields">
            <label
              v-for="field in COLOR_FIELDS"
              :key="field.key"
              class="appearance-field"
            >
              <span class="appearance-field__label">
                {{ field.label }}
                <small>{{ field.hint }}</small>
              </span>
              <ColorField
                :model-value="draft.colors[field.key]"
                :label="field.label"
                @update:model-value="$event && onColorInput(field.key, $event)"
              />
              <input
                type="text"
                class="appearance-field__hex"
                :value="hexText[field.key]"
                maxlength="7"
                spellcheck="false"
                autocomplete="off"
                :aria-label="`${field.label} : code hexadécimal`"
                @input="onHexInput(field.key, ($event.target as HTMLInputElement).value)"
              />
            </label>
          </div>

          <p v-if="appearance.vision.value !== 'none'" class="appearance-note">
            Mode daltonien {{ activeVision.label }} actif : il remplace l'accent et les
            couleurs d'état de ce preset.
          </p>
          <p v-else-if="draft.states" class="appearance-note">
            <span class="appearance-note__dots" aria-hidden="true">
              <span :style="{ background: draft.states.danger }" />
              <span :style="{ background: draft.states.warn }" />
              <span :style="{ background: draft.states.info }" />
            </span>
            Couleurs d'état (fermé, alerte, info) reprises de
            {{
              draft.statesFrom?.startsWith('son ')
                ? draft.statesFrom
                : `« ${draft.statesFrom} »`
            }}.
          </p>
          <p v-if="textContrast < 4.5" class="appearance-warning" role="status">
            <Icon name="lucide:eye-off" size="14" />
            Texte peu lisible : contraste de
            {{ textContrast.toFixed(1).replace('.', ',') }}:1 avec le fond ou les
            panneaux, 4,5:1 conseillé.
          </p>
          <p v-if="error" class="appearance-error" role="alert">
            {{ error }}
          </p>
        </form>

        <footer class="appearance-footer">
          <template v-if="mode === 'list'">
            <button
              v-if="appearance.canCreate.value"
              type="button"
              class="appearance-button"
              @click="startCopy(appearance.activePreset.value)"
            >
              <Icon name="lucide:plus" size="15" /> Nouveau preset
            </button>
            <button
              type="button"
              class="appearance-button appearance-button--ghost"
              @click="close"
            >
              Fermer
            </button>
          </template>
          <template v-else>
            <button
              type="button"
              class="appearance-button appearance-button--ghost"
              @click="backToList"
            >
              Annuler
            </button>
            <button type="button" class="appearance-button" @click="save(false)">
              Enregistrer
            </button>
            <button
              type="submit"
              form="appearance-form"
              class="appearance-button appearance-button--primary"
            >
              Enregistrer et activer
            </button>
          </template>
        </footer>
      </section>
    </div>

    <ConfirmDialog
      v-model:visible="confirmDeleteVisible"
      title="Supprimer ce preset ?"
      :message="`« ${pendingDelete?.name ?? ''} » sera supprimé de ce navigateur.${
        pendingDelete?.id === appearance.activePreset.value.id
          ? ' L’apparence BCES d’origine reprendra.'
          : ''
      }`"
      confirm-label="Supprimer"
      cancel-label="Annuler"
      danger
      @confirm="confirmDelete"
      @cancel="cancelDelete"
    />
  </Teleport>
</template>

<style scoped>
.appearance-overlay {
  position: fixed;
  inset: 0;
  z-index: 1000;
  display: grid;
  place-items: center;
  padding: 24px;
  background: rgba(5, 8, 11, 0.72);
  backdrop-filter: blur(8px);
}

.appearance-panel {
  display: flex;
  flex-direction: column;
  width: min(640px, 100%);
  max-height: min(760px, 92vh);
  border: 1px solid var(--dp-line-strong);
  border-radius: 16px;
  overflow: hidden;
  background: var(--dp-panel);
  box-shadow: 0 24px 80px rgba(0, 0, 0, 0.55);
}

.appearance-panel:focus {
  outline: none;
}

.appearance-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 18px 22px;
  border-bottom: 1px solid var(--dp-line);
  background: var(--dp-panel-2);
}

.appearance-header__start {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
}

.appearance-header__icon {
  display: grid;
  place-items: center;
  flex-shrink: 0;
  width: 40px;
  height: 40px;
  border: 1px solid var(--dp-accent-line);
  border-radius: 10px;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}

.appearance-header__info {
  min-width: 0;
}

.appearance-header h2 {
  margin: 0;
  overflow: hidden;
  color: var(--dp-text);
  font-size: 17px;
  font-weight: 700;
  letter-spacing: -0.02em;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.appearance-header p {
  margin: 3px 0 0;
  color: var(--dp-text-2);
  font-size: 12px;
  line-height: 1.4;
}

.appearance-close {
  display: grid;
  place-items: center;
  flex-shrink: 0;
  width: 34px;
  height: 34px;
  border: 1px solid var(--dp-line);
  border-radius: 8px;
  color: var(--dp-text-2);
  background: transparent;
  cursor: pointer;
}

.appearance-close:hover {
  border-color: var(--dp-line-strong);
  color: var(--dp-text);
  background: var(--dp-panel-3);
}

.appearance-body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 16px 22px;
}

.appearance-vision {
  margin: 0 0 18px;
  padding: 0;
  border: 0;
}

.appearance-vision legend,
.appearance-subtitle {
  margin: 0 0 8px;
  padding: 0;
  color: var(--dp-text);
  font-size: 13px;
  font-weight: 700;
}

.appearance-vision__options {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 4px;
  padding: 4px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-bg);
}

.appearance-vision__option {
  position: relative;
  display: grid;
  place-content: center;
  justify-items: center;
  gap: 2px;
  min-height: 46px;
  text-align: center;
  border: 1px solid transparent;
  border-radius: 8px;
  color: var(--dp-text-2);
  font-size: 12px;
  font-weight: 650;
  cursor: pointer;
}

.appearance-vision__option small {
  color: var(--dp-text-2);
  font-size: 10px;
  font-weight: 500;
}

.appearance-vision__option:hover {
  color: var(--dp-text);
}

.appearance-vision__option:has(input:checked) {
  border-color: var(--dp-accent-line);
  color: var(--dp-text);
  background: var(--dp-accent-soft);
}

.appearance-vision__option:has(input:focus-visible) {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}

.appearance-vision__option input {
  position: absolute;
  inset: 0;
  margin: 0;
  opacity: 0;
  cursor: pointer;
}

.appearance-vision p {
  margin: 8px 0 0;
  color: var(--dp-text-2);
  font-size: 11px;
  line-height: 1.4;
}

.appearance-list {
  display: grid;
  gap: 8px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.appearance-card {
  display: flex;
  align-items: center;
  gap: 14px;
  padding: 10px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
}

.appearance-card--active {
  border-color: var(--dp-accent-line);
  background: var(--dp-accent-soft);
}

.appearance-preview {
  position: relative;
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  flex-shrink: 0;
  width: 84px;
  height: 56px;
  padding: 6px;
  border: 1px solid;
  border-radius: 8px;
}

.appearance-preview__panel {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  padding: 5px 6px;
  border: 1px solid;
  border-radius: 4px;
}

.appearance-preview__text {
  width: 30px;
  height: 4px;
  border-radius: 2px;
}

.appearance-preview__accent {
  width: 14px;
  height: 8px;
  border-radius: 3px;
}

.appearance-preview__states,
.appearance-note__dots {
  display: flex;
  gap: 4px;
}

.appearance-preview__states span,
.appearance-note__dots span {
  width: 10px;
  height: 10px;
  border-radius: 50%;
}

.appearance-card__info {
  display: grid;
  flex: 1;
  gap: 3px;
  min-width: 0;
}

.appearance-card__info strong {
  display: flex;
  align-items: center;
  gap: 8px;
  color: var(--dp-text);
  font-size: 13px;
  font-weight: 700;
}

.appearance-card__info small {
  color: var(--dp-text-2);
  font-size: 11px;
  line-height: 1.4;
}

.appearance-card__badge {
  padding: 1px 7px;
  border: 1px solid var(--dp-accent-line);
  border-radius: 999px;
  color: var(--dp-accent);
  font-size: 10px;
  font-weight: 700;
}

.appearance-card__actions {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-shrink: 0;
}

.appearance-button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: 36px;
  padding: 0 14px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 12px;
  font-weight: 650;
  white-space: nowrap;
  cursor: pointer;
  transition:
    border-color 0.15s ease,
    background 0.15s ease;
}

.appearance-button:hover {
  border-color: var(--dp-line-strong);
  background: var(--dp-panel-3);
}

.appearance-button--ghost {
  color: var(--dp-text-2);
  background: transparent;
}

.appearance-button--primary {
  border-color: transparent;
  color: color-mix(in srgb, var(--dp-accent) 15%, var(--dp-on-accent));
  background: var(--dp-accent);
}

.appearance-button--primary:hover {
  border-color: transparent;
  background: var(--dp-accent);
  filter: brightness(1.08);
}

.appearance-icon-button {
  display: grid;
  place-items: center;
  width: 34px;
  height: 34px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  color: var(--dp-text-2);
  background: transparent;
  cursor: pointer;
}

.appearance-icon-button:hover {
  border-color: var(--dp-line-strong);
  color: var(--dp-text);
  background: var(--dp-panel-3);
}

.appearance-icon-button--danger:hover {
  border-color: var(--dp-danger-line);
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}

.appearance-button:focus-visible,
.appearance-icon-button:focus-visible,
.appearance-close:focus-visible,
.appearance-form input:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}

.appearance-form {
  display: grid;
  align-content: start;
  gap: 14px;
}

.appearance-name {
  display: grid;
  gap: 6px;
  color: var(--dp-text-2);
  font-size: 12px;
  font-weight: 650;
}

.appearance-name input,
.appearance-field__hex {
  min-height: 36px;
  padding: 0 10px;
  border: 1px solid var(--dp-line);
  border-radius: 8px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 13px;
}

.appearance-fields {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}

.appearance-field {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 36px 84px;
  align-items: center;
  gap: 8px;
  padding: 8px 10px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  background: var(--dp-panel-2);
}

.appearance-field__label {
  display: grid;
  gap: 2px;
  min-width: 0;
  color: var(--dp-text);
  font-size: 12px;
  font-weight: 650;
}

.appearance-field__label small {
  overflow: hidden;
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 500;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.appearance-field__hex {
  width: 100%;
  font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  font-size: 12px;
  text-transform: lowercase;
}

.appearance-note,
.appearance-warning,
.appearance-error {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0;
  padding: 8px 10px;
  border-radius: 8px;
  font-size: 12px;
  line-height: 1.4;
}

.appearance-list + .appearance-note {
  margin-top: 10px;
}

.appearance-note {
  border: 1px solid var(--dp-line);
  color: var(--dp-text-2);
  background: var(--dp-panel-2);
}

.appearance-warning {
  border: 1px solid var(--dp-warn-line);
  color: var(--dp-text);
  background: var(--dp-warn-soft);
}

.appearance-error {
  border: 1px solid var(--dp-danger-line);
  color: var(--dp-text);
  background: var(--dp-danger-soft);
}

.appearance-footer {
  display: flex;
  justify-content: flex-end;
  flex-wrap: wrap;
  gap: 8px;
  padding: 14px 22px;
  border-top: 1px solid var(--dp-line);
  background: var(--dp-panel-2);
}

@media (max-width: 640px) {
  .appearance-overlay {
    padding: 12px;
  }

  .appearance-card {
    flex-wrap: wrap;
  }

  .appearance-card__info {
    flex-basis: calc(100% - 98px);
  }

  .appearance-card__actions {
    justify-content: flex-end;
    width: 100%;
  }

  .appearance-fields {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
