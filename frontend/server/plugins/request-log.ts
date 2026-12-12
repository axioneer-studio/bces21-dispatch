/**
 * Journal du serveur Nuxt : par défaut, en production (`npm run preview`,
 * Docker), il n'écrit que « Listening on… ». Ici :
 * - une ligne par requête : pages, et /api et /ws relayés au backend
 *   (méthode, chemin, statut, durée) ;
 * - les erreurs serveur (5xx) avec leur détail ; une 4xx reste une ligne ;
 * - la navigation dans l'app (`NAV`), envoyée par le navigateur
 *   (app/plugins/navigation-log.client.ts → server/routes/_log/navigation.post.ts).
 * Chemins sans query, pour ne rien écrire de sensible.
 *
 * Les fichiers /_nuxt et statiques ne sont pas journalisés (identiques pour
 * tous, très nombreux) sauf avec NUXT_REQUEST_LOG=all.
 * NUXT_REQUEST_LOG=false coupe les lignes de requête (les erreurs restent).
 */
import type { H3Event } from "h3";

// /_nuxt couvre aussi /_nuxt_icon (icônes) et /__nuxt.
const ASSET_PREFIXES = ["/_nuxt", "/__nuxt", "/_ipx/"];
/** Refus courants (non connecté, interdit, introuvable) : en INFO, comme le backend. */
const ROUTINE_REFUSALS = new Set([401, 403, 404]);
/** Navigation envoyée par le navigateur : déjà sa propre ligne « NAV ». */
const NAVIGATION_LOG = "/_log/navigation";
const STATIC_FILE =
  /\.(?:js|mjs|css|map|png|jpe?g|gif|svg|webp|ico|woff2?|ttf|txt|json)$/i;

const startedAt = new WeakMap<H3Event, number>();

function isAsset(path: string) {
  return (
    ASSET_PREFIXES.some((prefix) => path.startsWith(prefix)) ||
    STATIC_FILE.test(path)
  );
}

export default defineNitroPlugin((nitroApp) => {
  const mode = String(useRuntimeConfig().requestLog);
  const enabled = mode !== "false";
  const withAssets = mode === "all";

  nitroApp.hooks.hook("request", (event) => {
    if (event.path === NAVIGATION_LOG) return;
    if (enabled && (withAssets || !isAsset(event.path)))
      startedAt.set(event, Date.now());
  });

  /** Écrit la ligne de la requête, une seule fois. */
  const logRequest = (event: H3Event, status: number) => {
    const start = startedAt.get(event);
    if (start === undefined) return;
    startedAt.delete(event);
    const message = `${event.method} ${logPath(event.path)} ${status} ${Date.now() - start}ms`;
    if (status >= 500) console.error(logLine("ERROR", message));
    else if (status >= 400 && !ROUTINE_REFUSALS.has(status))
      console.warn(logLine("WARN", message));
    else console.log(logLine("INFO", message));
  };

  nitroApp.hooks.hook("afterResponse", (event) => {
    logRequest(event, getResponseStatus(event));
  });

  // Une erreur 4xx (page ou fichier introuvable…) n'est qu'une ligne de
  // requête ; le détail (pile) est réservé aux vraies erreurs serveur.
  nitroApp.hooks.hook("error", (error, { event }) => {
    const status =
      (error as { statusCode?: number }).statusCode ??
      (event ? getResponseStatus(event) : 500);
    if (event && status < 500) {
      logRequest(event, status);
      return;
    }
    if (event) logRequest(event, status);
    const where = event
      ? `${event.method} ${logPath(event.path)}`
      : "hors requête";
    console.error(logLine("ERROR", `erreur serveur (${where}) :`), error);
  });
});
