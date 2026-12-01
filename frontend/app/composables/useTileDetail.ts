/**
 * Fenêtre « Détail » d'une tuile (TileDetailDialog, une seule dans le layout) :
 * un double-clic sur n'importe quelle tuile l'ouvre sur son employé.
 */
export function useTileDetail() {
  const employeeId = useState<number | null>("tile-detail-employee", () => null);

  function open(id: number) {
    employeeId.value = id;
  }

  function close() {
    employeeId.value = null;
  }

  return { employeeId, open, close };
}
