<script setup lang="ts">
import ShareDialog from '~/components/ShareDialog.vue'
import { useAppToast } from '~/composables/useAppToast'
import {
  LSES_DONATION_THRESHOLD,
  addDaysIso,
  apiError,
  formatCount,
  formatDateTime,
  formatPrice,
  formatShortDate,
  isStale,
  stockApi,
  todayIso,
  type BloodBagBatch,
  type BloodSettings,
  type StockCompany,
  type StockLocation,
} from '~/utils/stock'

/**
 * Poches de sang, comme les colonnes AB:AC du tableur : une liste de 30 jours
 * (date de péremption → nombre de poches) que l'on recale sur une date choisie
 * (RecalageDate.gs), et la destruction des poches périmées par une entreprise
 * (DestructionPoche.gs).
 */
const props = defineProps<{
  batches: BloodBagBatch[]
  settings: BloodSettings
  companies: StockCompany[]
  /** Emplacement « sang » : dernière mise à jour des poches. */
  location: StockLocation | null
  /** Pôle Stock : choisir l'entreprise qui détruit les poches périmées. */
  canManage: boolean
}>()
const emit = defineEmits<{
  (e: 'changed'): void
  (e: 'editing', value: boolean): void
}>()

const toast = useAppToast()
/** Change à minuit : périmées, « Demain »… sans F5. */
const today = useToday()

const windowStart = computed(() => props.settings.window_start || today.value)
/** Une poche de sang donnée est valable 5 jours. */
const UPCOMING_DAYS = 5
const windowEnd = computed(() => addDaysIso(today.value, UPCOMING_DAYS))
const quantityByDate = computed(
  () => new Map(props.batches.map((batch) => [batch.expires_on, batch.quantity])),
)
function dayRow(iso: string, outside: boolean) {
  const [y, m, d] = iso.split('-').map(Number)
  return {
    iso,
    outside,
    weekday: new Date(Date.UTC(y!, m! - 1, d!)).toLocaleDateString('fr-FR', {
      weekday: 'short',
      timeZone: 'UTC',
    }),
    label: `${String(d).padStart(2, '0')}/${String(m).padStart(2, '0')}`,
    quantity: quantityByDate.value.get(iso) ?? 0,
  }
}
/**
 * Les 30 jours de la liste, plus toute date hors de la liste qui a encore des
 * poches : une poche périmée reste visible jusqu'à sa destruction.
 */
const days = computed(() => {
  // Partie « Périmées » : les jours passés de la liste recalée.
  const fromWindow = Array.from({ length: props.settings.window_days }, (_, index) =>
    addDaysIso(windowStart.value, index),
  ).filter((iso) => iso < today.value)
  // « À venir » : d'aujourd'hui à J+5, une poche donnée étant valable 5 jours.
  const upcoming = Array.from({ length: UPCOMING_DAYS + 1 }, (_, index) =>
    addDaysIso(today.value, index),
  )
  const inWindow = [...new Set([...fromWindow, ...upcoming])]
  const inSet = new Set(inWindow)
  const outside = props.batches
    .filter((batch) => batch.quantity > 0 && !inSet.has(batch.expires_on))
    .map((batch) => batch.expires_on)
  return [
    ...inWindow.map((iso) => dayRow(iso, false)),
    ...outside.map((iso) => dayRow(iso, true)),
  ].sort((a, b) => a.iso.localeCompare(b.iso))
})
/** « Masquer les 0 » : n'afficher que les jours qui ont des poches (mémorisé). */
const HIDE_EMPTY_KEY = 'bces:stock-blood-hide-empty'
const hideEmpty = ref(false)
onMounted(() => (hideEmpty.value = localStorage.getItem(HIDE_EMPTY_KEY) === '1'))
function toggleHideEmpty() {
  hideEmpty.value = !hideEmpty.value
  localStorage.setItem(HIDE_EMPTY_KEY, hideEmpty.value ? '1' : '0')
}
const stale = computed(() => isStale(props.location?.updated_at ?? null))

