<script setup lang="ts">
/**
 * Qui est en service et où (tout le Dispatch sauf « Hors service BCES »),
 * avec l'état de l'hôpital, du LSES et du SAFD.
 * Faite pour le téléphone ; ouverte à tout compte connecté et validé.
 */
definePageMeta({ layout: 'dispatch', title: 'En service' })
useHead({ title: 'En service' })

const { gradeColor } = useGradeColors()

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
interface OnDutyServices {
  hospital: string
  lses: string
  lses_central: string
  safd: string
}
interface OnDuty {
  count: number
  groups: OnDutyGroup[]
  services?: OnDutyServices
}

/** Icône et couleur de chaque case du Dispatch. */
const KINDS: Record<string, { icon: string; color: string; away?: boolean }> = {
  centrale: { icon: 'lucide:radio-tower', color: '#46996d' },
  intervention: { icon: 'lucide:siren', color: '#d9534f' },
  hopital: { icon: 'lucide:heart-pulse', color: '#e0736f' },
  astreinte: { icon: 'lucide:phone-call', color: '#5b9bd5' },
  'astreinte-fin': { icon: 'lucide:moon-star', color: '#8e7cc3', away: true },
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
} = await useAsyncData(
  'on-duty-details',
  () => $fetch<OnDuty>('/api/on-duty/details', { credentials: 'include', headers }),
  { default: () => ({ count: 0, groups: [] }) },
)

const countPeople = (keep: (group: OnDutyGroup) => boolean) =>
  onDuty.value.groups
    .filter(keep)
    .reduce((total, group) => total + group.people.length, 0)
/** D'astreinte : pas sur le terrain, mais rappelables. */
const onCallCount = computed(() => countPeople((group) => group.kind === 'astreinte'))
/** Indisponibles : congés, IPT, astreinte fin de service et pause. */
const awayCount = computed(() => countPeople((group) => !!kindOf(group).away))
/** Disponibles : tous les autres (Centrale, interventions, Hôpital…). */
const activeCount = computed(
  () => onDuty.value.count - awayCount.value - onCallCount.value,
)

// --- Services : mêmes libellés que le bandeau du Dispatch ---

type Tone = 'on' | 'night' | 'off' | 'bug'
interface ServiceCard {
  key: string
  name: string
  icon: string
  label: string
  tone: Tone
  extra?: string
}
const services = computed<ServiceCard[]>(() => {
  const status = onDuty.value.services
  if (!status) return []
  // Comme sur le Dispatch : personne en service, l'hôpital est fermé.
  const hospital = onDuty.value.count ? status.hospital : 'ferme'
  const openState = (value: string): { label: string; tone: Tone } =>
    value === 'ouvert'
      ? { label: 'Ouvert', tone: 'on' }
      : value === 'nuit'
        ? { label: 'Nuit', tone: 'night' }
        : value === 'ferme'
          ? { label: 'Fermé', tone: 'off' }
          : { label: 'Inconnu', tone: 'bug' }
  const lsesCentral = ['ouvert', 'nuit'].includes(status.lses)
    ? status.lses_central.trim()
    : ''
  return [
    {
      key: 'hopital',
      name: 'Hôpital',
      icon: 'lucide:heart-pulse',
      ...openState(hospital),
    },
    {
      key: 'lses',
      name: 'LSES',
      icon: 'lucide:hospital',
      ...openState(status.lses),
      extra: lsesCentral || undefined,
    },
    {
      key: 'safd',
      name: 'SAFD',
      icon: 'lucide:fire-extinguisher',
      ...(status.safd === 'disponible'
        ? { label: 'Disponibles', tone: 'on' as const }
        : status.safd === 'indisponible'
          ? { label: 'Indisponibles', tone: 'off' as const }
          : { label: 'Inconnu', tone: 'bug' as const }),
    },
  ]
})

// --- Recherche et raccourcis ---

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

const groupId = (group: OnDutyGroup) =>
  `en-service-${normalize(group.label).replace(/[^a-z0-9]+/g, '-')}`

function jumpTo(group: OnDutyGroup) {
  document
    .getElementById(groupId(group))
    ?.scrollIntoView({ behavior: 'smooth', block: 'start' })
}

// Le Dispatch change sans cesse : rechargée à chaque mouvement, et toutes les 30 s par sécurité.
useLiveRefresh(() => refresh(), { paths: ['/api/dispatch'] })
let timer: ReturnType<typeof setInterval> | undefined
/** Appli installée : rechargée en revenant dessus (téléphone mis en veille, autre appli…). */
function refreshWhenBack() {
  if (document.visibilityState === 'visible') void refresh()
}
onMounted(() => {
  timer = setInterval(() => void refresh(), 30_000)
  document.addEventListener('visibilitychange', refreshWhenBack)
  window.addEventListener('online', refreshWhenBack)
})
onBeforeUnmount(() => {
  clearInterval(timer)
  document.removeEventListener('visibilitychange', refreshWhenBack)
  window.removeEventListener('online', refreshWhenBack)
})
</script>

