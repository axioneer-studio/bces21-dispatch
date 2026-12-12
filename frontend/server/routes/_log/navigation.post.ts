/**
 * Navigation dans l'app : le changement de page se fait dans le navigateur
 * (sans requête de page), qui l'envoie ici pour qu'il figure dans le journal.
 * Chemins seuls (sans query), bornés en longueur ; jamais d'erreur renvoyée.
 */
const MAX_PATH = 200;

function cleanPath(value: unknown) {
  if (typeof value !== "string" || !value.startsWith("/")) return null;
  return logPath(value).slice(0, MAX_PATH);
}

export default defineEventHandler(async (event) => {
  setResponseStatus(event, 204);
  if (String(useRuntimeConfig().requestLog) === "false") return null;
  const body = await readBody(event).catch(() => null);
  const from = cleanPath(body?.from);
  const to = cleanPath(body?.to);
  if (!to) return null;
  console.log(logLine("INFO", `NAV ${from ?? "?"} → ${to}`));
  return null;
});
