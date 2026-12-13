<script setup lang="ts">
import {
  LSES_DONATION_THRESHOLD,
  STOCK_LOCATIONS,
  formatCount,
  formatPrice,
  orderQuantity,
  type StockLocationKey,
  type StockPage,
  unitPrices,
} from '~/utils/stock'
import { useAppToast } from '~/composables/useAppToast'
import '~/assets/css/stock.css'

definePageMeta({ layout: 'dispatch' })
useHead({ title: 'Stock' })

const toast = useAppToast()
const requestHeaders = import.meta.server ? useRequestHeaders(['cookie']) : undefined

const emptyPage: StockPage = {
  items: [],
  companies: [],
  locations: [],
  blood_batches: [],
  blood_settings: {
    window_start: '',
    window_days: 30,
    destroyer_company_id: null,
    price_per_bag: 100,
    donation_threshold: LSES_DONATION_THRESHOLD,
  },
  blood_destructions: [],
  price_groups: [],
  orders: [],
  fleet_repairs: [],
  fleet_entries: [],
  can_manage: false,
}

const { data: initial } = await useAsyncData('stock-page', () =>
  $fetch<StockPage>('/api/stock', {
    credentials: 'include',
    headers: requestHeaders,
  }).catch(() => emptyPage),
)
const stock = ref<StockPage>(initial.value ?? emptyPage)

/** Un panneau en cours d'édition bloque le rafraîchissement en arrière-plan. */
const editingPanels = ref(new Set<string>())
function setEditing(panel: string, editing: boolean) {
  const next = new Set(editingPanels.value)
  if (editing) next.add(panel)
  else next.delete(panel)
  editingPanels.value = next
}

let loading = false
async function load(force = false) {
  if (loading || (!force && editingPanels.value.size)) return
  loading = true
  try {
    stock.value = await $fetch<StockPage>('/api/stock', {
      credentials: 'include',
    })
  } catch (error) {
    const detail = (error as { data?: { detail?: string } }).data?.detail
    toast.error(detail || 'Impossible de charger le stock.')
  } finally {
    loading = false
  }
}

useLiveRefresh(() => load(), {
  onFocus: false,
  paths: ['/api/stock'],
  // Un panneau en cours d'édition : on attend qu'il ait fini.
  isBusy: () => editingPanels.value.size > 0,
})
const onFocus = () => void load()
onMounted(() => window.addEventListener('focus', onFocus))
onBeforeUnmount(() => window.removeEventListener('focus', onFocus))

const sections = [
  ...STOCK_LOCATIONS,
  {
    key: 'commandes' as const,
    label: 'Commandes',
    icon: 'lucide:shopping-cart',
    description: 'Commandes passées aux entreprises, à partir des quantités à commander.',
  },
  {
    key: 'vehicules' as const,
    label: 'Véhicules',
    icon: 'lucide:ambulance',
    description:
      'Répa flotte faite par une entreprise, et véhicules proposés dans la flotte du Dispatch.',
  },
]
type StockSection = (typeof sections)[number]['key']

const { active: activeSection, select: selectSection } = useHashTab(
  sections.map((section) => section.key) as StockSection[],
  'frigo',
)

function moveSectionTab(step: -1 | 1) {
  const index = sections.findIndex((section) => section.key === activeSection.value)
  const next = sections[(index + step + sections.length) % sections.length]
  if (!next) return
  selectSection(next.key)
  nextTick(() => document.querySelector<HTMLElement>(`#stock-tab-${next.key}`)?.focus())
}

function itemsOf(location: StockLocationKey) {
  return stock.value.items
    .filter((item) => item.location === location)
    .sort((a, b) => Number(b.is_blood) - Number(a.is_blood) || a.position - b.position)
}
function locationOf(location: StockLocationKey) {
  return stock.value.locations.find((entry) => entry.key === location) ?? null
}

