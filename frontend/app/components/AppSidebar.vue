<script setup lang="ts">
import { NAV_ITEMS, type NavGroup, type NavItem } from '~/utils/navigation'
const { logoUrl, siteName } = useBranding()

type SidebarMode = 'collapsed' | 'expanded' | 'hover'

const STORAGE_KEY = 'bces:sidebar-mode'
const mode = ref<SidebarMode>('hover')
const hovering = ref(false)
const settingsOpen = ref(false)
const modeWrap = ref<HTMLElement | null>(null)
let hoverTimer: ReturnType<typeof setTimeout> | null = null
const requestHeaders = import.meta.server ? useRequestHeaders(['cookie']) : undefined
const { data: currentUser, refresh: refreshCurrentUser } = await useAsyncData(
  'sidebar-current-user',
  async () => {
    try {
      const requestFetch = import.meta.server ? useRequestFetch() : $fetch
      return await requestFetch<{
        is_super_admin: boolean
        is_spectator?: boolean
        super_admin_available: boolean
        super_admin_enabled: boolean
        page_access: string[]
        training_permissions: string[]
      }>('/api/me', { credentials: 'include', headers: requestHeaders })
    } catch {
      return null
    }
  },
)
const canViewRegistrations = computed(() =>
  Boolean(
    currentUser.value?.is_super_admin ||
    currentUser.value?.page_access.includes('administration'),
  ),
)
const { data: pendingRegistrationCount, refresh: refreshPendingRegistrationCount } =
  await useAsyncData('sidebar-pending-registrations', async () => {
    if (!canViewRegistrations.value) return 0
    try {
      const requestFetch = import.meta.server ? useRequestFetch() : $fetch
      const result = await requestFetch<{ count: number }>('/api/auth/pending', {
        credentials: 'include',
        headers: requestHeaders,
      })
      return result.count
    } catch {
      return 0
    }
  })
/** Stock : emplacements sans mise à jour depuis plus de 24 h. */
const { data: staleStockCount, refresh: refreshStaleStockCount } = await useAsyncData(
  'sidebar-stale-stock',
  async () => {
    if (!currentUser.value) return 0
    try {
      const requestFetch = import.meta.server ? useRequestFetch() : $fetch
      const result = await requestFetch<{ count: number }>('/api/stock/stale', {
        credentials: 'include',
        headers: requestHeaders,
      })
      return result.count
    } catch {
      return 0
    }
  },
)

/**
 * Crise en cours : au moins un blessé pas encore soigné (même règle que le chrono
 * de la page Crise). Pastille vue par tous les comptes connectés, avec ou sans
 * accès à la page Crise : `/api/crisis/live` ne renvoie que oui ou non.
 */
const { data: crisisLive, refresh: refreshCrisisLive } = await useAsyncData(
  'sidebar-crisis-live',
  async () => {
    if (!currentUser.value) return false
    try {
      const requestFetch = import.meta.server ? useRequestFetch() : $fetch
      const result = await requestFetch<{ live: boolean }>('/api/crisis/live', {
        credentials: 'include',
        headers: requestHeaders,
      })
      return result.live
    } catch {
      return false
    }
  },
)

const modeOptions: ReadonlyArray<{
  value: SidebarMode
  label: string
  icon: string
}> = [
  { value: 'collapsed', label: 'Réduite', icon: 'lucide:panel-left-close' },
  { value: 'expanded', label: 'Étendue', icon: 'lucide:panel-left-open' },
  { value: 'hover', label: 'Au survol', icon: 'lucide:mouse-pointer-2' },
]
const fallbackMode: { value: SidebarMode; label: string; icon: string } = {
  value: 'hover',
  label: 'Au survol',
  icon: 'lucide:mouse-pointer-2',
}

const expanded = computed(
  () => mode.value === 'expanded' || (mode.value === 'hover' && hovering.value),
)

