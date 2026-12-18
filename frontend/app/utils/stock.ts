/** Page Stock : types de l'API et calculs repris du tableur « Gestion Stock BCES ». */

import type { FleetEntry } from '~/composables/useDispatchStore'

export type StockLocationKey = 'frigo' | 'placard' | 'sang'
export type StockOrderStatus = 'pending' | 'delivered' | 'unknown'

export interface StockCompany {
  id: number
  name: string
  logo_url: string
  orderable: boolean
  /** Peut faire la répa flotte (sans prix). */
  fleet_repair: boolean
}

export interface StockItem {
  id: number
  location: StockLocationKey
  position: number
  name: string
  /** Emoji placé devant le nom dans le récapitulatif de commande. */
  emoji: string
  image_url: string
  unit_price: number
  unit_weight: number
  base_stock: number
  current_stock: number
  out_of_stock: boolean
  company_ids: number[]
  updated_at: string
  /** Article système « Perfusion sanguine » : en lecture seule, épinglé en haut des Placards. */
  is_blood: boolean
  /** Groupe de prix de gros et prix appliqué quand le groupe dépasse son seuil. */
  price_group_id: number | null
  bulk_price: number
  /** Prix réduit certains jours (jours ISO : 1 = lundi … 7 = dimanche). */
  day_price: number
  day_price_days: number[]
}

export const WEEKDAYS: readonly { day: number; short: string; label: string }[] = [
  { day: 1, short: 'L', label: 'lundi' },
  { day: 2, short: 'M', label: 'mardi' },
  { day: 3, short: 'M', label: 'mercredi' },
  { day: 4, short: 'J', label: 'jeudi' },
  { day: 5, short: 'V', label: 'vendredi' },
  { day: 6, short: 'S', label: 'samedi' },
  { day: 7, short: 'D', label: 'dimanche' },
]

/** Jour ISO d'aujourd'hui (1 = lundi … 7 = dimanche), comme `JOURSEM(…; 2)`. */
export function isoWeekday(date = new Date()): number {
  return ((date.getDay() + 6) % 7) + 1
}

/** Jours du prix réduit, en toutes lettres (« vendredi », « samedi et dimanche »). */
export function weekdayNames(days: number[]): string {
  const names = WEEKDAYS.filter((entry) => days.includes(entry.day)).map(
    (entry) => entry.label,
  )
  return names.length > 1
    ? `${names.slice(0, -1).join(', ')} et ${names.at(-1)}`
    : (names[0] ?? '')
}

/** Le prix réduit du jour s'applique-t-il aujourd'hui ? */
export function hasDayPrice(item: StockItem, today = isoWeekday()): boolean {
  return item.day_price > 0 && (item.day_price_days ?? []).includes(today)
}

/**
 * Emojis proposés dans la fiche article : ceux de l'onglet « Param - Emoji »
 * du tableur, puis quelques-uns pour les articles qui n'en avaient pas.
 */
export const STOCK_EMOJIS: readonly string[] = [
  '🍔',
  '🥗',
  '🥩',
  '🥤',
  '🧉',
  '🍦',
  '🍩',
  '🍟',
  '🐟',
  '🍫',
  '🍣',
  '🦐',
  '🍵',
  '🍲',
  '🍪',
  '🍕',
  '🧀',
  '🌮',
  '🥣',
  '🧃',
  '🍗',
  '🦪',
  '🍰',
  '🍢',
  '🍤',
  '🥪',
  '🥛',
  '🍋',
  '🍞',
  '🍖',
  '🍷',
  '🍺',
  '💊',
  '💉',
  '🩸',
  '🩹',
  '🦯',
  '🦽',
  '🛏️',
  '🧰',
  '🧯',
  '🧽',
  '🤤',
  '📟',
  '🎇',
  '🦺',
  '🎗️',
  '📄',
  '✂️',
  '📱',
  '📷',
  '🚧',
  '🔧',
  '🤿',
  '🎫',
  '🛡️',
]