/** Les jours périmés en premier, puis ceux à venir. */
const groups = computed(() => {
  // « Masquer les 0 » ne concerne que les périmées : « À venir » reste complet.
  const expiredDays = days.value.filter(
    (day) =>
      day.iso < today.value &&
      (!hideEmpty.value || day.quantity > 0 || drafts[day.iso] !== undefined),
  )
  const upcomingDays = days.value.filter((day) => day.iso >= today.value)
  return [
    {
      key: 'expired',
      title: 'Périmées',
      icon: 'lucide:trash-2',
      rows: expiredDays,
      total: expiredDays.reduce((total, day) => total + day.quantity, 0),
    },
    {
      key: 'upcoming',
      title: 'À venir',
      icon: 'lucide:droplet',
      rows: upcomingDays,
      total: upcomingDays.reduce((total, day) => total + day.quantity, 0),
    },
  ].filter((group) => group.rows.length || (group.key === 'expired' && hideEmpty.value))
})
const maxQuantity = computed(() => Math.max(1, ...days.value.map((day) => day.quantity)))

function daysUntil(iso: string) {
  const [y, m, d] = iso.split('-').map(Number)
  const [ty, tm, td] = today.value.split('-').map(Number)
  return Math.round((Date.UTC(y!, m! - 1, d!) - Date.UTC(ty!, tm! - 1, td!)) / 86_400_000)
}
function dayState(iso: string) {
  const days = daysUntil(iso)
  if (days < -1) return `Périmée depuis ${-days} j`
  if (days === -1) return 'Périmée hier'
  if (days === 0) return 'Périme aujourd’hui'
  if (days === 1) return 'Demain'
  return `Dans ${days} j`
}
function dayTone(iso: string) {
  const days = daysUntil(iso)
  if (days < 0) return 'expired'
  if (days === 0) return 'today'
  if (days <= 3) return 'soon'
  return 'ok'
}

/* ---------- Totaux ---------- */
const sum = (batches: BloodBagBatch[]) =>
  batches.reduce((total, batch) => total + batch.quantity, 0)
const usable = computed(() =>
  sum(props.batches.filter((batch) => batch.expires_on >= today.value)),
)
const expired = computed(() =>
  sum(props.batches.filter((batch) => batch.expires_on < today.value)),
)
/** Poches qui périment aujourd'hui : à utiliser en priorité. */
const expiringToday = computed(() =>
  sum(props.batches.filter((batch) => daysUntil(batch.expires_on) === 0)),
)
const donationThreshold = computed(
  () => props.settings.donation_threshold ?? LSES_DONATION_THRESHOLD,
)
const donation = computed(() => Math.max(0, usable.value - donationThreshold.value))
const destroyer = computed(
  () =>
    props.companies.find(
      (company) => company.id === props.settings.destroyer_company_id,
    ) ?? null,
)

/* ---------- Quantités modifiables sur place ---------- */
/* Saisie comme le stock actuel des articles : nombre, ou « +5 » / « -2 » ;
 * Entrée enregistre et passe à la ligne suivante. */
const drafts = reactive<Record<string, string>>({})
const focused = ref(false)
const savingDays = ref(new Set<string>())
const savedDays = ref(new Set<string>())
const listRef = ref<HTMLElement | null>(null)

