/**
 * Dates et heures des champs de saisie, en texte comme les champs natifs :
 * `AAAA-MM-JJ`, `HH:MM` et `AAAA-MM-JJTHH:MM`. Aucun fuseau n'entre en jeu.
 */
export type DateFieldType = 'date' | 'time' | 'datetime'

const pad = (value: number, length = 2) => String(value).padStart(length, '0')

export const isoDate = (year: number, month: number, day: number) =>
  `${pad(year, 4)}-${pad(month)}-${pad(day)}`

export const daysInMonth = (year: number, month: number) =>
  new Date(Date.UTC(year, month, 0)).getUTCDate()

/** Même jour, `months` mois plus tard ; le 31 devient le dernier jour du mois. */
export function addMonthsIso(iso: string, months: number): string {
  const [year, month, day] = iso.split('-').map(Number) as [number, number, number]
  const index = year * 12 + month - 1 + months
  const nextYear = Math.floor(index / 12)
  const nextMonth = (index % 12) + 1
  return isoDate(nextYear, nextMonth, Math.min(day, daysInMonth(nextYear, nextMonth)))
}

/** Place du jour dans la semaine, lundi = 0. */
export function weekdayIndex(iso: string): number {
  return (new Date(`${iso}T00:00:00Z`).getUTCDay() + 6) % 7
}

export function splitDateValue(value: string): { date: string; time: string } {
  return {
    date: /^\d{4}-\d{2}-\d{2}/.exec(value)?.[0] ?? '',
    time: /(?:^|T)(\d{2}:\d{2})/.exec(value)?.[1] ?? '',
  }
}

/** Valeur telle qu'on la lit : `16/11/2026 14:30`. */
export function formatDateValue(value: string, type: DateFieldType): string {
  const { date, time } = splitDateValue(value)
  if (type === 'time') return time
  if (!date) return ''
  const text = date.split('-').reverse().join('/')
  return type === 'datetime' && time ? `${text} ${time}` : text
}

function parseTime(text: string): string | null {
  const match = /^(\d{1,2})\s*[:hH]\s*(\d{2})$/.exec(text)
  if (!match || Number(match[1]) > 23 || Number(match[2]) > 59) return null
  return `${pad(Number(match[1]))}:${match[2]}`
}

/**
 * Valeur d'un texte tapé, ou `null` s'il est incomplet ou impossible (31/02).
 * `defaultTime` complète une date seule quand l'heure est attendue.
 */
export function parseDateText(
  text: string,
  type: DateFieldType,
  defaultTime?: string,
): string | null {
  const clean = text.trim()
  if (type === 'time') return parseTime(clean)
  const match = /^(\d{1,2})\D(\d{1,2})\D(\d{4})(?:[\sT]+(.+))?$/.exec(clean)
  if (!match) return null
  const [day, month, year] = [Number(match[1]), Number(match[2]), Number(match[3])]
  if (year < 1900 || year > 2199 || month < 1 || month > 12) return null
  if (day < 1 || day > daysInMonth(year, month)) return null
  const date = isoDate(year, month, day)
  if (type === 'date') return match[4] ? null : date
  const time = match[4] ? parseTime(match[4]) : defaultTime
  return time ? `${date}T${time}` : null
}

/** Ajoute les séparateurs pendant la frappe : `16112026` → `16/11/2026`. */
export function maskDateText(text: string, type: DateFieldType): string {
  // « 3/ » : le séparateur tapé termine un nombre à un chiffre.
  const digits = text
    .replace(
      /(^|\D)(\d)(?=\D)/g,
      (_, before: string, digit: string) => `${before}0${digit}`,
    )
    .replace(/\D/g, '')
  const separators = type === 'time' ? [':'] : ['/', '/', ' ', ':']
  const sizes = type === 'time' ? [2, 2] : type === 'date' ? [2, 2, 4] : [2, 2, 4, 2, 2]
  let result = ''
  let start = 0
  for (const [index, size] of sizes.entries()) {
    const part = digits.slice(start, start + size)
    result += part
    start += size
    if (part.length < size || index === sizes.length - 1) break
    result += separators[index]
  }
  return result
}
