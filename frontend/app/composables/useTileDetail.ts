/**
 * Fenêtre « Détail » d'une tuile (TileDetailDialog, une seule dans le layout) :
 * un double-clic sur n'importe quelle tuile l'ouvre sur son employé.
 */
export function useTileDetail() {
  const employeeId = useState<number | null>("tile-detail-employee", () => null);
  const slotKind = useState<string | null>("tile-detail-slot-kind", () => null);

  function open(id: number, kind: string | null = null) {
    employeeId.value = id;
    slotKind.value = kind;
  }

  function close() {
    employeeId.value = null;
    slotKind.value = null;
  }

  return { employeeId, slotKind, open, close };
}
