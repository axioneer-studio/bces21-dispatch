<script setup lang="ts">
const { logoUrl, siteName } = useBranding();
import { NAV_ITEMS, type NavItem } from "~/utils/navigation";

type SidebarMode = "collapsed" | "expanded" | "hover";

const STORAGE_KEY = "bces:sidebar-mode";
const mode = ref<SidebarMode>("hover");
const hovering = ref(false);
const settingsOpen = ref(false);
const modeWrap = ref<HTMLElement | null>(null);
let hoverTimer: ReturnType<typeof setTimeout> | null = null;
const requestHeaders = import.meta.server
  ? useRequestHeaders(["cookie"])
  : undefined;
const { data: currentUser, refresh: refreshCurrentUser } = await useAsyncData(
  "sidebar-current-user",
  async () => {
    try {
      const requestFetch = import.meta.server ? useRequestFetch() : $fetch;
      return await requestFetch<{
        is_super_admin: boolean;
        is_spectator?: boolean;
        super_admin_available: boolean;
        super_admin_enabled: boolean;
        page_access: string[];
        training_permissions: string[];
      }>("/api/me", { credentials: "include", headers: requestHeaders });
    } catch {
      return null;
    }
  },
);
const canViewRegistrations = computed(() =>
  Boolean(
    currentUser.value?.is_super_admin ||
    currentUser.value?.page_access.includes("administration"),
  ),
);
const {
  data: pendingRegistrationCount,
  refresh: refreshPendingRegistrationCount,
} = await useAsyncData("sidebar-pending-registrations", async () => {
  if (!canViewRegistrations.value) return 0;
  try {
    const requestFetch = import.meta.server ? useRequestFetch() : $fetch;
    const result = await requestFetch<{ count: number }>("/api/auth/pending", {
      credentials: "include",
      headers: requestHeaders,
    });
    return result.count;
  } catch {
    return 0;
  }
});
/** Stock : emplacements sans mise à jour depuis plus de 24 h. */
const { data: staleStockCount, refresh: refreshStaleStockCount } =
  await useAsyncData("sidebar-stale-stock", async () => {
    if (!currentUser.value) return 0;
    try {
      const requestFetch = import.meta.server ? useRequestFetch() : $fetch;
      const result = await requestFetch<{ count: number }>("/api/stock/stale", {
        credentials: "include",
        headers: requestHeaders,
      });
      return result.count;
    } catch {
      return 0;
    }
  });

const modeOptions: ReadonlyArray<{
  value: SidebarMode;
  label: string;
  icon: string;
}> = [
  { value: "collapsed", label: "Réduite", icon: "lucide:panel-left-close" },
  { value: "expanded", label: "Étendue", icon: "lucide:panel-left-open" },
  { value: "hover", label: "Au survol", icon: "lucide:mouse-pointer-2" },
];
const fallbackMode: { value: SidebarMode; label: string; icon: string } = {
  value: "hover",
  label: "Au survol",
  icon: "lucide:mouse-pointer-2",
};

const expanded = computed(
  () => mode.value === "expanded" || (mode.value === "hover" && hovering.value),
);

/** Pages ouvertes à tout compte validé, même sans rôle : elles n'ont pas de case à cocher dans les rôles. */
const PUBLIC_PAGES = new Set([
  "dispatch",
  "crisis",
  "hospital",
  "agenda",
  "documents",
  "stock",
  "training",
]);

/** Formation : réservée aux formateurs (droit donné par une formation de Pôles & Spé). */
const TRAINER_PERMISSION = "training.validate";

const visibleItems = computed<NavItem[]>(() =>
  NAV_ITEMS.filter((item) => {
    if (currentUser.value?.is_spectator) return SPECTATOR_PAGES.has(item.page);
    if (PUBLIC_PAGES.has(item.page)) return Boolean(currentUser.value);
    if (item.page === "trainer") {
      return (
        currentUser.value?.is_super_admin ||
        currentUser.value?.training_permissions.includes(TRAINER_PERMISSION)
      );
    }
    return (
      currentUser.value?.is_super_admin ||
      currentUser.value?.page_access.includes(item.page)
    );
  }),
);

function setMode(next: SidebarMode) {
  mode.value = next;
  hovering.value = false;
  settingsOpen.value = false;
  if (import.meta.client) localStorage.setItem(STORAGE_KEY, next);
}

function onMouseEnter() {
  if (mode.value !== "hover") return;
  hoverTimer = setTimeout(() => {
    hovering.value = true;
  }, 250);
}

