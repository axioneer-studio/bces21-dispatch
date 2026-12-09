/**
 * Adresse d'une icône de l'application installée (générée par l'API à partir du
 * logo). Le nom du fichier du logo sert de version : un nouveau logo change
 * l'adresse, les téléphones ne gardent pas l'ancienne icône.
 */
export function appIconUrl(size: number, logoUrl: string) {
  const version = logoUrl.split("/").pop() ?? "";
  return `/api/branding/icon/${size}.png?v=${encodeURIComponent(version)}`;
}
