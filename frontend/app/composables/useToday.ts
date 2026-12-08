import type { Ref } from "vue";
import { todayIso } from "~/utils/stock";

/**
 * Date du jour (AAAA-MM-JJ, fuseau du navigateur) qui change toute seule à
 * minuit : tout ce qui en dépend (« Aujourd'hui », « Périme demain », agenda
 * des 7 jours…) se met à jour sans F5.
 *
 * Au changement de jour, les pages rechargent aussi leurs données (les
 * listes « du jour » calculées par le serveur), comme après une modification.
 */
const CHECK_EVERY_MS = 30_000;

const today = ref(todayIso());
let started = false;
/** Pris pendant le setup : `useState` n'est pas disponible dans un minuteur. */
let revision: Ref<number> | null = null;

function check() {
  const current = todayIso();
  if (current === today.value) return;
  today.value = current;
  if (revision) revision.value += 1;
}

function start() {
  if (started || !import.meta.client) return;
  started = true;
  revision = useState<number>("realtime-data-revision", () => 0);
  check();
  // Minuit précis, puis une vérification régulière : un ordinateur en veille
  // retarde les minuteurs, et l'heure système peut changer.
  const msToMidnight = () => {
    const now = new Date();
    const next = new Date(now);
    next.setHours(24, 0, 1, 0);
    return next.getTime() - now.getTime();
  };
  const atMidnight = () => {
    check();
    setTimeout(atMidnight, msToMidnight());
  };
  setTimeout(atMidnight, msToMidnight());
  setInterval(check, CHECK_EVERY_MS);
  window.addEventListener("focus", check);
  document.addEventListener("visibilitychange", check);
}

export function useToday(): Readonly<Ref<string>> {
  // Côté serveur, le module vit des jours : on recalcule à chaque rendu.
  if (import.meta.server) return readonly(ref(todayIso()));
  start();
  return readonly(today);
}
