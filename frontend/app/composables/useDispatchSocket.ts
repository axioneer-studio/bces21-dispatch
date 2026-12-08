import type { DispatchSnapshot } from "./useDispatchStore";
import {
  onRealtimeMessage,
  useRealtimeConnected,
} from "./useRealtimeBus";

/**
 * Le Dispatch suit la connexion temps réel commune (app.vue) au lieu d'ouvrir
 * la sienne : un seul WebSocket par onglet, donc deux fois moins d'envois
 * pour le serveur. À chaque (re)connexion, le serveur renvoie l'état complet.
 */
export const useDispatchSocket = (
  onEmployeesChanged?: () => void | Promise<void>,
) => {
  const { applySnapshot, applyResetSnapshot, setConnected } =
    useDispatchStore();
  const realtimeConnected = useRealtimeConnected();

  let unsubscribe: (() => void) | null = null;
  let stopWatch: (() => void) | null = null;

  function connect() {
    if (!import.meta.client || unsubscribe) return;
    unsubscribe = onRealtimeMessage((message) => {
      if (message.type === "snapshot" && message.data) {
        applySnapshot(message.data as DispatchSnapshot);
      } else if (message.type === "assignments_reset" && message.data) {
        applyResetSnapshot(message.data as DispatchSnapshot);
      } else if (message.type === "employees_changed") {
        void onEmployeesChanged?.();
      }
    });
    stopWatch = watch(realtimeConnected, (value) => setConnected(value), {
      immediate: true,
    });
  }

  function disconnect() {
    unsubscribe?.();
    unsubscribe = null;
    stopWatch?.();
    stopWatch = null;
  }

  return { connect, disconnect };
};