const visibleItems = computed<NavItem[]>(() =>
  NAV_ITEMS.filter((item) => canSeePage(currentUser.value, item.page)),
)

/** Pages visibles, par section, dans l'ordre de NAV_ITEMS. */
const navGroups = computed(() => {
  const groups: { name: NavGroup; items: NavItem[] }[] = []
  for (const item of visibleItems.value) {
    const last = groups.at(-1)
    if (last?.name === item.group) last.items.push(item)
    else groups.push({ name: item.group, items: [item] })
  }
  return groups
})

function setMode(next: SidebarMode) {
  mode.value = next
  hovering.value = false
  settingsOpen.value = false
  if (import.meta.client) localStorage.setItem(STORAGE_KEY, next)
}

function onMouseEnter() {
  if (mode.value !== 'hover') return
  hoverTimer = setTimeout(() => {
    hovering.value = true
  }, 500)
}

function onMouseLeave() {
  if (hoverTimer) clearTimeout(hoverTimer)
  hoverTimer = null
  hovering.value = false
  settingsOpen.value = false
}

onMounted(() => {
  const stored = localStorage.getItem(STORAGE_KEY)
  if (stored === 'collapsed' || stored === 'expanded' || stored === 'hover')
    mode.value = stored
})

onBeforeUnmount(() => {
  if (hoverTimer) clearTimeout(hoverTimer)
  if (import.meta.client)
    document.removeEventListener('pointerdown', onDocumentPointerDown)
})

const currentMode = computed(
  () => modeOptions.find((option) => option.value === mode.value) ?? fallbackMode,
)

function toggleSettings() {
  settingsOpen.value = !settingsOpen.value
}

function onDocumentPointerDown(event: PointerEvent) {
  if (!settingsOpen.value) return
  if (modeWrap.value && !modeWrap.value.contains(event.target as Node))
    settingsOpen.value = false
}

watch(settingsOpen, (open) => {
  if (import.meta.client) {
    if (open) document.addEventListener('pointerdown', onDocumentPointerDown)
    else document.removeEventListener('pointerdown', onDocumentPointerDown)
  }
})

// --- Bouton « Superadmin » : le super-admin coupe ou rétablit ses propres droits ---

const toast = useAppToast()
const route = useRoute()
watch(
  () => route.fullPath,
  () => {
    if (canViewRegistrations.value) void refreshPendingRegistrationCount()
    void refreshStaleStockCount()
    void refreshCrisisLive()
  },
)
// En direct : droits du compte (pages visibles), demandes d'inscription et
// stock à mettre à jour (cf. useLiveRefresh).
useLiveRefresh(refreshCurrentUser, {
  paths: ['/api/me', '/api/admin', '/api/direction', '/api/auth'],
})
useLiveRefresh(
  () => (canViewRegistrations.value ? refreshPendingRegistrationCount() : null),
  {
    onFocus: false,
    paths: ['/api/auth', '/api/admin/registrations', '/api/admin/users'],
  },
)
// Pastille de la Crise : mise à jour même pendant la saisie sur la page Crise,
// où l'on tape presque toujours dans une ligne quand un blessé arrive.
useLiveRefresh(refreshCrisisLive, {
  onFocus: false,
  paths: ['/api/crisis'],
  whileTyping: true,
})
useLiveRefresh(refreshStaleStockCount, {
  onFocus: false,
  paths: ['/api/stock'],
})
// Le délai de 24 h passe aussi sans aucune modification : on revérifie.
let staleTimer: ReturnType<typeof setInterval> | null = null
onMounted(() => {
  staleTimer = setInterval(() => void refreshStaleStockCount(), 5 * 60 * 1000)
})
onBeforeUnmount(() => {
  if (staleTimer) clearInterval(staleTimer)
})
const togglingSuperAdmin = ref(false)
const superAdminEnabled = computed(() => Boolean(currentUser.value?.super_admin_enabled))
const superAdminLabel = computed(() =>
  superAdminEnabled.value
    ? 'Superadmin activé : cliquer pour n’avoir que les accès de votre rôle'
    : 'Superadmin désactivé : cliquer pour récupérer tous les accès',
)

