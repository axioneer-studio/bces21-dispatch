<script setup lang="ts">
/**
 * Qui est en service et où (tout le Dispatch sauf « Hors service BCES »).
 * Faite pour le téléphone ; ouverte à tout compte connecté et validé.
 */
definePageMeta({ layout: 'dispatch', title: 'En service' })
useHead({ title: 'En service' })

interface OnDutyPerson {
  name: string
  grade: string | null
  grade_color: string | null
  is_temporary?: boolean
}
interface OnDutyGroup {
  kind: string
  label: string
  detail: string | null
  people: OnDutyPerson[]
}
interface OnDuty {
  count: number
  groups: OnDutyGroup[]
}

/** Icône et couleur de chaque case du Dispatch. */
const KINDS: Record<string, { icon: string; color: string; away?: boolean }> = {
  centrale: { icon: 'lucide:radio-tower', color: '#46996d' },
  intervention: { icon: 'lucide:siren', color: '#d9534f' },
  hopital: { icon: 'lucide:heart-pulse', color: '#e0736f' },
  astreinte: { icon: 'lucide:phone-call', color: '#5b9bd5' },
  'astreinte-fin': { icon: 'lucide:moon-star', color: '#8e7cc3' },
  conges: { icon: 'lucide:palmtree', color: '#d4a548', away: true },
  ipt: { icon: 'lucide:accessibility', color: '#9aa7b6', away: true },
  pause: { icon: 'lucide:coffee', color: '#c08457', away: true },
}
const kindOf = (group: OnDutyGroup) =>
  KINDS[group.kind] ?? { icon: 'lucide:users', color: '#9aa7b6' }

const headers = import.meta.server ? useRequestHeaders(['cookie']) : undefined
const {
  data: onDuty,
  refresh,
  error,
  status,
} = await useAsyncData(
  'on-duty-details',
  () => $fetch<OnDuty>('/api/on-duty/details', { credentials: 'include', headers }),
  { default: () => ({ count: 0, groups: [] }) },
)
const loading = computed(() => status.value === 'pending')
const updatedAt = ref(new Date())
watch(onDuty, () => (updatedAt.value = new Date()))
const updatedLabel = computed(() =>
  updatedAt.value.toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' }),
)

/** Disponibles (Centrale, interventions, Hôpital, astreintes) / en congé, IPT ou pause. */
const awayCount = computed(() =>
  onDuty.value.groups
    .filter((group) => kindOf(group).away)
    .reduce((total, group) => total + group.people.length, 0),
)
const activeCount = computed(() => onDuty.value.count - awayCount.value)

const search = ref('')
const normalize = (value: string) =>
  value.normalize('NFD').replace(/[̀-ͯ]/g, '').toLocaleLowerCase('fr')
/** Recherche par nom, grade ou endroit. */
const groups = computed(() => {
  const query = normalize(search.value.trim())
  if (!query) return onDuty.value.groups
  return onDuty.value.groups
    .map((group) => {
      if (normalize(`${group.label} ${group.detail ?? ''}`).includes(query)) return group
      return {
        ...group,
        people: group.people.filter((person) =>
          normalize(`${person.name} ${person.grade ?? ''}`).includes(query),
        ),
      }
    })
    .filter((group) => group.people.length)
})

function initials(name: string) {
  const parts = name.split(/\s+/).filter(Boolean)
  return ((parts[0]?.[0] ?? '') + (parts[1]?.[0] ?? '')).toUpperCase() || '?'
}

function groupId(group: OnDutyGroup) {
  return `en-service-${normalize(group.label).replace(/[^a-z0-9]+/g, '-')}`
}

function jumpTo(group: OnDutyGroup) {
  document
    .getElementById(groupId(group))
    ?.scrollIntoView({ behavior: 'smooth', block: 'start' })
}

// Le Dispatch change sans cesse : rechargée à chaque mouvement, et toutes les 30 s par sécurité.
useLiveRefresh(() => refresh(), { paths: ['/api/dispatch'] })
let timer: ReturnType<typeof setInterval> | undefined
onMounted(() => {
  timer = setInterval(() => void refresh(), 30_000)
})
onBeforeUnmount(() => clearInterval(timer))
</script>

