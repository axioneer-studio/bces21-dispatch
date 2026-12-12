import {
  augmentDemoResponse,
  demoResponseFor,
  isDemoPath,
} from '~/utils/tutorials/demo-api'

/**
 * Visites guidées : pendant une visite, les réponses de l'API reçoivent des
 * exemples (utils/tutorials/demo-api), dans ce navigateur seulement. Une requête
 * qui vise un élément d'exemple (identifiant négatif) ne part jamais au serveur.
 *
 * On passe par window.fetch : le $fetch importé par les pages (ofetch) l'appelle
 * à chaque requête, alors qu'il garde sa propre instance de $fetch.
 */
export default defineNuxtPlugin(() => {
  const run = useState<unknown>('tutorial-run', () => null)
  const original = window.fetch.bind(window)

  const json = (body: unknown, status = 200) =>
    new Response(JSON.stringify(body), {
      status,
      headers: { 'Content-Type': 'application/json' },
    })

  window.fetch = async (input: RequestInfo | URL, init?: RequestInit) => {
    if (!run.value) return original(input, init)
    const url = new URL(
      typeof input === 'string' || input instanceof URL ? input : input.url,
      window.location.origin,
    )
    if (url.origin !== window.location.origin || !url.pathname.startsWith('/api/'))
      return original(input, init)
    const method = (
      init?.method ?? (input instanceof Request ? input.method : 'GET')
    ).toUpperCase()

    if (isDemoPath(url.pathname)) {
      const local = method === 'GET' ? demoResponseFor(url.pathname) : null
      return local
        ? json(local)
        : json(
            { detail: 'Élément d’exemple de la visite guidée : rien n’est enregistré.' },
            400,
          )
    }

    const response = await original(input, init)
    if (method !== 'GET' || !response.ok) return response
    if (!response.headers.get('content-type')?.includes('application/json'))
      return response
    try {
      const data = await response.clone().json()
      const augmented = augmentDemoResponse(url.pathname, data)
      return augmented === data ? response : json(augmented, response.status)
    } catch {
      return response
    }
  }
})