/**
 * Un seul changement à la fois : le bouton reste grisé, avec un indicateur de
 * chargement, du premier clic jusqu'au rechargement de la page. Il ne redevient
 * cliquable qu'en cas d'erreur.
 */
async function toggleSuperAdmin() {
  if (togglingSuperAdmin.value) return
  togglingSuperAdmin.value = true
  try {
    currentUser.value = await $fetch<NonNullable<typeof currentUser.value>>(
      '/api/me/super-admin',
      {
        method: 'PATCH',
        body: { enabled: !superAdminEnabled.value },
        credentials: 'include',
      },
    )
  } catch {
    toast.error('Changement du mode superadmin impossible.')
    togglingSuperAdmin.value = false
    return
  }
  // Le changement de droits recharge tout (cf. watch sur rightsSignature).
  togglingSuperAdmin.value = false
}

/**
 * Mes droits ont changé (bouton Superadmin, rôle modifié par un admin…) :
 * chaque page calcule ses boutons à partir de ses propres données
 * (`can_manage`…) et n'écoute que ses propres changements. On recharge donc
 * TOUT, et on revérifie l'accès à la page actuelle (redirection si le rôle
 * seul n'y donne plus accès).
 */
const router = useRouter()
const liveRevision = useState<number>('realtime-data-revision', () => 0)
const rightsSignature = computed(() => {
  const user = currentUser.value
  if (!user) return ''
  return JSON.stringify([
    user.is_super_admin,
    Boolean(user.is_spectator),
    [...user.page_access].sort(),
    [...user.training_permissions].sort(),
  ])
})
watch(rightsSignature, (next, previous) => {
  if (!import.meta.client || !previous || !next || next === previous) return
  liveRevision.value += 1
  void refreshNuxtData()
  void router.replace({
    path: route.path,
    query: route.query,
    hash: route.hash,
    force: true,
  })
})

const { logout, loggingOut } = useLogout()

const config = useRuntimeConfig()
const appVersion = config.public.appVersion

// Jeux cachés : dix clics d'affilée sur le logo.
const GAMES_CLICKS = 10
const gamesOpen = ref(false)
let logoClicks = 0
let lastLogoClick = 0
function onLogoClick() {
  const now = Date.now()
  logoClicks = now - lastLogoClick < 1000 ? logoClicks + 1 : 1
  lastLogoClick = now
  if (logoClicks < GAMES_CLICKS) return
  logoClicks = 0
  gamesOpen.value = true
}
</script>

