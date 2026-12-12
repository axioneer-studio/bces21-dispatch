<script setup lang="ts">
import { onClickOutside } from '@vueuse/core'
import ShareDialog from '~/components/ShareDialog.vue'
import ConfirmDialog from '~/components/ConfirmDialog.vue'
import { useAppToast } from '~/composables/useAppToast'
import { useTouchSort } from '~/composables/useTouchSort'
import {
  STOCK_EMOJIS,
  STOCK_LOCATIONS,
  apiError,
  formatCount,
  formatDateTime,
  formatPrice,
  formatWeight,
  WEEKDAYS,
  hasDayPrice,
  weekdayNames,
  isStale,
  orderQuantity,
  stockApi,
  stockName,
  type StockCompany,
  type StockItem,
  type StockLocation,
  type StockLocationKey,
  type StockPriceGroup,
} from '~/utils/stock'

/**
 * Articles d'un emplacement (Frigo, Placards, Poches de sang) : stock de base,
 * stock actuel modifiable sur place, quantité à commander (arrondie à la
 * dizaine comme dans le tableur), ordre libre par glisser-déposer.
 */
const props = defineProps<{
  locationKey: StockLocationKey
  location: StockLocation | null
  items: StockItem[]
  /** Tous les articles, pour lister les membres des groupes de prix de gros. */
  allItems: StockItem[]
  /** Prix unitaire appliqué (prix de gros compris), par article. */
  prices: Map<number, number>
  priceGroups: StockPriceGroup[]
  companies: StockCompany[]
  /** Pôle Stock : gérer les articles (ajout, modification, ordre) et les entreprises. */
  canManage: boolean
}>()
const emit = defineEmits<{
  (e: 'changed'): void
  (e: 'editing', value: boolean): void
}>()

const toast = useAppToast()

/* ---------- Filtres ---------- */
const search = ref('')
const companyFilter = ref<number | ''>('')
const onlyToOrder = ref(false)
const filtering = computed(
  () => Boolean(search.value.trim()) || companyFilter.value !== '' || onlyToOrder.value,
)
const visibleItems = computed(() => {
  const query = stockName(search.value.trim())
  return props.items.filter((item) => {
    if (query && !stockName(item.name).includes(query)) return false
    if (companyFilter.value !== '' && !item.company_ids.includes(companyFilter.value))
      return false
    if (onlyToOrder.value && orderQuantity(item) === 0) return false
    return true
  })
})
const companiesById = computed(
  () => new Map(props.companies.map((company) => [company.id, company])),
)
const locationCompanies = computed(() => {
  const ids = new Set(props.items.flatMap((item) => item.company_ids))
  return props.companies.filter((company) => ids.has(company.id))
})

/* ---------- Totaux (comme les cellules du tableur) ---------- */
function priceOf(item: StockItem) {
  return props.prices.get(item.id) ?? item.unit_price
}
const groupsById = computed(
  () => new Map(props.priceGroups.map((group) => [group.id, group])),
)
/** Réduction appliquée aujourd'hui : « vendredi », « gros »… */
function appliedLabel(item: StockItem): string | null {
  const price = priceOf(item)
  if (price >= item.unit_price) return null
  if (hasDayPrice(item) && price === item.day_price)
    return weekdayNames(item.day_price_days)
  return 'gros'
}
/** Réductions possibles qui ne s'appliquent pas aujourd'hui. */
function priceHints(item: StockItem): string[] {
  const hints: string[] = []
  const applied = priceOf(item)
  if (
    item.price_group_id !== null &&
    item.bulk_price > 0 &&
    applied !== item.bulk_price
  ) {
    hints.push(`gros ${formatPrice(item.bulk_price)}`)
  }
  if (item.day_price > 0 && item.day_price_days.length && applied !== item.day_price) {
    hints.push(`${weekdayNames(item.day_price_days)} ${formatPrice(item.day_price)}`)
  }
  return hints
}
const stale = computed(() => isStale(props.location?.updated_at ?? null))
const totalWeight = computed(() =>
  props.items.reduce((sum, item) => sum + item.current_stock * item.unit_weight, 0),
)
const orderWeight = computed(() =>
  props.items.reduce((sum, item) => sum + orderQuantity(item) * item.unit_weight, 0),
)
const orderPrice = computed(() =>
  props.items.reduce((sum, item) => sum + orderQuantity(item) * priceOf(item), 0),
)
const capacity = computed(() => props.location?.capacity_kg ?? 0)
const remaining = computed(() => capacity.value - totalWeight.value)
const fillPercent = computed(() =>
  capacity.value > 0 ? Math.min(100, (totalWeight.value / capacity.value) * 100) : 0,
)
const visibleTotals = computed(() => ({
  weight: visibleItems.value.reduce(
    (sum, item) => sum + item.current_stock * item.unit_weight,
    0,
  ),
  order: visibleItems.value.reduce((sum, item) => sum + orderQuantity(item), 0),
  price: visibleItems.value.reduce(
    (sum, item) => sum + orderQuantity(item) * priceOf(item),
    0,
  ),
  orderWeight: visibleItems.value.reduce(
    (sum, item) => sum + orderQuantity(item) * item.unit_weight,
    0,
  ),
}))

/* ---------- Stock actuel modifiable sur place ----------
 * Pensé pour l'inventaire : on tape la valeur comptée (ou « +20 » / « -5 »
 * pour ajouter ou retirer), Entrée enregistre et passe à la ligne suivante,
 * comme dans le tableur. */
const drafts = reactive<Record<number, string>>({})
const savingIds = ref(new Set<number>())
/** Lignes enregistrées à l'instant : coche verte pendant un court moment. */
const savedIds = ref(new Set<number>())
const tableWrap = ref<HTMLElement | null>(null)

