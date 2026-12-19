import {
  type H3Event,
  appendResponseHeader,
  getHeader,
  getQuery,
  sendRedirect,
  setResponseHeader,
} from 'h3'
import { $fetch } from 'ofetch'

interface ExchangeResponse {
  redirect?: string
  message?: string
  token?: string
}

/** Réponse « trop de requêtes » : Discord limite les connexions. */
const HTTP_TOO_MANY_REQUESTS = 429

/** Domaines du site : le cookie de session est partagé avec leurs sous-domaines. */
const COOKIE_DOMAINS = ['axioneer.com', 'bces-tools.com']

/**
 * Attribut Domain du cookie selon l'hôte demandé : un navigateur refuse un
 * cookie posé pour un autre domaine que le sien. Hôte inconnu : pas d'attribut,
 * le cookie reste limité à cet hôte.
 */
function cookieDomainAttr(host: string) {
  const hostname = host.toLowerCase().replace(/:\d+$/, '')
  const domain = COOKIE_DOMAINS.find((d) => hostname === d || hostname.endsWith(`.${d}`))
  return domain ? `; Domain=.${domain}` : ''
}

/** Redirection 302, avec les cookies à poser ou à effacer. */
function redirect(event: H3Event, location: string, cookies: string[] = []) {
  for (const cookie of cookies) appendResponseHeader(event, 'Set-Cookie', cookie)
  return sendRedirect(event, location, 302)
}

export default defineEventHandler(async (event) => {
  const query = getQuery(event)
  const code = query.code as string | undefined
  const state = query.state as string | undefined
  const error = query.error as string | undefined

  if (error) return redirect(event, `/?error=${encodeURIComponent(error)}`)
  if (!code || !state) return redirect(event, '/?error=missing_code')

  const config = useRuntimeConfig()
  // apiServerBase : dans Docker en développement, localhost est le conteneur Nuxt.
  const apiBase = String(
    config.apiServerBase || config.public.apiBase || 'http://localhost:8000',
  ).replace(/\/$/, '')

  // Transmet les cookies (dont le cookie d'état OAuth) au backend
  let data: ExchangeResponse | undefined
  try {
    const response = await $fetch.raw<ExchangeResponse>(
      `${apiBase}/api/auth/discord/exchange`,
      {
        method: 'POST',
        body: { code, state },
        headers: {
          cookie: getHeader(event, 'cookie') ?? '',
        },
      },
    )
    data = response._data
  } catch (err) {
    const fetchError = err as { statusCode?: number; status?: number }
    const errorCode =
      fetchError.statusCode === HTTP_TOO_MANY_REQUESTS ||
      fetchError.status === HTTP_TOO_MANY_REQUESTS
        ? 'discord_rate_limited'
        : 'discord_failed'
    return redirect(event, `/?error=${errorCode}`)
  }

  const redirectUrl = data?.redirect || '/dispatch'

  // Pose le cookie de session et redirige dans une seule réponse HTTP.
  // Sur localhost (dev), Domain=localhost permet au cookie d'être envoyé
  // aussi au backend (localhost:8000) depuis le frontend (localhost:3000).
  // En production, le domaine du site (.axioneer.com ou .bces-tools.com, selon
  // l'hôte) permet au cookie d'être envoyé aussi au backend API
  // (api.bces.axioneer.com) depuis le frontend (bces.axioneer.com), notamment
  // pour le WebSocket.
  // SameSite=None + Secure est requis en HTTPS pour que le cookie soit
  // envoyé sur les connexions cross-site (WebSocket vers api.bces.axioneer.com).
  const host = getHeader(event, 'host') ?? ''
  const isLocalhost =
    host.startsWith('localhost') || host.startsWith('127.0.0.1') || host.startsWith('::1')
  const isHttps = getHeader(event, 'x-forwarded-proto') === 'https'
  const sameSite = isHttps ? 'None' : 'Lax'
  const secure = isHttps ? '; Secure' : ''
  const domainAttr = isLocalhost ? '; Domain=localhost' : cookieDomainAttr(host)
  // Réponse propre à ce navigateur : jamais mise en cache par un proxy.
  setResponseHeader(event, 'Cache-Control', 'private, no-store')
  if (data?.token) {
    // Le jeton reste dans le cookie HttpOnly : jamais dans l'URL (il partirait
    // avec un lien copié, l'historique ou le Referer). Le WebSocket demande un
    // ticket d'une minute à /api/auth/ws-ticket.
    const sessionCookie =
      `bces_session=${data.token}; Path=/; HttpOnly; ` +
      `SameSite=${sameSite}${secure}${domainAttr}; Max-Age=${14 * 24 * 60 * 60}`
    return redirect(event, redirectUrl, [sessionCookie])
  }

  const clearedSessionCookie =
    `bces_session=; Path=/; HttpOnly; ` +
    `SameSite=${sameSite}${secure}${domainAttr}; Max-Age=0`
  const clearedStateCookie =
    `bces_oauth_state_${state}=; Path=/; HttpOnly; ` +
    `SameSite=${sameSite}${secure}${domainAttr}; Max-Age=0`
  return redirect(event, redirectUrl, [clearedSessionCookie, clearedStateCookie])
})
