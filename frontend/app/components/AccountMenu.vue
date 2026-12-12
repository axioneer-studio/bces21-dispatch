<script setup lang="ts">
interface AccountUser {
  discord_username: string;
  prenom_rp: string | null;
  nom_rp: string | null;
  /** Une tuile active est liée au compte. */
  has_tile: boolean;
  /** Image de profil choisie dans Ma tuile ; absente : les initiales. */
  avatar_url: string | null;
  /** Message court visible par tous dans le détail de sa tuile. */
  profile_message: string | null;
}

const requestHeaders = import.meta.server
  ? useRequestHeaders(["cookie"])
  : undefined;
const { data: account, refresh: refreshAccount } = await useAsyncData(
  "account-menu-user",
  async () => {
    try {
      const requestFetch = import.meta.server ? useRequestFetch() : $fetch;
      return await requestFetch<AccountUser>("/api/me", {
        credentials: "include",
        headers: requestHeaders,
      });
    } catch {
      return null;
    }
  },
);

// Nom, photo et grade à jour sans F5 (cf. useLiveRefresh).
useLiveRefresh(refreshAccount, {
  onFocus: false,
  paths: [
    "/api/me",
    "/api/auth",
    "/api/admin/users",
    "/api/employee",
    "/api/direction",
  ],
});

const { logout, loggingOut } = useLogout();
const route = useRoute();
/** Spectateur : pas de « Ma tuile », il ne modifie rien. */
const spectator = useSpectator();
const { run: tutorialRun } = useTutorial();
const appearanceOpen = ref(false);
const tileOpen = ref(false);
const tutorialsOpen = ref(false);

function openAppearance() {
  closeMenu();
  appearanceOpen.value = true;
}

function openTutorials() {
  closeMenu();
  tutorialsOpen.value = true;
}

function openTile() {
  closeMenu();
  tileOpen.value = true;
}

watch(
  [appearanceOpen, tileOpen, tutorialsOpen],
  ([appearance, tile, tutorials]) => {
    // Une visite lancée garde le focus dans sa bulle.
    if (!appearance && !tile && !tutorials && !tutorialRun.value)
      trigger.value?.focus();
  },
);

const menuId = useId();
const open = ref(false);
const root = ref<HTMLElement | null>(null);
const trigger = ref<HTMLButtonElement | null>(null);
const menu = ref<HTMLElement | null>(null);
const avatarFailed = ref(false);

/** Prénom et nom RP du compte, ou le nom Discord tant qu'ils manquent. */
const displayName = computed(() => {
  const user = account.value;
  if (!user) return "";
  const name = [user.prenom_rp, user.nom_rp]
    .map((part) => part?.trim())
    .filter(Boolean)
    .join(" ");
  return name || user.discord_username;
});

const initials = computed(() =>
  displayName.value
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((word) => word[0]?.toLocaleUpperCase("fr"))
    .join(""),
);

const avatarUrl = computed(() =>
  avatarFailed.value ? null : (account.value?.avatar_url ?? null),
);

watch(
  () => account.value?.avatar_url,
  () => {
    avatarFailed.value = false;
  },
);

/** Image envoyée ou retirée depuis Ma tuile : le menu suit sans recharger. */
function onAvatarChanged(url: string | null) {
  if (account.value) account.value = { ...account.value, avatar_url: url };
}

function onProfileMessageChanged(message: string | null) {
  if (account.value)
    account.value = { ...account.value, profile_message: message };
}

function menuItems(): HTMLElement[] {
  return Array.from(
    menu.value?.querySelectorAll<HTMLElement>(
      '[role="menuitem"]:not(:disabled)',
    ) ?? [],
  );
}

async function openMenu(focus: "first" | "last" = "first") {
  open.value = true;
  await nextTick();
  const items = menuItems();
  (focus === "first" ? items[0] : items[items.length - 1])?.focus();
}

function closeMenu(restoreFocus = false) {
  if (!open.value) return;
  open.value = false;
  if (restoreFocus) trigger.value?.focus();
}

function toggleMenu() {
  if (open.value) closeMenu();
  else void openMenu();
}

function onTriggerKeydown(event: KeyboardEvent) {
  if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    event.preventDefault();
    void openMenu(event.key === "ArrowDown" ? "first" : "last");
  }
}

function onMenuKeydown(event: KeyboardEvent) {
  if (event.key === "Escape") {
    event.preventDefault();
    closeMenu(true);
    return;
  }
  const items = menuItems();
  if (!items.length) return;
  const index = items.indexOf(document.activeElement as HTMLElement);
  let next: number | null = null;
  if (event.key === "ArrowDown") next = (index + 1) % items.length;
  else if (event.key === "ArrowUp")
    next = (index - 1 + items.length) % items.length;
  else if (event.key === "Home") next = 0;
  else if (event.key === "End") next = items.length - 1;
  if (next === null) return;
  event.preventDefault();
  items[next]?.focus();
}