function parseQuantity(raw: string, current: number): number | null {
  const text = raw.replace(/\s/g, '')
  if (text === '') return 0
  const relative = /^([+-])(\d+)$/.exec(text)
  if (relative) {
    const delta = Number(relative[2]) * (relative[1] === '-' ? -1 : 1)
    return Math.max(0, current + delta)
  }
  return /^\d+$/.test(text) ? Number(text) : null
}
function isDirtyDay(iso: string, current: number) {
  const raw = drafts[iso]
  return raw !== undefined && parseQuantity(raw, current) !== current
}
function relativePreview(iso: string, current: number) {
  const raw = drafts[iso]
  if (!raw || !/^[+-]/.test(raw.trim())) return null
  return parseQuantity(raw, current)
}
function toggleSet(target: typeof savingDays, iso: string, on: boolean) {
  const next = new Set(target.value)
  if (on) next.add(iso)
  else next.delete(iso)
  target.value = next
}
async function commit(iso: string, current: number) {
  const raw = drafts[iso]
  if (raw === undefined) return
  delete drafts[iso]
  const quantity = parseQuantity(raw, current)
  if (quantity === null) {
    toast.error('Tapez un nombre (ou +5 / -2 pour ajouter ou retirer).')
    return
  }
  if (quantity === current) return
  toggleSet(savingDays, iso, true)
  try {
    await stockApi('/blood-batches', 'POST', { expires_on: iso, quantity })
    toggleSet(savedDays, iso, true)
    setTimeout(() => toggleSet(savedDays, iso, false), 1600)
    emit('changed')
  } catch (err) {
    toast.error(apiError(err, 'Mise à jour impossible.'))
  } finally {
    toggleSet(savingDays, iso, false)
  }
}
function focusSibling(event: KeyboardEvent, delta: 1 | -1) {
  const inputs = [
    ...(listRef.value?.querySelectorAll<HTMLInputElement>('input[data-bag-input]') ?? []),
  ]
  const next = inputs[inputs.indexOf(event.target as HTMLInputElement) + delta]
  if (next) next.focus()
  else (event.target as HTMLInputElement).blur()
}
function onBagKey(iso: string, event: KeyboardEvent) {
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
    delete drafts[iso]
    ;(event.target as HTMLInputElement).blur()
  }
}

/* ---------- Recalage (popup, comme MenuRecalageDate.html) ---------- */
const recalVisible = ref(false)
const recalDate = ref('')
const recalBusy = ref(false)
const recalError = ref('')
function openRecal() {
  recalDate.value = windowStart.value
  recalError.value = ''
  recalVisible.value = true
}
/** Poches encore en stock avant la date choisie. */
const bagsBeforeRecal = computed(() =>
  recalDate.value
    ? sum(props.batches.filter((batch) => batch.expires_on < recalDate.value))
    : 0,
)
/** Hors pôle Stock : pas de recalage après des poches encore en stock. */
const recalBlocked = computed(() => !props.canManage && bagsBeforeRecal.value > 0)
/** Date la plus loin autorisée hors pôle Stock : celle de la première poche. */
const firstBagDate = computed(
  () =>
    props.batches
      .filter((batch) => batch.quantity > 0)
      .map((batch) => batch.expires_on)
      .sort()[0] ?? null,
)
watch(recalDate, () => (recalError.value = ''))
async function recaler() {
  if (!recalDate.value) {
    recalError.value = 'Choisissez la nouvelle date de départ.'
    return
  }
  // Le message est déjà affiché dans la popup : pas de doublon en bas.
  if (recalBlocked.value) return
  recalBusy.value = true
  recalError.value = ''
  try {
    await stockApi('/blood/window', 'PUT', { start: recalDate.value })
    recalVisible.value = false
    toast.success(
      `Dates recalées du ${formatShortDate(recalDate.value)} au ${formatShortDate(addDaysIso(recalDate.value, props.settings.window_days - 1))}.`,
    )
    emit('changed')
  } catch (err) {
    recalError.value = apiError(err, 'Recalage impossible.')
  } finally {
    recalBusy.value = false
  }
}

/* ---------- Inventaire ---------- */
async function markUpdated() {
  try {
    await stockApi('/locations/sang/updated', 'POST')
    toast.success('Inventaire des poches de sang enregistré.')
    emit('changed')
  } catch (err) {
    toast.error(apiError(err, 'Mise à jour impossible.'))
  }
}

/* ---------- Seuil des dons au LSES ---------- */
const donationVisible = ref(false)
const donationBusy = ref(false)
const donationError = ref('')
const donationDraft = ref('')
function openDonation() {
  donationDraft.value = String(donationThreshold.value)
  donationError.value = ''
  donationVisible.value = true
}
async function saveDonation() {
  const value = Math.floor(Number(donationDraft.value))
  if (donationDraft.value.trim() === '' || !Number.isFinite(value) || value < 0) {
    donationError.value = 'Le seuil doit être un nombre positif.'
    return
  }
  donationBusy.value = true
  try {
    await stockApi('/blood/donation', 'PUT', { threshold: value })
    donationVisible.value = false
    toast.success(`Dons au LSES au-delà de ${value} poches utilisables.`)
    emit('changed')
  } catch (err) {
    donationError.value = apiError(err, 'Enregistrement impossible.')
  } finally {
    donationBusy.value = false
  }
}

