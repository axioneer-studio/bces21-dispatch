/**
 * Envoie chaque changement de page au serveur Nuxt, qui l'écrit dans son
 * journal (`NAV /dispatch → /agenda`). Le premier chargement n'est pas envoyé :
 * le serveur a déjà journalisé la requête de la page. Chemins seuls, sans query.
 */
export default defineNuxtPlugin(() => {
  const router = useRouter();
  router.afterEach((to, from, failure) => {
    if (failure || !from.matched.length || to.path === from.path) return;
    const body = JSON.stringify({ from: from.path, to: to.path });
    try {
      const queued = navigator.sendBeacon(
        "/_log/navigation",
        new Blob([body], { type: "application/json" }),
      );
      if (queued) return;
    } catch {
      // Fall through to fetch below.
    }
    void fetch("/_log/navigation", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body,
      credentials: "same-origin",
      keepalive: true,
    }).catch(() => {
      // Journal seulement : un échec d'envoi ne doit rien gêner.
    });
  });
});