<template>
  <main class="es">
    <AppHeaderResources>
      <span class="es__updated">
        <span class="es__live" :class="{ 'is-loading': loading }"></span>
        À jour à {{ updatedLabel }}
      </span>
      <button
        type="button"
        class="es__refresh"
        aria-label="Actualiser"
        title="Actualiser"
        :disabled="loading"
        @click="refresh()"
      >
        <Icon name="lucide:refresh-cw" size="14" :class="{ 'is-spinning': loading }" />
      </button>
    </AppHeaderResources>

    <section class="es__total" aria-live="polite">
      <div class="es__total-main">
        <strong>{{ onDuty.count }}</strong>
        <span>{{
          onDuty.count > 1 ? 'personnes en service' : 'personne en service'
        }}</span>
      </div>
      <div v-if="onDuty.count" class="es__total-split">
        <span
          ><i class="is-active"></i>{{ activeCount }} disponible{{
            activeCount > 1 ? 's' : ''
          }}</span
        >
        <span v-if="awayCount"><i></i>{{ awayCount }} en pause, congé ou IPT</span>
      </div>
    </section>

    <p v-if="error" class="es__message es__message--error" role="alert">
      <Icon name="lucide:wifi-off" size="18" />
      Impossible de charger la liste. Réessayez dans un instant.
    </p>
    <p v-else-if="!onDuty.count" class="es__message">
      <Icon name="lucide:moon" size="18" />
      Personne n’est en service pour le moment.
    </p>

    <template v-else>
      <nav class="es__chips" aria-label="Aller à un endroit">
        <button
          v-for="group in onDuty.groups"
          :key="group.label"
          type="button"
          class="es__chip"
          :style="{ '--kind': kindOf(group).color }"
          @click="jumpTo(group)"
        >
          <Icon :name="kindOf(group).icon" size="13" />
          {{ group.label }}
          <b>{{ group.people.length }}</b>
        </button>
      </nav>

      <label class="es__search">
        <Icon name="lucide:search" size="16" />
        <input
          v-model="search"
          type="search"
          placeholder="Nom, grade ou endroit…"
          aria-label="Rechercher"
          enterkeyhint="search"
        />
        <button v-if="search" type="button" aria-label="Effacer" @click="search = ''">
          <Icon name="lucide:x" size="15" />
        </button>
      </label>

      <p v-if="!groups.length" class="es__message">
        Aucun résultat pour « {{ search }} ».
      </p>

      <div class="es__groups">
        <section
          v-for="group in groups"
          :id="groupId(group)"
          :key="group.label"
          class="es__group"
          :class="{ 'is-away': kindOf(group).away }"
          :style="{ '--kind': kindOf(group).color }"
        >
          <header class="es__group-head">
            <span class="es__group-icon"
              ><Icon :name="kindOf(group).icon" size="16"
            /></span>
            <div>
              <h2>{{ group.label }}</h2>
              <small v-if="group.detail">{{ group.detail }}</small>
            </div>
            <span class="es__group-count">{{ group.people.length }}</span>
          </header>
          <ul>
            <li
              v-for="person in group.people"
              :key="person.name"
              class="es__person"
              :class="{ 'es__person--temporary': person.is_temporary }"
            >
              <span
                class="es__avatar"
                :style="{
                  '--grade': person.is_temporary
                    ? 'var(--dp-info)'
                    : person.grade_color || '#64748b',
                }"
                aria-hidden="true"
                >{{ initials(person.name) }}</span
              >
              <span class="es__name">{{ person.name }}</span>
              <!-- Tuile temporaire : même couleur que sur le Dispatch. -->
              <span v-if="person.is_temporary" class="es__grade es__grade--temporary"
                >LSES</span
              >
              <span
                v-else-if="person.grade"
                class="es__grade"
                :style="{ '--grade': person.grade_color || '#64748b' }"
                >{{ person.grade }}</span
              >
            </li>
          </ul>
        </section>
      </div>
    </template>
  </main>
</template>

<style scoped>
/* Même cadre que les autres pages : fond uni du Dispatch, la page défile seule. */
.es {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 14px;
  background: var(--dp-bg);
  color: var(--dp-text);
}
.es > * {
  max-width: 760px;
  margin-inline: auto;
}

/* Dans le header commun */
.es__updated {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: var(--dp-text-dim);
  font-size: 12px;
  white-space: nowrap;
}
.es__live {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--dp-accent);
  animation: es-pulse 2s infinite;
}
.es__live.is-loading {
  background: var(--dp-warn);
}
.es__refresh {
  display: grid;
  width: 30px;
  height: 30px;
  place-items: center;
  border: 1px solid var(--dp-line);
  border-radius: 8px;
  color: var(--dp-text-2);
  background: var(--dp-panel-2);
}
.es__refresh:hover:not(:disabled) {
  color: var(--dp-accent);
  border-color: var(--dp-accent-line);
}
.es__refresh:disabled {
  opacity: 0.6;
}
.is-spinning {
  animation: es-spin 0.9s linear infinite;
}

/* Total */
.es__total {
  margin-bottom: 12px;
  padding: 14px 16px;
  border: 1px solid var(--dp-accent-line);
  border-radius: 12px;
  background: var(--dp-accent-soft);
}
.es__total-main {
  display: flex;
  align-items: baseline;
  gap: 10px;
}
.es__total-main strong {
  color: var(--dp-accent);
  font-size: 38px;
  font-weight: 800;
  line-height: 1;
  font-variant-numeric: tabular-nums;
}
.es__total-main span {
  font-size: 15px;
  font-weight: 600;
}
.es__total-split {
  display: flex;
  flex-wrap: wrap;
  gap: 6px 14px;
  margin-top: 10px;
  color: var(--dp-text-2);
  font-size: 12px;
}
.es__total-split span {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}
.es__total-split i {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--dp-warn);
}
.es__total-split i.is-active {
  background: var(--dp-accent);
}

