<script setup lang="ts">
import ConfirmDialog from '~/components/ConfirmDialog.vue'
import type { FleetRepairCompany } from '~/utils/stock'

/**
 * Répa flotte : choix de l'entreprise qui la fait, puis confirmation.
 * Partagée par le Dispatch et la page Stock.
 */
const props = defineProps<{
  visible: boolean
  companies: FleetRepairCompany[]
  /** Lignes de la flotte qui seront supprimées (inconnu hors du Dispatch). */
  entries?: number
  busy?: boolean
  loading?: boolean
  /** Lien vers la liste des entreprises (droit Stock). */
  canManageCompanies?: boolean
}>()
const emit = defineEmits<{
  (e: 'update:visible', value: boolean): void
  (e: 'confirm', companyId: number): void
}>()

const selected = ref<number | null>(null)
watch(
  () => [props.visible, props.companies] as const,
  ([visible, companies]) => {
    if (!visible) return
    // Une seule entreprise : choisie d'office. Sinon, garder le choix s'il existe encore.
    if (companies.length === 1) selected.value = companies[0]!.id
    else if (!companies.some((company) => company.id === selected.value))
      selected.value = null
  },
  { immediate: true },
)

const message = computed(() => {
  if (props.entries === undefined)
    return 'Toutes les lignes de la flotte du Dispatch (véhicule, lieu et informations) seront supprimées.'
  if (!props.entries) return 'La flotte est déjà vide : la répa sera seulement notée.'
  return props.entries > 1
    ? `Les ${props.entries} lignes de la flotte (véhicule, lieu et informations) seront supprimées.`
    : 'La ligne de la flotte (véhicule, lieu et informations) sera supprimée.'
})

function confirm() {
  if (selected.value !== null) emit('confirm', selected.value)
}
</script>

<template>
  <ConfirmDialog
    :visible="props.visible"
    title="Faire la répa flotte"
    :message="message"
    icon="lucide:wrench"
    confirm-label="Faire la répa flotte"
    cancel-label="Annuler"
    :busy="props.busy"
    :confirm-disabled="selected === null"
    :close-on-confirm="false"
    @update:visible="emit('update:visible', $event)"
    @confirm="confirm"
  >
    <template #content>
      <div class="fleet-repair">
        <p class="fleet-repair__label">Entreprise qui fait la répa</p>
        <p v-if="props.loading" class="fleet-repair__loading">
          <Icon name="lucide:loader-circle" size="14" class="fleet-repair__spin" />
          Chargement des entreprises…
        </p>
        <div
          v-else-if="props.companies.length"
          class="fleet-repair__list"
          role="radiogroup"
          aria-label="Entreprise qui fait la répa"
        >
          <label
            v-for="company in props.companies"
            :key="company.id"
            class="fleet-repair__company"
            :class="{ 'is-selected': selected === company.id }"
          >
            <input
              v-model="selected"
              type="radio"
              name="fleet-repair-company"
              :value="company.id"
              class="sr-only"
            />
            <span class="fleet-repair__logo">
              <img v-if="company.logo_url" :src="company.logo_url" :alt="''" />
              <Icon v-else name="lucide:building-2" size="16" />
            </span>
            <strong>{{ company.name }}</strong>
            <Icon
              v-if="selected === company.id"
              name="lucide:check"
              size="15"
              class="fleet-repair__check"
            />
          </label>
        </div>
        <div v-else class="fleet-repair__empty">
          <span class="fleet-repair__empty-icon"
            ><Icon name="lucide:building-2" size="18"
          /></span>
          <div>
            <strong>Aucune entreprise de répa</strong>
            <p v-if="props.canManageCompanies">
              Cochez « Fait la répa flotte » sur une entreprise dans
              <NuxtLink to="/stock#commandes">Stock › Entreprises</NuxtLink>.
            </p>
            <p v-else>Demandez au pôle Stock d’en indiquer une.</p>
          </div>
        </div>
      </div>
    </template>
  </ConfirmDialog>
</template>

<style scoped>
.fleet-repair {
  display: grid;
  gap: 10px;
  padding: 18px 24px 20px;
}
.fleet-repair__label {
  margin: 0;
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.fleet-repair__list {
  display: grid;
  gap: 6px;
  max-height: 280px;
  overflow-y: auto;
}
.fleet-repair__company {
  display: flex;
  align-items: center;
  gap: 10px;
  min-height: 46px;
  padding: 6px 12px 6px 8px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
  cursor: pointer;
  transition:
    border-color 0.12s ease,
    background 0.12s ease;
}
.fleet-repair__company:hover {
  border-color: var(--dp-line-strong);
}
.fleet-repair__company:focus-within {
  border-color: var(--dp-accent-line);
  box-shadow: 0 0 0 3px var(--dp-accent-soft);
}
.fleet-repair__company.is-selected {
  border-color: var(--dp-accent-line);
  background: var(--dp-accent-soft);
  box-shadow: inset 3px 0 0 var(--dp-accent);
}
.fleet-repair__company strong {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  color: var(--dp-text);
  font-size: 13px;
  font-weight: 650;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.fleet-repair__logo {
  display: grid;
  flex: none;
  width: 32px;
  height: 32px;
  place-items: center;
  overflow: hidden;
  border-radius: 9px;
  color: var(--dp-text-2);
  background: var(--dp-panel);
}
/* Logo : affiché tel quel, sans cadre (le fond reste pour l'icône de repli). */
.fleet-repair__logo:has(img) {
  overflow: visible;
  border-radius: 0;
  background: transparent;
}
.fleet-repair__logo img {
  width: 100%;
  height: 100%;
  object-fit: contain;
}
.fleet-repair__check {
  flex: none;
  color: var(--dp-accent);
}
.fleet-repair__empty {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 14px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
}
.fleet-repair__empty-icon {
  display: grid;
  flex: none;
  width: 38px;
  height: 38px;
  place-items: center;
  border-radius: 11px;
  color: var(--dp-warn);
  background: var(--dp-warn-soft);
}
.fleet-repair__empty strong {
  color: var(--dp-text);
  font-size: 13px;
  font-weight: 650;
}
.fleet-repair__empty p {
  margin: 2px 0 0;
  color: var(--dp-text-2);
  font-size: 12px;
  line-height: 1.45;
}
.fleet-repair__empty a {
  color: var(--dp-accent);
  font-weight: 600;
}
.fleet-repair__loading {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0;
  padding: 14px;
  color: var(--dp-text-2);
  font-size: 12px;
}
.fleet-repair__spin {
  animation: fleet-repair-spin 0.8s linear infinite;
}
@keyframes fleet-repair-spin {
  to {
    transform: rotate(360deg);
  }
}
</style>
