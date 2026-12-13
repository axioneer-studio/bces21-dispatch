<script setup lang="ts">
import ConfirmDialog from '~/components/ConfirmDialog.vue'
import FleetRepairDialog from '~/components/FleetRepairDialog.vue'
import { useAppToast } from '~/composables/useAppToast'
import type { FleetEntry } from '~/composables/useDispatchStore'
import {
  apiError,
  formatDateTime,
  type FleetRepair,
  type FleetVehicle,
  type StockCompany,
} from '~/utils/stock'

/**
 * Onglet Véhicules du Stock : répa flotte (avec l'entreprise qui la fait),
 * historique des répas et catalogue des véhicules de la flotte du Dispatch.
 */
const props = defineProps<{
  repairs: FleetRepair[]
  /** Lignes de la flotte du Dispatch : les véhicules sortis ressortent en orange. */
  entries: FleetEntry[]
  companies: StockCompany[]
  /** Droit Stock : modifier le catalogue. La répa est ouverte à tous. */
  canManage: boolean
}>()
const emit = defineEmits<{ (e: 'changed'): void }>()

const toast = useAppToast()

// --- Répa flotte ---

const repairCompanies = computed(() =>
  props.companies
    .filter((company) => company.fleet_repair)
    .map(({ id, name, logo_url }) => ({ id, name, logo_url })),
)
const lastRepair = computed(() => props.repairs[0] ?? null)
const REPAIRS_PREVIEW = 8
const showAllRepairs = ref(false)
const visibleRepairs = computed(() =>
  showAllRepairs.value ? props.repairs : props.repairs.slice(0, REPAIRS_PREVIEW),
)
const repairVisible = ref(false)
const repairing = ref(false)
async function repair(companyId: number) {
  if (repairing.value) return
  repairing.value = true
  try {
    const done = await $fetch<FleetRepair>('/api/stock/fleet-repairs', {
      method: 'POST',
      body: { company_id: companyId },
      credentials: 'include',
    })
    toast.success(`Répa flotte faite par ${done.company_name} : la flotte est vidée.`)
    repairVisible.value = false
    emit('changed')
  } catch (cause) {
    toast.error(apiError(cause, 'Impossible de faire la répa flotte.'))
  } finally {
    repairing.value = false
  }
}
/** Message prêt à coller, en bloc de code comme les commandes : « Répa Flotte faite le 12/12 par le Benny's ». */
function repairText(repair: FleetRepair) {
  const day = new Date(repair.repaired_at).toLocaleDateString('fr-FR', {
    day: '2-digit',
    month: '2-digit',
  })
  return `Répa Flotte faite le ${day} par le ${repair.company_name}`
}
const repairMessage = (repair: FleetRepair) =>
  ['```', repairText(repair), '```'].join('\n')
const copiedRepairId = ref<number | null>(null)
let copiedTimer: ReturnType<typeof setTimeout> | undefined
async function copyRepair(repair: FleetRepair) {
  try {
    await navigator.clipboard.writeText(repairMessage(repair))
    copiedRepairId.value = repair.id
    clearTimeout(copiedTimer)
    copiedTimer = setTimeout(() => (copiedRepairId.value = null), 1800)
    toast.success('Message copié.')
  } catch {
    toast.error('Copie impossible : le navigateur l’a refusée.')
  }
}
onBeforeUnmount(() => clearTimeout(copiedTimer))

/** Retirer une répa de l'historique : pôle Stock (et super admins) seulement. */
const repairToDelete = ref<FleetRepair | null>(null)
const repairDeleteVisible = ref(false)
const deletingRepair = ref(false)
function askDeleteRepair(repair: FleetRepair) {
  repairToDelete.value = repair
  repairDeleteVisible.value = true
}
async function confirmDeleteRepair() {
  const repair = repairToDelete.value
  if (!repair || deletingRepair.value) return
  deletingRepair.value = true
  try {
    await $fetch(`/api/stock/fleet-repairs/${repair.id}`, {
      method: 'DELETE',
      credentials: 'include',
    })
    repairDeleteVisible.value = false
    toast.success('Répa supprimée de l’historique.')
    emit('changed')
  } catch (cause) {
    toast.error(apiError(cause, 'Suppression de la répa impossible.'))
  } finally {
    deletingRepair.value = false
  }
}

/** Ligne de la flotte du Dispatch où le véhicule est inscrit, s'il y est. */
const entryByVehicle = computed(
  () =>
    new Map(
      props.entries.flatMap((entry) =>
        entry.vehicle_id == null ? [] : [[entry.vehicle_id, entry] as const],
      ),
    ),
)
const fleetEntry = (vehicle: FleetVehicle) => entryByVehicle.value.get(vehicle.id)

const companyLogo = (repair: FleetRepair) =>
  props.companies.find((company) => company.id === repair.company_id)?.logo_url ?? ''

// --- Catalogue des véhicules ---

const vehicles = ref<FleetVehicle[]>([])
const loadingVehicles = ref(true)
async function loadVehicles() {
  try {
    vehicles.value = await $fetch<FleetVehicle[]>('/api/admin/vehicles', {
      credentials: 'include',
    })
  } catch (cause) {
    toast.error(apiError(cause, 'Impossible de charger les véhicules.'))
  } finally {
    loadingVehicles.value = false
  }
}
onMounted(loadVehicles)

/*
 * Les lignes se modifient sur place : chacune garde sa dernière version
 * enregistrée pour n'afficher « Enregistrer » et « Annuler » qu'après une
 * modification.
 */
const baseline = ref<Record<number, string>>({})
const vehicleKey = (vehicle: FleetVehicle) =>
  JSON.stringify([vehicle.name.trim(), vehicle.plate ?? '', vehicle.model ?? ''])