<template>
  <aside
    class="sidebar"
    :class="{ 'sidebar--expanded': expanded }"
    @mouseenter="onMouseEnter"
    @mouseleave="onMouseLeave"
  >
    <div class="sidebar__brand">
      <img
        :src="logoUrl"
        :alt="siteName"
        class="sidebar__logo"
        width="28"
        height="28"
        draggable="false"
        @click="onLogoClick"
      />
      <LazyGamesDialog v-if="gamesOpen" @close="gamesOpen = false" />
      <span v-if="expanded" class="sidebar__brand-name" :title="siteName">{{
        siteName
      }}</span>
      <span
        v-if="expanded"
        class="sidebar__version"
        aria-label="Version de l’application"
      >
        v{{ appVersion }}
      </span>
    </div>

    <nav class="sidebar__nav" aria-label="Navigation principale">
      <section
        v-for="group in navGroups"
        :key="group.name"
        class="sidebar__group"
        :aria-label="group.name"
      >
        <p v-if="expanded" class="sidebar__group-title">{{ group.name }}</p>
        <span v-else class="sidebar__group-rule" aria-hidden="true" />
        <NuxtLink
          v-for="item in group.items"
          :key="item.to"
          :to="item.to"
          class="sidebar__link"
          :aria-label="item.label"
          :title="item.label"
          active-class="sidebar__link--active"
        >
          <span class="sidebar__icon">
            <Icon :name="item.icon" size="18" />
          </span>
          <span v-if="expanded" class="sidebar__label">{{ item.label }}</span>
          <span
            v-if="item.page === 'administration' && (pendingRegistrationCount ?? 0) > 0"
            class="sidebar__badge"
            :class="{ 'sidebar__badge--expanded': expanded }"
            :aria-label="`${pendingRegistrationCount ?? 0} inscription${(pendingRegistrationCount ?? 0) > 1 ? 's' : ''} à valider`"
            >{{ pendingRegistrationCount ?? 0 }}</span
          >
          <span
            v-if="item.page === 'crisis' && crisisLive"
            class="sidebar__live"
            :class="{ 'sidebar__live--expanded': expanded }"
            role="status"
            aria-label="Crise en cours"
            title="Crise en cours"
            ><span class="sidebar__live-dot" aria-hidden="true" /><template
              v-if="expanded"
              >En cours</template
            ></span
          >
          <span
            v-if="item.page === 'stock' && (staleStockCount ?? 0) > 0"
            class="sidebar__badge"
            :class="{ 'sidebar__badge--expanded': expanded }"
            :aria-label="`${staleStockCount ?? 0} emplacement${(staleStockCount ?? 0) > 1 ? 's' : ''} du stock à mettre à jour (plus de 24 h)`"
            :title="`${staleStockCount ?? 0} emplacement${(staleStockCount ?? 0) > 1 ? 's' : ''} à mettre à jour (plus de 24 h)`"
            >{{ staleStockCount ?? 0 }}</span
          >
        </NuxtLink>
      </section>
    </nav>

    <div class="sidebar__bottom">
      <button
        v-if="currentUser?.super_admin_available"
        type="button"
        class="sidebar__link sidebar__superadmin"
        :class="{ 'sidebar__superadmin--off': !superAdminEnabled }"
        role="switch"
        :aria-checked="superAdminEnabled"
        :aria-label="
          togglingSuperAdmin ? 'Changement du mode superadmin en cours' : superAdminLabel
        "
        :aria-busy="togglingSuperAdmin"
        :title="togglingSuperAdmin ? 'Changement en cours…' : superAdminLabel"
        :disabled="togglingSuperAdmin"
        @click="toggleSuperAdmin"
      >
        <span class="sidebar__icon">
          <Icon
            v-if="togglingSuperAdmin"
            name="lucide:loader-circle"
            size="18"
            class="sidebar__spin"
          />
          <Icon
            v-else
            :name="superAdminEnabled ? 'lucide:shield-check' : 'lucide:shield-off'"
            size="18"
          />
        </span>
        <template v-if="expanded">
          <span class="sidebar__label">{{
            togglingSuperAdmin ? 'Changement…' : 'Superadmin'
          }}</span>
          <span v-if="!togglingSuperAdmin" class="sidebar__switch" aria-hidden="true" />
        </template>
      </button>
      <div class="sidebar__footer">
        <div
          ref="modeWrap"
          class="sidebar__mode-wrap"
          @keydown.esc="settingsOpen = false"
        >
          <button
            type="button"
            class="sidebar__mode"
            :class="{ 'sidebar__mode--open': settingsOpen }"
            :title="currentMode.label"
            aria-haspopup="listbox"
            :aria-expanded="settingsOpen"
            :aria-label="`Affichage de la navigation : ${currentMode.label}`"
            @click="toggleSettings"
          >
            <Icon :name="currentMode.icon" size="15" />
            <span v-if="expanded" class="sidebar__mode-label">{{
              currentMode.label
            }}</span>
            <Icon
              v-if="expanded"
              name="lucide:chevron-up"
              size="13"
              class="sidebar__mode-chevron"
              :class="{ 'sidebar__mode-chevron--open': settingsOpen }"
            />
          </button>
          <ul
            v-if="settingsOpen"
            class="sidebar__mode-menu"
            role="listbox"
            aria-label="Affichage de la navigation"
          >
            <li
              v-for="option in modeOptions"
              :key="option.value"
              role="option"
              :aria-selected="mode === option.value"
              class="sidebar__mode-option"
              :class="{ 'sidebar__mode-option--active': mode === option.value }"
              tabindex="0"
              @click="setMode(option.value)"
              @keydown.enter.prevent="setMode(option.value)"
              @keydown.space.prevent="setMode(option.value)"
            >
              <Icon :name="option.icon" size="14" />
              <span>{{ option.label }}</span>
              <Icon
                v-if="mode === option.value"
                name="lucide:check"
                size="13"
                class="sidebar__mode-check"
              />
            </li>
          </ul>
        </div>
        <button
          type="button"
          class="sidebar__logout"
          aria-label="Déconnexion"
          title="Déconnexion"
          :disabled="loggingOut"
          @click="logout"
        >
          <Icon name="lucide:log-out" size="16" />
        </button>
      </div>
    </div>
  </aside>