const itemsToOrder = computed(
  () => stock.value.items.filter((item) => orderQuantity(item) > 0).length,
)
/** Prix unitaires, prix de gros compris. */
const prices = computed(() =>
  unitPrices(stock.value.items, stock.value.price_groups ?? []),
)
const estimatedOrderPrice = computed(() =>
  stock.value.items.reduce(
    (sum, item) =>
      sum + orderQuantity(item) * (prices.value.get(item.id) ?? item.unit_price),
    0,
  ),
)
const today = useToday()
const usableBloodBags = computed(() => {
  const todayValue = today.value
  return stock.value.blood_batches
    .filter((batch) => batch.expires_on >= todayValue)
    .reduce((sum, batch) => sum + batch.quantity, 0)
})
const pendingOrders = computed(
  () => stock.value.orders.filter((order) => order.status === 'pending').length,
)
</script>

<template>
  <main class="stock-page">
    <header class="stock-header">
      <div class="stock-header__top">
        <div class="stock-header__intro">
          <p class="stock-eyebrow"><span /> BCES <b>/</b> LOGISTIQUE</p>
          <h1>Stock</h1>
          <p>
            Suivez le frigo, les placards et les poches de sang, et passez les commandes
            aux entreprises.
          </p>
        </div>
        <div
          class="stock-overview"
          data-tour="stock-overview"
          aria-label="Résumé du stock"
        >
          <article class="stock-stat stock-stat--items">
            <span class="stock-stat__icon"><Icon name="lucide:package" size="18" /></span>
            <span class="stock-stat__value"
              ><strong>{{ stock.items.length }}</strong
              ><small>Articles</small></span
            >
          </article>
          <article class="stock-stat stock-stat--order">
            <span class="stock-stat__icon"
              ><Icon name="lucide:package-plus" size="18"
            /></span>
            <span class="stock-stat__value"
              ><strong>{{ itemsToOrder }}</strong
              ><small>À commander</small></span
            >
          </article>
          <article class="stock-stat stock-stat--price">
            <span class="stock-stat__icon"
              ><Icon name="lucide:circle-dollar-sign" size="18"
            /></span>
            <span class="stock-stat__value"
              ><strong>{{ formatPrice(estimatedOrderPrice) }}</strong
              ><small>Commande estimée</small></span
            >
          </article>
          <article
            class="stock-stat stock-stat--blood"
            :title="`Au-delà de ${stock.blood_settings.donation_threshold ?? LSES_DONATION_THRESHOLD} poches utilisables, le surplus peut être donné au LSES.`"
          >
            <span class="stock-stat__icon"><Icon name="lucide:droplet" size="18" /></span>
            <span class="stock-stat__value"
              ><strong>{{ formatCount(usableBloodBags) }}</strong
              ><small>Poches utilisables</small></span
            >
          </article>
          <article class="stock-stat stock-stat--pending">
            <span class="stock-stat__icon"><Icon name="lucide:truck" size="18" /></span>
            <span class="stock-stat__value"
              ><strong>{{ pendingOrders }}</strong
              ><small>Commandes en attente</small></span
            >
          </article>
        </div>
      </div>
    </header>

    <nav
      class="stock-nav"
      data-tour="stock-tabs"
      role="tablist"
      aria-label="Sections du stock"
      @keydown.left.prevent="moveSectionTab(-1)"
      @keydown.right.prevent="moveSectionTab(1)"
    >
      <button
        v-for="section in sections"
        :id="`stock-tab-${section.key}`"
        :key="section.key"
        type="button"
        role="tab"
        :aria-selected="activeSection === section.key"
        :aria-controls="`stock-${section.key}`"
        :tabindex="activeSection === section.key ? 0 : -1"
        :class="{ 'is-active': activeSection === section.key }"
        @click="selectSection(section.key)"
      >
        <Icon :name="section.icon" size="16" /> {{ section.label }}
      </button>
    </nav>

    <section
      v-for="section in sections"
      v-show="activeSection === section.key"
      :id="`stock-${section.key}`"
      :key="section.key"
      class="stock-section"
      role="tabpanel"
      :aria-labelledby="`stock-tab-${section.key}`"
    >
      <div class="stock-section__heading">
        <h2>{{ section.label }}</h2>
        <p>{{ section.description }}</p>
      </div>

      <StockOrdersPanel
        v-if="section.key === 'commandes'"
        :items="stock.items"
        :companies="stock.companies"
        :orders="stock.orders"
        :price-groups="stock.price_groups ?? []"
        :blood-batches="stock.blood_batches"
        :blood-settings="stock.blood_settings"
        :can-order="stock.can_manage"
        @changed="load(true)"
        @editing="setEditing('commandes', $event)"
      />
      <StockVehiclesPanel
        v-else-if="section.key === 'vehicules'"
        :repairs="stock.fleet_repairs ?? []"
        :entries="stock.fleet_entries ?? []"
        :companies="stock.companies"
        :can-manage="stock.can_manage"
        @changed="load(true)"
      />
      <template v-else>
        <StockBloodPanel
          v-if="section.key === 'sang'"
          :batches="stock.blood_batches"
          :settings="stock.blood_settings"
          :companies="stock.companies"
          :location="locationOf('sang')"
          :can-manage="stock.can_manage"
          @changed="load(true)"
          @editing="setEditing('sang-batches', $event)"
        />
        <StockItemsPanel
          v-else
          :location-key="section.key"
          :location="locationOf(section.key)"
          :items="itemsOf(section.key)"
          :all-items="stock.items"
          :prices="prices"
          :price-groups="stock.price_groups ?? []"
          :companies="stock.companies"
          :can-manage="stock.can_manage"
          @changed="load(true)"
          @editing="setEditing(section.key, $event)"
        />
      </template>
    </section>
  </main>