watch(
  vehicles,
  (list) => {
    baseline.value = Object.fromEntries(list.map((v) => [v.id, vehicleKey(v)]))
  },
  { immediate: true },
)
const isDirty = (vehicle: FleetVehicle) =>
  baseline.value[vehicle.id] !== vehicleKey(vehicle)
function resetVehicle(vehicle: FleetVehicle) {
  const saved = baseline.value[vehicle.id]
  if (!saved) return
  const [name, plate, model] = JSON.parse(saved) as [string, string, string]
  vehicle.name = name
  vehicle.plate = plate || null
  vehicle.model = model || null
}

type SortKey = 'name' | 'plate' | 'model' | 'fleet'
const COLUMNS: { key: SortKey; label: string }[] = [
  { key: 'name', label: 'Véhicule' },
  { key: 'plate', label: 'Plaque' },
  { key: 'model', label: 'Modèle' },
  { key: 'fleet', label: 'Informations flotte' },
]
/**
 * Valeur triée d'une colonne. « Informations flotte » : le lieu (les véhicules
 * sortis sans lieu passent en tête des sortis) ; `null` hors de la flotte.
 */
function sortValue(vehicle: FleetVehicle, key: SortKey): string | null {
  if (key !== 'fleet') return vehicle[key]
  const entry = fleetEntry(vehicle)
  return entry ? entry.location || ' ' : null
}
const sort = ref<{ key: SortKey; dir: 1 | -1 }>({ key: 'model', dir: 1 })
/** Un clic sur une colonne trie par elle (A → Z), un second inverse (Z → A). */
function sortBy(key: SortKey) {
  sort.value =
    sort.value.key === key ? { key, dir: sort.value.dir === 1 ? -1 : 1 } : { key, dir: 1 }
}
/** Texte de tri : sans les tirets, puces et emojis du début (« - 🚑 BCES… »). */
const sortText = (value: string | null) => (value ?? '').replace(/^[^\p{L}\p{N}]+/u, '')
const compare = (a: string | null, b: string | null) =>
  sortText(a).localeCompare(sortText(b), 'fr', { sensitivity: 'base', numeric: true })
const search = ref('')
const shownVehicles = computed(() => {
  const { key, dir } = sort.value
  const others = (['model', 'plate', 'name'] as const).filter((k) => k !== key)
  const query = search.value.trim().toLocaleLowerCase('fr')
  return vehicles.value
    .filter(
      (vehicle) =>
        !query ||
        [
          vehicle.name,
          vehicle.plate ?? '',
          vehicle.model ?? '',
          fleetEntry(vehicle)?.location ?? '',
          fleetEntry(vehicle)?.note ?? '',
        ]
          .join(' ')
          .toLocaleLowerCase('fr')
          .includes(query),
    )
    .sort((a, b) => {
      // Les champs vides restent en fin de liste, dans les deux sens.
      const left = sortValue(a, key)
      const right = sortValue(b, key)
      const empty = Number(!left) - Number(!right)
      if (empty) return empty
      const main = dir * compare(left, right)
      if (main) return main
      for (const other of others) {
        const next = compare(a[other], b[other])
        if (next) return next
      }
      return a.id - b.id
    })
})

const form = reactive({ name: '', plate: '', model: '' })
const creating = ref(false)
async function createVehicle() {
  if (creating.value || !form.name.trim()) return
  creating.value = true
  try {
    const vehicle = await $fetch<FleetVehicle>('/api/admin/vehicles', {
      method: 'POST',
      body: { name: form.name, plate: form.plate || null, model: form.model || null },
      credentials: 'include',
    })
    vehicles.value = [...vehicles.value, vehicle]
    form.name = ''
    form.plate = ''
    form.model = ''
    toast.success('Véhicule ajouté.')
  } catch (cause) {
    toast.error(apiError(cause, 'Création du véhicule impossible.'))
  } finally {
    creating.value = false
  }
}

const workingIds = ref<number[]>([])
async function withWorking(id: number, task: () => Promise<void>) {
  if (workingIds.value.includes(id)) return
  workingIds.value.push(id)
  try {
    await task()
  } finally {
    workingIds.value = workingIds.value.filter((item) => item !== id)
  }
}
async function saveVehicle(vehicle: FleetVehicle) {
  if (!vehicle.name.trim()) return
  await withWorking(vehicle.id, async () => {
    try {
      const saved = await $fetch<FleetVehicle>(`/api/admin/vehicles/${vehicle.id}`, {
        method: 'PATCH',
        body: {
          name: vehicle.name,
          plate: vehicle.plate || null,
          model: vehicle.model || null,
        },
        credentials: 'include',
      })
      Object.assign(vehicle, saved)
      vehicles.value = [...vehicles.value]
    } catch (cause) {
      toast.error(apiError(cause, 'Modification du véhicule impossible.'))
    }
  })
}

const toDelete = ref<FleetVehicle | null>(null)
const deleteVisible = ref(false)
function askDelete(vehicle: FleetVehicle) {
  toDelete.value = vehicle
  deleteVisible.value = true
}
async function confirmDelete() {
  const vehicle = toDelete.value
  if (!vehicle) return
  await withWorking(vehicle.id, async () => {
    try {
      await $fetch(`/api/admin/vehicles/${vehicle.id}`, {
        method: 'DELETE',
        credentials: 'include',
      })
      vehicles.value = vehicles.value.filter((item) => item.id !== vehicle.id)
      toast.success('Véhicule supprimé.')
    } catch (cause) {
      toast.error(apiError(cause, 'Suppression du véhicule impossible.'))
    }
  })
}

// --- Import du garage (JSON exporté du jeu) : seuls nom, plaque et modèle sont repris ---

