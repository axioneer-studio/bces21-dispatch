<script setup lang="ts">
import ShareDialog from '~/components/ShareDialog.vue'
import ConfirmDialog from '~/components/ConfirmDialog.vue'
import { useAppToast } from '~/composables/useAppToast'
import { demoOrder, useTutorialDemo } from '~/utils/tutorials/demo'
import {
  ORDER_STATUSES,
  STOCK_LOCATIONS,
  apiError,
  formatCount,
  formatPrice,
  formatWeight,
  isBloodDestructionLine,
  orderQuantity,
  orderRecap,
  stockApi,
  stockName,
  hasDayPrice,
  unitPrices,
  weekdayNames,
  type BloodBagBatch,
  type BloodSettings,
  type StockCompany,
  type StockPriceGroup,
  type StockItem,
  type StockOrder,
  type StockOrderStatus,
} from '~/utils/stock'

/**
 * Commandes aux entreprises, sur le modèle de `CommandeV3.gs` / `MenuCommande.html` :
 * on choisit l'entreprise, ses articles arrivent avec la quantité à commander,
 * on ajuste, puis la commande s'ajoute à l'historique « En attente ».
 */
const props = defineProps<{
  items: StockItem[]
  companies: StockCompany[]
  orders: StockOrder[]
  priceGroups: StockPriceGroup[]
  /** Pour joindre la destruction des poches périmées à la commande. */
  bloodBatches: BloodBagBatch[]
  bloodSettings: BloodSettings
  /** Pôle Stock : gérer les commandes et les entreprises. */
  canOrder: boolean
}>()
const emit = defineEmits<{
  (e: 'changed'): void
  (e: 'editing', value: boolean): void
}>()

const toast = useAppToast()
const locationLabel = (key: string) =>
  STOCK_LOCATIONS.find((entry) => entry.key === key)?.label ?? key

function companyItems(companyId: number) {
  return props.items
    .filter((item) => item.company_ids.includes(companyId))
    .sort((a, b) => stockName(a.name).localeCompare(stockName(b.name), 'fr'))
}

/** Prix unitaires (prix de gros compris) d'après les quantités à commander. */
const prices = computed(() => unitPrices(props.items, props.priceGroups))
const priceOf = (item: StockItem) => prices.value.get(item.id) ?? item.unit_price

/** Poches périmées que l'entreprise de destruction peut emporter. */
const today = useToday()
const expiredBags = computed(() => {
  const todayValue = today.value
  return props.bloodBatches
    .filter((batch) => batch.expires_on < todayValue)
    .reduce((sum, batch) => sum + batch.quantity, 0)
})
/** Image de l'article « Perfusion sanguine », reprise pour la ligne de destruction. */
const bloodImage = computed(
  () => props.items.find((item) => item.is_blood)?.image_url ?? '',
)
const isDestroyer = (companyId: number | '') =>
  companyId !== '' && companyId === props.bloodSettings.destroyer_company_id

/** Une carte par entreprise commandable, avec ce qu'il manque chez elle. */
const companySummaries = computed(() =>
  props.companies
    .filter((company) => company.orderable)
    .map((company) => {
      const items = companyItems(company.id)
      const toOrder = items.filter((item) => orderQuantity(item) > 0)
      return {
        company,
        itemCount: items.length,
        toOrderCount: toOrder.length,
        price: toOrder.reduce(
          (sum, item) => sum + orderQuantity(item) * priceOf(item),
          0,
        ),
        weight: toOrder.reduce(
          (sum, item) => sum + orderQuantity(item) * item.unit_weight,
          0,
        ),
        pending: props.orders.filter(
          (order) => order.company_id === company.id && order.status === 'pending',
        ).length,
      }
    })
    .sort(
      (a, b) =>
        b.toOrderCount - a.toOrderCount ||
        a.company.name.localeCompare(b.company.name, 'fr'),
    ),
)

/* ---------- Nouvelle commande ---------- */
interface DraftLine {
  item: StockItem
  quantity: string
  /** Quantité au moment où le champ prend le focus : base de « +10 » / « -5 ». */
  before?: number
}
const orderVisible = ref(false)
const orderCompanyId = ref<number | ''>('')
const orderLines = ref<DraftLine[]>([])
const orderBusy = ref(false)
const orderError = ref('')
const showAllLines = ref(false)
/** Joindre la destruction des poches périmées (entreprise de destruction). */
const destroyBlood = ref(false)

function openOrder(companyId?: number) {
  orderError.value = ''
  destroyBlood.value = false
  orderCompanyId.value = companyId ?? ''
  showAllLines.value = false
  fillLines()
  orderVisible.value = true
}
function fillLines() {
  const id = orderCompanyId.value
  orderLines.value =
    id === ''
      ? []
      : companyItems(id).map((item) => ({
          item,
          quantity: String(orderQuantity(item)),
        }))
}
watch(orderCompanyId, fillLines)

/**
 * Même saisie que le stock actuel : un nombre, ou « +10 » / « -5 » pour
 * ajouter ou retirer ; Entrée passe à la ligne suivante.
 */