/* ---------- Entreprise de destruction ---------- */
const destroyerVisible = ref(false)
const destroyerBusy = ref(false)
const destroyerError = ref('')
const destroyerForm = reactive({ company_id: '' as number | '', price: '100' })
function openDestroyer() {
  destroyerForm.company_id = props.settings.destroyer_company_id ?? ''
  destroyerForm.price = String(props.settings.price_per_bag)
  destroyerError.value = ''
  destroyerVisible.value = true
}
async function saveDestroyer() {
  const price = Number(destroyerForm.price)
  if (!Number.isFinite(price) || price < 0) {
    destroyerError.value = 'Prix invalide.'
    return
  }
  destroyerBusy.value = true
  try {
    await stockApi('/blood/destroyer', 'PUT', {
      company_id: destroyerForm.company_id === '' ? null : destroyerForm.company_id,
      price_per_bag: price,
    })
    destroyerVisible.value = false
    emit('changed')
  } catch (err) {
    destroyerError.value = apiError(err, 'Enregistrement impossible.')
  } finally {
    destroyerBusy.value = false
  }
}

const editing = computed(
  () =>
    focused.value ||
    Object.keys(drafts).length > 0 ||
    destroyerVisible.value ||
    donationVisible.value ||
    recalVisible.value,
)
watch(editing, (value) => emit('editing', value))
onBeforeUnmount(() => emit('editing', false))
</script>