type ImportedVehicle = { name: string; plate: string | null; model: string | null }
type ImportTone = 'add' | 'edit' | 'same' | 'remove'
interface ImportPreview {
  file: string
  vehicles: ImportedVehicle[]
  stats: { label: string; count: number; tone: ImportTone; icon: string }[]
  sections: {
    title: string
    tone: ImportTone
    icon: string
    rows: { name: string; plate: string | null; detail?: string }[]
  }[]
  removed: number
}

const fileInput = ref<HTMLInputElement | null>(null)
const importing = ref(false)
const importPreview = ref<ImportPreview | null>(null)
const importVisible = ref(false)

const optionalText = (value: unknown) =>
  typeof value === 'string' && value.trim() ? value.trim() : null

function parseGarageJson(text: string): ImportedVehicle[] {
  let data: unknown
  try {
    data = JSON.parse(text)
  } catch {
    throw new Error('Le fichier n’est pas un JSON valide.')
  }
  if (!Array.isArray(data))
    throw new Error('Le JSON doit contenir une liste de véhicules.')
  return data.map((item, index) => {
    const entry = (item ?? {}) as Record<string, unknown>
    const name = optionalText(entry.name)
    if (!name) throw new Error(`Le véhicule n°${index + 1} n’a pas de nom.`)
    if (name.length > 64) throw new Error(`Le nom « ${name} » dépasse 64 caractères.`)
    const plate = optionalText(entry.plateText)?.toUpperCase() ?? null
    if (plate && plate.length > 16)
      throw new Error(`La plaque « ${plate} » dépasse 16 caractères.`)
    const model = optionalText(entry.model)
    if (model && model.length > 64)
      throw new Error(`Le modèle « ${model} » dépasse 64 caractères.`)
    return { name, plate, model }
  })
}

/** Ce qui change sur un véhicule : « ancien nom : … · plaque : A → B ». */
function vehicleChange(before: FleetVehicle, after: ImportedVehicle): string {
  const parts: string[] = []
  if (before.name !== after.name) parts.push(`ancien nom : ${before.name}`)
  if ((before.plate ?? null) !== after.plate)
    parts.push(`plaque : ${before.plate || 'aucune'} → ${after.plate || 'aucune'}`)
  if ((before.model ?? null) !== after.model)
    parts.push(`modèle : ${before.model || 'aucun'} → ${after.model || 'aucun'}`)
  return parts.join(' · ')
}

/**
 * Aperçu de l'import, avec la même correspondance que le serveur : par plaque,
 * sinon par nom pour les véhicules sans plaque.
 */
function previewImport(file: string, imported: ImportedVehicle[]): ImportPreview {
  const byPlate = new Map(
    vehicles.value.flatMap((vehicle) =>
      vehicle.plate ? [[vehicle.plate.toUpperCase(), vehicle] as const] : [],
    ),
  )
  const withoutPlate = new Map<string, FleetVehicle[]>()
  for (const vehicle of vehicles.value) {
    if (vehicle.plate) continue
    withoutPlate.set(vehicle.name, [...(withoutPlate.get(vehicle.name) ?? []), vehicle])
  }
  const kept = new Set<number>()
  const added: ImportedVehicle[] = []
  const changed: { before: FleetVehicle; after: ImportedVehicle }[] = []
  let unchanged = 0
  for (const item of imported) {
    const vehicle = item.plate
      ? byPlate.get(item.plate)
      : withoutPlate.get(item.name)?.shift()
    if (!vehicle) {
      added.push(item)
      continue
    }
    kept.add(vehicle.id)
    if (
      vehicle.name !== item.name ||
      (vehicle.plate ?? null) !== item.plate ||
      (vehicle.model ?? null) !== item.model
    )
      changed.push({ before: vehicle, after: item })
    else unchanged += 1
  }
  const removed = vehicles.value.filter((vehicle) => !kept.has(vehicle.id))
  const sections: ImportPreview['sections'] = []
  if (removed.length)
    sections.push({
      title: 'Supprimés et retirés des lignes de la flotte',
      tone: 'remove',
      icon: 'lucide:minus',
      rows: removed.map((v) => ({ name: v.name, plate: v.plate, detail: v.model ?? '' })),
    })
  if (added.length)
    sections.push({
      title: 'Ajoutés',
      tone: 'add',
      icon: 'lucide:plus',
      rows: added.map((v) => ({ name: v.name, plate: v.plate, detail: v.model ?? '' })),
    })
  if (changed.length)
    sections.push({
      title: 'Modifiés',
      tone: 'edit',
      icon: 'lucide:pencil',
      rows: changed.map(({ before, after }) => ({
        name: after.name,
        plate: after.plate,
        detail: vehicleChange(before, after),
      })),
    })
  return {
    file,
    vehicles: imported,
    removed: removed.length,
    stats: [
      { label: 'Ajoutés', count: added.length, tone: 'add', icon: 'lucide:plus' },
      { label: 'Modifiés', count: changed.length, tone: 'edit', icon: 'lucide:pencil' },
      { label: 'Inchangés', count: unchanged, tone: 'same', icon: 'lucide:check' },
      { label: 'Supprimés', count: removed.length, tone: 'remove', icon: 'lucide:minus' },
    ],
    sections,
  }
}

async function pickImport(event: Event) {
  const input = event.target as HTMLInputElement
  const file = input.files?.[0]
  input.value = ''
  if (!file || importing.value) return
  try {
    importPreview.value = previewImport(file.name, parseGarageJson(await file.text()))
    importVisible.value = true
  } catch (cause) {
    toast.error(cause instanceof Error ? cause.message : 'Lecture du fichier impossible.')
  }
}