function parseQuantity(line: DraftLine): number | null {
  const text = line.quantity.replace(/\s/g, '')
  const relative = /^([+-])(\d+)$/.exec(text)
  if (relative) {
    const delta = Number(relative[2]) * (relative[1] === '-' ? -1 : 1)
    return Math.max(0, (line.before ?? 0) + delta)
  }
  if (text === '') return 0
  return /^\d+$/.test(text) ? Number(text) : null
}
const lineQuantity = (line: DraftLine) => parseQuantity(line) ?? line.before ?? 0
/** « +20 » : on montre le résultat pendant la saisie. */
const relativePreview = (line: DraftLine) =>
  /^[+-]/.test(line.quantity.trim()) ? lineQuantity(line) : null
function onQuantityFocus(line: DraftLine, event: FocusEvent) {
  line.before = lineQuantity(line)
  ;(event.target as HTMLInputElement).select()
}
function onQuantityBlur(line: DraftLine) {
  line.quantity = String(lineQuantity(line))
  line.before = undefined
}
const linesRef = ref<HTMLElement | null>(null)
function focusSiblingQuantity(event: KeyboardEvent, delta: 1 | -1) {
  const inputs = [
    ...(linesRef.value?.querySelectorAll<HTMLInputElement>('input[data-qty-input]') ??
      []),
  ]
  const next = inputs[inputs.indexOf(event.target as HTMLInputElement) + delta]
  if (next) next.focus()
  else (event.target as HTMLInputElement).blur()
}
function onQuantityKey(line: DraftLine, event: KeyboardEvent) {
  if (event.key === 'Enter') {
    event.preventDefault()
    focusSiblingQuantity(event, event.shiftKey ? -1 : 1)
  } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
    event.preventDefault()
    focusSiblingQuantity(event, event.key === 'ArrowDown' ? 1 : -1)
  } else if (event.key === 'Escape') {
    // Annule la saisie sans fermer la fenêtre.
    event.preventDefault()
    event.stopPropagation()
    line.quantity = String(line.before ?? lineQuantity(line))
    ;(event.target as HTMLInputElement).blur()
  }
}
const shownLines = computed(() =>
  showAllLines.value
    ? orderLines.value
    : orderLines.value.filter(
        (line) => lineQuantity(line) > 0 || orderQuantity(line.item) > 0,
      ),
)
const hiddenLineCount = computed(() => orderLines.value.length - shownLines.value.length)
/** Prix de gros selon les quantités de cette commande. */
const orderPrices = computed(() => {
  const quantities = new Map(
    orderLines.value.map((line) => [line.item.id, lineQuantity(line)]),
  )
  return unitPrices(
    props.items,
    props.priceGroups,
    (item) => quantities.get(item.id) ?? 0,
  )
})
const linePrice = (line: DraftLine) =>
  orderPrices.value.get(line.item.id) ?? line.item.unit_price
function lineDiscount(line: DraftLine) {
  const price = linePrice(line)
  return hasDayPrice(line.item) && price === line.item.day_price
    ? weekdayNames(line.item.day_price_days)
    : 'gros'
}
const destroyQuantity = computed(() =>
  destroyBlood.value && isDestroyer(orderCompanyId.value) ? expiredBags.value : 0,
)
const orderTotals = computed(() =>
  orderLines.value.reduce(
    (totals, line) => {
      const quantity = lineQuantity(line)
      totals.price += quantity * linePrice(line)
      totals.weight += quantity * line.item.unit_weight
      totals.count += quantity > 0 ? 1 : 0
      return totals
    },
    {
      price: destroyQuantity.value * props.bloodSettings.price_per_bag,
      weight: 0,
      count: destroyQuantity.value ? 1 : 0,
    },
  ),
)

async function submitOrder() {
  if (orderCompanyId.value === '') {
    orderError.value = 'Choisissez une entreprise.'
    return
  }
  const lines = orderLines.value
    .filter((line) => lineQuantity(line) > 0)
    .map((line) => ({
      item_id: line.item.id,
      name: line.item.name,
      image_url: line.item.image_url,
      quantity: lineQuantity(line),
      unit_price: linePrice(line),
      unit_weight: line.item.unit_weight,
    }))
  if (!lines.length && !destroyQuantity.value) {
    orderError.value = 'Indiquez une quantité pour au moins un article.'
    return
  }
  orderBusy.value = true
  orderError.value = ''
  try {
    const order = await stockApi<StockOrder>('/orders', 'POST', {
      company_id: orderCompanyId.value,
      lines,
      destroy_blood: destroyQuantity.value,
    })
    orderVisible.value = false
    toast.success(`Commande ${order.company_name} enregistrée.`)
    expandedId.value = order.id
    emit('changed')
  } catch (err) {
    orderError.value = apiError(err, 'Commande impossible.')
  } finally {
    orderBusy.value = false
  }
}

/* ---------- Historique ---------- */
const companyFilter = ref<number | ''>('')
const statusFilter = ref<StockOrderStatus | ''>('')
/** Visite guidée : une commande d'exemple s'il n'y en a aucune (ce navigateur seulement). */
const tutorialDemo = useTutorialDemo()
const visibleOrders = computed(() =>
  (tutorialDemo.value && !props.orders.length ? [demoOrder()] : props.orders).filter(
    (order) =>
      (companyFilter.value === '' || order.company_id === companyFilter.value) &&
      (statusFilter.value === '' || order.status === statusFilter.value),
  ),
)
const expandedId = ref<number | null>(null)