</template>

<style scoped>
.sidebar {
  --sb-collapsed: 60px;
  --sb-expanded: 224px;
  position: sticky;
  top: 0;
  z-index: 50;
  display: flex;
  flex-direction: column;
  flex-shrink: 0;
  width: var(--sb-collapsed);
  height: 100vh;
  border-right: 1px solid var(--dp-line);
  background:
    radial-gradient(
      120% 40% at 0% 0%,
      color-mix(in srgb, var(--dp-accent) 7%, transparent),
      transparent 70%
    ),
    var(--dp-panel-2);
  transition: width 0.22s cubic-bezier(0.4, 0, 0.2, 1);
}

.sidebar--expanded {
  width: var(--sb-expanded);
}

/* --- Marque ------------------------------------------------------------ */

.sidebar__brand {
  display: flex;
  flex-shrink: 0;
  align-items: center;
  gap: 10px;
  min-width: 0;
  /* Même hauteur et même filet que le header : une seule ligne continue. */
  height: var(--dp-header-height);
  padding: 0 15px;
  overflow: hidden;
  border-bottom: 1px solid var(--dp-header-line);
}

.sidebar__logo {
  flex-shrink: 0;
  width: 30px;
  height: auto;
  filter: drop-shadow(0 2px 6px rgba(0, 0, 0, 0.35));
  transition: transform 0.2s ease;
}

.sidebar:hover .sidebar__logo,
.sidebar--expanded .sidebar__logo {
  transform: scale(1.05);
}

.sidebar__brand-name {
  /* Nom réglable dans Paramètres : coupé avec « … » s'il est trop long. */
  min-width: 0;
  overflow: hidden;
  color: var(--dp-text);
  font-size: 14px;
  font-weight: 800;
  letter-spacing: 0.04em;
  text-overflow: ellipsis;
  text-transform: uppercase;
  white-space: nowrap;
}

