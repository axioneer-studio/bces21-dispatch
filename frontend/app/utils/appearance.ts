/**
 * Presets d'apparence : chacun redéfinit, pour la personne connectée et sur ce
 * navigateur seulement, les variables `--dp-*` de assets/css/dispatch.css.
 * Un preset ne fixe que quelques couleurs de base ; les nuances (panneaux,
 * textes secondaires, bordures fortes, tuiles) en sont calculées ici, les
 * teintes transparentes (`-soft`, `-line`) par dispatch.css.
 */

export interface AppearanceColors {
  /** Accent : boutons d'action et états actifs (ouvert, en service…). */
  accent: string
  background: string
  panel: string
  text: string
  line: string
}

/** Couleurs d'état : changées par certains presets fournis et par le mode daltonien. */
export interface AppearanceStates {
  danger: string
  warn: string
  info: string
}

export interface AppearancePreset {
  id: string
  name: string
  colors: AppearanceColors
  /** Absent : les couleurs d'état d'origine. */
  states?: AppearanceStates
}

export interface BuiltInPreset extends AppearancePreset {
  description: string
}

export const COLOR_FIELDS: ReadonlyArray<{
  key: keyof AppearanceColors
  label: string
  hint: string
}> = [
  { key: 'accent', label: 'Accent', hint: "Boutons d'action et états actifs" },
  { key: 'background', label: 'Fond', hint: 'Fond de la page' },
  { key: 'panel', label: 'Panneaux', hint: 'Cartes, colonnes et fenêtres' },
  { key: 'text', label: 'Texte', hint: 'Texte principal' },
  { key: 'line', label: 'Bordures', hint: 'Séparations et contours' },
]

export const DEFAULT_PRESET_ID = 'bces'
/** Couleurs d'état de dispatch.css, quand un preset ne les change pas. */
export const DEFAULT_STATES: AppearanceStates = {
  danger: '#d9534f',
  warn: '#c98a2e',
  info: '#3d7fb8',
}
export const MAX_CUSTOM_PRESETS = 20
export const MAX_PRESET_NAME_LENGTH = 40

export const BUILT_IN_PRESETS: readonly BuiltInPreset[] = [
  {
    id: DEFAULT_PRESET_ID,
    name: 'BCES',
    description: "L'apparence d'origine.",
    colors: {
      accent: '#46996d',
      background: '#0f1216',
      panel: '#171b21',
      text: '#e2e8f0',
      line: '#2a313b',
    },
  },
  {
    id: 'clair',
    name: 'Clair',
    description:
      'Thème blanc doux : panneaux blanc cassé sur fond gris clair, texte ardoise plutôt que noir, pour lire longtemps sans éblouissement.',
    colors: {
      accent: '#1b7552',
      background: '#eceff3',
      panel: '#f8f9fb',
      text: '#1d2733',
      line: '#d5dbe2',
    },
    states: { danger: '#b8352d', warn: '#9a5b00', info: '#2b5fb0' },
  },
  {
    id: 'contraste-eleve',
    name: 'Contraste élevé',
    description:
      "Basse vision : texte blanc sur fond noir, bordures et couleurs d'état plus vives.",
    colors: {
      accent: '#5fd394',
      background: '#000000',
      panel: '#0b0d10',
      text: '#ffffff',
      line: '#4a5361',
    },
    states: { danger: '#ff6b6b', warn: '#ffd35c', info: '#6cb6ff' },
  },
]

/** Mode daltonien : se combine avec n'importe quel preset. */
export type ColorVision = 'none' | 'protanopia' | 'deuteranopia' | 'tritanopia'