function statusOf(key: StockOrderStatus) {
  return ORDER_STATUSES.find((entry) => entry.key === key) ?? ORDER_STATUSES[0]!
}
async function setStatus(order: StockOrder, status: StockOrderStatus) {
  try {
    await stockApi(`/orders/${order.id}/status`, 'PUT', { status })
    order.status = status
    emit('changed')
  } catch (err) {
    toast.error(apiError(err, 'Statut non enregistré.'))
  }
}
/** Poches de sang reçues avec la commande (article « Perfusion sanguine »). */
function bloodReceived(order: StockOrder) {
  const bloodIds = new Set(props.items.filter((i) => i.is_blood).map((i) => i.id))
  return order.lines
    .filter((line) => line.item_id !== null && bloodIds.has(line.item_id))
    .reduce((total, line) => total + line.quantity, 0)
}
/** Bouton affiché tant que la commande n'est pas mise en stock ; grisé tant
 *  qu'elle n'est pas livrée ou sans le droit Stock. */
function canApply(order: StockOrder) {
  return !order.applied_at
}
function applyBlocked(order: StockOrder) {
  if (!props.canOrder) return 'Réservé au pôle Stock'
  if (order.status !== 'delivered') return 'Disponible une fois la commande livrée'
  return ''
}
function appliedTitle(order: StockOrder) {
  if (!order.applied_by) return 'Stock à jour'
  return `Stock à jour · ${order.applied_by}`
}

const applying = ref<number | null>(null)
const applyVisible = ref(false)
const toApply = ref<StockOrder | null>(null)
const applyExpiry = ref('')

/** Toujours une confirmation ; la péremption n'est demandée que pour des poches reçues. */
function askApply(order: StockOrder) {
  toApply.value = order
  applyExpiry.value = ''
  applyVisible.value = true
}
async function applyOrder(order: StockOrder, bloodExpiresOn?: string) {
  applying.value = order.id
  try {
    const saved = await stockApi<StockOrder>(`/orders/${order.id}/apply`, 'POST', {
      blood_expires_on: bloodExpiresOn || null,
    })
    Object.assign(order, saved)
    toast.success('Stock mis à jour avec la commande.')
    emit('changed')
  } catch (err) {
    toast.error(apiError(err, 'Mise à jour du stock impossible.'))
  } finally {
    applying.value = null
  }
}
/** Ce que la mise à jour va faire, en une phrase. */
interface ApplyRow {
  key: string
  name: string
  image: string
  quantity: number
  kind: 'add' | 'blood' | 'destroy' | 'missing'
  /** Emplacement · stock avant → après, ou ce qui arrive à la ligne. */
  detail: string
}
/** Détail ligne par ligne de ce que la mise à jour va faire. */
const applyRows = computed<ApplyRow[]>(() => {
  const order = toApply.value
  if (!order) return []
  return order.lines
    .filter((line) => line.quantity > 0)
    .flatMap((line, index): ApplyRow[] => {
      const key = `${index}-${line.name}`
      if (isBloodDestructionLine(line)) {
        return [
          {
            key,
            name: 'Poches périmées détruites',
            image: line.image_url,
            quantity: line.quantity,
            kind: 'destroy',
            detail: 'Retirées des poches de sang',
          },
        ]
      }
      if (line.item_id === null) return []
      const item = props.items.find((entry) => entry.id === line.item_id)
      if (!item) {
        return [
          {
            key,
            name: line.name,
            image: line.image_url,
            quantity: line.quantity,
            kind: 'missing',
            detail: 'Retiré du catalogue : ignoré',
          },
        ]
      }
      const after = item.current_stock + line.quantity
      return [
        {
          key,
          name: item.name,
          image: item.image_url || line.image_url,
          quantity: line.quantity,
          kind: item.is_blood ? 'blood' : 'add',
          detail: item.is_blood
            ? `Nouveau lot · ${formatCount(item.current_stock)} → ${formatCount(after)}`
            : `${locationLabel(item.location)} · ${formatCount(item.current_stock)} → ${formatCount(after)}`,
        },
      ]
    })
})
const applyMessage = computed(() =>
  toApply.value
    ? `Commande ${toApply.value.company_name} : le stock ne peut être mis à jour qu’une fois.`
    : '',
)
const applyNeedsExpiry = computed(
  () => !!toApply.value && bloodReceived(toApply.value) > 0,
)
function confirmApply() {
  const order = toApply.value
  if (order) void applyOrder(order, applyExpiry.value)
  toApply.value = null
}

async function copyRecap(order: StockOrder) {
  try {
    await navigator.clipboard.writeText(orderRecap(order, props.items))
    toast.success('Récapitulatif copié : collez-le sur Discord.')
  } catch {
    toast.error('Copie impossible.')
  }
}
function formatOrderDate(value: string) {
  return new Date(value).toLocaleString('fr-FR', {
    day: '2-digit',
    month: '2-digit',
    year: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  })
}