function draftValue(item: StockItem) {
  return drafts[item.id] ?? String(item.current_stock)
}
/** Valeur visée par la saisie : nombre, ou « +N » / « -N » sur le stock actuel. */
function parseDraft(item: StockItem, raw: string): number | null {
  const text = raw.replace(/\s/g, '').replace(',', '.')
  const relative = /^([+-])(\d+)$/.exec(text)
  if (relative) {
    const delta = Number(relative[2]) * (relative[1] === '-' ? -1 : 1)
    return Math.max(0, item.current_stock + delta)
  }
  if (!/^\d+$/.test(text)) return null
  return Number(text)
}
function draftTarget(item: StockItem): number | null {
  const raw = drafts[item.id]
  return raw === undefined ? item.current_stock : parseDraft(item, raw)
}
function isDirty(item: StockItem) {
  return drafts[item.id] !== undefined && draftTarget(item) !== item.current_stock
}
/** « +20 » : on montre le résultat avant d'enregistrer. */
function relativePreview(item: StockItem) {
  const raw = drafts[item.id]
  if (!raw || !/^[+-]/.test(raw.trim())) return null
  return draftTarget(item)
}
function setDraft(item: StockItem, value: string) {
  drafts[item.id] = value
}
function flashSaved(id: number) {
  savedIds.value = new Set(savedIds.value).add(id)
  setTimeout(() => {
    const next = new Set(savedIds.value)
    next.delete(id)
    savedIds.value = next
  }, 1600)
}
async function commitCurrent(item: StockItem) {
  const raw = drafts[item.id]
  if (raw === undefined) return
  if (raw.trim() === '') {
    delete drafts[item.id]
    return
  }
  const value = parseDraft(item, raw)
  if (value === null) {
    toast.error('Tapez un nombre (ou +10 / -5 pour ajouter ou retirer).')
    delete drafts[item.id]
    return
  }
  if (value === item.current_stock) {
    delete drafts[item.id]
    return
  }
  savingIds.value = new Set(savingIds.value).add(item.id)
  try {
    const updated = await stockApi<StockItem>(`/items/${item.id}/current`, 'PATCH', {
      current_stock: value,
    })
    item.current_stock = updated.current_stock
    delete drafts[item.id]
    flashSaved(item.id)
    emit('changed')
  } catch (err) {
    toast.error(apiError(err, 'Mise à jour du stock impossible.'))
  } finally {
    const next = new Set(savingIds.value)
    next.delete(item.id)
    savingIds.value = next
  }
}
function cancelDraft(item: StockItem, event: KeyboardEvent) {
  delete drafts[item.id]
  ;(event.target as HTMLInputElement).blur()
}
/** Entrée / flèches : passe au champ de la ligne suivante ou précédente. */
function focusSibling(event: KeyboardEvent, delta: 1 | -1) {
  const inputs = [
    ...(tableWrap.value?.querySelectorAll<HTMLInputElement>('input[data-stock-input]') ??
      []),
  ]
  const index = inputs.indexOf(event.target as HTMLInputElement)
  const next = inputs[index + delta]
  if (next) {
    next.focus()
  } else {
    ;(event.target as HTMLInputElement).blur()
  }
}
function onStockKey(item: StockItem, event: KeyboardEvent) {
  if (event.key === 'Enter') {
    event.preventDefault()
    focusSibling(event, event.shiftKey ? -1 : 1)
  } else if (event.key === 'ArrowDown') {
    event.preventDefault()
    focusSibling(event, 1)
  } else if (event.key === 'ArrowUp') {
    event.preventDefault()
    focusSibling(event, -1)
  } else if (event.key === 'Escape') {
    cancelDraft(item, event)
  }
}

/* ---------- Ordre (glisser-déposer) ---------- */
/** « Perfusion sanguine » reste épinglée en haut : hors tri et hors glisser-déposer. */
const sortableIds = computed(() =>
  props.items.filter((item) => !item.is_blood).map((item) => item.id),
)
const visibleSortable = computed(() =>
  visibleItems.value.filter((item) => !item.is_blood),
)
const canReorder = computed(() => props.canManage && !filtering.value)
const dragId = ref<number | null>(null)
const dropId = ref<number | null>(null)
/** Seule la poignée lance le glisser : la saisie du stock reste normale. */
const armedId = ref<number | null>(null)