export const COLOR_VISIONS: ReadonlyArray<{
  value: ColorVision
  label: string
  /** Pour qui ne connaît pas le nom : quelques mots, puis une phrase. */
  hint: string
  explanation: string
  /** Ce que le mode change sur le site. */
  description: string
}> = [
  {
    value: 'none',
    label: 'Aucun',
    hint: 'Couleurs normales',
    explanation: 'Toutes les couleurs sont bien perçues.',
    description: "Les couleurs de l'apparence choisie, sans adaptation.",
  },
  {
    value: 'protanopia',
    label: 'Protanopie',
    hint: 'Rouge mal perçu',
    explanation: 'Voit mal le rouge : il paraît sombre et se confond avec le vert.',
    description:
      'Sur le site : bleu pour ce qui est actif ou ouvert, orange clair pour ce qui est fermé ou en erreur. Les couleurs des grades sont adaptées.',
  },
  {
    value: 'deuteranopia',
    label: 'Deutéranopie',
    hint: 'Vert mal perçu',
    explanation:
      'Voit mal le vert : il se confond avec le rouge. La forme la plus fréquente.',
    description:
      'Sur le site : bleu pour ce qui est actif ou ouvert, orange pour ce qui est fermé ou en erreur. Les couleurs des grades sont adaptées.',
  },
  {
    value: 'tritanopia',
    label: 'Tritanopie',
    hint: 'Bleu mal perçu',
    explanation:
      'Voit mal le bleu : il se confond avec le vert, et le jaune avec le rose. Très rare.',
    description:
      'Sur le site : cyan pour ce qui est actif ou ouvert, rouge pour ce qui est fermé, ambre pour les alertes. Les couleurs des grades sont adaptées.',
  },
]

type VisionColors = AppearanceStates & { accent: string }

/** Accent et couleurs d'état de chaque mode, sur panneaux sombres ou clairs. */
const VISION_COLORS: Record<
  Exclude<ColorVision, 'none'>,
  Record<'dark' | 'light', VisionColors>
> = {
  protanopia: {
    dark: { accent: '#4b9fe1', danger: '#e8793a', warn: '#f5dc50', info: '#d45fc0' },
    light: { accent: '#1c64a8', danger: '#8f2d05', warn: '#806a10', info: '#6d1f7a' },
  },
  deuteranopia: {
    dark: { accent: '#4b9fe1', danger: '#e8793a', warn: '#e6c84a', info: '#c27ba0' },
    light: { accent: '#1c64a8', danger: '#c2410c', warn: '#5c4a08', info: '#6b1f66' },
  },
  tritanopia: {
    dark: { accent: '#26b5c2', danger: '#e0505f', warn: '#f2b25c', info: '#a3b4c8' },
    light: { accent: '#0b7480', danger: '#a3123a', warn: '#9c5f00', info: '#35446b' },
  },
}

/** Le preset tel qu'il s'affiche avec ce mode daltonien. */
export function withVision<T extends AppearancePreset>(
  preset: T,
  vision: ColorVision,
): T {
  if (vision === 'none') return preset
  const { accent, ...states } = VISION_COLORS[vision][presetColorScheme(preset)]
  return {
    ...preset,
    id: `${preset.id}+${vision}`,
    colors: { ...preset.colors, accent },
    states,
  }
}

const HEX = /^#[0-9a-f]{6}$/i

export function isHexColor(value: unknown): value is string {
  return typeof value === 'string' && HEX.test(value)
}

type Rgb = [number, number, number]

function toRgb(hex: string): Rgb {
  const value = Number.parseInt(hex.slice(1), 16)
  return [(value >> 16) & 255, (value >> 8) & 255, value & 255]
}

function toHex([r, g, b]: Rgb): string {
  return `#${[r, g, b]
    .map((channel) =>
      Math.round(Math.min(255, Math.max(0, channel)))
        .toString(16)
        .padStart(2, '0'),
    )
    .join('')}`
}

/** `from` mélangé à `amount` (0 à 1) de `to`. */
function mix(from: string, to: string, amount: number): string {
  const a = toRgb(from)
  const b = toRgb(to)
  return toHex([0, 1, 2].map((i) => a[i]! + (b[i]! - a[i]!) * amount) as Rgb)
}

function luminance(hex: string): number {
  const [r, g, b] = toRgb(hex).map((channel) => {
    const c = channel / 255
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
  }) as Rgb
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}

/** Rapport de contraste WCAG (1 à 21). */
export function contrastRatio(first: string, second: string): number {
  const [light, dark] = [luminance(first), luminance(second)].sort((x, y) => y - x) as [
    number,
    number,
  ]
  return (light + 0.05) / (dark + 0.05)
}

