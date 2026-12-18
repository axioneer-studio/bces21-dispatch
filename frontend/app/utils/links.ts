/** Nom du site d'une adresse web, sans « www. ». */
export function linkHost(url: string) {
  try {
    return new URL(url).host.replace(/^www\./, '')
  } catch {
    return url
  }
}