const deleteVisible = ref(false)
const toDelete = ref<StockOrder | null>(null)
function askDelete(order: StockOrder) {
  toDelete.value = order
  deleteVisible.value = true
}
async function confirmDelete() {
  const order = toDelete.value
  if (!order) return
  try {
    await stockApi(`/orders/${order.id}`, 'DELETE')
    toast.success('Commande supprimée.')
    emit('changed')
  } catch (err) {
    toast.error(apiError(err, 'Suppression impossible.'))
  } finally {
    toDelete.value = null
  }
}

const companiesVisible = ref(false)
const editing = computed(
  () => orderVisible.value || deleteVisible.value || companiesVisible.value,
)
watch(editing, (value) => emit('editing', value))
onBeforeUnmount(() => emit('editing', false))
</script>

<template>
  <div class="stk-orders">
    <div class="stk-toolbar">
      <span class="stk-orders__title">À commander par entreprise</span>
      <span class="stk-toolbar__spacer" />
      <button
        v-if="props.canOrder"
        type="button"
        class="stk-button"
        @click="companiesVisible = true"
      >
        <Icon name="lucide:building-2" size="15" /> Entreprises
      </button>
      <button
        v-if="props.canOrder"
        type="button"
        class="stk-button stk-button--primary"
        data-tour="stock-new-order"
        @click="openOrder()"
      >
        <Icon name="lucide:shopping-cart" size="15" /> Nouvelle commande
      </button>
    </div>
    <p v-if="!props.canOrder" class="stk-orders__locked">
      <Icon name="lucide:lock" size="14" />
      Les commandes et les entreprises sont réservées au pôle Stock (formation « Stock »).
      Vous pouvez consulter ce qu’il faut commander et l’historique.
    </p>

    <div v-if="!companySummaries.length" class="stk-empty">
      <Icon name="lucide:building-2" size="22" />
      <p>
        Aucune entreprise commandable. Ajoutez des entreprises, puis liez-les aux
        articles.
      </p>
    </div>
    <div v-else class="stk-orders__companies">
      <article
        v-for="summary in companySummaries"
        :key="summary.company.id"
        class="stk-company-card"
        data-tour="stock-company-card"
        :class="{ 'has-order': summary.toOrderCount > 0 }"
      >
        <header>
          <span class="stk-thumb">
            <img
              v-if="summary.company.logo_url"
              :src="summary.company.logo_url"
              :alt="summary.company.name"
            />
            <Icon v-else name="lucide:building-2" size="16" />
          </span>
          <span class="stk-company-card__name">
            <strong :title="summary.company.name">{{ summary.company.name }}</strong>
            <small
              >{{ summary.itemCount }} article{{ summary.itemCount > 1 ? 's' : ''
              }}<template v-if="summary.pending">
                · {{ summary.pending }} en attente</template
              ></small
            >
          </span>
        </header>
        <dl>
          <div :class="summary.toOrderCount ? 'is-warn' : 'is-dim'">
            <dt>À commander</dt>
            <dd>
              {{ summary.toOrderCount }} article{{ summary.toOrderCount > 1 ? 's' : '' }}
            </dd>
          </div>
          <div>
            <dt>Prix</dt>
            <dd>{{ formatPrice(summary.price) }}</dd>
          </div>
          <div>
            <dt>Poids</dt>
            <dd>{{ formatWeight(summary.weight) }}</dd>
          </div>
          <div
            v-if="isDestroyer(summary.company.id)"
            :class="expiredBags ? 'is-danger' : 'is-dim'"
            title="Cette entreprise détruit les poches de sang périmées"
          >
            <dt><Icon name="lucide:droplet" size="11" /> Poches périmées</dt>
            <dd>{{ formatCount(expiredBags) }} à détruire</dd>
          </div>
        </dl>
        <button
          v-if="props.canOrder"
          type="button"
          class="stk-button"
          :class="{ 'stk-button--primary': summary.toOrderCount > 0 }"
          :disabled="!summary.itemCount"
          @click="openOrder(summary.company.id)"
        >
          <Icon name="lucide:shopping-cart" size="14" /> Commander
        </button>
      </article>
    </div>

    <div class="stk-toolbar stk-orders__history-bar">
      <span class="stk-orders__title">Historique des commandes</span>
      <span class="stk-toolbar__spacer" />
      <label class="stk-select">
        <Icon name="lucide:building-2" size="15" />
        <select v-model="companyFilter" aria-label="Filtrer par entreprise">
          <option value="">Toutes les entreprises</option>
          <option
            v-for="company in props.companies"
            :key="company.id"
            :value="company.id"
          >
            {{ company.name }}
          </option>
        </select>
      </label>
      <label class="stk-select">
        <Icon name="lucide:filter" size="15" />
        <select v-model="statusFilter" aria-label="Filtrer par statut">
          <option value="">Tous les statuts</option>
          <option v-for="status in ORDER_STATUSES" :key="status.key" :value="status.key">
            {{ status.emoji }} {{ status.label }}
          </option>
        </select>
      </label>
    </div>

    <div v-if="!visibleOrders.length" class="stk-empty">
      <Icon name="lucide:receipt" size="22" />
      <p>Aucune commande.</p>
    </div>
    <ul v-else class="stk-order-list">
      <li
        v-for="order in visibleOrders"
        :key="order.id"
        :class="{ 'is-open': expandedId === order.id }"
      >
        <div class="stk-order-row" data-tour="stock-order-row">
          <button
            type="button"
            class="stk-icon-button"
            :aria-expanded="expandedId === order.id"
            aria-label="Voir le détail"
            @click="expandedId = expandedId === order.id ? null : order.id"
          >
            <Icon
              :name="
                expandedId === order.id ? 'lucide:chevron-down' : 'lucide:chevron-right'
              "
              size="15"
            />
          </button>
          <span class="stk-order-row__main">
            <strong>{{ order.company_name }}</strong>
            <small
              >{{ formatOrderDate(order.created_at) }} · par
              {{ order.ordered_by || '—' }}</small
            >
          </span>
          <span class="stk-order-row__figure">
            <small>Articles</small>{{ order.lines.length }}
          </span>
          <span class="stk-order-row__figure">
            <small>Prix</small>{{ formatPrice(order.total_price) }}
          </span>
          <span class="stk-order-row__figure">
            <small>Poids</small>{{ formatWeight(order.total_weight) }}
          </span>
          <label
            v-if="props.canOrder"
            class="stk-select stk-order-row__status"
            data-tour="stock-order-status"
          >
            <select
              :value="order.status"
              aria-label="Statut de la commande"
              @change="
                setStatus(
                  order,
                  ($event.target as HTMLSelectElement).value as StockOrderStatus,
                )
              "
            >
              <option
                v-for="status in ORDER_STATUSES"
                :key="status.key"
                :value="status.key"
              >
                {{ status.emoji }} {{ status.label }}
              </option>
            </select>
          </label>
          <span v-else class="stk-chip" data-tour="stock-order-status"
            >{{ statusOf(order.status).emoji }} {{ statusOf(order.status).label }}</span
          >
          <button
            v-if="canApply(order)"
            type="button"
            class="stk-icon-button stk-order-apply"
            :class="{ 'is-busy': applying === order.id }"
            :disabled="!!applyBlocked(order) || applying === order.id"
            aria-label="Mettre à jour le stock"
            data-tour="stock-order-apply"
            :title="applyBlocked(order) || 'Mettre à jour le stock'"
            @click="askApply(order)"
          >
            <Icon
              :name="
                applying === order.id ? 'lucide:loader-circle' : 'lucide:package-plus'
              "
              size="14"
              :class="{ 'is-spinning': applying === order.id }"
            />
          </button>
          <span
            v-else-if="order.applied_at"
            class="stk-icon-button stk-order-applied"
            role="img"
            :aria-label="appliedTitle(order)"
            data-tour="stock-order-apply"
            :title="appliedTitle(order)"
          >
            <Icon name="lucide:package-check" size="14" />
          </span>
          <button
            type="button"
            class="stk-icon-button"
            aria-label="Copier le récapitulatif"
            data-tour="stock-order-copy"
            title="Copier le récapitulatif pour Discord"
            @click="copyRecap(order)"
          >
            <Icon name="lucide:clipboard-copy" size="14" />
          </button>
          <button
            v-if="props.canOrder"
            type="button"
            class="stk-icon-button stk-icon-button--danger"
            aria-label="Supprimer la commande"
            @click="askDelete(order)"
          >
            <Icon name="lucide:trash-2" size="14" />
          </button>
        </div>
        <table v-if="expandedId === order.id" class="stk-table stk-order-lines">
          <thead>
            <tr>
              <th class="is-left">Article</th>
              <th>Quantité</th>
              <th>Prix unité</th>
              <th>Poids</th>
              <th>Prix</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="(line, index) in order.lines" :key="index">
              <td class="is-left">
                <span class="stk-article">
                  <span class="stk-thumb">
                    <img v-if="line.image_url" :src="line.image_url" alt="" />
                    <Icon v-else name="lucide:package" size="16" />
                  </span>
                  <strong>{{ line.name }}</strong>
                </span>
              </td>
              <td>x {{ formatCount(line.quantity) }}</td>
              <td>{{ formatPrice(line.unit_price) }}</td>
              <td>{{ formatWeight(line.quantity * line.unit_weight) }}</td>
              <td>{{ formatPrice(line.quantity * line.unit_price) }}</td>
            </tr>
          </tbody>
        </table>
      </li>
    </ul>

    <ShareDialog
      v-model:visible="orderVisible"
      title="Nouvelle commande"
      :error="orderError"
      :busy="orderBusy"
      confirm-label="Passer la commande"
      @confirm="submitOrder"
    >
      <template #content>
        <div class="stk-order-form">
          <label class="stk-field">
            <span>Entreprise</span>
            <select v-model="orderCompanyId" class="stk-input">
              <option value="" disabled>Sélectionner une entreprise</option>
              <option
                v-for="summary in companySummaries"
                :key="summary.company.id"
                :value="summary.company.id"
              >
                {{ summary.company.name }}
              </option>
            </select>
          </label>

          <p v-if="orderCompanyId === ''" class="stk-note">
            Choisissez l’entreprise : ses articles arrivent avec la quantité à commander,
            que vous pouvez ajuster.
          </p>
          <label
            v-if="isDestroyer(orderCompanyId)"
            class="stk-destroy"
            :class="{ 'is-on': destroyBlood && expiredBags, 'is-disabled': !expiredBags }"
          >
            <span class="stk-thumb">
              <img v-if="bloodImage" :src="bloodImage" alt="" />
              <Icon v-else name="lucide:droplet" size="16" />
            </span>
            <span class="stk-order-form__name">
              <strong>Destruction des poches périmées</strong>
              <small v-if="expiredBags">
                {{ formatCount(expiredBags) }} poche{{
                  expiredBags > 1 ? 's' : ''
                }}
                périmée{{ expiredBags > 1 ? 's' : '' }} ·
                {{ formatPrice(props.bloodSettings.price_per_bag) }} la poche · retirées
                du stock à la mise à jour, une fois livrée
              </small>
              <small v-else>Aucune poche périmée à détruire.</small>
            </span>
            <span class="stk-switch">
              <input
                v-model="destroyBlood"
                type="checkbox"
                role="switch"
                :disabled="!expiredBags"
                aria-label="Joindre la destruction des poches périmées à la commande"
              />
              <span class="stk-switch__track" aria-hidden="true" />
              <span class="stk-switch__label">{{
                destroyBlood && expiredBags ? 'Jointe' : 'Joindre'
              }}</span>
            </span>
            <span class="stk-order-form__total">
              {{ formatPrice(expiredBags * props.bloodSettings.price_per_bag) }}
              <small>{{
                destroyBlood && expiredBags ? 'ajouté au total' : 'non inclus'
              }}</small>
            </span>
          </label>
          <p v-if="orderCompanyId !== '' && !orderLines.length" class="stk-note">
            Aucun article n’est lié à cette entreprise.
          </p>
          <template v-if="orderCompanyId !== '' && orderLines.length">
            <ul ref="linesRef" class="stk-order-form__lines">
              <li
                v-for="line in shownLines"
                :key="line.item.id"
                :class="{ 'is-selected': lineQuantity(line) > 0 }"
              >
                <span class="stk-thumb">
                  <img v-if="line.item.image_url" :src="line.item.image_url" alt="" />
                  <Icon v-else name="lucide:package" size="16" />
                </span>
                <span class="stk-order-form__name">
                  <strong>{{ line.item.name }}</strong>
                  <small
                    >{{ locationLabel(line.item.location) }} ·
                    <template v-if="linePrice(line) !== line.item.unit_price"
                      ><s>{{ formatPrice(line.item.unit_price) }}</s>
                      <b class="stk-bulk"
                        >{{ formatPrice(linePrice(line)) }} ({{ lineDiscount(line) }})</b
                      ></template
                    ><template v-else>{{ formatPrice(line.item.unit_price) }}</template>
                    ·
                    {{ formatWeight(line.item.unit_weight) }} · stock
                    {{ line.item.current_stock }}/{{ line.item.base_stock }}</small
                  >
                </span>
                <span v-if="line.item.out_of_stock" class="stk-chip stk-chip--danger"
                  >Rupture</span
                >
                <span
                  class="stk-stock"
                  :class="{ 'is-dirty': parseQuantity(line) === null }"
                >
                  <span v-if="relativePreview(line) !== null" class="stk-stock__preview"
                    >→ {{ formatCount(relativePreview(line)!) }}</span
                  >
                  <input
                    v-model="line.quantity"
                    data-qty-input
                    type="text"
                    inputmode="numeric"
                    autocomplete="off"
                    :aria-label="`Quantité de ${line.item.name}`"
                    title="Tapez la quantité, ou +10 / -5. Entrée : ligne suivante."
                    @focus="onQuantityFocus(line, $event)"
                    @blur="onQuantityBlur(line)"
                    @keydown="onQuantityKey(line, $event)"
                  />
                </span>
                <span class="stk-order-form__total">
                  {{ formatPrice(lineQuantity(line) * linePrice(line)) }}
                  <small>{{
                    formatWeight(lineQuantity(line) * line.item.unit_weight)
                  }}</small>
                </span>
              </li>
            </ul>
            <button
              v-if="hiddenLineCount > 0 || showAllLines"
              type="button"
              class="stk-button"
              @click="showAllLines = !showAllLines"
            >
              <Icon :name="showAllLines ? 'lucide:eye-off' : 'lucide:eye'" size="14" />
              {{
                showAllLines
                  ? 'Masquer les articles sans commande'
                  : `Afficher les ${hiddenLineCount} autres articles`
              }}
            </button>
            <div class="stk-meters">
              <div class="stk-meter">
                <span>Lignes</span>
                <strong>{{ orderTotals.count }}</strong>
              </div>
              <div class="stk-meter">
                <span>Poids total</span>
                <strong>{{ formatWeight(orderTotals.weight) }}</strong>
              </div>
              <div class="stk-meter stk-meter--accent">
                <span>Prix total</span>
                <strong>{{ formatPrice(orderTotals.price) }}</strong>
              </div>
            </div>
          </template>
        </div>
      </template>
    </ShareDialog>

    <ConfirmDialog
      v-model:visible="deleteVisible"
      title="Supprimer la commande"
      :message="`Supprimer la commande ${toDelete?.company_name ?? ''} de l’historique ?`"
      confirm-label="Supprimer"
      danger
      icon="lucide:trash-2"
      @confirm="confirmDelete"
    />
    <ConfirmDialog
      v-model:visible="applyVisible"
      title="Mettre à jour le stock"
      :message="applyMessage"
      wide
      confirm-label="Mettre à jour"
      icon="lucide:package-check"
      :confirm-disabled="applyNeedsExpiry && !applyExpiry"
      @confirm="confirmApply"
    >
      <template #content>
        <div class="stk-apply">
          <p class="stk-apply__label">Ce qui change</p>
          <ul v-if="applyRows.length" class="stk-apply-list">
            <li
              v-for="row in applyRows"
              :key="row.key"
              class="stk-apply-row"
              :class="`is-${row.kind}`"
            >
              <span class="stk-thumb stk-apply-row__thumb">
                <img v-if="row.image" :src="row.image" alt="" />
                <Icon v-else name="lucide:package" size="15" />
              </span>
              <span class="stk-apply-row__main">
                <strong>{{ row.name }}</strong>
                <small>{{ row.detail }}</small>
              </span>
              <span class="stk-apply-row__qty"
                >{{ row.kind === 'destroy' ? '−' : row.kind === 'missing' ? '' : '+'
                }}{{ formatCount(row.quantity) }}</span
              >
            </li>
          </ul>
          <p v-else class="stk-apply-empty">Aucune ligne ne change le stock.</p>
          <label v-if="applyNeedsExpiry" class="stk-field stk-apply-expiry">
            <span>Péremption des poches reçues <i>*</i></span>
            <input v-model="applyExpiry" type="date" />
          </label>
        </div>
      </template>
    </ConfirmDialog>
    <StockCompaniesDialog
      v-model:visible="companiesVisible"
      :companies="props.companies"
      @changed="emit('changed')"
    />
  </div>