/**
 * Variables CSS d'un preset. Le preset d'origine n'en pose aucune : la page
 * garde exactement les valeurs de dispatch.css.
 */
export function presetVariables(preset: AppearancePreset): Record<string, string> {
  if (preset.id === DEFAULT_PRESET_ID) return {}
  const { accent, background, panel, text, line } = preset.colors
  const light = presetColorScheme(preset) === 'light'
  const tile = mix(panel, text, 0.04)
  const variables: Record<string, string> = {
    '--dp-bg': background,
    '--dp-panel': panel,
    '--dp-panel-2': mix(panel, text, 0.03),
    '--dp-panel-3': mix(panel, text, 0.06),
    '--dp-line': line,
    '--dp-line-strong': mix(line, text, 0.085),
    '--dp-text': text,
    // Sur fond clair, le fond est une teinte moyenne : les textes secondaires
    // s'en éloignent davantage pour rester lisibles posés dessus.
    '--dp-text-2': mix(text, background, light ? 0.22 : 0.3),
    '--dp-text-dim': mix(text, background, light ? 0.42 : 0.56),
    '--dp-accent': accent,
    '--dp-tile-bg': tile,
    '--dp-tile-border': mix(line, text, 0.04),
    '--dp-tile-bg-active': mix(tile, accent, 0.06),
    '--dp-lift': light ? mix(text, '#000000', 0.35) : '#ffffff',
    '--dp-sink': light ? '#ffffff' : '#000000',
    '--dp-on-accent':
      contrastRatio(accent, '#000000') >= contrastRatio(accent, '#ffffff')
        ? '#000000'
        : '#ffffff',
  }
  if (preset.states) {
    variables['--dp-danger'] = preset.states.danger
    variables['--dp-warn'] = preset.states.warn
    variables['--dp-info'] = preset.states.info
    variables['--dp-on-info'] =
      contrastRatio(preset.states.info, '#000000') >=
      contrastRatio(preset.states.info, '#ffffff')
        ? '#000000'
        : '#ffffff'
  }
  return variables
}

/**
 * Texte plus foncé que les panneaux : thème clair, même sur un fond moyen.
 * Les contrastes (--dp-lift, --dp-sink), les champs et les barres de
 * défilement du navigateur suivent.
 */
export function presetColorScheme(preset: AppearancePreset): 'light' | 'dark' {
  return luminance(preset.colors.text) < luminance(preset.colors.panel) ? 'light' : 'dark'
}

// --- Stockage dans le navigateur ---

const STORAGE_PREFIX = 'bces:appearance:'
/** Dernière apparence appliquée, relue avant l'affichage (APPEARANCE_BOOT_SCRIPT). */
export const APPLIED_STORAGE_KEY = `${STORAGE_PREFIX}applied`

export interface StoredAppearance {
  activeId: string
  vision: ColorVision
  presets: AppearancePreset[]
}

export interface AppliedAppearance {
  userId: number
  id: string
  variables: Record<string, string>
  colorScheme: 'light' | 'dark'
}

function accountKey(userId: number): string {
  return `${STORAGE_PREFIX}user:${userId}`
}

function parsePreset(value: unknown): AppearancePreset | null {
  if (!value || typeof value !== 'object') return null
  const raw = value as Record<string, unknown>
  const colors = raw.colors as Record<string, unknown> | undefined
  const states = raw.states as Record<string, unknown> | undefined
  const name = typeof raw.name === 'string' ? raw.name.trim() : ''
  if (typeof raw.id !== 'string' || !raw.id || !name || !colors) return null
  if (!COLOR_FIELDS.every(({ key }) => isHexColor(colors[key]))) return null
  const preset: AppearancePreset = {
    id: raw.id,
    name: name.slice(0, MAX_PRESET_NAME_LENGTH),
    colors: {
      accent: colors.accent as string,
      background: colors.background as string,
      panel: colors.panel as string,
      text: colors.text as string,
      line: colors.line as string,
    },
  }
  if (
    states &&
    isHexColor(states.danger) &&
    isHexColor(states.warn) &&
    isHexColor(states.info)
  ) {
    preset.states = {
      danger: states.danger,
      warn: states.warn,
      info: states.info,
    }
  }
  return preset
}

