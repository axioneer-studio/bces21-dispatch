<script setup lang="ts">
import ShareDialog from '~/components/ShareDialog.vue'
import ConfirmDialog from '~/components/ConfirmDialog.vue'
import { useAppToast } from '~/composables/useAppToast'
import { apiError, stockApi, type StockCompany } from '~/utils/stock'

/** Liste des entreprises : ajout, modification et suppression. */
const props = defineProps<{
  visible: boolean
  companies: StockCompany[]
}>()
const emit = defineEmits<{
  (e: 'update:visible', value: boolean): void
  (e: 'changed'): void
}>()

const toast = useAppToast()
const editingId = ref<number | null>(null)
const busy = ref(false)
const error = ref('')
const form = reactive({ name: '', logo_url: '', orderable: true, fleet_repair: false })
const toDelete = ref<StockCompany | null>(null)
const deleteVisible = ref(false)

function reset() {
  editingId.value = null
  form.name = ''
  form.logo_url = ''
  form.orderable = true
  form.fleet_repair = false
  error.value = ''
}
watch(
  () => props.visible,
  (visible) => {
    if (visible) reset()
  },
)

function edit(company: StockCompany) {
  editingId.value = company.id
  form.name = company.name
  form.logo_url = company.logo_url
  form.orderable = company.orderable
  form.fleet_repair = company.fleet_repair
  error.value = ''
}

async function save() {
  if (!form.name.trim()) {
    error.value = 'Le nom de l’entreprise est obligatoire.'
    return
  }
  busy.value = true
  error.value = ''
  try {
    if (editingId.value === null) {
      await stockApi('/companies', 'POST', { ...form })
      toast.success('Entreprise ajoutée.')
    } else {
      await stockApi(`/companies/${editingId.value}`, 'PUT', { ...form })
      toast.success('Entreprise modifiée.')
    }
    reset()
    emit('changed')
  } catch (err) {
    error.value = apiError(err, 'Enregistrement impossible.')
  } finally {
    busy.value = false
  }
}

function askDelete(company: StockCompany) {
  toDelete.value = company
  deleteVisible.value = true
}
async function confirmDelete() {
  const company = toDelete.value
  if (!company) return
  busy.value = true
  try {
    await stockApi(`/companies/${company.id}`, 'DELETE')
    toast.success(`${company.name} supprimée.`)
    if (editingId.value === company.id) reset()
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
    title="Entreprises"
    :error="error"
    :busy="busy"
    :confirm-label="editingId === null ? 'Ajouter l’entreprise' : 'Enregistrer'"
    cancel-label="Fermer"
    @update:visible="emit('update:visible', $event)"
    @confirm="save"
  >
    <template #content>
      <div class="stk-companies">
        <ul v-if="props.companies.length" class="stk-companies__list">
          <li
            v-for="company in props.companies"
            :key="company.id"
            :class="{ 'is-editing': editingId === company.id }"
          >
            <span class="stk-thumb">
              <img v-if="company.logo_url" :src="company.logo_url" :alt="company.name" />
              <Icon v-else name="lucide:building-2" size="16" />
            </span>
            <span class="stk-companies__name">
              <strong>{{ company.name }}</strong>
              <small
                >{{
                  company.orderable ? 'Commandable' : 'Suivi seulement (pas de commande)'
                }}<template v-if="company.fleet_repair"> · Répa flotte</template></small
              >
            </span>
            <button
              type="button"
              class="stk-icon-button"
              aria-label="Modifier"
              @click="edit(company)"
            >
              <Icon name="lucide:pencil" size="14" />
            </button>
            <button
              type="button"
              class="stk-icon-button stk-icon-button--danger"
              aria-label="Supprimer"
              @click="askDelete(company)"
            >
              <Icon name="lucide:trash-2" size="14" />
            </button>
          </li>
        </ul>
        <p v-else class="stk-note">Aucune entreprise pour l’instant.</p>

        <div class="stk-companies__form">
          <h3>
            {{ editingId === null ? 'Nouvelle entreprise' : 'Modifier l’entreprise' }}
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
              <input v-model="form.name" maxlength="80" />
            </label>
            <label>
              <span>Logo (lien d’image)</span>
              <input v-model="form.logo_url" maxlength="500" placeholder="https://…" />
            </label>
            <label class="stk-check is-wide">
              <input v-model="form.orderable" type="checkbox" />
              <span
                >Commandable
                <small
                  >Décochez pour suivre ses articles sans la proposer dans les
                  commandes.</small
                ></span
              >
            </label>
            <label class="stk-check is-wide">
              <input v-model="form.fleet_repair" type="checkbox" />
              <span
                >Fait la répa flotte
                <small
                  >Proposée au moment de la répa flotte, au Dispatch et dans Stock ›
                  Véhicules (sans prix).</small
                ></span
              >
            </label>
          </div>
        </div>
      </div>
    </template>
  </ShareDialog>

  <ConfirmDialog
    v-model:visible="deleteVisible"
    title="Supprimer l’entreprise"
    :message="`Supprimer ${toDelete?.name ?? ''} ? Ses articles restent en stock, sans cette entreprise. L’historique des commandes est conservé.`"
    confirm-label="Supprimer"
    danger
    icon="lucide:trash-2"
    @confirm="confirmDelete"
  />
</template>

<style scoped>
.stk-companies {
  display: grid;
  gap: 18px;
}
.stk-companies__list {
  display: grid;
  gap: 6px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.stk-companies__list li {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px 10px;
  border: 1px solid var(--dp-line);
  border-radius: 11px;
}
.stk-companies__list li.is-editing {
  border-color: var(--dp-accent-line);
  background: var(--dp-accent-soft);
}
.stk-companies__name {
  display: grid;
  flex: 1;
  min-width: 0;
  gap: 2px;
}
.stk-companies__name strong {
  font-size: 12px;
}
.stk-companies__name small {
  color: var(--dp-text-dim);
  font-size: 10px;
}
.stk-companies__form h3 {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  margin: 0 0 12px;
  font-size: 13px;
}
</style>