function onDragStart(item: StockItem, event: DragEvent) {
  if (!canReorder.value || item.is_blood) return
  dragId.value = item.id
  event.dataTransfer?.setData('text/plain', String(item.id))
  if (event.dataTransfer) event.dataTransfer.effectAllowed = 'move'
}
function onDragOver(item: StockItem, event: DragEvent) {
  if (dragId.value === null || item.is_blood) return
  event.preventDefault()
  dropId.value = item.id
}
function onDragEnd() {
  armedId.value = null
  dragId.value = null
  dropId.value = null
}
async function onDrop(target: StockItem) {
  const sourceId = dragId.value
  onDragEnd()
  if (sourceId === null || sourceId === target.id || target.is_blood) return
  const ids = [...sortableIds.value]
  const from = ids.indexOf(sourceId)
  ids.splice(from, 1)
  ids.splice(ids.indexOf(target.id), 0, sourceId)
  await saveOrder(ids)
}
/** Même tri au doigt : appui long sur la poignée, puis glisser. */
useTouchSort(tableWrap, {
  canStart: (id) =>
    canReorder.value && props.items.some((item) => item.id === id && !item.is_blood),
  onStart: (id) => {
    dragId.value = id
  },
  onOver: (id) => {
    const target = props.items.find((item) => item.id === id)
    dropId.value = target && !target.is_blood ? target.id : null
  },
  onDrop: () => {
    const target = props.items.find((item) => item.id === dropId.value)
    if (target) void onDrop(target)
    else onDragEnd()
  },
  onCancel: onDragEnd,
})
async function move(item: StockItem, delta: -1 | 1) {
  const ids = [...sortableIds.value]
  const index = ids.indexOf(item.id)
  const target = index + delta
  if (target < 0 || target >= ids.length) return
  ;[ids[index], ids[target]] = [ids[target]!, ids[index]!]
  await saveOrder(ids)
}
async function saveOrder(ids: number[]) {
  // Affichage immédiat, avant la réponse du serveur.
  ids.forEach((id, position) => {
    const item = props.items.find((entry) => entry.id === id)
    if (item) item.position = position
  })
  try {
    await stockApi('/items/order', 'PUT', {
      location: props.locationKey,
      item_ids: ids,
    })
  } catch (err) {
    toast.error(apiError(err, 'Ordre non enregistré.'))
  }
  emit('changed')
}
const sortConfirmVisible = ref(false)
async function sortAlphabetically() {
  try {
    await stockApi('/items/sort', 'POST', { location: props.locationKey })
    toast.success('Articles triés par ordre alphabétique.')
    emit('changed')
  } catch (err) {
    toast.error(apiError(err, 'Tri impossible.'))
  }
}

async function markUpdated() {
  try {
    await stockApi(`/locations/${props.locationKey}/updated`, 'POST')
    toast.success('Mise à jour enregistrée.')
    emit('changed')
  } catch (err) {
    toast.error(apiError(err, 'Mise à jour impossible.'))
  }
}

/* ---------- Capacité ---------- */
const capacityVisible = ref(false)
const capacityDraft = ref('')
const capacityBusy = ref(false)
const capacityError = ref('')
function openCapacity() {
  capacityDraft.value = String(capacity.value)
  capacityError.value = ''
  capacityVisible.value = true
}
async function saveCapacity() {
  const value = Number(capacityDraft.value)
  if (!Number.isFinite(value) || value < 0) {
    capacityError.value = 'Capacité invalide.'
    return
  }
  capacityBusy.value = true
  try {
    await stockApi(`/locations/${props.locationKey}`, 'PUT', { capacity_kg: value })
    capacityVisible.value = false
    emit('changed')
  } catch (err) {
    capacityError.value = apiError(err, 'Enregistrement impossible.')
  } finally {
    capacityBusy.value = false
  }
}

/* ---------- Ajout / modification d'un article ---------- */
const itemDialogVisible = ref(false)
/** « Perfusion sanguine » : seuls le poids et le stock de base se modifient. */
const editingBlood = computed(
  () =>
    editingId.value !== null &&
    props.items.some((item) => item.id === editingId.value && item.is_blood),
)
const editingId = ref<number | null>(null)
const itemBusy = ref(false)
const itemError = ref('')
const itemForm = reactive({
  location: props.locationKey as StockLocationKey,
  name: '',
  emoji: '',
  image_url: '',
  unit_price: '0',
  unit_weight: '0',
  base_stock: '0',
  current_stock: '0',
  out_of_stock: false,
  price_group_id: '' as number | '',
  bulk_price: '0',
  day_price: '0',
  day_price_days: [] as number[],
  company_ids: [] as number[],
})
const imageBroken = ref(false)
watch(
  () => itemForm.image_url,
  () => (imageBroken.value = false),
)
const formOrderQuantity = computed(() =>
  orderQuantity({
    base_stock: Number(itemForm.base_stock) || 0,
    current_stock: Number(itemForm.current_stock) || 0,
    out_of_stock: itemForm.out_of_stock,
  }),
)

