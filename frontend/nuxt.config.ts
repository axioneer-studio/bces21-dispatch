// https://nuxt.com/docs/api/configuration/nuxt-config
import tailwindcss from '@tailwindcss/vite'
import { readFileSync } from 'node:fs'

declare const process: { env: Record<string, string | undefined> }

const publicApiBase = process.env.NUXT_PUBLIC_API_BASE || 'http://localhost:8000'
const apiProxyBase = (
  process.env.API_INTERNAL_BASE ||
  process.env.NUXT_PUBLIC_API_BASE ||
  'http://localhost:8000'
).replace(/\/$/, '')
const frontendPackage = JSON.parse(
  readFileSync(new URL('./package.json', import.meta.url), 'utf8'),
) as { version: string }

export default defineNuxtConfig({
  compatibilityDate: '2025-07-15',
  devtools: { enabled: true },

  modules: ['@nuxt/ui', '@nuxt/icon', '@pinia/nuxt', '@vueuse/nuxt', '@nuxt/eslint'],

  icon: {
    localApiEndpoint: '/_nuxt_icon',
  },

  // Inter et Cascadia Code viennent de Google. Les autres services sont coupés :
  // une panne chez l'un d'eux suffisait à faire échouer la construction.
  fonts: {
    providers: {
      adobe: false,
      bunny: false,
      fontshare: false,
      fontsource: false,
      googleicons: false,
      npm: false,
    },
  },

  css: ['~/assets/css/main.css', '~/assets/css/dispatch.css'],

  vite: {
    plugins: [tailwindcss()],
  },

  app: {
    head: {
      // Titre « <page> • <nom du site> » : titleTemplate dans app.vue.
      title: 'Dispatch',
      htmlAttrs: { lang: 'fr', class: 'dark' },
      bodyAttrs: { class: 'dark-body' },
      meta: [
        { charset: 'utf-8' },
        // viewport-fit=cover : l'appli installée occupe tout l'écran, les bords
        // (encoche, barre du bas) sont gérés avec env(safe-area-inset-*).
        {
          name: 'viewport',
          content: 'width=device-width, initial-scale=1, viewport-fit=cover',
        },
        { name: 'color-scheme', content: 'dark' },
        // Appli installée : barre d'état sombre comme l'en-tête ; navigateur : vert.
        { name: 'theme-color', media: '(display-mode: standalone)', content: '#0f1216' },
        { name: 'theme-color', content: '#46996D' },
        {
          name: 'description',
          content:
            "Dispatch BCES - Plateforme web tout-en-un dédiée à la gestion opérationnelle des services de secours, centralisant les interventions, les équipes, les effectifs, les véhicules, les ressources et l'ensemble des opérations quotidiennes au sein d'une interface unique.",
        },
        // Open Graph
        {
          property: 'og:description',
          content:
            "Dispatch BCES - Plateforme web tout-en-un dédiée à la gestion opérationnelle des services de secours, centralisant les interventions, les équipes, les effectifs, les véhicules, les ressources et l'ensemble des opérations quotidiennes au sein d'une interface unique.",
        },
        { property: 'og:type', content: 'website' },
        { property: 'og:url', content: 'https://bces.axioneer.com' },
        // og:title, og:site_name, twitter:title, og:image, twitter:image : app.vue
        // (nom et image de fond réglés dans Administration › Paramètres).
        // Twitter
        { name: 'twitter:card', content: 'summary_large_image' },
        {
          name: 'twitter:description',
          content:
            "Dispatch BCES - Plateforme web tout-en-un dédiée à la gestion opérationnelle des services de secours, centralisant les interventions, les équipes, les effectifs, les véhicules, les ressources et l'ensemble des opérations quotidiennes au sein d'une interface unique.",
        },
        // Facebook
        { property: 'fb:app_id', content: '' },
      ],
      // Favicon : le logo du site, ajouté par app.vue (réglable dans Paramètres).
    },
  },

  ui: {
    colorMode: false,
  },
  devServer: {
    host: 'localhost',
  },
  nitro: {
    compressPublicAssets: true,
    routeRules: {
      '/api/**': {
        proxy: apiProxyBase + '/api/**',
      },
      '/ws/**': {
        proxy: apiProxyBase + '/ws/**',
      },
    },
  },

  runtimeConfig: {
    /** Journal des requêtes : NUXT_REQUEST_LOG=false le coupe, =all ajoute /_nuxt. */
    requestLog: 'true',
    /** Adresse de l'API pour le serveur Nuxt (NUXT_API_SERVER_BASE) ; vide : apiBase. */
    apiServerBase: '',
    public: {
      appVersion: frontendPackage.version,
      apiBase: publicApiBase,
      discordAuthUrl: process.env.NUXT_PUBLIC_DISCORD_AUTH_URL || '/api/auth/discord/url',
      timezone: process.env.NUXT_PUBLIC_TIMEZONE || 'Europe/Paris',
    },
  },
})