function onMouseLeave() {
  if (hoverTimer) clearTimeout(hoverTimer);
  hoverTimer = null;
  hovering.value = false;
  settingsOpen.value = false;
}

onMounted(() => {
  const stored = localStorage.getItem(STORAGE_KEY);
  if (stored === "collapsed" || stored === "expanded" || stored === "hover")
    mode.value = stored;
});

onBeforeUnmount(() => {
  if (hoverTimer) clearTimeout(hoverTimer);
  if (import.meta.client)
    document.removeEventListener("pointerdown", onDocumentPointerDown);
});

const currentMode = computed(
  () =>
    modeOptions.find((option) => option.value === mode.value) ?? fallbackMode,
);

function toggleSettings() {
  settingsOpen.value = !settingsOpen.value;
}

function onDocumentPointerDown(event: PointerEvent) {
  if (!settingsOpen.value) return;
  if (modeWrap.value && !modeWrap.value.contains(event.target as Node))
    settingsOpen.value = false;
}

watch(settingsOpen, (open) => {
  if (import.meta.client) {
    if (open) document.addEventListener("pointerdown", onDocumentPointerDown);
    else document.removeEventListener("pointerdown", onDocumentPointerDown);
  }
});

// --- Bouton « Superadmin » : le super-admin coupe ou rétablit ses propres droits ---

const toast = useAppToast();
const route = useRoute();
watch(
  () => route.fullPath,
  () => {
    if (canViewRegistrations.value) void refreshPendingRegistrationCount();
    void refreshStaleStockCount();
  },
);
// En direct : droits du compte (pages visibles), demandes d'inscription et
// stock à mettre à jour (cf. useLiveRefresh).
useLiveRefresh(refreshCurrentUser, {
  paths: ["/api/me", "/api/admin", "/api/direction", "/api/auth"],
});
useLiveRefresh(
  () => (canViewRegistrations.value ? refreshPendingRegistrationCount() : null),
  { onFocus: false, paths: ["/api/auth", "/api/admin/registrations", "/api/admin/users"] },
);
useLiveRefresh(refreshStaleStockCount, { onFocus: false, paths: ["/api/stock"] });
// Le délai de 24 h passe aussi sans aucune modification : on revérifie.
let staleTimer: ReturnType<typeof setInterval> | null = null;
onMounted(() => {
  staleTimer = setInterval(() => void refreshStaleStockCount(), 5 * 60 * 1000);
});
onBeforeUnmount(() => {
  if (staleTimer) clearInterval(staleTimer);
});
const togglingSuperAdmin = ref(false);
const superAdminEnabled = computed(() =>
  Boolean(currentUser.value?.super_admin_enabled),
);
const superAdminLabel = computed(() =>
  superAdminEnabled.value
    ? "Superadmin activé : cliquer pour n’avoir que les accès de votre rôle"
    : "Superadmin désactivé : cliquer pour récupérer tous les accès",
);

/**
 * Un seul changement à la fois : le bouton reste grisé, avec un indicateur de
 * chargement, du premier clic jusqu'au rechargement de la page. Il ne redevient
 * cliquable qu'en cas d'erreur.
 */
async function toggleSuperAdmin() {
  if (togglingSuperAdmin.value) return;
  togglingSuperAdmin.value = true;
  try {
    currentUser.value = await $fetch<NonNullable<typeof currentUser.value>>(
      "/api/me/super-admin",
      {
        method: "PATCH",
        body: { enabled: !superAdminEnabled.value },
        credentials: "include",
      },
    );
  } catch {
    toast.error("Changement du mode superadmin impossible.");
    togglingSuperAdmin.value = false;
    return;
  }
  // Le changement de droits recharge tout (cf. watch sur rightsSignature).
  togglingSuperAdmin.value = false;
}

/**
 * Mes droits ont changé (bouton Superadmin, rôle modifié par un admin…) :
 * chaque page calcule ses boutons à partir de ses propres données
 * (`can_manage`…) et n'écoute que ses propres changements. On recharge donc
 * TOUT, et on revérifie l'accès à la page actuelle (redirection si le rôle
 * seul n'y donne plus accès).
 */
const router = useRouter();
const liveRevision = useState<number>("realtime-data-revision", () => 0);
const rightsSignature = computed(() => {
  const user = currentUser.value;
  if (!user) return "";
  return JSON.stringify([
    user.is_super_admin,
    Boolean(user.is_spectator),
    [...user.page_access].sort(),
    [...user.training_permissions].sort(),
  ]);
});
watch(rightsSignature, (next, previous) => {
  if (!import.meta.client || !previous || !next || next === previous) return;
  liveRevision.value += 1;
  void refreshNuxtData();
  void router.replace({
    path: route.path,
    query: route.query,
    hash: route.hash,
    force: true,
  });
});