/**
 * Mode enregistré. Avant ce réglage, le daltonisme était un preset fourni
 * (« rouge-vert », « bleu-jaune ») ou une copie de celui-ci : on le
 * retrouve. « Rouge-vert » couvrait deux daltonismes : la deutéranopie, la plus
 * fréquente, le remplace.
 */
function parseVision(
  raw: Record<string, unknown>,
  active: AppearancePreset | undefined,
): ColorVision {
  const known = COLOR_VISIONS.find(({ value }) => value === raw.vision)
  if (known) return known.value
  const danger = active?.states?.danger
  if (raw.activeId === 'rouge-vert' || danger === VISION_COLORS.deuteranopia.dark.danger)
    return 'deuteranopia'
  if (raw.activeId === 'bleu-jaune' || danger === VISION_COLORS.tritanopia.dark.danger)
    return 'tritanopia'
  return 'none'
}

/** Le stockage peut manquer (navigation privée, données bloquées) : jamais d'erreur. */
export function readStoredAppearance(userId: number): StoredAppearance {
  const fallback: StoredAppearance = {
    activeId: DEFAULT_PRESET_ID,
    vision: 'none',
    presets: [],
  }
  try {
    const raw = JSON.parse(localStorage.getItem(accountKey(userId)) ?? 'null')
    if (!raw || typeof raw !== 'object') return fallback
    const builtInIds = new Set(BUILT_IN_PRESETS.map((preset) => preset.id))
    const presets = (Array.isArray(raw.presets) ? raw.presets : [])
      .map(parsePreset)
      .filter(
        (preset: AppearancePreset | null): preset is AppearancePreset =>
          preset !== null && !builtInIds.has(preset.id),
      )
      .slice(0, MAX_CUSTOM_PRESETS)
    const activeId =
      typeof raw.activeId === 'string' &&
      (builtInIds.has(raw.activeId) ||
        presets.some((preset: AppearancePreset) => preset.id === raw.activeId))
        ? raw.activeId
        : DEFAULT_PRESET_ID
    const active = presets.find((preset: AppearancePreset) => preset.id === activeId)
    return { activeId, vision: parseVision(raw, active), presets }
  } catch {
    return fallback
  }
}

/** Faux si le navigateur refuse l'enregistrement. */
export function writeStoredAppearance(userId: number, stored: StoredAppearance): boolean {
  try {
    localStorage.setItem(accountKey(userId), JSON.stringify(stored))
    return true
  } catch {
    return false
  }
}

export function writeAppliedAppearance(applied: AppliedAppearance | null) {
  try {
    if (applied) localStorage.setItem(APPLIED_STORAGE_KEY, JSON.stringify(applied))
    else localStorage.removeItem(APPLIED_STORAGE_KEY)
  } catch {
    /* Sans stockage, l'apparence s'appliquera après le chargement. */
  }
}

/**
 * Clé écrite en dur (= APPLIED_STORAGE_KEY) : le script ne contient aucune
 * valeur interpolée.
 *
 * Script en ligne du <head> : pose la dernière apparence appliquée avant le
 * premier affichage, sans attendre l'application (pas de flash des couleurs
 * d'origine). Seules des variables `--dp-*` sont acceptées.
 */
export const APPEARANCE_BOOT_SCRIPT = `(function(){try{var s=JSON.parse(localStorage.getItem("bces:appearance:applied")||"null");if(!s||!s.variables||typeof s.variables!=="object")return;var r=document.documentElement,v=s.variables;for(var k in v){if(/^--dp-[a-z0-9-]+$/.test(k)&&/^#[0-9a-f]{6}$/i.test(v[k]))r.style.setProperty(k,v[k])}if(s.colorScheme==="light"||s.colorScheme==="dark"){r.style.colorScheme=s.colorScheme;r.setAttribute("data-scheme",s.colorScheme)}r.setAttribute("data-appearance",String(s.id))}catch(e){}})();`
