<script setup lang="ts">
import { appIconUrl } from '~/utils/appIcon'
import { APPEARANCE_BOOT_SCRIPT } from '~/utils/appearance'
import { emitRealtimeMessage, useRealtimeConnected } from '~/composables/useRealtimeBus'

const config = useRuntimeConfig()
const route = useRoute()
const tutorialEpoch = useState('tutorial-epoch', () => 0)
/** Pages faites aussi pour le téléphone (le reste affiche « Écran trop petit »). */
const ANY_SCREEN_PAGES = ['/', '/doc-api', ...SMALL_SCREEN_PAGES]
const anyScreen = computed(() => ANY_SCREEN_PAGES.includes(route.path))
const toast = useAppToast()
const appearance = useAppearance()
const { load: loadGradeColors } = useGradeColors()

const { branding, load: loadBranding } = useBranding()
await callOnce('branding', loadBranding)
// Logo, fond et nom du site changés dans Paramètres : visibles partout tout de suite.
useLiveRefresh(loadBranding, {
  onFocus: false,
  paths: ['/api/admin/settings/branding'],
})
// Couleurs de grade changées dans Direction (affichage daltonien).
useLiveRefresh(loadGradeColors, {
  onFocus: false,
  whileTyping: true,
  paths: ['/api/direction/grades'],
})
// Changement de jour à minuit : les pages se mettent à jour (cf. useToday).
useToday()

// Aperçu des liens partagés (SEO) : l'image de fond réglée dans Paramètres.
// Les robots veulent une adresse absolue.
const requestOrigin = useRequestURL().origin
const seoImage = computed(
  () => new URL(branding.value.background_url, requestOrigin).href,
)
const siteTitle = computed(() => `Dispatch • ${branding.value.name}`)
useSeoMeta({
  ogTitle: siteTitle,
  ogSiteName: siteTitle,
  twitterTitle: siteTitle,
  ogImage: seoImage,
  twitterImage: seoImage,
})

useHead({
  // « Administration » → « Administration • <nom du site> ».
  titleTemplate: computed(() => `%s • ${branding.value.name}`),
  htmlAttrs: {
    // Image de fond réglée dans Administration › Paramètres (cf. main.css).
    style: computed(
      () => `--bces-background-image: url("${branding.value.background_url}")`,
    ),
  },
  link: [
    // Le logo sert aussi de favicon.
    { key: 'bces-favicon', rel: 'icon', href: computed(() => branding.value.logo_url) },
    // Application ajoutée à l'écran d'accueil : nom et icône (Android via le
    // manifeste, iOS via apple-touch-icon).
    { key: 'bces-manifest', rel: 'manifest', href: '/manifest.webmanifest' },
    {
      key: 'bces-touch-icon',
      rel: 'apple-touch-icon',
      sizes: '180x180',
      href: computed(() => appIconUrl(180, branding.value.logo_url)),
    },
  ],
  meta: [
    {
      key: 'bces-app-name',
      name: 'application-name',
      content: computed(() => branding.value.name),
    },
    {
      key: 'bces-apple-title',
      name: 'apple-mobile-web-app-title',
      content: computed(() => branding.value.name),
    },
    { key: 'bces-apple-capable', name: 'apple-mobile-web-app-capable', content: 'yes' },
    { key: 'bces-mobile-capable', name: 'mobile-web-app-capable', content: 'yes' },
    {
      key: 'bces-apple-status',
      name: 'apple-mobile-web-app-status-bar-style',
      content: 'black',
    },
  ],
  script: [
    {
      key: 'bces-appearance',
      innerHTML: APPEARANCE_BOOT_SCRIPT,
      tagPriority: 'critical',
    },
  ],
})

/** Presets d'apparence du compte connecté (navigateur seulement, cf. useAppearance). */
async function loadAppearance() {
  try {
    const me = await $fetch<{ id: number }>('/api/me', {
      credentials: 'include',
    })
    appearance.loadForUser(me.id)
    await loadGradeColors()
  } catch {
    // Pas de session : l'écran de connexion n'utilise pas les couleurs du Dispatch.
  }
}
const revision = useState('realtime-data-revision', () => 0)
const { agendaEvents, agendaLoaded } = useRealtimeData()
/** Seule connexion WebSocket de l'onglet : les pages s'y abonnent (useRealtimeBus). */
const realtimeConnected = useRealtimeConnected()
let socket: WebSocket | null = null
let reconnect: ReturnType<typeof setTimeout> | undefined
let ping: ReturnType<typeof setInterval> | undefined
let attempt = 0
let alive = true
let connecting = false
/** Déjà connecté une fois : une reconnexion peut avoir manqué des messages. */
let everConnected = false

function clearSocket() {
  if (reconnect) clearTimeout(reconnect)
  if (ping) clearInterval(ping)
  reconnect = undefined
  ping = undefined
  if (socket) {
    socket.onclose = null
    socket.close()
    socket = null
  }
  realtimeConnected.value = false
}