<template>
  <div class="stk-blood">
    <section
      ref="listRef"
      class="stk-bags"
      data-tour="stock-blood-list"
      aria-label="Poches de sang par date de péremption"
    >
      <header class="stk-bags__head">
        <div>
          <h3>Poches par date de péremption</h3>
          <p>
            Liste du {{ formatShortDate(windowStart) }} au
            {{ formatShortDate(windowEnd) }} · tapez la quantité (ou +5 / -2), Entrée
            passe à la ligne suivante.
          </p>
        </div>
        <span class="stk-bags__actions">
          <button
            type="button"
            class="stk-button"
            title="Note l’heure du dernier inventaire des poches de sang"
            @click="markUpdated"
          >
            <Icon name="lucide:clipboard-check" size="15" /> Inventaire fait
          </button>
          <button
            type="button"
            class="stk-button"
            data-tour="stock-blood-recal"
            @click="openRecal"
          >
            <Icon name="lucide:calendar-range" size="15" /> Recaler les dates
          </button>
        </span>
      </header>

      <div
        v-for="group in groups"
        :key="group.key"
        class="stk-bags__group"
        :class="`is-${group.key}`"
      >
        <div class="stk-bags__group-head">
          <span><Icon :name="group.icon" size="14" /> {{ group.title }}</span>
          <button
            v-if="group.key === 'expired'"
            type="button"
            class="stk-bags__toggle"
            :aria-pressed="hideEmpty"
            title="Cache les jours périmés sans poche"
            @click="toggleHideEmpty"
          >
            <Icon :name="hideEmpty ? 'lucide:eye' : 'lucide:eye-off'" size="13" />
            {{ hideEmpty ? 'Afficher les 0' : 'Masquer les 0' }}
          </button>
          <strong
            >{{ formatCount(group.total) }} poche{{ group.total > 1 ? 's' : '' }}</strong
          >
        </div>
        <p v-if="!group.rows.length" class="stk-bags__none">Aucune poche.</p>
        <ul v-else>
          <li
            v-for="day in group.rows"
            :key="day.iso"
            class="stk-bag"
            data-tour="stock-blood-day"
            :class="[`is-${dayTone(day.iso)}`, { 'is-empty': !day.quantity }]"
          >
            <span class="stk-bag__date">
              <strong>{{ day.label }}</strong>
              <small>{{ day.weekday }}</small>
            </span>
            <span class="stk-bag__state">{{ dayState(day.iso) }}</span>
            <span class="stk-bag__bar" aria-hidden="true">
              <i :style="{ width: `${(day.quantity / maxQuantity) * 100}%` }" />
            </span>
            <span
              class="stk-bag__qty"
              :class="{
                'is-dirty': isDirtyDay(day.iso, day.quantity),
                'is-saved': savedDays.has(day.iso),
              }"
            >
              <span class="stk-bag__status" aria-hidden="true">
                <Icon
                  v-if="savingDays.has(day.iso)"
                  name="lucide:loader-circle"
                  size="13"
                  class="stk-spin"
                />
                <Icon v-else-if="savedDays.has(day.iso)" name="lucide:check" size="13" />
                <span
                  v-else-if="relativePreview(day.iso, day.quantity) !== null"
                  class="stk-bag__preview"
                >
                  → {{ relativePreview(day.iso, day.quantity) ?? '?' }}
                </span>
              </span>
              <input
                data-bag-input
                type="text"
                inputmode="numeric"
                autocomplete="off"
                :value="drafts[day.iso] ?? String(day.quantity)"
                :aria-label="`Poches qui périment le ${day.label}`"
                title="Tapez le nombre de poches, ou +5 / -2. Entrée : ligne suivante."
                @focus="
                  focused = true
                  ;($event.target as HTMLInputElement).select()
                "
                @input="drafts[day.iso] = ($event.target as HTMLInputElement).value"
                @keydown="onBagKey(day.iso, $event)"
                @blur="
                  () => {
                    focused = false
                    commit(day.iso, day.quantity)
                  }
                "
              />
            </span>
          </li>
        </ul>
      </div>
    </section>

    <aside class="stk-blood__side">
      <div class="stk-blood__stats" data-tour="stock-blood-stats">
        <div class="stk-meter" :class="{ 'stk-meter--danger': stale }">
          <span>🕒 Dernière mise à jour</span>
          <strong class="stk-blood__date">{{
            formatDateTime(props.location?.updated_at ?? null)
          }}</strong>
          <small v-if="props.location?.updated_by"
            >par {{ props.location.updated_by }}</small
          >
          <small v-else>Aucune mise à jour enregistrée.</small>
          <small v-if="stale" class="stk-blood__stale"
            >Plus de 24 h : à mettre à jour.</small
          >
        </div>
        <div class="stk-meter">
          <span>🧮 Total</span>
          <strong>{{ formatCount(usable + expired) }}</strong>
          <small
            >{{ formatCount(usable) }} utilisables ·
            {{ formatCount(expired) }} périmées</small
          >
        </div>
        <div class="stk-meter stk-meter--accent">
          <span>🩸 Utilisables</span>
          <strong>{{ formatCount(usable) }}</strong>
          <small v-if="expiringToday"
            >dont {{ formatCount(expiringToday) }} à utiliser aujourd’hui</small
          >
          <small v-else>Aucune à utiliser en priorité aujourd’hui.</small>
        </div>
        <div class="stk-meter" :class="{ 'stk-meter--danger': expired > 0 }">
          <span>🗑️ Périmées</span>
          <strong>{{ formatCount(expired) }}</strong>
          <small
            >{{ formatPrice(expired * props.settings.price_per_bag) }} à la
            destruction</small
          >
        </div>
        <div class="stk-meter" :class="{ 'stk-meter--warn': donation > 0 }">
          <span class="stk-blood__meter-head">
            🎁 Dons LSES
            <button
              v-if="props.canManage"
              type="button"
              class="stk-link"
              @click="openDonation"
            >
              Modifier
            </button>
          </span>
          <strong>{{ formatCount(donation) }}</strong>
          <small>Au-delà de {{ formatCount(donationThreshold) }} utilisables</small>
        </div>
      </div>

      <div class="stk-blood__card" data-tour="stock-blood-destroyer">
        <div class="stk-blood__card-head">
          <span class="stk-blood__title">Entreprise de destruction</span>
          <button
            v-if="props.canManage"
            type="button"
            class="stk-link"
            @click="openDestroyer"
          >
            Modifier
          </button>
        </div>
        <p class="stk-blood__destroyer">
          <Icon name="lucide:building-2" size="15" />
          <strong>{{ destroyer?.name ?? 'Aucune entreprise choisie' }}</strong>
          <small>{{ formatPrice(props.settings.price_per_bag) }} / poche</small>
        </p>
        <p class="stk-blood__hint">
          <Icon name="lucide:shopping-cart" size="13" />
          La destruction se fait avec une commande à cette entreprise, dans l’onglet
          Commandes.
        </p>
      </div>
    </aside>

    <ShareDialog
      v-model:visible="recalVisible"
      title="Recaler les dates"
      :error="recalError"
      :busy="recalBusy"
      confirm-label="Recaler les dates"
      @confirm="recaler"
    >
      <template #content>
        <div class="stk-form">
          <label class="is-wide">
            <span>Nouvelle date de départ</span>
            <span class="stk-recal-date">
              <DateField
                v-model="recalDate"
                label="Nouvelle date de départ"
                @keydown.enter.prevent="recaler"
              />
              <button
                type="button"
                class="stk-button"
                :class="{ 'stk-button--active': recalDate === today }"
                @click="recalDate = todayIso()"
              >
                <Icon name="lucide:calendar-check" size="15" /> Aujourd’hui
              </button>
            </span>
          </label>
          <div v-if="recalBlocked" class="stk-recal-blocked is-wide" role="alert">
            <Icon name="lucide:lock" size="16" />
            <div>
              <strong>Date trop loin</strong>
              <p>
                {{ formatCount(bagsBeforeRecal) }} poche{{
                  bagsBeforeRecal > 1 ? 's' : ''
                }}
                en stock périme{{ bagsBeforeRecal > 1 ? 'nt' : '' }} avant le
                {{ formatShortDate(recalDate) }}. Seul le pôle Stock peut recaler après
                des poches.
              </p>
              <button
                v-if="firstBagDate"
                type="button"
                class="stk-button"
                @click="recalDate = firstBagDate"
              >
                <Icon name="lucide:calendar-arrow-up" size="14" />
                Partir du {{ formatShortDate(firstBagDate) }} (première poche)
              </button>
            </div>
          </div>
          <p v-else-if="recalDate" class="stk-note is-wide">
            La liste ira du <strong>{{ formatShortDate(recalDate) }}</strong> au
            <strong>{{
              formatShortDate(addDaysIso(recalDate, props.settings.window_days - 1))
            }}</strong>. Les poches restent sur leur date de péremption ; les périmées
            restent affichées jusqu’à leur destruction.
          </p>
        </div>
      </template>
    </ShareDialog>

    <ShareDialog
      v-model:visible="donationVisible"
      title="Dons au LSES"
      :error="donationError"
      :busy="donationBusy"
      @confirm="saveDonation"
    >
      <template #content>
        <div class="stk-form">
          <label class="is-wide">
            <span>Seuil de poches utilisables</span>
            <input
              v-model="donationDraft"
              type="number"
              min="0"
              step="1"
              @keydown.enter.prevent="saveDonation"
            />
          </label>
          <p class="stk-note is-wide">
            Au-delà de ce nombre de poches utilisables, le surplus peut être donné au
            LSES. Aujourd’hui :
            <strong>{{
              formatCount(Math.max(0, usable - (Math.floor(Number(donationDraft)) || 0)))
            }}</strong>
            poche(s) à donner.
          </p>
        </div>
      </template>
    </ShareDialog>

    <ShareDialog
      v-model:visible="destroyerVisible"
      title="Destruction des poches périmées"
      :error="destroyerError"
      :busy="destroyerBusy"
      @confirm="saveDestroyer"
    >
      <template #content>
        <div class="stk-form">
          <label>
            <span>Entreprise qui détruit les poches</span>
            <SelectMenu
              :model-value="String(destroyerForm.company_id)"
              label="Entreprise qui détruit les poches"
              :groups="[
                {
                  options: [
                    { value: '', label: 'Aucune' },
                    ...namedOptions(props.companies),
                  ],
                },
              ]"
              @update:model-value="
                destroyerForm.company_id = $event ? Number($event) : ''
              "
            />
          </label>
          <label>
            <span>Prix par poche ($)</span>
            <input v-model="destroyerForm.price" type="number" min="0" step="1" />
          </label>
        </div>
      </template>
    </ShareDialog>
  </div>
