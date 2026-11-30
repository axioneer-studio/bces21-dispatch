/**
 * Déconnexion : le serveur révoque le jeton de session et efface le cookie,
 * puis la page se recharge entièrement sur la connexion Discord. Le rechargement
 * vide les données en cache et ferme le WebSocket ouvert avec l'ancien jeton.
 */
export function useLogout() {
  const toast = useAppToast();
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
    reloadNuxtApp({ path: "/", force: true });
  }

  return { logout, loggingOut };
}