function openItemDialog(item?: StockItem) {
  editingId.value = item?.id ?? null
  itemError.value = ''
  itemForm.location = item?.location ?? props.locationKey
  itemForm.name = item?.name ?? ''
  itemForm.emoji = item?.emoji ?? ''
  itemForm.image_url = item?.image_url ?? ''
  itemForm.unit_price = String(item?.unit_price ?? 0)
  itemForm.unit_weight = String(item?.unit_weight ?? 0)
  itemForm.base_stock = String(item?.base_stock ?? 0)
  itemForm.current_stock = String(item?.current_stock ?? 0)
  itemForm.out_of_stock = item?.out_of_stock ?? false
  itemForm.price_group_id = item?.price_group_id ?? ''
  itemForm.bulk_price = String(item?.bulk_price ?? 0)
  itemForm.day_price = String(item?.day_price ?? 0)
  itemForm.day_price_days = [...(item?.day_price_days ?? [])]
  itemForm.company_ids = [...(item?.company_ids ?? [])]
  itemDialogVisible.value = true
}
const emojiOpen = ref(false)
const emojiZone = ref<HTMLElement | null>(null)
onClickOutside(emojiZone, () => (emojiOpen.value = false))
watch(itemDialogVisible, () => (emojiOpen.value = false))
function pickEmoji(emoji: string) {
  itemForm.emoji = emoji
  emojiOpen.value = false
}
function toggleDay(day: number) {
  itemForm.day_price_days = itemForm.day_price_days.includes(day)
    ? itemForm.day_price_days.filter((entry) => entry !== day)
    : [...itemForm.day_price_days, day].sort()
}
function toggleCompany(id: number) {
  itemForm.company_ids = itemForm.company_ids.includes(id)
    ? itemForm.company_ids.filter((entry) => entry !== id)
    : [...itemForm.company_ids, id]
}
function numberField(value: string, integer: boolean): number | null {
  const parsed = Number(String(value).replace(',', '.'))
  if (!Number.isFinite(parsed) || parsed < 0) return null
  return integer ? Math.floor(parsed) : parsed
}
async function saveItem() {
  const payload = {
    location: itemForm.location,
    name: itemForm.name.trim(),
    emoji: itemForm.emoji.trim(),
    image_url: itemForm.image_url.trim(),
    unit_price: numberField(itemForm.unit_price, false),
    unit_weight: numberField(itemForm.unit_weight, false),
    base_stock: numberField(itemForm.base_stock, true),
    current_stock: numberField(itemForm.current_stock, true),
    out_of_stock: itemForm.out_of_stock,
    price_group_id: itemForm.price_group_id === '' ? null : itemForm.price_group_id,
    bulk_price: numberField(itemForm.bulk_price, false),
    day_price: numberField(itemForm.day_price, false),
    day_price_days: itemForm.day_price_days,
    company_ids: itemForm.company_ids,
  }
  if (!payload.name) {
    itemError.value = 'Le nom de l’article est obligatoire.'
    return
  }
  if (
    [
      payload.unit_price,
      payload.unit_weight,
      payload.base_stock,
      payload.current_stock,
      payload.bulk_price,
      payload.day_price,
    ].some((value) => value === null)
  ) {
    itemError.value = 'Les prix, poids et stocks doivent être des nombres positifs.'
    return
  }
  itemBusy.value = true
  itemError.value = ''
  try {
    if (editingId.value === null) {
      await stockApi('/items', 'POST', payload)
      toast.success(`${payload.name} ajouté.`)
    } else {
      await stockApi(`/items/${editingId.value}`, 'PUT', payload)
      toast.success(`${payload.name} modifié.`)
    }
    itemDialogVisible.value = false
    emit('changed')
  } catch (err) {
    itemError.value = apiError(err, 'Enregistrement impossible.')
  } finally {
    itemBusy.value = false
  }
}

/* ---------- Suppression ---------- */
const deleteVisible = ref(false)
const toDelete = ref<StockItem | null>(null)
function askDelete(item: StockItem) {
  toDelete.value = item
  deleteVisible.value = true
}
async function confirmDelete() {
  const item = toDelete.value
  if (!item) return
  try {
    await stockApi(`/items/${item.id}`, 'DELETE')
    toast.success(`${item.name} supprimé.`)
    emit('changed')
  } catch (err) {
    toast.error(apiError(err, 'Suppression impossible.'))
  } finally {
    toDelete.value = null
  }
}

const companiesVisible = ref(false)
const groupsVisible = ref(false)
/** Les poches de sang ne sont pas des articles : pas d'emplacement « sang » ici. */
const itemLocations = STOCK_LOCATIONS.filter((entry) => entry.key !== 'sang')

/* Pas de rafraîchissement en arrière-plan pendant une saisie. */
const focusedInput = ref(false)
const editing = computed(
  () =>
    itemDialogVisible.value ||
    deleteVisible.value ||
    capacityVisible.value ||
    companiesVisible.value ||
    groupsVisible.value ||
    sortConfirmVisible.value ||
    focusedInput.value ||
    Object.keys(drafts).length > 0 ||
    dragId.value !== null,
)
watch(editing, (value) => emit('editing', value))
onBeforeUnmount(() => emit('editing', false))

const brokenImages = ref(new Set<number>())
function markBroken(id: number) {
  brokenImages.value = new Set(brokenImages.value).add(id)
}
</script>

