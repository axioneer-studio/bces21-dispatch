/**
 * Tous les emojis (noms et mots-clés français), chargés à la première ouverture
 * du sélecteur. Liste tirée d'Emojibase (licence MIT), plus les mots du métier.
 *
 * assets/emojis.txt : « # Catégorie », puis « emoji|nom|mots-clés|teintes », où
 * teintes vaut « 1 » (teinte juste après le premier caractère) ou les cinq
 * variantes. La première catégorie reprend des emojis des suivantes.
 */
export interface EmojiItem {
  emoji: string
  name: string
  /** Nom et mots-clés sans accents, pour la recherche. */
  search: string
  tones: string[]
}
export interface EmojiGroup {
  label: string
  items: EmojiItem[]
}

export const SKIN_TONES = ['', '🏻', '🏼', '🏽', '🏾', '🏿'] as const

export function normalizeEmojiSearch(text: string) {
  return text
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .replaceAll('œ', 'oe')
    .replaceAll('æ', 'ae')
}

/** Le même emoji peut être écrit avec ou sans son sélecteur d'affichage. */
export const emojiKey = (emoji: string) => emoji.replaceAll('\u{FE0F}', '')

function withTone(emoji: string, tone: string) {
  const [first = '', ...rest] = emoji
  return first + tone + rest.join('').replace(/^\u{FE0F}/u, '')
}

function parse(text: string): EmojiGroup[] {
  const groups: EmojiGroup[] = []
  const known = new Map<string, EmojiItem>()
  const shortcuts: string[] = []
  for (const line of text.split(/\r?\n/)) {
    if (line.startsWith('# ')) {
      groups.push({ label: line.slice(2), items: [] })
      continue
    }
    if (!line) continue
    if (groups.length === 1) {
      shortcuts.push(line)
      continue
    }
    const [emoji = '', name = '', keywords = '', tones = ''] = line.split('|')
    const item: EmojiItem = {
      emoji,
      name,
      search: normalizeEmojiSearch(`${name} ${keywords}`),
      tones:
        tones === '1'
          ? SKIN_TONES.slice(1).map((tone) => withTone(emoji, tone))
          : tones.split(' ').filter(Boolean),
    }
    known.set(emoji, item)
    groups.at(-1)!.items.push(item)
  }
  groups[0]!.items = shortcuts.flatMap((emoji) => known.get(emoji) ?? [])
  return groups
}

const groups = shallowRef<EmojiGroup[]>([])
let loading: Promise<void> | null = null

export function useEmojiList() {
  function load() {
    loading ??= import('~/assets/emojis.txt?raw')
      .then((file) => void (groups.value = parse(file.default)))
      .catch((cause) => {
        loading = null
        throw cause
      })
    return loading
  }
  return { groups, load }
}
