/**
 * Déconnexion : le serveur révoque le jeton de session et efface le cookie,
 * puis la page se recharge entièrement sur la connexion Discord. Le rechargement
 * vide les données en cache et ferme le WebSocket ouvert avec l'ancien jeton.
 * L'apparence du compte n'est plus appliquée au prochain chargement ; ses
 * presets restent dans le navigateur pour sa prochaine connexion.
 */
export function useLogout() {
  const toast = useAppToast();
  const appearance = useAppearance();
  const loggingOut = ref(false);

  async function logout() {
    if (loggingOut.value) return;
    loggingOut.value = true;
    try {
      await $fetch("/api/auth/logout", {
        method: "POST",
        credentials: "include",
      });
    } catch {
      toast.error("Déconnexion impossible, réessayez.");
      loggingOut.value = false;
      return;
    }
    appearance.clear();
    reloadNuxtApp({ path: "/", force: true });
  }

  return { logout, loggingOut };
}