export interface StockPriceGroup {
  id: number
  name: string
  /** Au-delà de cette quantité commandée (tous articles du groupe), prix de gros. */
  threshold: number
}

export interface StockLocation {
  key: StockLocationKey
  capacity_kg: number
  updated_at: string | null
  updated_by: string
}

export interface BloodBagBatch {
  id: number
  expires_on: string
  quantity: number
}

export interface BloodSettings {
  /** Premier jour de la liste (recalage), AAAA-MM-JJ. */
  window_start: string
  window_days: number
  /** Entreprise qui détruit les poches périmées. */
  destroyer_company_id: number | null
  price_per_bag: number
  /** Au-delà de ce nombre de poches utilisables, surplus donnable au LSES. */
  donation_threshold: number
}

export interface BloodDestruction {
  id: number
  company_id: number | null
  company_name: string
  quantity: number
  unit_price: number
  destroyed_by: string
  status: StockOrderStatus
  created_at: string
}

export interface StockOrderLine {
  item_id: number | null
  name: string
  image_url: string
  quantity: number
  unit_price: number
  unit_weight: number
}

export interface StockOrder {
  id: number
  company_id: number | null
  company_name: string
  ordered_by: string
  status: StockOrderStatus
  lines: StockOrderLine[]
  total_price: number
  total_weight: number
  created_at: string
  /** Stock mis à jour avec la commande (`null` : pas encore). */
  applied_at: string | null
  /** Qui l'a fait ; vide pour les commandes d'avant la mise à jour en un clic. */
  applied_by: string | null
}

/** Répa flotte faite par une entreprise (flotte du Dispatch vidée). */
export interface FleetRepair {
  id: number
  company_id: number | null
  company_name: string
  repaired_by: string
  removed_entries: number
  repaired_at: string
}

/** Entreprise qui peut faire la répa flotte. */
export interface FleetRepairCompany {
  id: number
  name: string
  logo_url: string
}

/** Véhicule du catalogue de la flotte. */
export interface FleetVehicle {
  id: number
  name: string
  plate: string | null
  model: string | null
}

export interface StockPage {
  items: StockItem[]
  price_groups: StockPriceGroup[]
  companies: StockCompany[]
  locations: StockLocation[]
  blood_batches: BloodBagBatch[]
  blood_settings: BloodSettings
  blood_destructions: BloodDestruction[]
  orders: StockOrder[]
  /** Dernières répas flotte, la plus récente d'abord. */
  fleet_repairs: FleetRepair[]
  fleet_entries: FleetEntry[]
  /** Pôle Stock : gérer les articles et les commandes. Le stock actuel est ouvert à tous. */
  can_manage: boolean
}

export const STOCK_LOCATIONS: readonly {
  key: StockLocationKey
  label: string
  icon: string
  description: string
}[] = [
  {
    key: 'frigo',
    label: 'Frigo',
    icon: 'lucide:refrigerator',
    description: 'Nourriture et boissons du frigo du BCES.',
  },
  {
    key: 'placard',
    label: 'Placards',
    icon: 'lucide:archive',
    description: 'Matériel médical et fournitures rangés dans les placards.',
  },
  {
    key: 'sang',
    label: 'Poches de sang',
    icon: 'lucide:droplet',
    description: 'Poches de sang du BCES, suivies par date de péremption.',
  },
]

export const ORDER_STATUSES: readonly {
  key: StockOrderStatus
  label: string
  emoji: string
}[] = [
  { key: 'pending', label: 'En attente', emoji: '🟠' },
  { key: 'delivered', label: 'Livré', emoji: '🟢' },
  { key: 'unknown', label: 'Inconnu', emoji: '⚫' },
]

/** Seuil de dons au LSES par défaut (modifiable dans l'onglet Poches de sang). */
export const LSES_DONATION_THRESHOLD = 140