const { logout, loggingOut } = useLogout();

const config = useRuntimeConfig();
const appVersion = config.public.appVersion;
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
      />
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

    <nav class="sidebar__nav">
      <NuxtLink
        v-for="item in visibleItems"
        :key="item.to"
        :to="item.to"
        class="sidebar__link"
        :aria-label="item.label"
        :title="item.label"
        active-class="sidebar__link--active"
      >
        <Icon :name="item.icon" size="20" />
        <span v-if="expanded" class="sidebar__label">{{ item.label }}</span>
        <span
          v-if="
            item.page === 'administration' &&
            (pendingRegistrationCount ?? 0) > 0
          "
          class="sidebar__badge"
          :class="{ 'sidebar__badge--expanded': expanded }"
          :aria-label="`${pendingRegistrationCount ?? 0} inscription${(pendingRegistrationCount ?? 0) > 1 ? 's' : ''} à valider`"
          >{{ pendingRegistrationCount ?? 0 }}</span
        >
        <span
          v-if="item.page === 'stock' && (staleStockCount ?? 0) > 0"
          class="sidebar__badge"
          :class="{ 'sidebar__badge--expanded': expanded }"
          :aria-label="`${staleStockCount ?? 0} emplacement${(staleStockCount ?? 0) > 1 ? 's' : ''} du stock à mettre à jour (plus de 24 h)`"
          :title="`${staleStockCount ?? 0} emplacement${(staleStockCount ?? 0) > 1 ? 's' : ''} à mettre à jour (plus de 24 h)`"
          >{{ staleStockCount ?? 0 }}</span
        >
        <span
          v-if="expanded"
          class="sidebar__link-indicator"
          aria-hidden="true"
        />
      </NuxtLink>
    </nav>

    <div class="sidebar__bottom">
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
        v-if="currentUser?.super_admin_available"
        type="button"
        class="sidebar__link sidebar__superadmin"
        :class="{ 'sidebar__superadmin--off': !superAdminEnabled }"
        role="switch"
        :aria-checked="superAdminEnabled"
        :aria-label="
          togglingSuperAdmin
            ? 'Changement du mode superadmin en cours'
            : superAdminLabel
        "
        :aria-busy="togglingSuperAdmin"
        :title="togglingSuperAdmin ? 'Changement en cours…' : superAdminLabel"
        :disabled="togglingSuperAdmin"
        @click="toggleSuperAdmin"
      >
        <Icon
          v-if="togglingSuperAdmin"
          name="lucide:loader-circle"
          size="20"
          class="sidebar__spin"
        />
        <Icon
          v-else
          :name="
            superAdminEnabled ? 'lucide:shield-check' : 'lucide:shield-off'
          "
          size="20"
        />
        <template v-if="expanded">
          <span class="sidebar__label">{{
            togglingSuperAdmin ? "Changement…" : "Superadmin"
          }}</span>
          <span
            v-if="!togglingSuperAdmin"
            class="sidebar__switch"
            aria-hidden="true"
          />
        </template>
      </button>
      <button
        type="button"
        class="sidebar__link sidebar__link--button"
        aria-label="Déconnexion"
        :disabled="loggingOut"
        @click="logout"
      >
        <Icon name="lucide:log-out" size="20" />
        <span v-if="expanded" class="sidebar__label">Déconnexion</span>
      </button>
    </div>
  </aside>
</template>

<style scoped>
.sidebar {
  width: 56px;
  background: var(--dp-panel-2);
  border-right: 1px solid var(--dp-line);
  display: flex;
  flex-direction: column;
  transition: width 0.22s cubic-bezier(0.4, 0, 0.2, 1);
  flex-shrink: 0;
  height: 100vh;
  position: sticky;
  top: 0;
  z-index: 50;
}

.sidebar--expanded {
  width: 210px;
}

.sidebar__brand {
  display: flex;
  min-width: 0;
  overflow: hidden;
  align-items: center;
  gap: 10px;
  padding: 10px 14px;
  border-bottom: 1px solid var(--dp-line);
  height: 52px;
  flex-shrink: 0;
  background: linear-gradient(
    180deg,
    var(--dp-panel-2),
    color-mix(in srgb, var(--dp-lift) 2%, transparent)
  );
}