<template>
  <main class="es">
    <AppHeaderResources>
      <span class="es__count" aria-live="polite">
        <Icon name="lucide:users" size="12" />
        <strong>{{ onDuty.count }}</strong> en service
      </span>
    </AppHeaderResources>

    <div class="es__inner">
      <!-- Un seul bloc : disponibles / indisponibles, puis Hôpital, LSES et SAFD. -->
      <section class="es__status" aria-label="État du service">
        <div v-if="onDuty.count" class="es__split">
          <div class="es__stat is-active">
            <strong>{{ activeCount }}</strong>
            <span>disponible{{ activeCount > 1 ? 's' : '' }}</span>
          </div>
          <div class="es__stat is-on-call" :class="{ 'is-empty': !onCallCount }">
            <strong>{{ onCallCount }}</strong>
            <span>d’astreinte</span>
          </div>
          <div class="es__stat" :class="{ 'is-empty': !awayCount }">
            <strong>{{ awayCount }}</strong>
            <span>indisponible{{ awayCount > 1 ? 's' : '' }}</span>
          </div>
        </div>
        <ul v-if="services.length" class="es__services">
          <li
            v-for="service in services"
            :key="service.key"
            class="es__service"
            :data-tone="service.tone"
          >
            <span class="es__service-icon"><Icon :name="service.icon" size="15" /></span>
            <span class="es__service-main">
              <span class="es__service-name">{{ service.name }}</span>
              <small v-if="service.extra" :title="`Centrale du LSES : ${service.extra}`"
                ><Icon name="lucide:headset" size="11" />{{ service.extra }}</small
              >
            </span>
            <strong class="es__service-state"
              ><i aria-hidden="true" />{{ service.label }}</strong
            >
          </li>
        </ul>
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
        <!-- Barre collante : recherche et raccourcis vers chaque endroit. -->
        <div class="es__bar">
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
        </div>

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
              <li v-for="person in group.people" :key="person.name" class="es__person">
                <span
                  class="es__avatar"
                  :style="{
                    '--grade': person.is_temporary
                      ? 'var(--dp-info)'
                      : gradeColor(person.grade, person.grade_color) || '#64748b',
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
                  :style="{
                    '--grade': gradeColor(person.grade, person.grade_color) || '#64748b',
                  }"
                  >{{ person.grade }}</span
                >
              </li>
            </ul>
          </section>
        </div>
      </template>
    </div>
  </main>
</template>

<style scoped>
/*
 * La page défile seule dans le cadre du Dispatch : hauteur bornée par le
 * layout (min-height: 0) et défilement tactile autorisé.
 */
.es {
  flex: 1 1 0;
  min-height: 0;
  overflow-x: hidden;
  overflow-y: auto;
  overscroll-behavior: contain;
  -webkit-overflow-scrolling: touch;
  touch-action: pan-y;
  background: var(--dp-bg);
  color: var(--dp-text);
}
.es__inner {
  display: grid;
  gap: 12px;
  max-width: 760px;
  margin: 0 auto;
  padding: 14px calc(14px + env(safe-area-inset-right))
    calc(24px + env(safe-area-inset-bottom)) calc(14px + env(safe-area-inset-left));
}

/* Dans le header commun : nombre de personnes en service. */
/* Même pastille que celles de l'en-tête de l'Agenda. */
.es__count {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  padding: 5px 11px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  color: var(--dp-text-2);
  background: var(--dp-panel);
  font-size: 11px;
  font-weight: 600;
  white-space: nowrap;
}
.es__count strong {
  color: var(--dp-text);
  font-variant-numeric: tabular-nums;
}

