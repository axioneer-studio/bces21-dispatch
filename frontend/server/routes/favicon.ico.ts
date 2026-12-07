import { sendRedirect } from "h3";

/** Le favicon est le logo du site, réglé dans Administration › Paramètres
 *  (sinon le logo par défaut de public/assets/img/). */
export default defineEventHandler(async (event) => {
  let logoUrl = "/assets/img/logo.png";
  try {
    const branding = await $fetch<{ logo_url: string }>("/api/branding");
    if (branding.logo_url) logoUrl = branding.logo_url;
  } catch {
    // API injoignable : le logo par défaut.
  }
  return sendRedirect(event, logoUrl, 302);
});
