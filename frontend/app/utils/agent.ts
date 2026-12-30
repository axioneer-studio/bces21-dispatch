export interface Agent {
  id: number
  first_name: string
  last_name: string
  /** Surnom puis emojis choisis dans Ma tuile (« Doc 🚑🩺 ») ; sans surnom : le prénom. */
  display_name?: string | null
  phone: string | null
  email: string | null
  arrival_date: string | null
  gender: 'homme' | 'femme' | 'autre' | null
  birth_date: string | null
  diploma: boolean
  boat_license: boolean
  boat_license_date: string | null
  helicopter_license: boolean
  helicopter_license_date: string | null
  competencies: string[]
  is_active: boolean
  /** Tuile temporaire (renfort LSES…) créée depuis le Dispatch. */
  is_temporary?: boolean
  account_user_id: number | null
  account_username: string | null
  grade_id: number | null
  grade_name: string | null
  grade_level: number | null
  grade_color: string | null
  /** Grade coché « Fait partie de la Direction ». */
  grade_is_direction?: boolean
  grade_permissions: string[]
  /** L’astreinte a été validée par la Centrale. */
  astreinte_validated: boolean
  discord_id?: string | null
  discord_avatar?: string | null
}

export function sortAgentsByGradeAndArrival(agents: Agent[]): Agent[] {
  return [...agents].sort((a, b) => {
    const gradeOrder =
      (a.grade_level ?? Number.MAX_SAFE_INTEGER) -
      (b.grade_level ?? Number.MAX_SAFE_INTEGER)
    if (gradeOrder !== 0) return gradeOrder

    const arrivalOrder = (a.arrival_date ?? '9999-12-31').localeCompare(
      b.arrival_date ?? '9999-12-31',
    )
    if (arrivalOrder !== 0) return arrivalOrder

    return (
      a.first_name.localeCompare(b.first_name, 'fr') ||
      a.last_name.localeCompare(b.last_name, 'fr') ||
      a.id - b.id
    )
  })
}

export function agentFirstName(a: Agent): string {
  return a.first_name || a.account_username || 'Employé'
}

const EMOJI_START = String.raw`[\p{So}\p{Extended_Pictographic}]|[0-9#*]\u{FE0F}?\u{20E3}`
const EMOJI_PART = String.raw`[\p{Sk}\p{Mn}\p{Me}\u{200D}\u{E0020}-\u{E007F}\s]`
const TRAILING_EMOJIS = new RegExp(
  `(?:${EMOJI_START})(?:${EMOJI_START}|${EMOJI_PART})*$`,
  'u',
)
const STARTS_WITH_EMOJI = new RegExp(`^(?:${EMOJI_START})`, 'u')
const segmenter = new Intl.Segmenter('fr', { granularity: 'grapheme' })

/** Les emojis d'un texte, un par un ; le reste (lettres, espaces) est ignoré. */
export function emojisIn(text: string): string[] {
  return Array.from(segmenter.segment(text), (part) => part.segment).filter((part) =>
    STARTS_WITH_EMOJI.test(part),
  )
}

/**
 * Surnom et emojis d'un nom de tuile : « Doc 🚑🩺 » → « Doc » et [🚑, 🩺].
 * Même règle que `split_tile_name` (backend, services/employees).
 */
export function splitTileName(text: string | null | undefined) {
  const full = text?.trim() ?? ''
  const start = full.search(TRAILING_EMOJIS)
  return start < 0
    ? { nickname: full, emojis: [] }
    : { nickname: full.slice(0, start).trim(), emojis: emojisIn(full.slice(start)) }
}

/** Même limite que le back, en caractères réels ; les emojis de la fin ne comptent pas. */
export const TILE_NICKNAME_MAX_LENGTH = 24
export const tileNicknameLength = (text: string) =>
  [...splitTileName(text).nickname].length

/** L'inverse : le texte enregistré ; vide : rien de choisi. */
export function joinTileName(nickname: string, emojis: readonly string[]): string {
  return [nickname.split(/\s+/).filter(Boolean).join(' '), emojis.join('')]
    .filter(Boolean)
    .join(' ')
}

/**
 * Vrai nom, pour l'affectation des radios : le prénom, suivi de l'initiale du
 * nom si un autre employé a le même prénom. Le surnom et les emojis de la tuile
 * n'y figurent pas.
 */
export function agentRealName(a: Agent, allAgents?: Agent[]): string {
  const first = agentFirstName(a)
  const last = a.last_name || ''
  if (!last || !allAgents) return first
  const homonyms = allAgents.filter(
    (x) => agentFirstName(x).toLowerCase() === first.toLowerCase(),
  )
  return homonyms.length > 1 ? `${first} ${last.charAt(0).toUpperCase()}.` : first
}

/**
 * Nom et emojis de la tuile. Le nom est le surnom s'il y en a un ; sinon le
 * prénom, suivi de l'initiale du nom si une autre tuile affiche le même.
 */
export function agentTileParts(a: Agent, allAgents?: Agent[]) {
  const { nickname, emojis } = splitTileName(a.display_name)
  if (nickname) return { name: nickname, emojis }
  const first = agentFirstName(a)
  const last = a.last_name || ''
  const homonym =
    Boolean(last && allAgents) &&
    allAgents!.filter(
      (x) =>
        (splitTileName(x.display_name).nickname || agentFirstName(x)).toLowerCase() ===
        first.toLowerCase(),
    ).length > 1
  return { name: homonym ? `${first} ${last.charAt(0).toUpperCase()}.` : first, emojis }
}

/** Nom de la tuile suivi de tous ses emojis (« FranFran 🚑 »). */
export function agentDisplayName(a: Agent, allAgents?: Agent[]): string {
  const { name, emojis } = agentTileParts(a, allAgents)
  return joinTileName(name, emojis)
}

/**
 * Numéro d'appel : toujours au format `555-XXXX`.
 * - `5551234`, `555-1234`, `555 1234` → `555-1234`
 * - autres longueurs → last 4 masqués (`…1234`) pour rester compact
 */
export function agentCallsign(a: Agent): string {
  const raw = (a.phone || '').trim()
  if (!raw) return '—'
  const digits = raw.replace(/\D/g, '')
  if (digits.length < 4) return raw
  const last4 = digits.slice(-4)
  if (digits.length === 7) return `555-${last4}`
  return `…${last4}`
}

export function agentAvatarUrl(a: Agent): string | null {
  if (!a.discord_avatar || !a.discord_id) return null
  return `https://cdn.discordapp.com/avatars/${a.discord_id}/${a.discord_avatar}.png?size=80`
}