function onFocusOut(event: FocusEvent) {
  const target = event.relatedTarget as Node | null;
  if (target && root.value?.contains(target)) return;
  closeMenu();
}

function onDocumentPointerDown(event: PointerEvent) {
  if (root.value && !root.value.contains(event.target as Node)) closeMenu();
}

watch(open, (isOpen) => {
  if (!import.meta.client) return;
  if (isOpen) document.addEventListener("pointerdown", onDocumentPointerDown);
  else document.removeEventListener("pointerdown", onDocumentPointerDown);
});

watch(
  () => route.fullPath,
  () => closeMenu(),
);

onBeforeUnmount(() => {
  if (import.meta.client)
    document.removeEventListener("pointerdown", onDocumentPointerDown);
});
</script>

<template>
  <div v-if="account" ref="root" class="account-menu" @focusout="onFocusOut">
    <button
      ref="trigger"
      type="button"
      class="account-menu__trigger"
      data-tour="account-menu"
      :class="{ 'account-menu__trigger--open': open }"
      aria-haspopup="menu"
      :aria-expanded="open"
      :aria-controls="menuId"
      :aria-label="`Menu du compte : ${displayName}`"
      :title="displayName"
      @click="toggleMenu"
      @keydown="onTriggerKeydown"
    >
      <span class="account-menu__avatar" aria-hidden="true">
        <img
          v-if="avatarUrl"
          :src="avatarUrl"
          alt=""
          width="22"
          height="22"
          @error="avatarFailed = true"
        />
        <template v-else>{{ initials }}</template>
      </span>
      <span class="account-menu__name">{{ displayName }}</span>
      <Icon
        name="lucide:chevron-down"
        size="12"
        class="account-menu__chevron"
        aria-hidden="true"
      />
    </button>

    <div
      v-show="open"
      :id="menuId"
      ref="menu"
      class="account-menu__panel"
      role="menu"
      tabindex="-1"
      :aria-label="`Compte de ${displayName}`"
      @keydown="onMenuKeydown"
    >
      <div class="account-menu__header">
        <span
          class="account-menu__avatar account-menu__avatar--large"
          aria-hidden="true"
        >
          <img
            v-if="avatarUrl"
            :src="avatarUrl"
            alt=""
            width="34"
            height="34"
            @error="avatarFailed = true"
          />
          <template v-else>{{ initials }}</template>
        </span>
        <span class="account-menu__identity">
          <strong>{{ displayName }}</strong>
          <small>{{ account.discord_username }}</small>
        </span>
      </div>

      <hr class="account-menu__separator" />

      <button
        v-if="account.has_tile && !spectator"
        type="button"
        class="account-menu__item"
        role="menuitem"
        aria-haspopup="dialog"
        @click="openTile"
      >
        <Icon name="lucide:id-card" size="15" />
        Ma tuile
      </button>
      <button
        type="button"
        class="account-menu__item"
        role="menuitem"
        aria-haspopup="dialog"
        @click="openAppearance"
      >
        <Icon name="lucide:palette" size="15" />
        Apparence
      </button>
      <button
        type="button"
        class="account-menu__item"
        role="menuitem"
        aria-haspopup="dialog"
        @click="openTutorials"
      >
        <Icon name="lucide:compass" size="15" />
        Visites guidées
      </button>

      <hr class="account-menu__separator" />

      <button
        type="button"
        class="account-menu__item account-menu__item--danger"
        role="menuitem"
        :disabled="loggingOut"
        :aria-busy="loggingOut"
        @click="logout"
      >
        <Icon
          :name="loggingOut ? 'lucide:loader-circle' : 'lucide:log-out'"
          size="15"
          :class="{ 'account-menu__spin': loggingOut }"
        />
        {{ loggingOut ? "Déconnexion…" : "Se déconnecter" }}
      </button>
    </div>

    <AppearanceDialog v-model:visible="appearanceOpen" />
    <TutorialDialog v-model:visible="tutorialsOpen" />
    <TileDialog
      v-if="account.has_tile && !spectator"
      v-model:visible="tileOpen"
      :avatar-url="account.avatar_url"
      :profile-message="account.profile_message"
      :initials="initials"
      @avatar-changed="onAvatarChanged"
      @profile-message-changed="onProfileMessageChanged"
    />
  </div>
</template>

<style scoped>
/* Bloc de toute la hauteur du header, collé au bord droit de la page. */
.account-menu {
  position: relative;
  display: flex;
  flex-shrink: 0;
}