.sidebar__version {
  flex: none;
  margin-left: auto;
  padding: 2px 6px;
  border: 1px solid var(--dp-accent-line);
  border-radius: 999px;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
  font-size: 9.5px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

/* --- Navigation -------------------------------------------------------- */

.sidebar__nav {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 14px;
  min-height: 0;
  padding: 14px 8px;
  overflow-x: hidden;
  overflow-y: auto;
  scrollbar-width: thin;
}

.sidebar:not(.sidebar--expanded) .sidebar__nav {
  gap: 8px;
}

.sidebar__group {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.sidebar__group-title {
  margin: 0 0 5px;
  padding: 0 10px;
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.1em;
  text-transform: uppercase;
  white-space: nowrap;
}

.sidebar__group-rule {
  display: block;
  width: 20px;
  height: 1px;
  margin: 0 auto 6px;
  background: var(--dp-line-strong);
}

.sidebar__group:first-child .sidebar__group-rule {
  display: none;
}

.sidebar__link {
  position: relative;
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  min-height: 38px;
  padding: 4px 8px 4px 5px;
  overflow: hidden;
  border: none;
  border-radius: 9px;
  color: var(--dp-text-2);
  background: transparent;
  font-size: 13px;
  font-weight: 600;
  text-align: left;
  text-decoration: none;
  white-space: nowrap;
  cursor: pointer;
  transition:
    background 0.15s ease,
    color 0.15s ease;
}

.sidebar:not(.sidebar--expanded) .sidebar__link {
  justify-content: center;
  padding: 4px 0;
}

.sidebar__icon {
  display: grid;
  flex-shrink: 0;
  width: 30px;
  height: 30px;
  place-items: center;
  border-radius: 8px;
  transition:
    background 0.15s ease,
    color 0.15s ease,
    box-shadow 0.15s ease;
}

/* Un seul style, étendue comme réduite : fond vert léger et plat, sans
   cadre ni pastille imbriquée. Étendue, il couvre la ligne ; réduite, la
   pastille de l'icône. */
.sidebar__link:hover {
  color: var(--dp-text);
  background: color-mix(in srgb, var(--dp-lift) 4%, transparent);
}

.sidebar__link:focus-visible {
  outline: none;
  box-shadow: 0 0 0 2px color-mix(in srgb, var(--dp-accent) 35%, transparent);
}

.sidebar__link--active,
.sidebar__link--active:hover {
  color: var(--dp-text);
  background: var(--dp-accent-soft);
}

.sidebar__link--active .sidebar__icon {
  color: var(--dp-accent);
}

.sidebar__label {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}

.sidebar:not(.sidebar--expanded) .sidebar__link:not(.sidebar__superadmin),
.sidebar:not(.sidebar--expanded) .sidebar__link:not(.sidebar__superadmin):hover,
.sidebar:not(.sidebar--expanded) .sidebar__link--active {
  overflow: visible;
  background: transparent;
}

.sidebar:not(.sidebar--expanded) .sidebar__icon {
  width: 36px;
  height: 36px;
  border-radius: 10px;
}

.sidebar:not(.sidebar--expanded)
  .sidebar__link:not(.sidebar__superadmin):hover
  .sidebar__icon {
  color: var(--dp-text);
  background: color-mix(in srgb, var(--dp-lift) 6%, transparent);
}

.sidebar:not(.sidebar--expanded) .sidebar__link--active .sidebar__icon,
.sidebar:not(.sidebar--expanded) .sidebar__link--active:hover .sidebar__icon {
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}

.sidebar__badge {
  position: absolute;
  top: 0;
  right: 2px;
  display: grid;
  min-width: 17px;
  height: 17px;
  place-items: center;
  padding: 0 4px;
  border: 2px solid var(--dp-panel-2);
  border-radius: 999px;
  color: #fff;
  background: var(--dp-danger);
  font-size: 9px;
  font-weight: 800;
  font-variant-numeric: tabular-nums;
  line-height: 1;
}

.sidebar__badge--expanded {
  position: static;
  flex-shrink: 0;
  min-width: 20px;
  height: 18px;
  margin-left: auto;
  border: none;
  font-size: 10px;
}

/* Crise en cours : point rouge qui pulse (menu réduit), pastille « En cours » (menu ouvert). */
.sidebar__live {
  position: absolute;
  top: 3px;
  right: 5px;
  display: grid;
  width: 12px;
  height: 12px;
  place-items: center;
  border: 2px solid var(--dp-panel-2);
  border-radius: 999px;
  background: var(--dp-danger);
}
.sidebar__live-dot {
  width: 100%;
  height: 100%;
  border-radius: 999px;
  background: var(--dp-danger);
  animation: sidebar-live-pulse 1.6s ease-out infinite;
}
.sidebar__live--expanded {
  position: static;
  display: inline-flex;
  width: auto;
  height: 20px;
  flex-shrink: 0;
  align-items: center;
  gap: 6px;
  margin-left: auto;
  padding: 0 8px 0 7px;
  border: 0;
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
  font-size: 10px;
  font-weight: 750;
  white-space: nowrap;
}
.sidebar__live--expanded .sidebar__live-dot {
  width: 7px;
  height: 7px;
}
@keyframes sidebar-live-pulse {
  0% {
    box-shadow: 0 0 0 0 color-mix(in srgb, var(--dp-danger) 70%, transparent);
  }
  70%,
  100% {
    box-shadow: 0 0 0 6px transparent;
  }
}
@media (prefers-reduced-motion: reduce) {
  .sidebar__live-dot {
    animation: none;
  }
}

/* --- Bas : Superadmin, affichage, déconnexion -------------------------- */

.sidebar__bottom {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 10px 8px 12px;
  border-top: 1px solid var(--dp-line);
}

.sidebar__footer {
  display: flex;
  gap: 6px;
}

.sidebar:not(.sidebar--expanded) .sidebar__footer {
  flex-direction: column;
}

.sidebar__mode-wrap {
  position: relative;
  flex: 1;
  min-width: 0;
}

.sidebar__mode,
.sidebar__logout {
  display: inline-flex;
  align-items: center;
  min-height: 34px;
  border: 1px solid var(--dp-line);
  border-radius: 8px;
  color: var(--dp-text-dim);
  background: var(--dp-panel);
  cursor: pointer;
  transition:
    background 0.15s ease,
    color 0.15s ease,
    border-color 0.15s ease,
    box-shadow 0.15s ease;
}

.sidebar__mode {
  gap: 8px;
  width: 100%;
  min-width: 0;
  padding: 0 10px;
  font-size: 11px;
  font-weight: 600;
  white-space: nowrap;
}

.sidebar:not(.sidebar--expanded) .sidebar__mode {
  justify-content: center;
  padding: 0;
}

.sidebar__mode:hover,
.sidebar__mode--open {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}

.sidebar__mode--open {
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--dp-accent) 12%, transparent);
}