const importMessage = computed(() => {
  const preview = importPreview.value
  if (!preview) return ''
  return preview.sections.length
    ? `La liste des véhicules sera remplacée par les ${preview.vehicles.length} véhicules du fichier.`
    : 'Le fichier correspond déjà à la liste actuelle : rien ne changera.'
})

async function confirmImport() {
  const preview = importPreview.value
  if (!preview || importing.value) return
  importing.value = true
  try {
    const result = await $fetch<{
      created: number
      updated: number
      deleted: number
      vehicles: FleetVehicle[]
    }>('/api/admin/vehicles/import', {
      method: 'PUT',
      body: { vehicles: preview.vehicles },
      credentials: 'include',
    })
    vehicles.value = result.vehicles
    importVisible.value = false
    toast.success(
      `Import terminé : ${result.created} ajouté(s), ${result.updated} modifié(s), ${result.deleted} supprimé(s).`,
    )
  } catch (cause) {
    toast.error(apiError(cause, 'Import des véhicules impossible.'))
  } finally {
    importing.value = false
  }
}
</script>

<template>
  <div class="stk-vehicles">
    <!-- Répa flotte -->
    <section class="stk-repair" aria-labelledby="stk-repair-title">
      <header class="stk-repair__head">
        <span class="stk-repair__icon"><Icon name="lucide:wrench" size="18" /></span>
        <div class="stk-repair__intro">
          <h3 id="stk-repair-title">Répa flotte</h3>
          <p v-if="lastRepair">
            Dernière le <strong>{{ formatDateTime(lastRepair.repaired_at) }}</strong> par
            <strong>{{ lastRepair.company_name }}</strong>
            <span class="stk-repair__by"> · par {{ lastRepair.repaired_by }}</span>
          </p>
          <p v-else>Aucune répa flotte notée pour l’instant.</p>
        </div>
        <button
          v-if="lastRepair"
          type="button"
          class="stk-button"
          :title="repairText(lastRepair)"
          @click="copyRepair(lastRepair)"
        >
          <Icon
            :name="
              copiedRepairId === lastRepair.id ? 'lucide:check' : 'lucide:clipboard-copy'
            "
            size="15"
          />
          Copier le message
        </button>
        <button
          type="button"
          class="stk-button stk-button--primary"
          @click="repairVisible = true"
        >
          <Icon name="lucide:wrench" size="15" /> Faire la répa flotte
        </button>
      </header>
    </section>

    <!-- Catalogue des véhicules -->
    <section class="stk-fleet" aria-labelledby="stk-fleet-title">
      <div class="stk-toolbar">
        <span id="stk-fleet-title" class="stk-fleet__title"
          >Véhicules de la flotte
          <small v-if="vehicles.length">{{ vehicles.length }}</small></span
        >
        <span class="stk-toolbar__spacer" />
        <label v-if="vehicles.length" class="stk-search">
          <Icon name="lucide:search" size="14" />
          <input
            v-model="search"
            type="search"
            aria-label="Rechercher un véhicule"
            placeholder="Nom, plaque, modèle, lieu…"
          />
        </label>
        <template v-if="props.canManage">
          <input
            ref="fileInput"
            type="file"
            accept="application/json,.json"
            class="sr-only"
            tabindex="-1"
            aria-hidden="true"
            @change="pickImport"
          />
          <button
            type="button"
            class="stk-button"
            :disabled="importing"
            title="Le JSON du garage remplace la liste (nom, plaque et modèle)."
            @click="fileInput?.click()"
          >
            <Icon name="lucide:file-up" size="15" /> Importer un JSON
          </button>
        </template>
      </div>

      <p v-if="!props.canManage" class="stk-fleet__locked">
        <Icon name="lucide:lock" size="14" />
        Le catalogue est réservé au pôle Stock (formation « Stock »). Ces véhicules sont
        proposés dans la flotte du Dispatch.
      </p>

      <form
        v-if="props.canManage"
        class="stk-fleet__create"
        @submit.prevent="createVehicle"
      >
        <label
          ><span>Nom du véhicule <i>*</i></span
          ><input
            v-model="form.name"
            class="stk-input"
            required
            maxlength="64"
            placeholder="Ex. Ambulance"
        /></label>
        <label
          ><span>Plaque</span
          ><input
            v-model="form.plate"
            class="stk-input"
            maxlength="16"
            placeholder="Facultative"
        /></label>
        <label
          ><span>Modèle</span
          ><input
            v-model="form.model"
            class="stk-input"
            maxlength="64"
            placeholder="Facultatif"
        /></label>
        <button
          type="submit"
          class="stk-button stk-button--primary"
          :disabled="creating || !form.name.trim()"
        >
          <Icon name="lucide:plus" size="15" /> Ajouter
        </button>
      </form>

      <div v-if="loadingVehicles" class="stk-empty">
        <Icon name="lucide:loader-circle" size="22" class="stk-fleet__spin" />
        <p>Chargement des véhicules…</p>
      </div>
      <div v-else-if="!vehicles.length" class="stk-empty">
        <Icon name="lucide:car-front" size="22" />
        <p>Aucun véhicule enregistré.</p>
      </div>
      <div v-else-if="!shownVehicles.length" class="stk-empty">
        <Icon name="lucide:search-x" size="22" />
        <p>Aucun véhicule ne correspond à cette recherche.</p>
      </div>
      <div
        v-else
        class="stk-fleet__table"
        role="table"
        aria-label="Véhicules de la flotte"
      >
        <div class="stk-fleet__row stk-fleet__row--head" role="row">
          <span role="columnheader"><span class="sr-only">Icône</span></span>
          <button
            v-for="column in COLUMNS"
            :key="column.key"
            type="button"
            role="columnheader"
            class="stk-fleet__sort"
            :class="{ 'is-active': sort.key === column.key }"
            :aria-sort="
              sort.key === column.key
                ? sort.dir === 1
                  ? 'ascending'
                  : 'descending'
                : 'none'
            "
            @click="sortBy(column.key)"
          >
            {{ column.label }}
            <Icon
              :name="
                sort.key !== column.key
                  ? 'lucide:chevrons-up-down'
                  : sort.dir === 1
                    ? 'lucide:chevron-up'
                    : 'lucide:chevron-down'
              "
              size="12"
            />
          </button>
          <span role="columnheader"><span class="sr-only">Actions</span></span>
        </div>
        <form
          v-for="vehicle in shownVehicles"
          :key="vehicle.id"
          class="stk-fleet__row"
          :class="{ 'is-dirty': isDirty(vehicle), 'is-out': fleetEntry(vehicle) }"
          role="row"
          @submit.prevent="saveVehicle(vehicle)"
        >
          <span class="stk-fleet__icon" aria-hidden="true"
            ><Icon name="lucide:ambulance" size="15"
          /></span>
          <template v-if="props.canManage">
            <input
              v-model="vehicle.name"
              class="stk-fleet__ghost"
              :aria-label="`Nom du véhicule ${vehicle.name}`"
              required
              maxlength="64"
            />
            <input
              v-model="vehicle.plate"
              class="stk-fleet__ghost stk-fleet__plate"
              :aria-label="`Plaque de ${vehicle.name}`"
              maxlength="16"
              placeholder="Sans plaque"
            />
            <input
              v-model="vehicle.model"
              class="stk-fleet__ghost"
              :aria-label="`Modèle de ${vehicle.name}`"
              maxlength="64"
              placeholder="Modèle inconnu"
            />
            <span role="cell" class="stk-fleet__out">
              <template v-if="fleetEntry(vehicle)">
                <strong :title="fleetEntry(vehicle)?.location || 'Lieu non renseigné'"
                  ><Icon name="lucide:map-pin" size="12" />{{
                    fleetEntry(vehicle)?.location || 'Lieu non renseigné'
                  }}</strong
                >
                <small
                  v-if="fleetEntry(vehicle)?.note"
                  :title="fleetEntry(vehicle)?.note"
                  >{{ fleetEntry(vehicle)?.note }}</small
                >
              </template>
              <span v-else class="stk-fleet__out-none">—</span>
            </span>
            <span class="stk-fleet__actions">
              <template v-if="isDirty(vehicle)">
                <button
                  type="button"
                  class="stk-icon-button"
                  title="Annuler la modification"
                  aria-label="Annuler la modification"
                  :disabled="workingIds.includes(vehicle.id)"
                  @click="resetVehicle(vehicle)"
                >
                  <Icon name="lucide:undo-2" size="14" />
                </button>
                <button
                  type="submit"
                  class="stk-icon-button stk-fleet__save"
                  title="Enregistrer"
                  aria-label="Enregistrer"
                  :disabled="workingIds.includes(vehicle.id) || !vehicle.name.trim()"
                >
                  <Icon name="lucide:check" size="14" />
                </button>
              </template>
              <button
                type="button"
                class="stk-icon-button stk-icon-button--danger"
                title="Supprimer"
                :aria-label="`Supprimer ${vehicle.name}`"
                :disabled="workingIds.includes(vehicle.id)"
                @click="askDelete(vehicle)"
              >
                <Icon name="lucide:trash-2" size="14" />
              </button>
            </span>
          </template>
          <template v-else>
            <span role="cell" class="stk-fleet__text">{{ vehicle.name }}</span>
            <span role="cell" class="stk-fleet__text stk-fleet__plate">{{
              vehicle.plate || '—'
            }}</span>
            <span role="cell" class="stk-fleet__text is-dim">{{
              vehicle.model || '—'
            }}</span>
            <span role="cell" class="stk-fleet__out">
              <template v-if="fleetEntry(vehicle)">
                <strong :title="fleetEntry(vehicle)?.location || 'Lieu non renseigné'"
                  ><Icon name="lucide:map-pin" size="12" />{{
                    fleetEntry(vehicle)?.location || 'Lieu non renseigné'
                  }}</strong
                >
                <small
                  v-if="fleetEntry(vehicle)?.note"
                  :title="fleetEntry(vehicle)?.note"
                  >{{ fleetEntry(vehicle)?.note }}</small
                >
              </template>
              <span v-else class="stk-fleet__out-none">—</span>
            </span>
            <span />
          </template>
        </form>
      </div>
    </section>

    <!-- Historique des répas flotte -->
    <section
      v-if="props.repairs.length"
      class="stk-repair-log"
      aria-labelledby="stk-repair-log-title"
    >
      <div class="stk-toolbar">
        <span id="stk-repair-log-title" class="stk-fleet__title"
          >Historique des répas flotte <small>{{ props.repairs.length }}</small></span
        >
      </div>
      <div class="stk-repair-log__list">
        <ol
          v-if="props.repairs.length"
          class="stk-repair__history"
          :class="{ 'can-delete': props.canManage }"
        >
          <li v-for="entry in visibleRepairs" :key="entry.id">
            <span class="stk-repair__logo">
              <img v-if="companyLogo(entry)" :src="companyLogo(entry)" alt="" />
              <Icon v-else name="lucide:building-2" size="14" />
            </span>
            <span class="stk-repair__company">
              <strong>{{ entry.company_name }}</strong>
              <small>par {{ entry.repaired_by }}</small>
            </span>
            <span class="stk-repair__lines">
              {{
                entry.removed_entries
                  ? `${entry.removed_entries} ligne${entry.removed_entries > 1 ? 's' : ''} vidée${entry.removed_entries > 1 ? 's' : ''}`
                  : 'Flotte déjà vide'
              }}
            </span>
            <time :datetime="entry.repaired_at">{{
              formatDateTime(entry.repaired_at)
            }}</time>
            <button
              type="button"
              class="stk-icon-button stk-repair__copy"
              :class="{ 'is-copied': copiedRepairId === entry.id }"
              :title="`Copier : ${repairText(entry)}`"
              :aria-label="`Copier le message : ${repairText(entry)}`"
              @click="copyRepair(entry)"
            >
              <Icon
                :name="
                  copiedRepairId === entry.id ? 'lucide:check' : 'lucide:clipboard-copy'
                "
                size="14"
              />
            </button>
            <button
              v-if="props.canManage"
              type="button"
              class="stk-icon-button stk-icon-button--danger"
              title="Supprimer de l’historique"
              :aria-label="`Supprimer la répa de ${entry.company_name} du ${formatDateTime(entry.repaired_at)}`"
              @click="askDeleteRepair(entry)"
            >
              <Icon name="lucide:trash-2" size="14" />
            </button>
          </li>
        </ol>
        <button
          v-if="props.repairs.length > REPAIRS_PREVIEW"
          type="button"
          class="stk-repair__more"
          @click="showAllRepairs = !showAllRepairs"
        >
          {{
            showAllRepairs
              ? 'Afficher moins'
              : `Afficher les ${props.repairs.length} répas`
          }}
          <Icon
            :name="showAllRepairs ? 'lucide:chevron-up' : 'lucide:chevron-down'"
            size="13"
          />
        </button>
      </div>
    </section>

    <FleetRepairDialog
      v-model:visible="repairVisible"
      :companies="repairCompanies"
      :busy="repairing"
      :can-manage-companies="props.canManage"
      @confirm="repair"
    />

    <ConfirmDialog
      v-model:visible="repairDeleteVisible"
      title="Supprimer la répa"
      :message="
        repairToDelete
          ? `Retirer de l’historique la répa de ${repairToDelete.company_name} du ${formatDateTime(repairToDelete.repaired_at)} ? La flotte n’est pas modifiée.`
          : ''
      "
      confirm-label="Supprimer"
      danger
      icon="lucide:trash-2"
      :busy="deletingRepair"
      :close-on-confirm="false"
      @confirm="confirmDeleteRepair"
    />

    <ConfirmDialog
      v-model:visible="deleteVisible"
      title="Supprimer le véhicule"
      :message="`Supprimer le véhicule « ${toDelete?.name ?? ''} » ? Il sera retiré des lignes de la flotte.`"
      confirm-label="Supprimer"
      danger
      icon="lucide:trash-2"
      @confirm="confirmDelete"
    />

    <ConfirmDialog
      v-model:visible="importVisible"
      title="Importer les véhicules"
      :message="importMessage"
      :confirm-label="
        !importPreview?.sections.length
          ? 'Rien à importer'
          : importPreview.removed
            ? `Importer et supprimer ${importPreview.removed}`
            : 'Importer'
      "
      :confirm-disabled="!importPreview?.sections.length"
      :danger="!!importPreview?.removed"
      icon="lucide:file-up"
      :busy="importing"
      :close-on-confirm="false"
      @confirm="confirmImport"
    >
      <template v-if="importPreview" #content>
        <div class="stk-import">
          <div class="stk-import__file">
            <span class="stk-import__file-icon"
              ><Icon name="lucide:file-json" size="17"
            /></span>
            <span class="stk-import__file-text">
              <strong :title="importPreview.file">{{ importPreview.file }}</strong>
              <small
                >{{ importPreview.vehicles.length }} véhicule{{
                  importPreview.vehicles.length > 1 ? 's' : ''
                }}
                dans le fichier</small
              >
            </span>
          </div>
          <div class="stk-import__stats">
            <div
              v-for="stat in importPreview.stats"
              :key="stat.label"
              class="stk-import__stat"
              :data-tone="stat.tone"
              :class="{ 'is-zero': !stat.count }"
            >
              <span class="stk-import__stat-label"
                ><Icon :name="stat.icon" size="12" /> {{ stat.label }}</span
              >
              <strong>{{ stat.count }}</strong>
            </div>
          </div>
          <div
            v-for="section in importPreview.sections"
            :key="section.title"
            class="stk-import__section"
            :data-tone="section.tone"
          >
            <p class="stk-import__title">
              <Icon :name="section.icon" size="12" /> {{ section.title }}
              <small>{{ section.rows.length }}</small>
            </p>
            <ul>
              <li v-for="(row, index) in section.rows" :key="index">
                <strong>{{ row.name }}</strong>
                <code v-if="row.plate">{{ row.plate }}</code>
                <small v-if="row.detail">{{ row.detail }}</small>
              </li>
            </ul>
          </div>
        </div>
      </template>
    </ConfirmDialog>
  </div>