/**
 * Quantité à commander, comme la colonne « Commande » du tableur :
 * `SI(rupture ; 0 ; SI(base - actuel > 0 ; ARRONDI(base - actuel ; -1) ; 0))`.
 * ARRONDI(x ; -1) arrondit à la dizaine la plus proche (45 → 50, 44 → 40).
 */
export function orderQuantity(
  item: Pick<StockItem, 'base_stock' | 'current_stock' | 'out_of_stock'>,
): number {
  if (item.out_of_stock) return 0
  const missing = item.base_stock - item.current_stock
  return missing > 0 ? Math.round(missing / 10) * 10 : 0
}

/**
 * Prix unitaire de chaque article, prix de gros compris, comme
 * `SI(SOMME(commandes du groupe) > 100 ; prix de gros ; prix normal)` dans le
 * tableur. `quantityOf` donne la quantité commandée (par défaut la quantité à
 * commander) : la commande en cours peut donc changer le prix.
 */
export function unitPrices(
  items: StockItem[],
  groups: StockPriceGroup[],
  quantityOf: (item: StockItem) => number = orderQuantity,
): Map<number, number> {
  const totals = new Map<number, number>()
  for (const item of items) {
    if (item.price_group_id === null) continue
    totals.set(
      item.price_group_id,
      (totals.get(item.price_group_id) ?? 0) + quantityOf(item),
    )
  }
  const thresholds = new Map(groups.map((group) => [group.id, group.threshold]))
  const today = isoWeekday()
  return new Map(
    items.map((item) => {
      // Prix du jour (vendredi…) et prix de gros : le plus avantageux l'emporte.
      const base = hasDayPrice(item, today)
        ? Math.min(item.unit_price, item.day_price)
        : item.unit_price
      const threshold =
        item.price_group_id === null ? undefined : thresholds.get(item.price_group_id)
      const bulk =
        threshold !== undefined &&
        item.bulk_price > 0 &&
        (totals.get(item.price_group_id!) ?? 0) > threshold
      return [item.id, bulk ? Math.min(base, item.bulk_price) : base]
    }),
  )
}

/** Le prix de gros s'applique-t-il à cet article ? */
export function isBulkPrice(item: StockItem, prices: Map<number, number>): boolean {
  return (
    item.price_group_id !== null &&
    item.bulk_price > 0 &&
    prices.get(item.id) === item.bulk_price &&
    item.bulk_price !== item.unit_price
  )
}

/** Dernière mise à jour vieille de plus de 24 h (ou jamais faite). */
export function isStale(updatedAt: string | null): boolean {
  if (!updatedAt) return true
  return Date.now() - new Date(updatedAt).getTime() > 24 * 60 * 60 * 1000
}

export function stockName(value: string): string {
  return value.toLocaleLowerCase('fr')
}

const money = new Intl.NumberFormat('fr-FR', { maximumFractionDigits: 2 })
const kilos = new Intl.NumberFormat('fr-FR', {
  minimumFractionDigits: 1,
  maximumFractionDigits: 3,
})
const integer = new Intl.NumberFormat('fr-FR', { maximumFractionDigits: 0 })

export const formatPrice = (value: number) => `${money.format(value || 0)} $`
export const formatWeight = (value: number) => `${kilos.format(value || 0)} kg`
export const formatCount = (value: number) => integer.format(value || 0)

