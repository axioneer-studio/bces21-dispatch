import { appIconUrl } from '../../app/utils/appIcon'

/**
 * Manifeste de l'application : nom et icônes quand on l'ajoute à l'écran
 * d'accueil d'un téléphone. Nom et logo réglés dans Administration › Paramètres.
 */
export default defineEventHandler(async (event) => {
  let name = 'BCES'
  let logoUrl = '/assets/img/logo.png'
  try {
    const branding = await $fetch<{ name: string; logo_url: string }>('/api/branding')
    if (branding.name) name = branding.name
    if (branding.logo_url) logoUrl = branding.logo_url
  } catch {
    // API injoignable : nom et logo par défaut.
  }
  setResponseHeaders(event, {
    'content-type': 'application/manifest+json; charset=utf-8',
    'cache-control': 'no-cache',
  })
  const icons = [192, 512].flatMap((size) => [
    {
      src: appIconUrl(size, logoUrl),
      sizes: `${size}x${size}`,
      type: 'image/png',
      purpose: 'any',
    },
    {
      src: appIconUrl(size, logoUrl),
      sizes: `${size}x${size}`,
      type: 'image/png',
      purpose: 'maskable',
    },
  ])
  return {
    id: '/',
    name: `Dispatch • ${name}`,
    short_name: name,
    description: 'Dispatch BCES : interventions, équipes, effectifs et véhicules.',
    lang: 'fr',
    start_url: '/',
    scope: '/',
    display: 'standalone',
    background_color: '#0f1216',
    theme_color: '#46996D',
    icons,
  }
})