</template>

<style scoped>
.stock-page {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: clamp(22px, 4vw, 48px);
  background: var(--dp-bg);
}
.stock-header {
  display: grid;
  gap: 16px;
  margin-bottom: 18px;
  padding: clamp(24px, 2.5vw, 38px);
  border: 1px solid var(--dp-line);
  border-radius: 24px;
  background:
    radial-gradient(
      ellipse at 100% 0,
      color-mix(in srgb, var(--dp-accent) 8%, transparent),
      transparent 46%
    ),
    linear-gradient(
      145deg,
      color-mix(in srgb, var(--dp-lift) 2.5%, transparent),
      transparent 60%
    ),
    var(--dp-panel);
  box-shadow: 0 18px 48px rgba(0, 0, 0, 0.16);
}
.stock-header__top {
  display: grid;
  grid-template-columns: minmax(300px, 0.85fr) minmax(0, 1.6fr);
  align-items: center;
  gap: clamp(24px, 3vw, 46px);
}
.stock-header__intro {
  min-width: 0;
}
.stock-eyebrow {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0 0 12px;
  color: var(--dp-accent);
  font-size: 9px;
  font-weight: 800;
  letter-spacing: 0.16em;
}
.stock-eyebrow span {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--dp-accent);
  box-shadow: 0 0 0 4px var(--dp-accent-soft);
}
.stock-eyebrow b {
  color: var(--dp-text-dim);
  font-weight: 500;
}
.stock-header h1 {
  margin: 0;
  font-size: clamp(30px, 3vw, 42px);
  letter-spacing: -0.045em;
}
.stock-header__intro > p:last-child {
  max-width: 480px;
  margin: 10px 0 0;
  color: var(--dp-text-2);
  font-size: 13px;
  line-height: 1.6;
}
.stock-overview {
  display: grid;
  grid-template-columns: repeat(5, minmax(0, 1fr));
  gap: 9px;
}
.stock-stat {
  display: flex;
  min-width: 0;
  min-height: 82px;
  align-items: center;
  gap: 11px;
  padding: 13px;
  border: 1px solid var(--dp-line);
  border-radius: 15px;
  background:
    linear-gradient(
      145deg,
      color-mix(in srgb, var(--dp-lift) 3.5%, transparent),
      transparent 70%
    ),
    color-mix(in srgb, var(--dp-bg) 55%, transparent);
  transition:
    border-color 0.16s ease,
    transform 0.16s ease,
    background 0.16s ease;
}
.stock-stat:hover {
  transform: translateY(-2px);
  border-color: color-mix(in srgb, var(--stock-stat-color) 40%, var(--dp-line));
  background:
    linear-gradient(
      145deg,
      color-mix(in srgb, var(--stock-stat-color) 8%, transparent),
      transparent 78%
    ),
    var(--dp-panel);
}
.stock-stat__icon {
  display: grid;
  width: 38px;
  height: 38px;
  flex: 0 0 38px;
  place-items: center;
  border: 1px solid color-mix(in srgb, var(--stock-stat-color) 28%, transparent);
  border-radius: 12px;
  color: var(--stock-stat-color);
  background: color-mix(in srgb, var(--stock-stat-color) 12%, transparent);
}
.stock-stat__value {
  display: grid;
  min-width: 0;
  gap: 3px;
}
.stock-stat__value strong {
  overflow: hidden;
  color: var(--dp-text);
  font-size: clamp(16px, 1.2vw, 21px);
  font-variant-numeric: tabular-nums;
  letter-spacing: -0.03em;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.stock-stat__value small {
  color: var(--dp-text-dim);
  font-size: 9px;
  line-height: 1.2;
}
.stock-stat--items {
  --stock-stat-color: color-mix(in srgb, #077be1 50%, var(--dp-lift));
}
.stock-stat--order {
  --stock-stat-color: color-mix(in srgb, #d3971d 70%, var(--dp-lift));
}
.stock-stat--price {
  --stock-stat-color: color-mix(in srgb, #2f9e62 60%, var(--dp-lift));
}
.stock-stat--blood {
  --stock-stat-color: color-mix(in srgb, #c8323f 60%, var(--dp-lift));
}
.stock-stat--pending {
  --stock-stat-color: color-mix(in srgb, #6945ef 50%, var(--dp-lift));
}
.stock-readonly {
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

.stock-nav {
  display: flex;
  gap: 6px;
  margin-bottom: 14px;
  padding: 7px;
  overflow-x: auto;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background: var(--dp-panel);
}
.stock-nav button {
  display: inline-flex;
  min-height: 42px;
  align-items: center;
  gap: 8px;
  padding: 0 14px;
  border: 1px solid transparent;
  border-radius: 9px;
  color: var(--dp-text-2);
  background: transparent;
  font: inherit;
  font-size: 11px;
  font-weight: 650;
  cursor: pointer;
  white-space: nowrap;
  transition:
    background 0.15s ease,
    color 0.15s ease;
}
.stock-nav button:hover {
  color: var(--dp-text);
  background: var(--dp-panel-2);
}
.stock-nav button.is-active {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.stock-nav button:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: -2px;
}

.stock-section {
  display: grid;
  gap: 18px;
  padding: clamp(16px, 2vw, 22px);
  border: 1px solid var(--dp-line);
  border-radius: 18px;
  background:
    linear-gradient(
      145deg,
      color-mix(in srgb, var(--dp-lift) 2.5%, transparent),
      transparent 55%
    ),
    var(--dp-panel);
  box-shadow: 0 16px 40px rgba(0, 0, 0, 0.14);
}
.stock-section h2 {
  margin: 0;
  font-size: 20px;
  letter-spacing: -0.02em;
}
.stock-section__heading p {
  margin: 6px 0 0;
  color: var(--dp-text-2);
  font-size: 13px;
  line-height: 1.6;
}

@media (max-width: 1250px) {
  .stock-header__top {
    grid-template-columns: minmax(0, 1fr);
    gap: 18px;
  }
}
@media (max-width: 760px) {
  .stock-page {
    padding: 14px;
  }
  .stock-overview {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}
</style>