</template>

<style scoped>
.stk-blood {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 320px;
  align-items: start;
  gap: 16px;
}

/* Liste des poches */
.stk-bags {
  overflow: hidden;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background: color-mix(in srgb, var(--dp-bg) 35%, transparent);
}
.stk-bags__head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 14px 16px;
  border-bottom: 1px solid var(--dp-line);
}
.stk-bags__head h3 {
  margin: 0;
  font-size: 14px;
}
.stk-bags__head p {
  margin: 4px 0 0;
  color: var(--dp-text-dim);
  font-size: 11px;
}
.stk-bags__group-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 8px 16px;
  border-bottom: 1px solid var(--dp-line);
  color: var(--dp-text-2);
  background: var(--dp-panel-2);
  font-size: 10px;
  font-weight: 750;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}
.stk-bags__group-head span {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}
.stk-bags__group-head strong {
  color: var(--dp-text);
  font-variant-numeric: tabular-nums;
  letter-spacing: 0;
  text-transform: none;
}
.stk-bags__group.is-expired .stk-bags__group-head {
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}
.stk-bags__group ul {
  margin: 0;
  padding: 0;
  list-style: none;
}
.stk-bag {
  display: grid;
  grid-template-columns: 92px 150px minmax(60px, 1fr) 120px;
  align-items: center;
  gap: 14px;
  padding: 6px 16px;
  border-bottom: 1px solid color-mix(in srgb, var(--dp-line) 60%, transparent);
  --bag-color: var(--dp-accent);
}
.stk-bags__group:last-child li:last-child {
  border-bottom: 0;
}
.stk-bag:nth-child(even) {
  background: color-mix(in srgb, var(--dp-text) 3%, transparent);
}
.stk-bag:hover {
  background: color-mix(in srgb, var(--dp-text) 6%, transparent);
}
.stk-bags__actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}
.stk-bags__toggle {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  margin-left: auto;
  margin-right: 14px;
  padding: 3px 8px;
  border: 1px solid currentColor;
  border-radius: 7px;
  color: inherit;
  background: transparent;
  font: inherit;
  font-size: 9.5px;
  letter-spacing: 0.06em;
  text-transform: uppercase;
  cursor: pointer;
  opacity: 0.85;
}
.stk-bags__toggle:hover,
.stk-bags__toggle[aria-pressed='true'] {
  opacity: 1;
  background: color-mix(in srgb, currentColor 12%, transparent);
}
.stk-bags__none {
  margin: 0;
  padding: 10px 16px;
  color: var(--dp-text-dim);
  font-size: 11px;
}
.stk-blood__date {
  font-size: 14px !important;
}
.stk-meter--danger .stk-blood__date,
.stk-blood__stale {
  color: var(--dp-danger) !important;
}
.stk-bag.is-expired {
  --bag-color: var(--dp-danger);
}
.stk-bag__date {
  display: flex;
  align-items: baseline;
  gap: 7px;
}
.stk-bag__date strong {
  font-size: 13px;
  font-variant-numeric: tabular-nums;
}
.stk-bag__date small {
  color: var(--dp-text-dim);
  font-size: 10px;
  text-transform: capitalize;
}
.stk-bag__state {
  color: var(--dp-text-dim);
  font-size: 11px;
}
.stk-bag .stk-bag__state {
  color: var(--bag-color);
  font-weight: 650;
}
.stk-bag__bar {
  height: 6px;
  overflow: hidden;
  border-radius: 99px;
  background: var(--dp-panel-3);
}
.stk-bag__bar i {
  display: block;
  height: 100%;
  border-radius: inherit;
  background: var(--bag-color);
  transition: width 0.25s ease;
}
.stk-bag__qty {
  display: inline-flex;
  align-items: center;
  justify-content: flex-end;
  gap: 6px;
}
/* Même champ que le stock actuel des articles. */
.stk-bag input {
  width: 86px;
  min-height: 32px;
  padding: 0 10px;
  border: 1px solid transparent;
  border-radius: 8px;
  outline: none;
  color: var(--dp-text);
  background: color-mix(in srgb, var(--dp-bg) 70%, transparent);
  font: inherit;
  font-size: 13px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
  text-align: right;
  cursor: text;
  transition:
    border-color 0.15s,
    box-shadow 0.15s,
    background 0.15s;
}
.stk-bag input:hover {
  border-color: var(--dp-line);
}
.stk-bag input:focus {
  border-color: var(--dp-accent);
  background: var(--dp-bg);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--dp-accent) 14%, transparent);
}
.stk-bag__qty.is-dirty input {
  border-color: var(--dp-warn);
}
.stk-bag__qty.is-saved input {
  border-color: var(--dp-accent-line);
}
.stk-bag__status {
  display: inline-flex;
  min-width: 14px;
  justify-content: flex-end;
  color: var(--dp-accent);
}
.stk-bag__preview {
  color: var(--dp-warn);
  font-size: 11px;
  font-weight: 700;
  white-space: nowrap;
}
.stk-spin {
  animation: stk-bag-spin 0.8s linear infinite;
}
@keyframes stk-bag-spin {
  to {
    transform: rotate(360deg);
  }
}
.stk-bag.is-empty .stk-bag__date strong,
.stk-bag.is-empty input {
  color: var(--dp-text-dim);
  font-weight: 500;
}