.sidebar__mode:focus-visible,
.sidebar__logout:focus-visible {
  outline: none;
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--dp-accent) 15%, transparent);
}

.sidebar__mode-label {
  flex: 1;
  overflow: hidden;
  text-align: left;
  text-overflow: ellipsis;
}

.sidebar__mode-chevron {
  flex-shrink: 0;
  transition: transform 0.2s ease;
}

.sidebar__mode-chevron--open {
  transform: rotate(180deg);
}

.sidebar__logout {
  flex-shrink: 0;
  justify-content: center;
  width: 34px;
  padding: 0;
}

.sidebar:not(.sidebar--expanded) .sidebar__logout {
  width: 100%;
}

.sidebar__logout:hover:not(:disabled) {
  border-color: color-mix(in srgb, var(--dp-danger) 40%, transparent);
  color: color-mix(in srgb, var(--dp-danger) 70%, var(--dp-lift));
  background: color-mix(in srgb, var(--dp-danger) 10%, transparent);
}

.sidebar__logout:disabled {
  opacity: 0.55;
  cursor: wait;
}

.sidebar__mode-menu {
  position: absolute;
  right: 0;
  bottom: calc(100% + 6px);
  left: 0;
  z-index: 50;
  margin: 0;
  padding: 6px;
  list-style: none;
  border: 1px solid var(--dp-line-strong);
  border-radius: 10px;
  background: var(--dp-panel-2);
  box-shadow: 0 10px 30px rgba(0, 0, 0, 0.45);
}

.sidebar--expanded .sidebar__mode-menu {
  right: -40px;
}

.sidebar:not(.sidebar--expanded) .sidebar__mode-menu {
  right: auto;
  bottom: 0;
  left: calc(100% + 8px);
  width: 170px;
}