</template>

<style scoped>
.stk-orders {
  display: grid;
  gap: 14px;
}
.stk-orders__title {
  color: var(--dp-text-2);
  font-size: 10px;
  font-weight: 750;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}
.stk-orders__locked {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0;
  padding: 10px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 11px;
  color: var(--dp-text-2);
  background: color-mix(in srgb, var(--dp-bg) 40%, transparent);
  font-size: 11px;
}
.stk-orders__history-bar {
  margin-top: 8px;
}
.stk-orders__companies {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
  gap: 10px;
}
.stk-company-card {
  display: flex;
  flex-direction: column;
  gap: 12px;
  min-width: 0;
  padding: 14px;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background: color-mix(in srgb, var(--dp-bg) 40%, transparent);
}
.stk-company-card.has-order {
  border-color: var(--dp-warn-line);
}
.stk-company-card header {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}
.stk-company-card__name {
  display: grid;
  min-width: 0;
  gap: 2px;
}
.stk-company-card__name strong {
  overflow: hidden;
  font-size: 13px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.stk-company-card__name small {
  color: var(--dp-text-dim);
  font-size: 10px;
}
/* Une ligne par valeur : libellé à gauche, valeur à droite, jamais sur 2 lignes. */
.stk-company-card dl {
  display: grid;
  gap: 0;
  margin: 0;
  border-top: 1px solid color-mix(in srgb, var(--dp-line) 70%, transparent);
}
.stk-company-card dl > div {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 10px;
  padding: 6px 0;
  border-bottom: 1px solid color-mix(in srgb, var(--dp-line) 45%, transparent);
}
.stk-company-card dt {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  color: var(--dp-text-dim);
  font-size: 10.5px;
  white-space: nowrap;
}
.stk-company-card dd {
  margin: 0;
  font-size: 12px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}
.stk-company-card dl > .is-warn dd {
  color: var(--dp-warn);
}
.stk-company-card dl > .is-danger dt,
.stk-company-card dl > .is-danger dd {
  color: var(--dp-danger);
}
.stk-company-card dl > .is-dim dd {
  color: var(--dp-text-dim);
}
.stk-company-card > .stk-button {
  margin-top: auto;
}
/* Destruction des poches : présentée comme une ligne de la commande. */
.stk-destroy {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 7px 10px;
  border: 1px dashed var(--dp-line);
  border-radius: 11px;
  cursor: pointer;
  transition:
    border-color 0.15s,
    background 0.15s;
}
.stk-destroy:hover {
  border-color: var(--dp-danger-line);
}
.stk-destroy.is-on {
  border-style: solid;
  border-color: var(--dp-danger-line);
  background: var(--dp-danger-soft);
}
.stk-destroy.is-on .stk-order-form__total {
  color: var(--dp-danger);
}
.stk-destroy:not(.is-on) .stk-order-form__total {
  color: var(--dp-text-dim);
}
.stk-destroy.is-disabled {
  opacity: 0.55;
  cursor: default;
}
.stk-switch {
  position: relative;
  display: inline-flex;
  align-items: center;
  gap: 7px;
}
.stk-switch input {
  position: absolute;
  inset: 0;
  margin: 0;
  opacity: 0;
  cursor: inherit;
}
.stk-switch__track {
  position: relative;
  width: 32px;
  height: 18px;
  border-radius: 999px;
  background: var(--dp-line);
  transition: background 0.15s;
}
.stk-switch__track::after {
  position: absolute;
  top: 2px;
  left: 2px;
  width: 14px;
  height: 14px;
  border-radius: 50%;
  background: var(--dp-text);
  content: '';
  transition: transform 0.15s;
}
.stk-switch input:checked + .stk-switch__track {
  background: var(--dp-danger);
}
.stk-switch input:checked + .stk-switch__track::after {
  transform: translateX(14px);
}
.stk-switch input:focus-visible + .stk-switch__track {
  box-shadow: 0 0 0 3px var(--dp-danger-soft);
}
.stk-switch__label {
  min-width: 42px;
  color: var(--dp-text-dim);
  font-size: 11px;
  font-weight: 650;
}
.stk-destroy.is-on .stk-switch__label {
  color: var(--dp-danger);
}
.stk-bulk {
  color: var(--dp-accent);
}
.stk-order-list {
  display: grid;
  gap: 8px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.stk-order-list > li {
  overflow: hidden;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
}
.stk-order-list > li.is-open {
  border-color: var(--dp-accent-line);
}
/* Mettre à jour le stock : icône verte comme ses voisines copier / supprimer. */
.stk-order-apply {
  color: var(--dp-accent);
}
.stk-order-apply:hover:not(:disabled) {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.stk-order-apply.is-busy {
  cursor: progress;
}
.stk-order-apply .is-spinning {
  animation: stk-spin 0.9s linear infinite;
}
@keyframes stk-spin {
  to {
    transform: rotate(360deg);
  }
}
/* Déjà fait : même icône, grisée, sans clic. */
.stk-order-applied,
.stk-icon-button.stk-order-applied:hover {
  border-color: transparent;
  color: var(--dp-text-dim);
  background: transparent;
  opacity: 0.55;
  cursor: help;
}
/* Remplit la fenêtre (jusqu'à 90 % de l'écran, comme une nouvelle commande) :
   seule la liste défile, l'en-tête et les boutons restent visibles. */
.stk-apply {
  display: flex;
  flex: 1 1 auto;
  flex-direction: column;
  gap: 10px;
  min-height: 0;
  padding: 18px 24px 20px;
}
.stk-apply__label {
  margin: 0;
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.stk-apply-list {
  display: grid;
  flex: 1 1 auto;
  align-content: start;
  gap: 6px;
  min-height: 0;
  margin: 0;
  padding: 0;
  overflow-y: auto;
  list-style: none;
  /* L'espace gardé à droite évite que la barre touche les cartes. */
  scrollbar-gutter: stable;
  padding-right: 4px;
}
.stk-apply-row {
  display: flex;
  align-items: center;
  gap: 10px;
  min-height: 46px;
  padding: 6px 14px 6px 8px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
}
.stk-apply-row__thumb {
  width: 32px;
  height: 32px;
  flex-basis: 32px;
}
.stk-apply-row__main {
  display: grid;
  flex: 1;
  min-width: 0;
  gap: 2px;
}
.stk-apply-row__main strong {
  overflow: hidden;
  color: var(--dp-text);
  font-size: 13px;
  font-weight: 650;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.stk-apply-row__main small {
  color: var(--dp-text-dim);
  font-size: 11px;
  font-variant-numeric: tabular-nums;
}
.stk-apply-row__qty {
  padding: 3px 9px;
  border-radius: 99px;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
  font-size: 12px;
  font-weight: 750;
  font-variant-numeric: tabular-nums;
}
.stk-apply-row.is-destroy .stk-apply-row__qty {
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}
.stk-apply-row.is-missing {
  opacity: 0.55;
}
.stk-apply-row.is-missing .stk-apply-row__qty {
  color: var(--dp-text-dim);
  background: transparent;
  text-decoration: line-through;
}
.stk-apply-empty {
  margin: 0;
  color: var(--dp-text-dim);
  font-size: 12px;
}
.stk-apply-expiry {
  margin-top: 4px;
}
.stk-order-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px;
  padding: 8px 10px;
}
.stk-order-row__main {
  display: grid;
  flex: 1;
  min-width: 180px;
  gap: 2px;
}
.stk-order-row__main strong {
  font-size: 12px;
}
.stk-order-row__main small,
.stk-order-row__figure small {
  color: var(--dp-text-dim);
  font-size: 9px;
}
.stk-order-row__figure {
  display: grid;
  min-width: 80px;
  font-size: 11px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
  text-align: right;
}
.stk-order-row__status {
  min-height: 32px;
}
.stk-order-lines {
  min-width: 0;
  border-top: 1px solid var(--dp-line);
}
.stk-order-form {
  display: grid;
  gap: 14px;
}
.stk-order-form__lines {
  display: grid;
  gap: 6px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.stk-order-form__lines li {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 7px 10px;
  border: 1px solid var(--dp-line);
  border-radius: 11px;
}
.stk-order-form__lines li.is-selected {
  border-color: var(--dp-accent-line);
  background: var(--dp-accent-soft);
}
.stk-order-form__name {
  display: grid;
  flex: 1;
  min-width: 0;
  gap: 2px;
}
.stk-order-form__name strong {
  font-size: 12px;
}
.stk-order-form__name small {
  color: var(--dp-text-dim);
  font-size: 10px;
}
.stk-order-form__total {
  display: grid;
  min-width: 86px;
  font-size: 11px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
  text-align: right;
}
.stk-order-form__total small {
  color: var(--dp-text-dim);
  font-weight: 500;
}
</style>