/* Colonne latérale */
.stk-blood__side {
  position: sticky;
  top: 0;
  display: grid;
  gap: 10px;
}
.stk-recal-blocked {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 12px 14px;
  border: 1px solid var(--dp-danger-line);
  border-radius: 11px;
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}
.stk-recal-blocked > svg {
  flex: none;
  margin-top: 1px;
}
.stk-recal-blocked strong {
  display: block;
  font-size: 12px;
}
.stk-recal-blocked p {
  margin: 3px 0 10px;
  color: var(--dp-text-2);
  font-size: 11px;
  line-height: 1.45;
}
.stk-recal-date {
  display: flex;
  gap: 8px;
}
.stk-recal-date .date-field {
  --field-height: 39px;
  flex: 1;
  min-width: 0;
}
.stk-recal-date .stk-button {
  flex: none;
}
.stk-blood__stats {
  display: grid;
  gap: 8px;
}
.stk-blood__card {
  display: grid;
  gap: 10px;
  padding: 12px 14px;
  border: 1px solid var(--dp-line);
  border-radius: 13px;
  background: color-mix(in srgb, var(--dp-bg) 45%, transparent);
}
.stk-blood__card-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.stk-blood__title {
  color: var(--dp-text-dim);
  font-size: 9px;
  font-weight: 700;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}
