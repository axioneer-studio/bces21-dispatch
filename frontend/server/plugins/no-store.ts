/**
 * Les pages rendues par le serveur contiennent les données du compte connecté
 * (nom, droits, tuile) : aucun proxy ou CDN ne doit les garder en cache pour
 * les servir à quelqu'un d'autre. Les fichiers /_nuxt (identiques pour tous)
 * ne passent pas par ici et restent en cache.
 */
export default defineNitroPlugin((nitroApp) => {
  nitroApp.hooks.hook("render:response", (response) => {
    response.headers = {
      ...response.headers,
      "cache-control": "private, no-store",
    };
  });
});
