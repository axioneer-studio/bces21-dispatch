/**
 * Une seule connexion WebSocket par onglet : celle d'app.vue. Elle transmet
 * ici chaque message reçu, et les pages (le Dispatch par exemple) s'y
 * abonnent au lieu d'ouvrir leur propre connexion.
 */

export interface RealtimeMessage {
  type: string;
  data?: unknown;
}

type Listener = (message: RealtimeMessage) => void;

const listeners = new Set<Listener>();

/** Appelé par app.vue pour chaque message du serveur. */
export function emitRealtimeMessage(message: RealtimeMessage) {
  for (const listener of listeners) {
    try {
      listener(message);
    } catch {
      /* Un abonné en erreur ne doit pas priver les autres du message. */
    }
  }
}

/** S'abonne aux messages ; renvoie de quoi se désabonner. */
export function onRealtimeMessage(listener: Listener): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** Connexion temps réel ouverte (tenu à jour par app.vue). */
export function useRealtimeConnected() {
  return useState<boolean>("realtime-connected", () => false);
}