.stk-link {
  padding: 0;
  border: 0;
  color: var(--dp-accent);
  background: none;
  font: inherit;
  font-size: 11px;
  text-decoration: underline;
  cursor: pointer;
}
.stk-blood__meter-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.stk-blood__meter-head .stk-link {
  font-size: 10px;
  letter-spacing: 0;
  text-transform: none;
}
.stk-blood__hint {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  margin: 0;
  color: var(--dp-text-dim);
  font-size: 10.5px;
  line-height: 1.4;
}
.stk-blood__hint svg {
  flex: none;
  margin-top: 1px;
}
.stk-blood__destroyer {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0;
  color: var(--dp-text-2);
}
.stk-blood__destroyer strong {
  flex: 1;
  color: var(--dp-text);
  font-size: 13px;
}
.stk-blood__destroyer small {
  color: var(--dp-text-dim);
  font-size: 10px;
}
.stk-blood__history {
  display: grid;
  gap: 6px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.stk-blood__history li {
  display: grid;
  gap: 6px;
  padding: 8px 0;
  border-top: 1px solid color-mix(in srgb, var(--dp-line) 60%, transparent);
}
.stk-blood__history-main {
  display: grid;
  gap: 2px;
}
.stk-blood__history-main strong {
  font-size: 12px;
}
.stk-blood__history-main small {
  color: var(--dp-text-dim);
  font-size: 10px;
}
.stk-blood__history-actions {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.stk-blood__dialog-value {
  display: flex;
  min-height: 39px;
  align-items: center;
  color: var(--dp-text);
  font-size: 12px;
}

@media (max-width: 1100px) {
  .stk-blood {
    grid-template-columns: minmax(0, 1fr);
  }
  .stk-blood__side {
    position: static;
    grid-row: 1;
  }
  .stk-blood__stats {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }
}
@media (max-width: 640px) {
  .stk-bag {
    grid-template-columns: 80px 1fr 70px;
  }
  .stk-bag__bar {
    display: none;
  }
  .stk-blood__stats {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