/* Raccourcis */
.es__chips {
  display: flex;
  gap: 6px;
  margin-bottom: 12px;
  padding-bottom: 2px;
  overflow-x: auto;
  scrollbar-width: none;
}
.es__chips::-webkit-scrollbar {
  display: none;
}
.es__chip {
  display: inline-flex;
  flex: 0 0 auto;
  align-items: center;
  gap: 6px;
  padding: 6px 10px;
  border: 1px solid color-mix(in srgb, var(--kind) 40%, transparent);
  border-radius: 999px;
  color: var(--dp-text);
  background: color-mix(in srgb, var(--kind) 12%, transparent);
  font-size: 12px;
  font-weight: 600;
  white-space: nowrap;
}
.es__chip :deep(.iconify) {
  color: var(--kind);
}
.es__chip b {
  padding: 0 6px;
  border-radius: 999px;
  background: var(--dp-panel-3);
  font-size: 11px;
}

/* Recherche */
.es__search {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 42px;
  margin-bottom: 12px;
  padding: 0 12px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  color: var(--dp-text-dim);
  background: var(--dp-panel);
}
.es__search:focus-within {
  border-color: var(--dp-accent-line);
}
.es__search input {
  flex: 1;
  min-width: 0;
  height: 100%;
  padding: 0;
  border: 0;
  outline: 0;
  color: var(--dp-text);
  background: transparent;
  font-size: 16px; /* 16 px : pas de zoom automatique sur iPhone. */
}
.es__search input::-webkit-search-cancel-button {
  display: none;
}
.es__search button {
  display: grid;
  width: 28px;
  height: 28px;
  place-items: center;
  border-radius: 8px;
  color: var(--dp-text-2);
}

/* Endroits : une colonne sur téléphone, deux quand il y a la place. */
.es__groups {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 320px), 1fr));
  align-items: start;
  gap: 10px;
}
.es__group {
  scroll-margin-top: 12px;
  overflow: hidden;
  border: 1px solid var(--dp-line);
  border-left: 3px solid var(--kind);
  border-radius: 10px;
  background: var(--dp-panel);
}
.es__group.is-away {
  opacity: 0.85;
}
.es__group-head {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 9px 12px;
  background: color-mix(in srgb, var(--kind) 8%, transparent);
}
.es__group-icon {
  display: grid;
  width: 30px;
  height: 30px;
  flex: 0 0 30px;
  place-items: center;
  border-radius: 8px;
  color: var(--kind);
  background: color-mix(in srgb, var(--kind) 18%, transparent);
}
.es__group-head div {
  flex: 1;
  min-width: 0;
}
.es__group-head h2 {
  margin: 0;
  color: var(--dp-text);
  font-size: 14px;
  font-weight: 700;
}
.es__group-head small {
  display: block;
  overflow: hidden;
  color: var(--dp-text-dim);
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.es__group-count {
  min-width: 26px;
  padding: 2px 8px;
  border-radius: 999px;
  color: var(--dp-text);
  background: var(--dp-panel-3);
  font-size: 12px;
  font-weight: 700;
  text-align: center;
}
.es__group ul {
  margin: 0;
  padding: 2px 0;
  list-style: none;
}
.es__person {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
  min-height: 44px;
  padding: 6px 12px;
}
/* Tuile temporaire (renfort LSES…) : badge aux couleurs de la tuile du Dispatch. */
.es__grade--temporary {
  --grade: var(--dp-info);
  border-style: dashed;
  color: var(--dp-info);
  font-weight: 800;
  letter-spacing: 0.06em;
}
.es__person + .es__person {
  border-top: 1px solid var(--dp-line);
}
.es__avatar {
  display: grid;
  width: 30px;
  height: 30px;
  flex: 0 0 30px;
  place-items: center;
  border: 1px solid color-mix(in srgb, var(--grade) 55%, transparent);
  border-radius: 50%;
  color: var(--dp-text);
  background: color-mix(in srgb, var(--grade) 25%, transparent);
  font-size: 11px;
  font-weight: 700;
}
.es__name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  font-size: 14px;
  font-weight: 550;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.es__grade {
  flex: 0 1 auto;
  min-width: 0;
  overflow: hidden;
  padding: 2px 8px;
  border: 1px solid color-mix(in srgb, var(--grade) 45%, transparent);
  border-radius: 999px;
  background: color-mix(in srgb, var(--grade) 15%, transparent);
  font-size: 11px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* Messages */
.es__message {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  margin: 0 auto;
  padding: 22px 0;
  color: var(--dp-text-dim);
  text-align: center;
}
.es__message--error {
  color: var(--dp-danger);
}

@keyframes es-pulse {
  0% {
    box-shadow: 0 0 0 0 var(--dp-accent-line);
  }
  70%,
  100% {
    box-shadow: 0 0 0 7px transparent;
  }
}
@keyframes es-spin {
  to {
    transform: rotate(360deg);
  }
}
</style>
