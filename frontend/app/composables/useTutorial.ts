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
    if (steps.length) run.value = { id, steps, index: 0 };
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
    if (run.value) markDone(run.value.id);
    run.value = null;
  }

  function stop() {
    run.value = null;
  }

  return { run, tutorial, step, done, loadDone, start, next, previous, finish, stop };
}
