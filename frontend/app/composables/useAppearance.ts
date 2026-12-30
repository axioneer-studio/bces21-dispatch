import {
  BUILT_IN_PRESETS,
  DEFAULT_PRESET_ID,
  MAX_CUSTOM_PRESETS,
  MAX_PRESET_NAME_LENGTH,
  presetColorScheme,
  presetVariables,
  readStoredAppearance,
  withVision,
  writeAppliedAppearance,
  writeStoredAppearance,
  type AppearanceColors,
  type AppearancePreset,
  type AppearanceStates,
  type ColorVision,
} from '~/utils/appearance'

interface AppearanceState {
  /** Compte dont les presets sont chargés ; null tant que la session n'est pas connue. */
  userId: number | null
  activeId: string
  /** Mode daltonien, appliqué par-dessus le preset actif. */
  vision: ColorVision
  presets: AppearancePreset[]
}

/** Toutes les variables qu'un preset peut poser, pour les retirer d'un coup. */
const VARIABLE_KEYS = Object.keys(
  presetVariables({
    id: 'toutes',
    name: 'toutes',
    colors: BUILT_IN_PRESETS[0]!.colors,
    states: { danger: '#000000', warn: '#000000', info: '#000000' },
  }),
)

function newPresetId(): string {
  const random =
    globalThis.crypto?.randomUUID?.() ??
    `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`
  return `perso-${random}`
}

function paint(preset: AppearancePreset | null) {
  if (!import.meta.client) return
  const root = document.documentElement
  for (const key of VARIABLE_KEYS) root.style.removeProperty(key)
  root.style.removeProperty('color-scheme')
  root.removeAttribute('data-appearance')
  root.removeAttribute('data-scheme')
  if (!preset || preset.id === DEFAULT_PRESET_ID) return
  for (const [key, value] of Object.entries(presetVariables(preset)))
    root.style.setProperty(key, value)
  const scheme = presetColorScheme(preset)
  root.style.colorScheme = scheme
  root.setAttribute('data-scheme', scheme)
  root.setAttribute('data-appearance', preset.id)
}

/**
 * Presets d'apparence de la personne connectée, gardés dans ce navigateur et
 * rangés par compte : deux comptes sur le même navigateur ont chacun les leurs.
 */
export function useAppearance() {
  const state = useState<AppearanceState>('appearance', () => ({
    userId: null,
    activeId: DEFAULT_PRESET_ID,
    vision: 'none',
    presets: [],
  }))

  const presets = computed<AppearancePreset[]>(() => [
    ...BUILT_IN_PRESETS,
    ...state.value.presets,
  ])
  const activePreset = computed<AppearancePreset>(
    () =>
      presets.value.find((preset) => preset.id === state.value.activeId) ??
      BUILT_IN_PRESETS[0]!,
  )
  const vision = computed(() => state.value.vision)
  const customPresets = computed(() => state.value.presets)
  const canCreate = computed(() => state.value.presets.length < MAX_CUSTOM_PRESETS)

  function applyActive() {
    const preset = withVision(activePreset.value, state.value.vision)
    paint(preset)
    const userId = state.value.userId
    writeAppliedAppearance(
      userId === null || preset.id === DEFAULT_PRESET_ID
        ? null
        : {
            userId,
            id: preset.id,
            variables: presetVariables(preset),
            colorScheme: presetColorScheme(preset),
          },
    )
  }

  /** Faux si le navigateur a refusé l'enregistrement (le changement vaut jusqu'au rechargement). */
  function persist(): boolean {
    const userId = state.value.userId
    applyActive()
    if (userId === null) return false
    return writeStoredAppearance(userId, {
      activeId: state.value.activeId,
      vision: state.value.vision,
      presets: state.value.presets,
    })
  }

  function loadForUser(userId: number) {
    state.value = { userId, ...readStoredAppearance(userId) }
    applyActive()
  }

  /** Déconnexion ou session absente : apparence d'origine, plus rien de relu au prochain chargement. */
  function clear() {
    state.value = {
      userId: null,
      activeId: DEFAULT_PRESET_ID,
      vision: 'none',
      presets: [],
    }
    paint(null)
    writeAppliedAppearance(null)
  }

  function activate(id: string): boolean {
    if (!presets.value.some((preset) => preset.id === id)) return false
    state.value = { ...state.value, activeId: id }
    return persist()
  }

  function setVision(value: ColorVision): boolean {
    state.value = { ...state.value, vision: value }
    return persist()
  }

  /** Crée (sans `id`) ou met à jour un preset personnel ; renvoie son id, ou null s'il n'y a plus de place. */
  function savePreset(
    draft: {
      id?: string
      name: string
      colors: AppearanceColors
      states?: AppearanceStates
    },
    options: { activate?: boolean } = {},
  ): { id: string; stored: boolean } | null {
    const name = draft.name.trim().slice(0, MAX_PRESET_NAME_LENGTH)
    const existing = draft.id
      ? state.value.presets.find((preset) => preset.id === draft.id)
      : undefined
    if (!existing && !canCreate.value) return null
    const preset: AppearancePreset = {
      id: existing?.id ?? newPresetId(),
      name,
      colors: { ...draft.colors },
      ...(draft.states ? { states: { ...draft.states } } : {}),
    }
    const list = existing
      ? state.value.presets.map((item) => (item.id === preset.id ? preset : item))
      : [...state.value.presets, preset]
    state.value = {
      ...state.value,
      presets: list,
      activeId: options.activate ? preset.id : state.value.activeId,
    }
    return { id: preset.id, stored: persist() }
  }

  function removePreset(id: string): boolean {
    const activeId =
      state.value.activeId === id ? DEFAULT_PRESET_ID : state.value.activeId
    state.value = {
      ...state.value,
      activeId,
      presets: state.value.presets.filter((preset) => preset.id !== id),
    }
    return persist()
  }

  /** Aperçu en direct pendant l'édition, sans rien enregistrer. */
  function preview(preset: AppearancePreset) {
    paint(withVision(preset, state.value.vision))
  }

  function endPreview() {
    paint(withVision(activePreset.value, state.value.vision))
  }

  return {
    presets,
    customPresets,
    activePreset,
    vision,
    canCreate,
    loadForUser,
    clear,
    activate,
    setVision,
    savePreset,
    removePreset,
    preview,
    endPreview,
  }
}
