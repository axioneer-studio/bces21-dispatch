/** Choix d'un SelectMenu à partir d'une liste d'éléments nommés. */
export function namedOptions(items: readonly { id: number; name: string }[]) {
  return items.map((item) => ({ value: String(item.id), label: item.name }))
}