<template>
  <div class="stk-panel">
    <div class="stk-meters" data-tour="stock-meters">
      <div class="stk-meter">
        <span>Poids stocké</span>
        <strong>{{ formatWeight(totalWeight) }}</strong>
        <div
          class="stk-meter__bar"
          :class="{
            'is-warn': fillPercent >= 80 && fillPercent < 100,
            'is-danger': fillPercent >= 100,
          }"
        >
          <i :style="{ width: `${fillPercent}%` }"></i>
        </div>
        <small>
          sur {{ formatWeight(capacity) }}
          <button
            v-if="props.canManage"
            type="button"
            class="stk-link"
            @click="openCapacity"
          >
            modifier
          </button>
        </small>
      </div>
      <div
        class="stk-meter"
        :class="remaining < orderWeight ? 'stk-meter--danger' : 'stk-meter--accent'"
      >
        <span>Place restante</span>
        <strong>{{ formatWeight(remaining) }}</strong>
        <small v-if="remaining < orderWeight">
          Pas assez de place pour toute la commande.
        </small>
        <small v-else>Après commande : {{ formatWeight(remaining - orderWeight) }}</small>
      </div>
      <div class="stk-meter stk-meter--warn">
        <span>À commander</span>
        <strong>{{ formatPrice(orderPrice) }}</strong>
        <small>{{ formatWeight(orderWeight) }} à recevoir</small>
      </div>
      <div class="stk-meter" :class="{ 'stk-meter--danger': stale }">
        <span>Dernière mise à jour</span>
        <strong class="stk-meter__date">{{
          formatDateTime(props.location?.updated_at ?? null)
        }}</strong>
        <small v-if="props.location?.updated_by"
          >par {{ props.location.updated_by }}</small
        >
        <small v-else>Aucune mise à jour enregistrée.</small>
        <small v-if="stale" class="stk-stale">Plus de 24 h : inventaire à refaire.</small>
      </div>
    </div>

    <div class="stk-toolbar">
      <label class="stk-search" data-tour="stock-search">
        <Icon name="lucide:search" size="15" />
        <input
          v-model="search"
          type="search"
          placeholder="Rechercher un article…"
          aria-label="Rechercher un article"
        />
      </label>
      <label v-if="locationCompanies.length" class="stk-select">
        <Icon name="lucide:building-2" size="15" />
        <select v-model="companyFilter" aria-label="Filtrer par entreprise">
          <option value="">Toutes les entreprises</option>
          <option
            v-for="company in locationCompanies"
            :key="company.id"
            :value="company.id"
          >
            {{ company.name }}
          </option>
        </select>
      </label>
      <button
        type="button"
        class="stk-button"
        :class="{ 'stk-button--active': onlyToOrder }"
        :aria-pressed="onlyToOrder"
        @click="onlyToOrder = !onlyToOrder"
      >
        <Icon name="lucide:package-plus" size="15" /> À commander
      </button>
      <span class="stk-toolbar__spacer"></span>
      <button
        v-if="props.canManage"
        type="button"
        class="stk-button"
        data-tour="stock-companies"
        @click="companiesVisible = true"
      >
        <Icon name="lucide:building-2" size="15" /> Entreprises
      </button>
      <button
        v-if="props.canManage"
        type="button"
        class="stk-button"
        data-tour="stock-price-groups"
        @click="groupsVisible = true"
      >
        <Icon name="lucide:badge-percent" size="15" /> Prix de gros
      </button>
      <button
        type="button"
        class="stk-button"
        title="Note l’heure du dernier inventaire de cet emplacement"
        data-tour="stock-mark-updated"
        @click="markUpdated"
      >
        <Icon name="lucide:clipboard-check" size="15" /> Inventaire fait
      </button>
      <template v-if="props.canManage">
        <button
          type="button"
          class="stk-button"
          :disabled="sortableIds.length < 2"
          title="Remet les articles dans l’ordre alphabétique"
          data-tour="stock-sort"
          @click="sortConfirmVisible = true"
        >
          <Icon name="lucide:arrow-down-a-z" size="15" /> Trier A → Z
        </button>
        <button
          type="button"
          class="stk-button stk-button--primary"
          data-tour="stock-add-item"
          @click="openItemDialog()"
        >
          <Icon name="lucide:plus" size="15" /> Ajouter un article
        </button>
      </template>
    </div>

    <div v-if="!props.items.length" class="stk-empty">
      <Icon name="lucide:package-open" size="22" />
      <p>Aucun article ici pour l’instant.</p>
    </div>
    <div v-else-if="!visibleItems.length" class="stk-empty">
      <Icon name="lucide:search-x" size="22" />
      <p>Aucun article ne correspond aux filtres.</p>
    </div>
    <div v-else ref="tableWrap" class="stk-table-wrap">
      <table class="stk-table">
        <thead>
          <tr>
            <th v-if="props.canManage" class="is-left" aria-label="Ordre"></th>
            <th class="is-left">Article</th>
            <th>Stock base</th>
            <th>Stock actuel</th>
            <th>Prix unité</th>
            <th>Poids unité</th>
            <th>Poids total</th>
            <th data-tour="stock-order-column">À commander</th>
            <th>Prix commande</th>
            <th>Poids commande</th>
            <th v-if="props.canManage" aria-label="Actions"></th>
          </tr>
        </thead>
        <tbody>
          <tr
            v-for="item in visibleItems"
            :key="item.id"
            :class="{
              'is-pinned': item.is_blood,
              'is-empty':
                !item.is_blood && item.current_stock === 0 && item.base_stock === 0,
              'is-dragging': dragId === item.id,
              'is-drop-target': dropId === item.id && dragId !== item.id,
            }"
            :data-sort-id="item.is_blood ? undefined : item.id"
            :draggable="canReorder && armedId === item.id"
            @dragstart="onDragStart(item, $event)"
            @dragover="onDragOver(item, $event)"
            @drop.prevent="onDrop(item)"
            @dragend="onDragEnd"
          >
            <td v-if="props.canManage && item.is_blood" class="is-left">
              <span
                class="stk-order-cell stk-order-cell--locked"
                title="Épinglé en haut, hors tri"
              >
                <Icon name="lucide:lock" size="14" />
              </span>
            </td>
            <td v-else-if="props.canManage" class="is-left">
              <span
                class="stk-order-cell"
                :title="
                  canReorder
                    ? 'Glisser pour déplacer'
                    : 'Retirez les filtres pour changer l’ordre'
                "
              >
                <Icon
                  name="lucide:grip-vertical"
                  size="16"
                  class="stk-handle"
                  :class="{ 'is-disabled': !canReorder }"
                  data-sort-handle
                  @mousedown="armedId = item.id"
                  @mouseup="armedId = null"
                />
                <span class="stk-order-cell__arrows">
                  <button
                    type="button"
                    class="stk-mini"
                    :disabled="!canReorder || visibleSortable.indexOf(item) <= 0"
                    aria-label="Monter"
                    @click="move(item, -1)"
                  >
                    <Icon name="lucide:chevron-up" size="12" />
                  </button>
                  <button
                    type="button"
                    class="stk-mini"
                    :disabled="
                      !canReorder ||
                      visibleSortable.indexOf(item) === visibleSortable.length - 1
                    "
                    aria-label="Descendre"
                    @click="move(item, 1)"
                  >
                    <Icon name="lucide:chevron-down" size="12" />
                  </button>
                </span>
              </span>
            </td>
            <td class="is-left">
              <div class="stk-article">
                <span class="stk-thumb">
                  <img
                    v-if="item.image_url && !brokenImages.has(item.id)"
                    :src="item.image_url"
                    :alt="item.name"
                    loading="lazy"
                    @error="markBroken(item.id)"
                  />
                  <Icon v-else name="lucide:package" size="16" />
                </span>
                <span class="stk-article__copy">
                  <strong>{{ item.name }}</strong>
                  <span class="stk-chips">
                    <span
                      v-if="item.is_blood"
                      class="stk-chip stk-chip--locked"
                      data-tour="stock-blood-item"
                    >
                      <Icon name="lucide:lock" size="11" /> Lecture seule
                    </span>
                    <span v-if="item.out_of_stock" class="stk-chip stk-chip--danger"
                      >Rupture de stock</span
                    >
                    <span
                      v-for="companyId in item.company_ids"
                      :key="companyId"
                      class="stk-chip"
                    >
                      <img
                        v-if="companiesById.get(companyId)?.logo_url"
                        :src="companiesById.get(companyId)!.logo_url"
                        alt=""
                      />
                      {{ companiesById.get(companyId)?.name }}
                    </span>
                  </span>
                </span>
              </div>
            </td>
            <td>{{ formatCount(item.base_stock) }}</td>
            <td v-if="item.is_blood">
              <span
                class="stk-stock is-locked"
                title="Calculé depuis l’onglet Poches de sang"
              >
                <span class="stk-stock__status" aria-hidden="true">
                  <Icon name="lucide:lock" size="12" />
                </span>
                <input
                  type="text"
                  :value="formatCount(item.current_stock)"
                  disabled
                  :aria-label="`Stock actuel de ${item.name}, calculé depuis l’onglet Poches de sang`"
                />
              </span>
            </td>
            <td v-else>
              <span
                class="stk-stock"
                data-tour="stock-current"
                :class="{
                  'is-dirty': isDirty(item),
                  'is-low': item.current_stock < item.base_stock,
                  'is-saving': savingIds.has(item.id),
                  'is-saved': savedIds.has(item.id),
                }"
              >
                <span class="stk-stock__status" aria-hidden="true">
                  <Icon
                    v-if="savingIds.has(item.id)"
                    name="lucide:loader-circle"
                    size="13"
                    class="stk-spin"
                  />
                  <Icon v-else-if="savedIds.has(item.id)" name="lucide:check" size="13" />
                  <span
                    v-else-if="relativePreview(item) !== null"
                    class="stk-stock__preview"
                  >
                    → {{ relativePreview(item) ?? '?' }}
                  </span>
                </span>
                <input
                  data-stock-input
                  type="text"
                  inputmode="numeric"
                  autocomplete="off"
                  :value="draftValue(item)"
                  :aria-label="`Stock actuel de ${item.name}`"
                  :title="'Tapez le stock compté, ou +10 / -5. Entrée : ligne suivante.'"
                  @focus="
                    focusedInput = true
                    ;($event.target as HTMLInputElement).select()
                  "
                  @input="setDraft(item, ($event.target as HTMLInputElement).value)"
                  @keydown="onStockKey(item, $event)"
                  @blur="
                    () => {
                      focusedInput = false
                      commitCurrent(item)
                    }
                  "
                />
              </span>
            </td>
            <td>
              <span v-if="appliedLabel(item)" class="stk-price">
                <s>{{ formatPrice(item.unit_price) }}</s>
                <b>{{ formatPrice(priceOf(item)) }}</b>
                <small class="is-on">{{ appliedLabel(item) }}</small>
              </span>
              <span v-else class="stk-price">
                {{ formatPrice(item.unit_price) }}
                <small v-for="hint in priceHints(item)" :key="hint">{{ hint }}</small>
              </span>
            </td>
            <td class="is-dim">{{ formatWeight(item.unit_weight) }}</td>
            <td>{{ formatWeight(item.current_stock * item.unit_weight) }}</td>
            <td :class="orderQuantity(item) ? 'is-order' : 'is-dim'">
              {{ formatCount(orderQuantity(item)) }}
            </td>
            <td :class="{ 'is-dim': !orderQuantity(item) }">
              {{ formatPrice(orderQuantity(item) * priceOf(item)) }}
            </td>
            <td :class="{ 'is-dim': !orderQuantity(item) }">
              {{ formatWeight(orderQuantity(item) * item.unit_weight) }}
            </td>
            <td v-if="props.canManage && item.is_blood">
              <button
                type="button"
                class="stk-icon-button"
                aria-label="Modifier Perfusion sanguine"
                title="Modifier l’emoji, l’image, le poids et le stock de base"
                @click="openItemDialog(item)"
              >
                <Icon name="lucide:pencil" size="14" />
              </button>
            </td>
            <td v-else-if="props.canManage" data-tour="stock-item-actions">
              <button
                type="button"
                class="stk-icon-button"
                aria-label="Modifier"
                @click="openItemDialog(item)"
              >
                <Icon name="lucide:pencil" size="14" />
              </button>
              <button
                type="button"
                class="stk-icon-button stk-icon-button--danger"
                aria-label="Supprimer"
                @click="askDelete(item)"
              >
                <Icon name="lucide:trash-2" size="14" />
              </button>
            </td>
          </tr>
        </tbody>
        <tfoot>
          <tr>
            <td :colspan="props.canManage ? 6 : 5" class="is-left">
              {{ visibleItems.length }} article{{ visibleItems.length > 1 ? 's' : '' }}
            </td>
            <td>{{ formatWeight(visibleTotals.weight) }}</td>
            <td>{{ formatCount(visibleTotals.order) }}</td>
            <td>{{ formatPrice(visibleTotals.price) }}</td>
            <td>{{ formatWeight(visibleTotals.orderWeight) }}</td>
            <td v-if="props.canManage"></td>
          </tr>
        </tfoot>
      </table>
    </div>
    <p v-if="props.items.length" class="stk-note">
      Stock actuel : tapez le nombre compté, ou <b>+10</b> / <b>-5</b> pour ajouter ou
      retirer. <b>Entrée</b> enregistre et passe à la ligne suivante (Maj + Entrée ou ↑
      pour remonter, Échap pour annuler).
      <template v-if="props.canManage"
        >L’ordre se change en glissant les lignes ou avec les flèches.</template
      >
      <template v-else
        >Gérer les articles et les entreprises est réservé au pôle Stock.</template
      >
    </p>

    <ShareDialog
      v-model:visible="itemDialogVisible"
      :title="
        editingId === null
          ? 'Ajouter un article'
          : editingBlood
            ? 'Modifier Perfusion sanguine'
            : 'Modifier l’article'
      "
      :error="itemError"
      :busy="itemBusy"
      :confirm-label="editingId === null ? 'Ajouter' : 'Enregistrer'"
      @confirm="saveItem"
    >
      <template #content>
        <div class="stk-form">
          <p v-if="editingBlood" class="stk-note is-wide">
            <Icon name="lucide:lock" size="12" />
            Le stock actuel est le total des poches de sang, et le prix unitaire est le
            prix par poche de l’entreprise de destruction.
          </p>
          <div class="stk-field">
            <span>Nom de l’article <i>*</i></span>
            <div ref="emojiZone" class="stk-name-field">
              <button
                type="button"
                class="stk-emoji-button"
                :class="{ 'is-empty': !itemForm.emoji, 'is-open': emojiOpen }"
                :aria-expanded="emojiOpen"
                aria-label="Choisir l’emoji de l’article"
                title="Emoji affiché devant le nom dans le récapitulatif de commande"
                @click="emojiOpen = !emojiOpen"
              >
                <span v-if="itemForm.emoji">{{ itemForm.emoji }}</span>
                <Icon v-else name="lucide:smile-plus" size="17" />
              </button>
              <input
                v-model="itemForm.name"
                maxlength="120"
                aria-label="Nom de l’article"
                :disabled="editingBlood"
              />
              <div v-if="emojiOpen" class="stk-emoji-popover">
                <div class="stk-emoji-popover__head">
                  <input
                    v-model="itemForm.emoji"
                    maxlength="16"
                    placeholder="Coller un emoji…"
                    aria-label="Emoji de l’article"
                    @keydown.enter.prevent="emojiOpen = false"
                  />
                  <button
                    v-if="itemForm.emoji"
                    type="button"
                    class="stk-button"
                    @click="itemForm.emoji = ''"
                  >
                    Retirer
                  </button>
                </div>
                <div class="stk-emoji-grid">
                  <button
                    v-for="emoji in STOCK_EMOJIS"
                    :key="emoji"
                    type="button"
                    :class="{ 'is-active': itemForm.emoji === emoji }"
                    @click="pickEmoji(emoji)"
                  >
                    {{ emoji }}
                  </button>
                </div>
                <p>Affiché devant le nom dans le récapitulatif Discord.</p>
              </div>
            </div>
          </div>
          <label>
            <span>Emplacement</span>
            <select v-model="itemForm.location" :disabled="editingBlood">
              <option v-for="entry in itemLocations" :key="entry.key" :value="entry.key">
                {{ entry.label }}
              </option>
            </select>
          </label>
          <label class="is-wide">
            <span>Image (lien)</span>
            <span class="stk-image-preview">
              <span class="stk-thumb">
                <img
                  v-if="itemForm.image_url && !imageBroken"
                  :src="itemForm.image_url"
                  alt=""
                  @error="imageBroken = true"
                />
                <Icon v-else name="lucide:image" size="18" />
              </span>
              <input
                v-model="itemForm.image_url"
                maxlength="500"
                placeholder="https://s3.21jumpclick.fr/21depot/fivem/items/…png"
              />
            </span>
          </label>
          <label>
            <span>Stock de base</span>
            <input v-model="itemForm.base_stock" type="number" min="0" step="1" />
          </label>
          <label>
            <span>Stock actuel</span>
            <input
              v-model="itemForm.current_stock"
              type="number"
              min="0"
              step="1"
              :disabled="editingBlood"
            />
          </label>
          <label>
            <span>Prix unité ($)</span>
            <input
              v-model="itemForm.unit_price"
              type="number"
              min="0"
              step="0.01"
              :disabled="editingBlood"
            />
          </label>
          <label>
            <span>Poids unité (kg)</span>
            <input v-model="itemForm.unit_weight" type="number" min="0" step="0.001" />
          </label>
          <template v-if="!editingBlood">
            <label>
              <span>
                Groupe de prix de gros
                <button type="button" class="stk-link" @click="groupsVisible = true">
                  gérer
                </button>
              </span>
              <select v-model="itemForm.price_group_id">
                <option value="">Aucun (prix normal)</option>
                <option
                  v-for="group in props.priceGroups"
                  :key="group.id"
                  :value="group.id"
                >
                  {{ group.name }} (au-delà de {{ group.threshold }})
                </option>
              </select>
            </label>
            <label>
              <span>Prix de gros ($)</span>
              <input
                v-model="itemForm.bulk_price"
                type="number"
                min="0"
                step="0.01"
                :disabled="itemForm.price_group_id === ''"
              />
            </label>
            <label>
              <span>Prix réduit certains jours ($)</span>
              <input v-model="itemForm.day_price" type="number" min="0" step="0.01" />
            </label>
            <div class="stk-field">
              <span>Jours du prix réduit</span>
              <div class="stk-days" role="group" aria-label="Jours du prix réduit">
                <button
                  v-for="entry in WEEKDAYS"
                  :key="entry.day"
                  type="button"
                  :class="{ 'is-selected': itemForm.day_price_days.includes(entry.day) }"
                  :aria-pressed="itemForm.day_price_days.includes(entry.day)"
                  :title="entry.label"
                  @click="toggleDay(entry.day)"
                >
                  {{ entry.short }}
                </button>
              </div>
            </div>
          </template>
          <div class="stk-field is-wide">
            <span>Entreprises qui vendent cet article</span>
            <div v-if="props.companies.length" class="stk-pick">
              <button
                v-for="company in props.companies"
                :key="company.id"
                type="button"
                :class="{ 'is-selected': itemForm.company_ids.includes(company.id) }"
                :aria-pressed="itemForm.company_ids.includes(company.id)"
                @click="toggleCompany(company.id)"
              >
                <img v-if="company.logo_url" :src="company.logo_url" alt="" />
                {{ company.name }}
              </button>
            </div>
            <p v-else class="stk-note">
              Aucune entreprise : ajoutez-en avec le bouton « Entreprises ».
            </p>
          </div>
          <template v-if="!editingBlood">
            <label class="stk-check is-wide">
              <input v-model="itemForm.out_of_stock" type="checkbox" />
              <span
                >Rupture de stock chez le fournisseur
                <small>L’article n’est plus proposé à la commande.</small></span
              >
            </label>
            <p class="stk-note is-wide">
              À commander : <strong>{{ formatCount(formOrderQuantity) }}</strong>
              (écart entre stock de base et stock actuel, arrondi à la dizaine).
            </p>
          </template>
        </div>
      </template>
    </ShareDialog>

    <ShareDialog
      v-model:visible="capacityVisible"
      title="Capacité de l’emplacement"
      :error="capacityError"
      :busy="capacityBusy"
      @confirm="saveCapacity"
    >
      <template #content>
        <div class="stk-form">
          <label class="is-wide">
            <span>Capacité (kg)</span>
            <input v-model="capacityDraft" type="number" min="0" step="1" />
          </label>
        </div>
      </template>
    </ShareDialog>

    <ConfirmDialog
      v-model:visible="deleteVisible"
      title="Supprimer l’article"
      :message="`Supprimer ${toDelete?.name ?? ''} du stock ?`"
      confirm-label="Supprimer"
      danger
      icon="lucide:trash-2"
      @confirm="confirmDelete"
    />
    <ConfirmDialog
      v-model:visible="sortConfirmVisible"
      title="Trier par ordre alphabétique"
      message="L’ordre manuel de cet emplacement sera remplacé par l’ordre alphabétique."
      confirm-label="Trier"
      icon="lucide:arrow-down-a-z"
      @confirm="sortAlphabetically"
    />
    <StockCompaniesDialog
      v-model:visible="companiesVisible"
      :companies="props.companies"
      @changed="emit('changed')"
    />
    <StockPriceGroupsDialog
      v-model:visible="groupsVisible"
      :groups="props.priceGroups"
      :items="props.allItems"
      @changed="emit('changed')"
    />
  </div>