</template>

<style scoped>
.stk-vehicles {
  display: grid;
  gap: 18px;
}

/* Répa flotte */
.stk-repair {
  display: grid;
  gap: 12px;
  padding: 16px;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background: var(--dp-panel);
}
.stk-repair__head {
  display: flex;
  align-items: center;
  gap: 12px;
}
.stk-repair__icon {
  display: grid;
  flex: none;
  width: 40px;
  height: 40px;
  place-items: center;
  border-radius: 12px;
  color: var(--dp-warn);
  background: var(--dp-warn-soft);
}
.stk-repair__intro {
  flex: 1;
  min-width: 0;
}
.stk-repair__intro h3 {
  margin: 0;
  color: var(--dp-text);
  font-size: 14px;
  font-weight: 700;
}
.stk-repair__intro p {
  margin: 3px 0 0;
  color: var(--dp-text-2);
  font-size: 12px;
}
.stk-repair__intro strong {
  color: var(--dp-text);
  font-weight: 650;
}
.stk-repair__by {
  color: var(--dp-text-dim);
}
.stk-repair-log {
  display: grid;
  gap: 12px;
}
.stk-repair-log__list {
  display: grid;
  gap: 8px;
  padding: 8px;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background: var(--dp-panel);
}
.stk-repair__history {
  display: grid;
  gap: 2px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.stk-repair__history li {
  display: grid;
  grid-template-columns: 30px minmax(0, 1fr) auto 130px 32px;
  align-items: center;
  gap: 12px;
  min-height: 44px;
  padding: 0 10px;
  border-radius: 10px;
}
/* Pôle Stock : une colonne de plus pour la poubelle. */
.stk-repair__history.can-delete li {
  grid-template-columns: 30px minmax(0, 1fr) auto 130px 32px 32px;
}
.stk-repair__copy.is-copied {
  color: var(--dp-accent);
}
.stk-repair__history li:hover {
  background: var(--dp-panel-2);
}
.stk-repair__logo {
  display: grid;
  width: 30px;
  height: 30px;
  place-items: center;
  overflow: hidden;
  border-radius: 9px;
  color: var(--dp-text-2);
  background: var(--dp-panel-2);
}
.stk-repair__logo:has(img) {
  overflow: visible;
  border-radius: 0;
  background: transparent;
}
.stk-repair__logo img {
  width: 100%;
  height: 100%;
  object-fit: contain;
}
.stk-repair__company {
  display: grid;
  min-width: 0;
}
.stk-repair__company strong {
  overflow: hidden;
  color: var(--dp-text);
  font-size: 12.5px;
  font-weight: 650;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.stk-repair__company small {
  color: var(--dp-text-dim);
  font-size: 11px;
}
.stk-repair__lines {
  padding: 2px 9px;
  border-radius: 999px;
  color: var(--dp-text-2);
  background: var(--dp-panel-2);
  font-size: 10.5px;
  font-weight: 650;
  white-space: nowrap;
}
.stk-repair__history time {
  color: var(--dp-text-dim);
  font-size: 11.5px;
  font-variant-numeric: tabular-nums;
  text-align: right;
}
.stk-repair__more {
  display: inline-flex;
  justify-self: center;
  align-items: center;
  gap: 5px;
  padding: 5px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  color: var(--dp-text-2);
  background: transparent;
  font: inherit;
  font-size: 11px;
  font-weight: 650;
  cursor: pointer;
}
.stk-repair__more:hover {
  color: var(--dp-text);
  background: var(--dp-panel-2);
}

/* Catalogue */
.stk-fleet {
  display: grid;
  gap: 12px;
}
.stk-fleet__title {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  color: var(--dp-text-2);
  font-size: 10px;
  font-weight: 750;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}
.stk-fleet__title small {
  padding: 1px 7px;
  border-radius: 999px;
  color: var(--dp-text-2);
  background: var(--dp-panel-2);
  font-size: 10px;
  letter-spacing: 0;
}
.stk-fleet__locked {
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
.stk-fleet__create {
  display: grid;
  grid-template-columns: minmax(0, 1.3fr) minmax(0, 0.8fr) minmax(0, 1fr) auto;
  align-items: end;
  gap: 10px;
  padding: 14px;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background: var(--dp-panel);
}
.stk-fleet__create label {
  display: grid;
  gap: 6px;
  min-width: 0;
  color: var(--dp-text-2);
  font-size: 10px;
  font-weight: 650;
}
.stk-fleet__create i {
  color: var(--dp-danger);
  font-style: normal;
}
.stk-fleet__table {
  overflow: hidden;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background: var(--dp-panel);
}
.stk-fleet__row {
  display: grid;
  grid-template-columns:
    34px minmax(0, 1.3fr) minmax(0, 0.8fr) minmax(0, 1fr) minmax(0, 1.4fr)
    100px;
  align-items: center;
  gap: 10px;
  min-height: 46px;
  margin: 0;
  padding: 0 12px;
  border-top: 1px solid color-mix(in srgb, var(--dp-line) 70%, transparent);
  transition: background 0.12s ease;
}
.stk-fleet__row:hover {
  background: var(--dp-panel-2);
}
/* Véhicule inscrit dans la flotte du Dispatch. */
.stk-fleet__row.is-out {
  background: var(--dp-warn-soft);
  box-shadow: inset 3px 0 0 var(--dp-warn);
}
.stk-fleet__row.is-out .stk-fleet__icon {
  color: var(--dp-warn);
  background: color-mix(in srgb, var(--dp-warn) 18%, transparent);
}
/* Modification pas encore enregistrée (prime sur l'orange de la flotte). */
.stk-fleet__row.is-dirty {
  background: var(--dp-info-soft);
  box-shadow: inset 3px 0 0 var(--dp-info);
}
.stk-fleet__out {
  display: grid;
  min-width: 0;
  padding: 0 8px;
}
.stk-fleet__out strong {
  display: flex;
  align-items: center;
  gap: 5px;
  overflow: hidden;
  color: var(--dp-warn);
  font-size: 12px;
  font-weight: 650;
  white-space: nowrap;
}
.stk-fleet__out strong .iconify {
  flex: none;
}
.stk-fleet__out small {
  overflow: hidden;
  color: var(--dp-text-2);
  font-size: 11px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.stk-fleet__out-none {
  color: var(--dp-text-dim);
  font-size: 12px;
}
.stk-fleet__row--head {
  min-height: 38px;
  border-top: 0;
  border-bottom: 1px solid var(--dp-line);
}
.stk-fleet__row--head:hover {
  background: transparent;
}
.stk-fleet__row--head + .stk-fleet__row {
  border-top: 0;
}
.stk-fleet__sort {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 0;
  border: 0;
  color: var(--dp-text-dim);
  background: transparent;
  font: inherit;
  font-size: 10.5px;
  font-weight: 700;
  letter-spacing: 0.06em;
  text-transform: uppercase;
  cursor: pointer;
}
.stk-fleet__sort:hover,
.stk-fleet__sort.is-active {
  color: var(--dp-text);
}
.stk-fleet__icon {
  display: grid;
  width: 30px;
  height: 30px;
  place-items: center;
  border-radius: 9px;
  color: var(--dp-info);
  background: var(--dp-info-soft);
}
.stk-fleet__ghost {
  width: 100%;
  min-width: 0;
  height: 32px;
  padding: 0 8px;
  border: 1px solid transparent;
  border-radius: 8px;
  outline: none;
  color: var(--dp-text);
  background: transparent;
  font: inherit;
  font-size: 12.5px;
}
.stk-fleet__ghost:hover {
  border-color: var(--dp-line);
}
.stk-fleet__ghost:focus {
  border-color: var(--dp-accent-line);
  background: var(--dp-panel-2);
  box-shadow: 0 0 0 3px var(--dp-accent-soft);
}
.stk-fleet__ghost::placeholder {
  color: var(--dp-text-dim);
}
.stk-fleet__text {
  overflow: hidden;
  padding: 0 8px;
  color: var(--dp-text);
  font-size: 12.5px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.stk-fleet__text.is-dim {
  color: var(--dp-text-2);
}
.stk-fleet__plate {
  font-family: var(--dp-font-mono, ui-monospace, monospace);
  font-size: 12px;
  letter-spacing: 0.04em;
}
.stk-fleet__actions {
  display: flex;
  justify-content: flex-end;
  gap: 2px;
}
.stk-fleet__save:not(:disabled) {
  color: var(--dp-accent);
}
.stk-fleet__spin {
  animation: stk-fleet-spin 0.8s linear infinite;
}
@keyframes stk-fleet-spin {
  to {
    transform: rotate(360deg);
  }
}

/* Aperçu de l'import */
.stk-import {
  display: grid;
  gap: 12px;
  max-height: 52vh;
  overflow-y: auto;
  padding: 18px 24px 20px;
}
.stk-import__file {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
  padding: 12px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
}
.stk-import__file-icon {
  display: grid;
  flex: none;
  width: 38px;
  height: 38px;
  place-items: center;
  border-radius: 11px;
  color: var(--dp-info);
  background: var(--dp-info-soft);
}
.stk-import__file-text {
  display: grid;
  min-width: 0;
}
.stk-import__file-text strong {
  overflow: hidden;
  color: var(--dp-text);
  font-size: 12.5px;
  font-weight: 650;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.stk-import__file-text small {
  color: var(--dp-text-dim);
  font-size: 11px;
}
.stk-import__stats {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 8px;
}
.stk-import__stat {
  --tone: var(--dp-text-2);
  display: grid;
  gap: 4px;
  padding: 10px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
}
.stk-import__stat[data-tone='add'] {
  --tone: var(--dp-accent);
}
.stk-import__stat[data-tone='edit'] {
  --tone: var(--dp-info);
}
.stk-import__stat[data-tone='remove'] {
  --tone: var(--dp-danger);
}
.stk-import__stat:not(.is-zero) {
  border-color: color-mix(in srgb, var(--tone) 35%, var(--dp-line));
  background: color-mix(in srgb, var(--tone) 8%, var(--dp-panel-2));
}
.stk-import__stat-label {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.stk-import__stat-label .iconify {
  color: var(--tone);
}
.stk-import__stat strong {
  color: var(--dp-text);
  font-size: 20px;
  font-weight: 750;
  line-height: 1;
  font-variant-numeric: tabular-nums;
}
.stk-import__stat.is-zero strong {
  color: var(--dp-text-dim);
}
.stk-import__section {
  padding: 10px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
}
.stk-import__section[data-tone='remove'] {
  border-color: var(--dp-danger-line);
}
.stk-import__title {
  display: flex;
  align-items: center;
  gap: 6px;
  margin: 0 0 6px;
  color: var(--dp-text);
  font-size: 11.5px;
  font-weight: 700;
}
.stk-import__section[data-tone='add'] .stk-import__title .iconify {
  color: var(--dp-accent);
}
.stk-import__section[data-tone='edit'] .stk-import__title .iconify {
  color: var(--dp-info);
}
.stk-import__section[data-tone='remove'] .stk-import__title .iconify {
  color: var(--dp-danger);
}
.stk-import__title small {
  color: var(--dp-text-dim);
  font-weight: 600;
}
.stk-import__section ul {
  display: grid;
  gap: 4px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.stk-import__section li {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 4px 8px;
  font-size: 11.5px;
}
.stk-import__section li code {
  padding: 0 5px;
  border-radius: 4px;
  background: var(--dp-panel);
  font-size: 10.5px;
}
.stk-import__section li small {
  color: var(--dp-text-dim);
}

@media (max-width: 760px) {
  .stk-import__stats {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .stk-fleet__create {
    grid-template-columns: 1fr;
  }
  .stk-repair__head {
    flex-wrap: wrap;
  }
  .stk-repair__history li {
    grid-template-columns: 30px minmax(0, 1fr) auto 32px;
  }
  .stk-repair__history.can-delete li {
    grid-template-columns: 30px minmax(0, 1fr) auto 32px 32px;
  }
  .stk-repair__history time {
    grid-column: 2 / -1;
    text-align: left;
  }
}
</style>
