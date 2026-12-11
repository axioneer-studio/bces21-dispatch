import { TUTORIALS } from "~/utils/tutorials";
import type { Tutorial, TutorialStep } from "~/utils/tutorials/types";

const DONE_KEY = "bces:tutorials-done";

interface TutorialRun {
  id: string;
  /** Étapes retenues pour ce compte (celles de pages qu'il n'a pas sont ôtées). */
  steps: TutorialStep[];
  index: number;
}

/**
 * Visite guidée en cours (TutorialOverlay, un seul dans le layout) et
 * tutoriels déjà terminés. Tout reste dans ce navigateur.
 */
export function useTutorial() {
  const run = useState<TutorialRun | null>("tutorial-run", () => null);
  const done = useState<string[]>("tutorial-done", () => []);
  /** Page d'où la visite a été lancée : on y revient à la fin. */
  const origin = useState<string | null>("tutorial-origin", () => null);
  /** Change à chaque début et fin de visite : la page affichée se recharge (app.vue). */
  const epoch = useState("tutorial-epoch", () => 0);
  const router = useRouter();

  /** Recharge la page et ses données : avec les exemples pendant la visite, sans après. */
  async function reloadPage() {
    // Sans ça, la page recréée reprendrait les données déjà chargées (cache de useAsyncData).
    clearNuxtData();
    epoch.value += 1;
    await nextTick();
    await refreshNuxtData();
  }

  const tutorial = computed<Tutorial | null>(
    () => TUTORIALS.find((item) => item.id === run.value?.id) ?? null,
  );
  const step = computed<TutorialStep | null>(
    () => run.value?.steps[run.value.index] ?? null,
  );

  function loadDone() {
    if (!import.meta.client) return;
    try {
      const saved = JSON.parse(localStorage.getItem(DONE_KEY) ?? "[]");
      done.value = Array.isArray(saved)
        ? saved.filter((id): id is string => typeof id === "string")
        : [];
    } catch {
      done.value = [];
    }
  }

  function markDone(id: string) {
    if (done.value.includes(id)) return;
    done.value = [...done.value, id];
    if (import.meta.client) localStorage.setItem(DONE_KEY, JSON.stringify(done.value));
  }

  /** Lance un tutoriel ; `canSee` écarte les étapes des pages inaccessibles. */
  function start(id: string, canSee: (page: string) => boolean) {
    const found = TUTORIALS.find((item) => item.id === id);
    if (!found) return;
    const steps = found.steps.filter((item) => !item.requires || canSee(item.requires));
    if (!steps.length) return;
    origin.value = router.currentRoute.value.fullPath;
    run.value = { id, steps, index: 0 };
    void reloadPage();
  }

  /** Fin de visite : retour à la page de départ, rechargée sans les exemples. */
  async function end() {
    run.value = null;
    const back = origin.value;
    origin.value = null;
    // Une navigation de la dernière étape peut encore être en cours et l'emporter :
    // on réessaie quelques fois.
    for (let attempt = 0; back && attempt < 3; attempt += 1) {
      if (router.currentRoute.value.fullPath === back) break;
      try {
        await router.push(back);
      } catch {
        // Navigation refusée : on reste sur la page de la dernière étape.
      }
      await new Promise((resolve) => setTimeout(resolve, 200));
    }
    await reloadPage();
  }

  function go(index: number) {
    if (!run.value) return;
    run.value = {
      ...run.value,
      index: Math.max(0, Math.min(index, run.value.steps.length - 1)),
    };
  }

  function next() {
    if (!run.value) return;
    if (run.value.index >= run.value.steps.length - 1) finish();
    else go(run.value.index + 1);
  }

  function previous() {
    if (run.value) go(run.value.index - 1);
  }

  function finish() {
    if (!run.value) return;
    markDone(run.value.id);
    void end();
  }

  function stop() {
    if (run.value) void end();
  }

  return { run, tutorial, step, done, loadDone, start, next, previous, finish, stop };
}
