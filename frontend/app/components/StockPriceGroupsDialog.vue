<script setup lang="ts">
import ShareDialog from '~/components/ShareDialog.vue'
import ConfirmDialog from '~/components/ConfirmDialog.vue'
import { useAppToast } from '~/composables/useAppToast'
import {
  apiError,
  formatCount,
  formatPrice,
  stockApi,
  type StockItem,
  type StockPriceGroup,
} from '~/utils/stock'

/**
 * Groupes de prix de gros : quand la quantité commandée de tous les articles
 * d'un groupe dépasse son seuil, chacun passe à son prix de gros. Les articles
 * se rattachent à un groupe depuis leur fiche.
 */
const props = defineProps<{
  visible: boolean
  groups: StockPriceGroup[]
  items: StockItem[]
}>()
const emit = defineEmits<{
  (e: 'update:visible', value: boolean): void
  (e: 'changed'): void
}>()

const toast = useAppToast()
const editingId = ref<number | null>(null)
const busy = ref(false)
const error = ref('')
const form = reactive({ name: '', threshold: '100' })
const toDelete = ref<StockPriceGroup | null>(null)
const deleteVisible = ref(false)

function membersOf(group: StockPriceGroup) {
  return props.items.filter((item) => item.price_group_id === group.id)
}

function reset() {
  editingId.value = null
  form.name = ''
  form.threshold = '100'
  error.value = ''
}
watch(
  () => props.visible,
  (visible) => {
    if (visible) reset()
  },
)

function edit(group: StockPriceGroup) {
  editingId.value = group.id
  form.name = group.name
  form.threshold = String(group.threshold)
  error.value = ''
}

async function save() {
  const threshold = Math.floor(Number(form.threshold))
  if (!form.name.trim()) {
    error.value = 'Le nom du groupe est obligatoire.'
    return
  }
  if (!Number.isFinite(threshold) || threshold < 0) {
    error.value = 'Le seuil doit être un nombre positif.'
    return
  }
  busy.value = true
  error.value = ''
  const payload = { name: form.name.trim(), threshold }
  try {
    if (editingId.value === null) {
      await stockApi('/price-groups', 'POST', payload)
      toast.success('Groupe de prix de gros ajouté.')
    } else {
      await stockApi(`/price-groups/${editingId.value}`, 'PUT', payload)
      toast.success('Groupe de prix de gros modifié.')
    }
    reset()
    emit('changed')
  } catch (err) {
    error.value = apiError(err, 'Enregistrement impossible.')
  } finally {
    busy.value = false
  }
}

function askDelete(group: StockPriceGroup) {
  toDelete.value = group
  deleteVisible.value = true
}
async function confirmDelete() {
  const group = toDelete.value
  if (!group) return
  busy.value = true
  try {
    await stockApi(`/price-groups/${group.id}`, 'DELETE')
    toast.success(`${group.name} supprimé.`)
    if (editingId.value === group.id) reset()
    emit('changed')
  } catch (err) {
    toast.error(apiError(err, 'Suppression impossible.'))
  } finally {
    busy.value = false
    toDelete.value = null
  }
}
</script>

<template>
  <ShareDialog
    :visible="props.visible"
    title="Prix de gros"
    :error="error"
    :busy="busy"
    :confirm-label="editingId === null ? 'Ajouter le groupe' : 'Enregistrer'"
    cancel-label="Fermer"
    @update:visible="emit('update:visible', $event)"
    @confirm="save"
  >
    <template #content>
      <div class="stk-groups">
        <p class="stk-note">
          Quand la quantité à commander de tous les articles d’un groupe dépasse le seuil,
          chacun passe à son prix de gros. Rattachez un article à un groupe depuis sa
          fiche (« Modifier »).
        </p>
        <ul v-if="props.groups.length" class="stk-groups__list">
          <li
            v-for="group in props.groups"
            :key="group.id"
            :class="{ 'is-editing': editingId === group.id }"
          >
            <div class="stk-groups__head">
              <span class="stk-groups__name">
                <strong>{{ group.name }}</strong>
                <small
                  >Prix de gros au-delà de
                  {{ formatCount(group.threshold) }} commandés</small
                >
              </span>
              <button
                type="button"
                class="stk-icon-button"
                aria-label="Modifier"
                @click="edit(group)"
              >
                <Icon name="lucide:pencil" size="14" />
              </button>
              <button
                type="button"
                class="stk-icon-button stk-icon-button--danger"
                aria-label="Supprimer"
                @click="askDelete(group)"
              >
                <Icon name="lucide:trash-2" size="14" />
              </button>
            </div>
            <ul v-if="membersOf(group).length" class="stk-groups__members">
              <li v-for="item in membersOf(group)" :key="item.id">
                <span>{{ item.name }}</span>
                <small>
                  {{ formatPrice(item.unit_price) }} →
                  <b>{{ formatPrice(item.bulk_price) }}</b>
                </small>
              </li>
            </ul>
            <small v-else class="stk-groups__empty">Aucun article rattaché.</small>
          </li>
        </ul>
        <p v-else class="stk-note">Aucun groupe de prix de gros pour l’instant.</p>

        <div class="stk-groups__form">
          <h3>
            {{ editingId === null ? 'Nouveau groupe' : 'Modifier le groupe' }}
            <button
              v-if="editingId !== null"
              type="button"
              class="stk-button"
              @click="reset"
            >
              Annuler la modification
            </button>
          </h3>
          <div class="stk-form">
            <label>
              <span>Nom <i>*</i></span>
              <input
                v-model="form.name"
                maxlength="80"
                placeholder="Human Labs - médicaments"
              />
            </label>
            <label>
              <span>Seuil (quantité commandée)</span>
              <input v-model="form.threshold" type="number" min="0" step="1" />
            </label>
          </div>
        </div>
      </div>
    </template>
  </ShareDialog>

  <ConfirmDialog
    v-model:visible="deleteVisible"
    title="Supprimer le groupe"
    :message="`Supprimer ${toDelete?.name ?? ''} ? Ses articles repassent au prix normal.`"
    confirm-label="Supprimer"
    danger
    icon="lucide:trash-2"
    @confirm="confirmDelete"
  />
</template>

<style scoped>
.stk-groups {
  display: grid;
  gap: 16px;
}
.stk-groups__list {
  display: grid;
  gap: 8px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.stk-groups__list > li {
  display: grid;
  gap: 8px;
  padding: 10px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 11px;
}
.stk-groups__list > li.is-editing {
  border-color: var(--dp-accent-line);
  background: var(--dp-accent-soft);
}
.stk-groups__head {
  display: flex;
  align-items: center;
  gap: 8px;
}
.stk-groups__name {
  display: grid;
  flex: 1;
  min-width: 0;
  gap: 2px;
}
.stk-groups__name strong {
  font-size: 12px;
}
.stk-groups__name small,
.stk-groups__empty {
  color: var(--dp-text-dim);
  font-size: 10px;
}
.stk-groups__members {
  display: grid;
  gap: 4px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.stk-groups__members li {
  display: flex;
  justify-content: space-between;
  gap: 10px;
  font-size: 11px;
}
.stk-groups__members small {
  color: var(--dp-text-dim);
  font-variant-numeric: tabular-nums;
}
.stk-groups__members b {
  color: var(--dp-accent);
}
.stk-groups__form h3 {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  margin: 0 0 12px;
  font-size: 13px;
}
</style>
