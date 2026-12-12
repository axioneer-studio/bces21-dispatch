/** Ligne du journal du serveur Nuxt : `2026-12-12T03:34:12.899Z INFO  message`. */
export function logLine(level: "INFO" | "WARN" | "ERROR", message: string) {
  return `${new Date().toISOString()} ${level.padEnd(5)} ${message}`;
}

/** Chemin sans query : rien de sensible (`?code=…`, jetons) dans le journal. */
export function logPath(path: string) {
  return path.split("?")[0] || "/";
}