async function connect() {
  if (!import.meta.client || !alive || socket || connecting) return
  connecting = true
  // Pas de session (écran de connexion) : pas de WebSocket. Le ticket, valable
  // une minute, évite de mettre le jeton de session dans l'URL du WebSocket.
  let ticket: string
  try {
    ;({ ticket } = await $fetch<{ ticket: string }>('/api/auth/ws-ticket', {
      credentials: 'include',
    }))
  } catch {
    connecting = false
    return
  }
  const apiUrl = new URL(
    String(config.public.apiBase || window.location.origin),
    window.location.origin,
  )
  apiUrl.protocol = apiUrl.protocol === 'https:' ? 'wss:' : 'ws:'
  apiUrl.pathname = '/ws/dispatch'
  apiUrl.search = ''
  apiUrl.searchParams.set('ticket', ticket)
  try {
    socket = new WebSocket(apiUrl.toString())
  } catch {
    connecting = false
    return
  }
  socket.onopen = () => {
    connecting = false
    attempt = 0
    realtimeConnected.value = true
    // Après une coupure, les pages se remettent à jour (cf. useLiveRefresh).
    if (everConnected) revision.value += 1
    everConnected = true
    ping = setInterval(
      () => socket?.readyState === WebSocket.OPEN && socket.send('ping'),
      25_000,
    )
  }
  socket.onmessage = (event) => {
    try {
      const message = JSON.parse(event.data) as {
        type?: string
        data?: unknown
      }
      if (message.type === 'account_revoked') {
        void handleAccountRevoked()
        return
      }
      // Changement précis : chaque page décide (useLiveRefresh, via le bus).
      // « * » ou sans chemin (tâche de fond) : tout le monde recharge.
      if (message.type === 'data_changed') {
        const path = (message as { path?: unknown }).path
        if (typeof path !== 'string' || path === '*') revision.value += 1
      }
      if (message.type === 'agenda_events' && Array.isArray(message.data)) {
        agendaEvents.value = message.data
        agendaLoaded.value = true
      }
      if (message.type) emitRealtimeMessage(message)
    } catch {
      /* Ignore malformed messages. */
    }
  }
  socket.onclose = () => {
    connecting = false
    socket = null
    realtimeConnected.value = false
    if (ping) clearInterval(ping)
    ping = undefined
    if (alive) {
      const delay = Math.min(1000 * 2 ** attempt++, 30_000)
      reconnect = setTimeout(() => void connect(), delay)
    }
  }
}

async function handleAccountRevoked() {
  alive = false
  clearSocket()
  appearance.clear()
  toast.warning('Ton compte a été désactivé ou supprimé. Tu as été déconnecté.')
  try {
    await $fetch('/api/auth/logout', {
      method: 'POST',
      credentials: 'include',
    })
  } catch {
    // La session est déjà refusée côté serveur, même si le cookie ne peut pas être effacé.
  }
  await navigateTo('/', { replace: true })
}

/**
 * Téléphone tourné, fenêtre redimensionnée : petit écran → « En service »,
 * retour en grand écran → Dispatch (cf. access.global).
 */
let smallScreen: MediaQueryList | undefined
function onSmallScreen() {
  if (!smallScreen) return
  if (!smallScreen.matches) {
    if (route.path === SMALL_SCREEN_HOME) void navigateTo('/dispatch', { replace: true })
    return
  }
  // Pages de l'application seulement : connexion, attente, profil restent en place.
  if (!anyScreen.value && route.meta.layout === 'dispatch')
    void navigateTo(SMALL_SCREEN_HOME, { replace: true })
}

onMounted(() => {
  void connect()
  void loadAppearance()
  smallScreen = window.matchMedia(SMALL_SCREEN_QUERY)
  smallScreen.addEventListener('change', onSmallScreen)
  // Page du serveur pas faite pour cet écran : on change une fois l'hydratation finie.
  onNuxtReady(onSmallScreen)
})
watch(
  () => route.fullPath,
  () => {
    if (!socket) void connect()
  },
)
onBeforeUnmount(() => {
  smallScreen?.removeEventListener('change', onSmallScreen)
  alive = false
  clearSocket()
})
</script>

<template>
  <div>
    <NuxtRouteAnnouncer />
    <!-- Connexion, « En service », Agenda et doc de l'API restent utilisables sur téléphone. -->
    <div class="app-shell" :class="{ 'app-shell--any-screen': anyScreen }">
      <NuxtLayout>
        <!-- Visite guidée : la page se recharge au début et à la fin (exemples ajoutés puis retirés). -->
        <NuxtPage :page-key="(page) => `${page.path}:${tutorialEpoch}`" />
      </NuxtLayout>
      <ToastStack />
    </div>
    <SmallScreenNotice v-if="!anyScreen" />
  </div>
</template>

<style>
/* Téléphone, tablette à la verticale, fenêtre étroite : rien n'est
   utilisable, connexion comprise (cf. SmallScreenNotice). */
@media (max-width: 1023px), (orientation: portrait) and (pointer: coarse) {
  .app-shell:not(.app-shell--any-screen) {
    display: none;
  }
  /* Pages du téléphone : pas de barre latérale, mais des onglets en bas
     (cf. MobileTabBar). */
  .app-shell.app-shell--any-screen .sidebar {
    display: none;
  }
}
</style>