.sidebar__mode-option {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 9px 10px;
  border-radius: 7px;
  color: var(--dp-text-2);
  font-size: 12px;
  font-weight: 600;
  white-space: nowrap;
  cursor: pointer;
  transition:
    background 0.15s ease,
    color 0.15s ease;
}

.sidebar__mode-option span {
  flex: 1;
}

.sidebar__mode-option:hover,
.sidebar__mode-option:focus-visible {
  outline: none;
  color: var(--dp-text);
  background: var(--dp-panel-3);
}

.sidebar__mode-option--active,
.sidebar__mode-option--active:hover {
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}

.sidebar__mode-check {
  flex-shrink: 0;
}

/* Bouton Superadmin : même cadre que le bouton « Affichage ». Désactivé, il
   en a l'aspect au repos ; activé, l'aspect survolé (vert). */
.sidebar__superadmin,
.sidebar__superadmin:hover {
  gap: 10px;
  min-height: 38px;
  padding-right: 10px;
  border: 1px solid var(--dp-accent-line);
  border-radius: 8px;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}

.sidebar__superadmin:hover:not(:disabled) {
  background: color-mix(in srgb, var(--dp-accent) 20%, transparent);
}

.sidebar__superadmin .sidebar__icon {
  color: inherit;
}

.sidebar__superadmin--off,
.sidebar__superadmin--off:hover {
  border-color: var(--dp-line);
  color: var(--dp-text-dim);
  background: var(--dp-panel);
}

.sidebar__superadmin--off:hover:not(:disabled) {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}

.sidebar:not(.sidebar--expanded) .sidebar__superadmin .sidebar__icon,
.sidebar:not(.sidebar--expanded) .sidebar__superadmin:hover .sidebar__icon {
  width: 30px;
  height: 30px;
  background: transparent;
}

/* En cours : grisé, sans survol, jusqu'au rechargement. */
.sidebar__superadmin:disabled,
.sidebar__superadmin:disabled:hover {
  border-color: var(--dp-line);
  color: var(--dp-text-dim);
  background: var(--dp-panel);
  box-shadow: none;
  opacity: 0.6;
  cursor: wait;
}

.sidebar__spin {
  animation: sidebar-spin 0.9s linear infinite;
}

@keyframes sidebar-spin {
  to {
    transform: rotate(360deg);
  }
}

/* Interrupteur à droite du libellé (étendu seulement), comme hr-switch. */
.sidebar__switch {
  position: relative;
  display: block;
  flex: 0 0 34px;
  width: 34px;
  height: 20px;
  margin-left: auto;
  border: 1px solid var(--dp-line-strong);
  border-radius: 999px;
  background: var(--dp-panel-3);
  transition:
    background 0.16s ease,
    border-color 0.16s ease;
}

.sidebar__switch::after {
  position: absolute;
  top: 2px;
  left: 2px;
  width: 14px;
  height: 14px;
  border-radius: 50%;
  background: var(--dp-text-dim);
  content: '';
  transition:
    transform 0.16s ease,
    background 0.16s ease;
}

.sidebar__superadmin:not(.sidebar__superadmin--off) .sidebar__switch {
  border-color: var(--dp-accent);
  background: color-mix(in srgb, var(--dp-accent) 22%, transparent);
}

.sidebar__superadmin:not(.sidebar__superadmin--off) .sidebar__switch::after {
  background: var(--dp-accent);
  transform: translateX(14px);
}

.sidebar__superadmin:focus-visible .sidebar__switch {
  outline: 2px solid var(--dp-accent);
  outline-offset: 3px;
}

.sidebar__superadmin:disabled .sidebar__switch,
.sidebar__superadmin:disabled .sidebar__switch::after {
  opacity: 0.55;
}

@media (prefers-reduced-motion: reduce) {
  .sidebar,
  .sidebar * {
    transition: none !important;
  }
}
</style>
