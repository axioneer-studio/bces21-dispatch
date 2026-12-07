<script setup lang="ts">
import { APPEARANCE_BOOT_SCRIPT } from "~/utils/appearance";

const config = useRuntimeConfig();
const route = useRoute();
const toast = useAppToast();
const appearance = useAppearance();

const { branding, load: loadBranding } = useBranding();
await callOnce("branding", loadBranding);

// Aperçu des liens partagés (SEO) : l'image de fond réglée dans Paramètres.
// Les robots veulent une adresse absolue.
const requestOrigin = useRequestURL().origin;
const seoImage = computed(
  () => new URL(branding.value.background_url, requestOrigin).href,
);
const siteTitle = computed(() => `Dispatch • ${branding.value.name}`);
useSeoMeta({
  ogTitle: siteTitle,
  ogSiteName: siteTitle,
  twitterTitle: siteTitle,
  ogImage: seoImage,
  twitterImage: seoImage,
});

useHead({
  // « Administration » → « Administration • <nom du site> ».
  titleTemplate: computed(() => `%s • ${branding.value.name}`),
  htmlAttrs: {
    // Image de fond réglée dans Administration › Paramètres (cf. main.css).
    style: computed(
      () =>
        `--bces-background-image: url("${branding.value.background_url}")`,
    ),
  },
  link: [
    // Le logo sert aussi de favicon.
    { key: "bces-favicon", rel: "icon", href: computed(() => branding.value.logo_url) },
  ],
  script: [
    {
      key: "bces-appearance",
      innerHTML: APPEARANCE_BOOT_SCRIPT,
      tagPriority: "critical",
    },
  ],
});

/** Presets d'apparence du compte connecté (navigateur seulement, cf. useAppearance). */
async function loadAppearance() {
  try {
    const me = await $fetch<{ id: number }>("/api/me", {
      credentials: "include",
    });
    appearance.loadForUser(me.id);
  } catch {
    // Pas de session : l'écran de connexion n'utilise pas les couleurs du Dispatch.
  }
}
const revision = useState("realtime-data-revision", () => 0);
const { agendaEvents, agendaLoaded } = useRealtimeData();
let socket: WebSocket | null = null;
let reconnect: ReturnType<typeof setTimeout> | undefined;
let ping: ReturnType<typeof setInterval> | undefined;
let attempt = 0;
let alive = true;
let connecting = false;

function clearSocket() {
  if (reconnect) clearTimeout(reconnect);
  if (ping) clearInterval(ping);
  reconnect = undefined;
  ping = undefined;
  if (socket) {
    socket.onclose = null;
    socket.close();
    socket = null;
  }
}

async function connect() {
  if (!import.meta.client || !alive || socket || connecting) return;
  connecting = true;
  // Avoid connecting on the login screen; the WS authenticates from the session cookie.
  try {
    await $fetch("/api/me", { credentials: "include" });
  } catch {
    connecting = false;
    return;
  }
  const apiUrl = new URL(
    String(config.public.apiBase || window.location.origin),
    window.location.origin,
  );
  apiUrl.protocol = apiUrl.protocol === "https:" ? "wss:" : "ws:";
  apiUrl.pathname = "/ws/dispatch";
  apiUrl.search = "";
  const routeToken =
    typeof route.query.token === "string" ? route.query.token : "";
  if (routeToken) apiUrl.searchParams.set("token", routeToken);
  try {
    socket = new WebSocket(apiUrl.toString());
  } catch {
    connecting = false;
    return;
  }
  socket.onopen = () => {
    connecting = false;
    attempt = 0;
    ping = setInterval(
      () => socket?.readyState === WebSocket.OPEN && socket.send("ping"),
      25_000,
    );
  };
  socket.onmessage = (event) => {
    try {
      const message = JSON.parse(event.data) as {
        type?: string;
        data?: unknown;
      };
      if (message.type === "account_revoked") {
        void handleAccountRevoked();
        return;
      }
      if (message.type === "data_changed") revision.value += 1;
      if (message.type === "agenda_events" && Array.isArray(message.data)) {
        agendaEvents.value = message.data;
        agendaLoaded.value = true;
      }
    } catch {
      /* Ignore malformed messages. */
    }
  };
  socket.onclose = () => {
    connecting = false;
    socket = null;
    if (ping) clearInterval(ping);
    ping = undefined;
    if (alive) {
      const delay = Math.min(1000 * 2 ** attempt++, 30_000);
      reconnect = setTimeout(() => void connect(), delay);
    }
  };
}

async function handleAccountRevoked() {
  alive = false;
  clearSocket();
  appearance.clear();
  toast.warning(
    "Ton compte a été désactivé ou supprimé. Tu as été déconnecté.",
  );
  try {
    await $fetch("/api/auth/logout", {
      method: "POST",
      credentials: "include",
    });
  } catch {
    // La session est déjà refusée côté serveur, même si le cookie ne peut pas être effacé.
  }
  await navigateTo("/", { replace: true });
}

onMounted(() => {
  void connect();
  void loadAppearance();
});
watch(
  () => route.fullPath,
  () => {
    if (!socket) void connect();
  },
);
onBeforeUnmount(() => {
  alive = false;
  clearSocket();
});
</script>

<template>
  <div>
    <NuxtRouteAnnouncer />
    <NuxtLayout>
      <NuxtPage />
    </NuxtLayout>
    <ToastStack />
  </div>
</template>