</template>

<style scoped>
.stk-panel {
  display: grid;
  gap: 14px;
}
.stk-meter__date {
  font-size: 14px !important;
}
.stk-meter--danger .stk-meter__date,
.stk-stale {
  color: var(--dp-danger) !important;
}
.stk-spin {
  animation: stk-spin 0.8s linear infinite;
}
@keyframes stk-spin {
  to {
    transform: rotate(360deg);
  }
}
.stk-price {
  display: inline-flex;
  flex-direction: column;
  align-items: flex-end;
  line-height: 1.2;
}
.stk-price small.is-on {
  color: var(--dp-accent);
  font-weight: 650;
}
.stk-days {
  display: flex;
  gap: 4px;
}
.stk-days button {
  width: 34px;
  height: 34px;
  border: 1px solid var(--dp-line);
  border-radius: 8px;
  color: var(--dp-text-2);
  background: var(--dp-bg);
  font: inherit;
  font-size: 11px;
  font-weight: 700;
  cursor: pointer;
}
.stk-days button.is-selected {
  border-color: var(--dp-accent);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.stk-price s {
  color: var(--dp-text-dim);
  font-size: 10px;
}
.stk-price b {
  color: var(--dp-accent);
}
.stk-price small {
  color: var(--dp-text-dim);
  font-size: 9.5px;
}
.stk-link {
  padding: 0;
  border: 0;
  color: var(--dp-accent);
  background: none;
  font: inherit;
  text-decoration: underline;
  cursor: pointer;
}
.stk-button--active {
  border-color: var(--dp-warn-line);
  color: var(--dp-warn);
  background: var(--dp-warn-soft);
}
.stk-order-cell {
  display: inline-flex;
  align-items: center;
  gap: 2px;
}
.stk-order-cell__arrows {
  display: grid;
}
.stk-mini {
  display: inline-grid;
  width: 22px;
  height: 18px;
  place-items: center;
  padding: 0;
  border: 1px solid transparent;
  border-radius: 6px;
  color: var(--dp-text-dim);
  background: transparent;
  cursor: pointer;
}
.stk-qty .stk-mini {
  height: 30px;
  border-color: var(--dp-line);
}
.stk-mini:hover:not(:disabled) {
  color: var(--dp-text);
  background: var(--dp-panel-2);
}
.stk-mini:disabled {
  cursor: default;
  opacity: 0.3;
}
</style>
