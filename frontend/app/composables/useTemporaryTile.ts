import type { Agent } from "~/utils/agent";

/**
 * Formulaire d'une tuile temporaire (TemporaryTileDialog, un seul dans le
 * layout) : le « + » de « Hors service BCES » l'ouvre vide, le double-clic sur
 * une tuile temporaire l'ouvre sur elle.
 */
export function useTemporaryTile() {
  const visible = useState<boolean>("temporary-tile-visible", () => false);
  const agent = useState<Agent | null>("temporary-tile-agent", () => null);

  function create() {
    agent.value = null;
    visible.value = true;
  }

  function edit(target: Agent) {
    agent.value = target;
    visible.value = true;
  }

  function close() {
    visible.value = false;
    agent.value = null;
  }

  return { visible, agent, create, edit, close };
}