/** Date du jour au format AAAA-MM-JJ, dans le fuseau du navigateur. */
export function todayIso(): string {
  const now = new Date()
  const pad = (value: number) => String(value).padStart(2, '0')
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`
}

export function formatDateTime(value: string | null): string {
  if (!value) return 'Jamais'
  return new Date(value).toLocaleString('fr-FR', {
    day: '2-digit',
    month: '2-digit',
    year: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  })
}

/** Ajoute des jours à une date AAAA-MM-JJ (sans effet de fuseau horaire). */
export function addDaysIso(iso: string, days: number): string {
  const [y, m, d] = iso.split('-').map(Number)
  const date = new Date(Date.UTC(y!, m! - 1, d! + days))
  return date.toISOString().slice(0, 10)
}

export function formatShortDate(iso: string): string {
  const [year, month, day] = iso.split('-')
  return `${day}/${month}/${year}`
}

/** Ligne ajoutée par le serveur quand la destruction des poches est jointe. */
export const BLOOD_DESTRUCTION_LINE = 'Destruction poches de sang périmées'
export function isBloodDestructionLine(line: Pick<StockOrderLine, 'item_id' | 'name'>) {
  return line.item_id === null && line.name === BLOOD_DESTRUCTION_LINE
}

/**
 * Récapitulatif de commande à coller sur Discord, au format de `CommandeV3.gs`.
 * Chaque article est précédé de son emoji (onglet « Param - Emoji » du tableur),
 * pris sur l'article actuel : les anciennes commandes en profitent aussi.
 */
export function orderRecap(order: StockOrder, items: StockItem[] = []): string {
  const byId = new Map(items.map((item) => [item.id, item.emoji]))
  const byName = new Map(items.map((item) => [stockName(item.name), item.emoji]))
  const emojiOf = (line: StockOrderLine) =>
    (
      (line.item_id !== null ? byId.get(line.item_id) : undefined) ??
      byName.get(stockName(line.name)) ??
      ''
    ).trim()
  const label = (line: StockOrderLine) => {
    const emoji = emojiOf(line)
    return emoji ? `${emoji} ${line.name}` : line.name
  }
  const bloodEmoji = items.find((item) => item.is_blood)?.emoji.trim() || '🩸'
  const status = ORDER_STATUSES.find((entry) => entry.key === order.status)
  const created = new Date(order.created_at).toLocaleDateString('fr-FR')
  const pad = (value: string, size: number) =>
    value + ' '.repeat(Math.max(0, size - value.length))
  const destructions = order.lines.filter((line) => isBloodDestructionLine(line))
  const articles = order.lines.filter((line) => !isBloodDestructionLine(line))
  const lines = [
    '```',
    `Commande ${order.company_name} du ${created} par ${order.ordered_by} - Statut : ${status?.emoji ?? ''} - ${status?.label ?? ''}`,
    '----------------------------------------',
    ...articles.map(
      (line) =>
        `${pad(label(line), 30)} | ${pad(formatWeight(line.quantity * line.unit_weight), 10)} | x ${formatCount(line.quantity)}`,
    ),
    '----------------------------------------',
    // Destruction de poches jointe à la commande : sa propre ligne, à part,
    // avec l'emoji de l'article « Perfusion sanguine ».
    ...destructions.flatMap((line) => [
      `${bloodEmoji} ${formatCount(line.quantity)} poche${line.quantity > 1 ? 's' : ''} de sang à détruire | ${formatPrice(line.quantity * line.unit_price)}`,
      '----------------------------------------',
    ]),
    `➡️ ${pad('Total', 28)} | ${pad(formatWeight(order.total_weight), 10)} | ${formatPrice(order.total_price)}`,
    '```',
  ]
  return lines.join('\n')
}

/** Message d'erreur renvoyé par l'API (`detail`), sinon le message par défaut. */
export function apiError(error: unknown, fallback: string): string {
  const detail = (error as { data?: { detail?: unknown } })?.data?.detail
  if (typeof detail === 'string') return detail
  if (Array.isArray(detail)) return 'Certaines valeurs sont invalides.'
  return fallback
}

export function stockApi<T>(
  path: string,
  method: 'POST' | 'PUT' | 'PATCH' | 'DELETE',
  body?: unknown,
) {
  return $fetch<T>(`/api/stock${path}`, {
    method,
    body: body as Record<string, unknown> | undefined,
    credentials: 'include',
  })
}