/* État du service : un seul bloc. */
.es__status {
  overflow: hidden;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background: var(--dp-panel);
}
.es__split {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  border-bottom: 1px solid var(--dp-line);
}
.es__stat {
  display: grid;
  gap: 5px;
  min-width: 0;
  padding: 12px 14px;
}
.es__stat + .es__stat {
  border-left: 1px solid var(--dp-line);
}
.es__stat strong {
  color: var(--dp-warn);
  font-size: 24px;
  font-weight: 800;
  line-height: 1;
  font-variant-numeric: tabular-nums;
}
.es__stat.is-active strong {
  color: var(--dp-accent);
}
.es__stat.is-on-call strong {
  color: #5b9bd5;
}
.es__stat.is-empty strong {
  color: var(--dp-text-dim);
}
.es__stat span {
  overflow: hidden;
  color: var(--dp-text-2);
  font-size: 12.5px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.es__services {
  margin: 0;
  padding: 4px 0;
  list-style: none;
}
.es__service {
  --tone: var(--dp-text-2);
  display: flex;
  align-items: center;
  gap: 10px;
  min-height: 46px;
  padding: 6px 14px;
}
.es__service + .es__service {
  border-top: 1px solid color-mix(in srgb, var(--dp-line) 60%, transparent);
}
.es__service[data-tone='on'] {
  --tone: var(--dp-accent);
}
.es__service[data-tone='night'] {
  --tone: #8e7cc3;
}
.es__service[data-tone='off'] {
  --tone: var(--dp-danger);
}
.es__service[data-tone='bug'] {
  --tone: var(--dp-warn);
}
.es__service-icon {
  display: grid;
  flex: none;
  width: 30px;
  height: 30px;
  place-items: center;
  border-radius: 9px;
  color: var(--dp-text-2);
  background: var(--dp-panel-2);
}
.es__service-main {
  display: grid;
  flex: 1;
  min-width: 0;
}
.es__service-name {
  color: var(--dp-text);
  font-size: 13.5px;
  font-weight: 650;
}
.es__service-main small {
  display: flex;
  align-items: center;
  gap: 4px;
  overflow: hidden;
  color: var(--dp-text-dim);
  font-size: 11.5px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.es__service-main small .iconify {
  flex: none;
}
.es__service-state {
  display: inline-flex;
  flex: none;
  align-items: center;
  gap: 6px;
  padding: 4px 10px;
  border: 1px solid color-mix(in srgb, var(--tone) 35%, transparent);
  border-radius: 999px;
  color: var(--tone);
  background: color-mix(in srgb, var(--tone) 12%, transparent);
  font-size: 12px;
  font-weight: 700;
  white-space: nowrap;
}
.es__service-state i {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--tone);
}

/* Barre collante : reste en haut pendant le défilement. */
.es__bar {
  position: sticky;
  z-index: 2;
  top: 0;
  display: grid;
  gap: 8px;
  margin: 0 -14px;
  padding: 8px 14px 10px;
  border-bottom: 1px solid transparent;
  background: color-mix(in srgb, var(--dp-bg) 92%, transparent);
  backdrop-filter: blur(10px);
}
.es__search {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 42px;
  padding: 0 12px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  color: var(--dp-text-dim);
  background: var(--dp-panel);
}
.es__search:focus-within {
  border-color: var(--dp-accent-line);
  box-shadow: 0 0 0 3px var(--dp-accent-soft);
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
.es__chips {
  display: flex;
  gap: 6px;
  margin: 0 -14px;
  padding: 0 14px 2px;
  overflow-x: auto;
  overscroll-behavior-x: contain;
  touch-action: pan-x;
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
  height: 32px;
  padding: 0 10px;
  border: 1px solid color-mix(in srgb, var(--kind) 40%, transparent);
  border-radius: 999px;
  color: var(--dp-text);
  background: color-mix(in srgb, var(--kind) 12%, var(--dp-panel));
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

/* Endroits : une colonne sur téléphone, deux quand il y a la place. */
.es__groups {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 320px), 1fr));
  align-items: start;
  gap: 10px;
}
.es__group {
  scroll-margin-top: 110px;
  overflow: hidden;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background: var(--dp-panel);
}
.es__group.is-away {
  opacity: 0.85;
}
.es__group-head {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 12px;
  border-bottom: 1px solid var(--dp-line);
  background: color-mix(in srgb, var(--kind) 9%, transparent);
}
.es__group-icon {
  display: grid;
  width: 32px;
  height: 32px;
  flex: 0 0 32px;
  place-items: center;
  border-radius: 10px;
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
  color: var(--kind);
  background: color-mix(in srgb, var(--kind) 16%, transparent);
  font-size: 12px;
  font-weight: 800;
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
  min-height: 46px;
  padding: 6px 12px;
}
.es__person + .es__person {
  border-top: 1px solid color-mix(in srgb, var(--dp-line) 70%, transparent);
}
.es__avatar {
  display: grid;
  width: 32px;
  height: 32px;
  flex: 0 0 32px;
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
/* Tuile temporaire (renfort LSES…) : badge aux couleurs de la tuile du Dispatch. */
.es__grade--temporary {
  --grade: var(--dp-info);
  border-style: dashed;
  color: var(--dp-info);
  font-weight: 800;
  letter-spacing: 0.06em;
}

/* Messages */
.es__message {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  margin: 0;
  padding: 22px 0;
  color: var(--dp-text-dim);
  text-align: center;
}
.es__message--error {
  color: var(--dp-danger);
}

/* Petits écrans : services plus compacts. */
@media (max-width: 420px) {
  .es__inner {
    padding-inline: 10px;
  }
  .es__bar,
  .es__chips {
    margin-inline: -10px;
    padding-inline: 10px;
  }
  .es__stat,
  .es__service {
    padding-inline: 12px;
  }
}
</style>