.sidebar__logo {
  width: 30px;
  height: auto;
  flex-shrink: 0;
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
  text-overflow: ellipsis;
  font-size: 14px;
  font-weight: 700;
  letter-spacing: 0.05em;
  text-transform: uppercase;
  color: var(--dp-accent);
  white-space: nowrap;
  opacity: 0;
  transition: opacity 0.15s ease;
}

.sidebar__version {
  flex: none;
  color: var(--dp-text-dim);
  font-size: 10px;
  white-space: nowrap;
}

.sidebar--expanded .sidebar__brand-name {
  opacity: 1;
}

.sidebar__nav {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 3px;
  padding: 10px 6px;
}

.sidebar__bottom {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 10px 6px;
  border-top: 1px solid var(--dp-line);
  background: var(--dp-panel);
}

.sidebar__mode-wrap {
  position: relative;
  padding-bottom: 6px;
}

.sidebar__mode {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  min-width: 0;
  min-height: 34px;
  padding: 8px 10px;
  color: var(--dp-text-dim);
  background: var(--dp-panel);
  border: 1px solid var(--dp-line);
  border-radius: 8px;
  font-size: 11px;
  font-weight: 600;
  white-space: nowrap;
  cursor: pointer;
  transition:
    background 0.15s ease,
    color 0.15s ease,
    border-color 0.15s ease,
    box-shadow 0.15s ease;
}

.sidebar__mode:hover {
  color: var(--dp-accent);
  border-color: var(--dp-accent-line);
  background: var(--dp-accent-soft);
}

.sidebar__mode--open {
  color: var(--dp-accent);
  border-color: var(--dp-accent-line);
  background: var(--dp-accent-soft);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--dp-accent) 12%, transparent);
}

.sidebar:not(.sidebar--expanded) .sidebar__mode {
  justify-content: center;
  padding: 8px 0;
}

.sidebar:not(.sidebar--expanded) .sidebar__link {
  justify-content: center;
  padding: 10px 0;
}

.sidebar__mode-label {
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
}

.sidebar__mode-chevron {
  flex-shrink: 0;
  transition: transform 0.2s ease;
}

.sidebar__mode-chevron--open {
  transform: rotate(180deg);
}

.sidebar__mode-menu {
  position: absolute;
  left: 0;
  right: 0;
  bottom: calc(100% - 2px);
  z-index: 50;
  margin: 0;
  padding: 6px;
  list-style: none;
  background: var(--dp-panel-2);
  border: 1px solid var(--dp-line-strong);
  border-radius: 10px;
  box-shadow: 0 10px 30px rgba(0, 0, 0, 0.45);
}

.sidebar:not(.sidebar--expanded) .sidebar__mode-menu {
  left: calc(100% - 2px);
  right: auto;
  bottom: 0;
  width: 170px;
}

.sidebar__mode-option {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 9px 10px;
  color: var(--dp-text-2);
  font-size: 12px;
  font-weight: 600;
  white-space: nowrap;
  cursor: pointer;
  border-radius: 7px;
  transition:
    background 0.15s ease,
    color 0.15s ease;
}

.sidebar__mode-option span {
  flex: 1;
}

.sidebar__mode-option:hover,
.sidebar__mode-option:focus-visible {
  color: var(--dp-text);
  background: var(--dp-panel-3);
  outline: none;
}

.sidebar__mode-option--active,
.sidebar__mode-option--active:hover {
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}

.sidebar__mode-check {
  flex-shrink: 0;
}

.sidebar__link {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 10px 12px;
  border-radius: 8px;
  color: var(--dp-text-2);
  font-size: 13px;
  font-weight: 600;
  text-decoration: none;
  background: transparent;
  border: none;
  width: 100%;
  cursor: pointer;
  text-align: left;
  transition:
    background 0.15s ease,
    color 0.15s ease,
    box-shadow 0.15s ease;
  white-space: nowrap;
  position: relative;
  overflow: hidden;
}

.sidebar__link:hover {
  background: color-mix(in srgb, var(--dp-accent) 8%, transparent);
  color: var(--dp-text);
}

.sidebar__link:focus-visible {
  outline: none;
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--dp-accent) 15%, transparent);
}

.sidebar__link--active {
  background: var(--dp-accent-soft);
  color: var(--dp-accent);
  box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--dp-accent) 35%, transparent);
}

.sidebar__link--active .sidebar__link-indicator {
  background: var(--dp-accent);
}

.sidebar__label {
  flex: 1;
}

.sidebar__link-indicator {
  position: absolute;
  top: 0;
  bottom: 0;
  left: 0;
  width: 3px;
  background: transparent;
  transition: background 0.15s ease;
}