.account-menu__trigger {
  display: inline-flex;
  align-items: center;
  gap: 9px;
  min-width: 0;
  padding: 0 16px;
  border: 0;
  border-left: 1px solid var(--dp-header-line);
  border-radius: 0;
  color: var(--dp-text);
  background: transparent;
  font: inherit;
  font-size: 12px;
  font-weight: 650;
  cursor: pointer;
  transition: background 0.12s ease;
}

.account-menu__trigger:hover,
.account-menu__trigger--open {
  background: color-mix(in srgb, var(--dp-lift) 4%, transparent);
}

.account-menu__trigger:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: -2px;
}

.account-menu__item:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: -2px;
}

.account-menu__avatar {
  display: grid;
  place-items: center;
  flex: 0 0 26px;
  width: 26px;
  height: 26px;
  overflow: hidden;
  border-radius: 50%;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
  font-size: 9px;
  font-weight: 700;
  letter-spacing: 0.02em;
}

.account-menu__avatar img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.account-menu__avatar--large {
  flex-basis: 40px;
  width: 40px;
  height: 40px;
  font-size: 13px;
  box-shadow:
    0 0 0 2px var(--dp-panel-2),
    0 0 0 3px var(--dp-accent-line);
}

.account-menu__name {
  overflow: hidden;
  max-width: min(180px, 38vw);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.account-menu__chevron {
  flex-shrink: 0;
  color: var(--dp-text-dim);
  transition: transform 0.15s ease;
}

.account-menu__trigger--open .account-menu__chevron {
  transform: rotate(180deg);
}

/* Carte flottante sous le header, alignée à droite, comme les autres menus. */
.account-menu__panel {
  position: absolute;
  top: calc(100% + 6px);
  right: 10px;
  z-index: 40;
  display: flex;
  flex-direction: column;
  gap: 1px;
  width: 248px;
  max-width: calc(100vw - 32px);
  padding: 6px;
  border: 1px solid var(--dp-line-strong);
  border-radius: 12px;
  background: var(--dp-panel-2);
  box-shadow: 0 16px 40px rgba(0, 0, 0, 0.45);
}

.account-menu__panel:focus {
  outline: none;
}

.account-menu__header {
  display: flex;
  align-items: center;
  gap: 12px;
  margin-bottom: 2px;
  padding: 10px;
  border-radius: 8px;
  background: color-mix(in srgb, var(--dp-lift) 3%, transparent);
}

.account-menu__identity {
  display: grid;
  gap: 2px;
  min-width: 0;
}

.account-menu__identity strong,
.account-menu__identity small {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.account-menu__identity strong {
  color: var(--dp-text);
  font-size: 13.5px;
  font-weight: 700;
}

.account-menu__identity small {
  color: var(--dp-text-dim);
  font-size: 11px;
}

.account-menu__separator {
  margin: 4px 6px;
  border: 0;
  border-top: 1px solid var(--dp-line);
}

.account-menu__item {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  min-height: 34px;
  padding: 0 10px;
  border: 0;
  border-radius: 8px;
  color: var(--dp-text-2);
  background: transparent;
  font: inherit;
  font-size: 12.5px;
  font-weight: 600;
  text-align: left;
  cursor: pointer;
  transition:
    background 0.12s ease,
    color 0.12s ease;
}

.account-menu__item > .iconify {
  flex-shrink: 0;
  color: var(--dp-text-dim);
  transition: color 0.12s ease;
}

.account-menu__item:hover:not(:disabled),
.account-menu__item:focus-visible {
  color: var(--dp-text);
  background: var(--dp-accent-soft);
}

.account-menu__item:hover:not(:disabled) > .iconify,
.account-menu__item:focus-visible > .iconify {
  color: var(--dp-accent);
}

.account-menu__item--danger:hover:not(:disabled),
.account-menu__item--danger:focus-visible {
  color: color-mix(in srgb, var(--dp-danger) 70%, var(--dp-lift));
  background: color-mix(in srgb, var(--dp-danger) 12%, transparent);
}

.account-menu__item--danger:hover:not(:disabled) > .iconify,
.account-menu__item--danger:focus-visible > .iconify {
  color: inherit;
}

.account-menu__item:disabled {
  cursor: wait;
  opacity: 0.7;
}

.account-menu__spin {
  animation: account-menu-spin 1s linear infinite;
}

@keyframes account-menu-spin {
  to {
    transform: rotate(360deg);
  }
}

/* Téléphone : l'avatar seul, le nom reste dans l'en-tête du menu. */
@media (max-width: 640px) {
  .account-menu__trigger {
    padding: 0 12px;
  }

  .account-menu__name {
    display: none;
  }
}
</style>