.sidebar__badge {
  position: absolute;
  top: 3px;
  right: 3px;
  display: grid;
  min-width: 17px;
  height: 17px;
  place-items: center;
  padding: 0 4px;
  border: 1px solid var(--dp-panel-2);
  border-radius: 999px;
  color: #fff;
  background: var(--dp-danger);
  font-size: 9px;
  font-weight: 800;
  line-height: 1;
  font-variant-numeric: tabular-nums;
}

.sidebar__badge--expanded {
  position: static;
  flex-shrink: 0;
  min-width: 20px;
  height: 20px;
  margin-left: auto;
  font-size: 10px;
}

.sidebar__link--button {
  color: var(--dp-text-2);
}

.sidebar__link--button:hover {
  color: color-mix(in srgb, var(--dp-danger) 65%, var(--dp-lift));
  background: color-mix(in srgb, var(--dp-danger) 10%, transparent);
}

.sidebar__link--button:focus-visible {
  outline: none;
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--dp-danger) 15%, transparent);
}

/* Bouton Superadmin : toggle affirmé, états on/off et chargement soignés. */
.sidebar__superadmin {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 12px;
  border-radius: 8px;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
  border: 1px solid color-mix(in srgb, var(--dp-accent) 35%, transparent);
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
  transition:
    background 0.15s ease,
    color 0.15s ease,
    border-color 0.15s ease,
    box-shadow 0.15s ease;
  width: 100%;
  text-align: left;
}

.sidebar__superadmin:hover:not(:disabled) {
  background: color-mix(in srgb, var(--dp-accent) 22%, transparent);
  border-color: var(--dp-accent-line);
  color: var(--dp-text);
}

.sidebar__superadmin:focus-visible {
  outline: none;
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--dp-accent) 18%, transparent);
}

.sidebar__superadmin--off {
  color: var(--dp-text-dim);
  background: transparent;
  border-color: var(--dp-line-strong);
}

.sidebar__superadmin--off:hover:not(:disabled) {
  background: color-mix(in srgb, var(--dp-lift) 3%, transparent);
  border-color: var(--dp-line);
  color: var(--dp-text-2);
}

/* En cours : grisé, sans survol, jusqu'au rechargement. */
.sidebar__superadmin:disabled,
.sidebar__superadmin:disabled:hover {
  color: var(--dp-text-dim);
  background: transparent;
  border-color: var(--dp-line);
  opacity: 0.6;
  cursor: wait;
  box-shadow: none;
}

.sidebar__spin {
  animation: sidebar-spin 0.9s linear infinite;
}

@keyframes sidebar-spin {
  to {
    transform: rotate(360deg);
  }
}

/* Interrupteur visuel à droite du libellé (uniquement étendu).
   Même rendu que le switch hr-switch de la page ressources-humaines. */
.sidebar__switch {
  position: relative;
  display: block;
  width: 38px;
  height: 22px;
  flex: 0 0 38px;
  flex-shrink: 0;
  cursor: pointer;
  margin-left: auto;
}

.sidebar__switch::after {
  position: absolute;
  top: 2px;
  left: 2px;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  background: var(--dp-text-dim);
  content: "";
  transition:
    transform 0.16s ease,
    background 0.16s ease;
}

/* État ON (superadmin activé) : même rendu que hr-switch input:checked */
.sidebar__superadmin:not(.sidebar__superadmin--off) .sidebar__switch {
  border: 1px solid var(--dp-accent);
  background: var(--dp-accent-soft);
  border-radius: 999px;
  transition:
    background 0.16s ease,
    border-color 0.16s ease;
}

.sidebar__superadmin:not(.sidebar__superadmin--off) .sidebar__switch::after {
  transform: translateX(16px);
  background: var(--dp-accent);
}

/* État OFF : même rendu que hr-switch non coché */
.sidebar__superadmin--off .sidebar__switch {
  border: 1px solid var(--dp-line-strong);
  background: var(--dp-panel-3);
  border-radius: 999px;
  transition:
    background 0.16s ease,
    border-color 0.16s ease;
}

.sidebar__superadmin--off .sidebar__switch::after {
  transform: translateX(0);
  background: var(--dp-text-dim);
}

/* Focus visible : même rendu que hr-switch focus-visible */
.sidebar__superadmin:focus-visible .sidebar__switch {
  outline: 2px solid var(--dp-accent);
  outline-offset: 3px;
  border-radius: 999px;
}

/* Chargement / désactivé : tout passe en veille. */
.sidebar__superadmin:disabled .sidebar__switch,
.sidebar__superadmin:disabled .sidebar__switch::after {
  opacity: 0.55;
}
</style>
