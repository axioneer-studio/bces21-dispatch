<script setup lang="ts">
/**
 * Documentation des clés API, à partager : lisible sans compte. Les adresses et
 * les exemples (inventés) viennent du serveur, donc toujours à jour.
 */
// Sans gabarit : pas d'image de fond derrière le texte.
definePageMeta({ layout: false })
useHead({
  title: 'Documentation API',
  meta: [{ name: 'robots', content: 'noindex' }],
})

interface Read {
  route: string
  params: { name: string; in_path: boolean; kind: string; description: string }[]
  /** `null` : la réponse est un fichier. */
  example: unknown
}
interface Docs {
  scopes: {
    key: string
    label: string
    help: string
    parts: { label: string; help: string; reads: Read[] }[]
  }[]
}

const { data: docs } = await useAsyncData('api-docs', () =>
  $fetch<Docs>('/api/api-docs').catch(() => null),
)
const toast = useAppToast()
const origin = useRequestURL().origin

const ERRORS = [
  { code: 401, text: 'Clé absente, fausse ou supprimée.' },
  { code: 403, text: 'La clé n’a pas cet accès, ou la demande n’est pas un GET.' },
  { code: 404, text: 'Adresse ou élément introuvable.' },
  { code: 422, text: 'Paramètre manquant ou invalide.' },
]

const paramName = (param: Read['params'][number]) =>
  param.in_path ? `{${param.name}}` : `?${param.name}=`
const firstRoute = computed(
  () =>
    docs.value?.scopes
      .flatMap((scope) => scope.parts.flatMap((part) => part.reads))
      .find((read) => read.example && !read.params.length)?.route ?? '/api/stock',
)
const curl = (route: string) =>
  `curl -H "Authorization: Bearer VOTRE_CLE" "${origin}${route}"`
const javascript = computed(
  () => `const response = await fetch('${origin}${firstRoute.value}', {
  headers: { Authorization: 'Bearer VOTRE_CLE' },
})
const data = await response.json()`,
)

// --- Sommaire : la section en cours de lecture ---
const sections = computed(() => [
  { key: 'commencer', label: 'Commencer' },
  { key: 'erreurs', label: 'Erreurs' },
  ...(docs.value?.scopes ?? []),
])
const active = ref('commencer')
let frame = 0
/** Dernière section passée en haut de l'écran ; tout en bas, la dernière. */
function updateActive() {
  frame = 0
  const boxes = sections.value.flatMap(({ key }) => {
    const box = document.getElementById(key)?.getBoundingClientRect()
    return box ? [{ key, box }] : []
  })
  const last = boxes.at(-1)
  const current =
    last && last.box.bottom <= window.innerHeight
      ? last
      : boxes.findLast(({ box }) => box.top <= 120)
  active.value = current?.key ?? 'commencer'
}
function onScroll() {
  frame ||= requestAnimationFrame(updateActive)
}
onMounted(() => {
  updateActive()
  window.addEventListener('scroll', onScroll, { capture: true, passive: true })
  window.addEventListener('resize', onScroll)
})
onBeforeUnmount(() => {
  cancelAnimationFrame(frame)
  window.removeEventListener('scroll', onScroll, { capture: true })
  window.removeEventListener('resize', onScroll)
})

async function copy(text: string, message: string) {
  try {
    await navigator.clipboard.writeText(text)
    toast.success(message)
  } catch {
    toast.error('Copie impossible : sélectionnez le texte à la main.')
  }
}
</script>

<template>
  <div class="doc-page">
    <div class="doc">
      <nav class="doc-nav" aria-label="Sommaire">
        <a
          v-for="section in sections"
          :key="section.key"
          :href="`#${section.key}`"
          :aria-current="active === section.key ? 'location' : undefined"
        >
          {{ section.label }}
        </a>
      </nav>

      <main class="doc-main">
        <header class="doc-head">
          <div>
            <h1>Documentation API</h1>
            <p>
              Lire les infos du site depuis un bot ou un autre site, avec une clé API.
            </p>
          </div>
          <button
            type="button"
            class="doc-button"
            @click="copy(`${origin}/doc-api`, 'Lien copié.')"
          >
            <Icon name="lucide:link" size="14" /> Copier le lien
          </button>
        </header>

        <section id="commencer">
          <h2>Commencer</h2>
          <p>
            Demandez une clé à un super-admin du site, puis envoyez-la dans l’en-tête
            <code>Authorization</code> de chaque demande. Elle commence par
            <code>bces_</code>.
          </p>
          <div
            v-for="code in [curl(firstRoute), javascript]"
            :key="code"
            class="doc-code"
          >
            <pre>{{ code }}</pre>
            <button
              type="button"
              aria-label="Copier"
              title="Copier"
              @click="copy(code, 'Exemple copié.')"
            >
              <Icon name="lucide:copy" size="14" />
            </button>
          </div>
          <ul>
            <li>Les réponses sont en JSON et les dates en UTC.</li>
            <li>La clé lit seulement : elle ne peut rien modifier.</li>
            <li>
              Gardez-la sur votre serveur : qui la voit dans une page web peut s’en
              servir.
            </li>
            <li>Une clé ne reçoit que les infos cochées à sa création.</li>
          </ul>
        </section>

        <section id="erreurs">
          <h2>Erreurs</h2>
          <p>L’explication est dans le champ <code>detail</code> de la réponse.</p>
          <dl class="doc-errors">
            <template v-for="error in ERRORS" :key="error.code">
              <dt>{{ error.code }}</dt>
              <dd>{{ error.text }}</dd>
            </template>
          </dl>
        </section>

        <p v-if="!docs" class="doc-empty">
          Les adresses n’ont pas pu être chargées. Rechargez la page.
        </p>
        <section v-for="scope in docs?.scopes" :id="scope.key" :key="scope.key">
          <h2>{{ scope.label }}</h2>
          <p>{{ scope.help }}</p>
          <template v-for="part in scope.parts" :key="part.label">
            <h3>{{ part.label }}</h3>
            <p class="doc-help">{{ part.help }}</p>
            <details v-for="read in part.reads" :key="read.route" class="doc-read">
              <summary>
                <span>GET</span><code>{{ read.route }}</code>
                <Icon name="lucide:chevron-down" size="15" />
              </summary>
              <div class="doc-read__body">
                <template v-if="read.params.length">
                  <h4>Paramètres</h4>
                  <ul class="doc-params">
                    <li v-for="param in read.params" :key="param.name">
                      <code>{{ paramName(param) }}</code>
                      <span>
                        {{ param.kind
                        }}{{ param.description ? ` · ${param.description}` : '' }}
                      </span>
                    </li>
                  </ul>
                </template>
                <h4>Demande</h4>
                <div class="doc-code">
                  <pre>{{ curl(read.route) }}</pre>
                  <button
                    type="button"
                    aria-label="Copier"
                    title="Copier"
                    @click="copy(curl(read.route), 'Exemple copié.')"
                  >
                    <Icon name="lucide:copy" size="14" />
                  </button>
                </div>
                <h4>Réponse</h4>
                <p v-if="read.example === null">Un fichier, pas du JSON.</p>
                <div v-else class="doc-code">
                  <pre>{{ JSON.stringify(read.example, null, 2) }}</pre>
                </div>
              </div>
            </details>
          </template>
        </section>
        <p class="doc-note">
          Les valeurs des exemples sont inventées. Une info non remplie vaut
          <code>null</code>.
        </p>
      </main>
    </div>
  </div>
</template>

<style scoped>
.doc-help {
  margin: 0 0 8px;
  font-size: 13px;
}

.doc-page {
  min-height: 100vh;
  background: var(--dp-panel);
}

.doc {
  display: grid;
  width: 100%;
  max-width: 1080px;
  grid-template-columns: 190px minmax(0, 1fr);
  align-items: start;
  gap: 48px;
  margin: 0 auto;
  padding: 48px 24px 96px;
  color: var(--dp-text);
  font-size: 14px;
  line-height: 1.6;
}

.doc-nav {
  position: sticky;
  top: 48px;
  display: grid;
  gap: 2px;
}

.doc-nav a {
  padding: 6px 10px;
  border-radius: 8px;
  color: var(--dp-text-2);
  font-size: 13px;
  text-decoration: none;
}

.doc-nav a:hover,
.doc-nav a:focus-visible {
  background: var(--dp-panel-2);
  color: var(--dp-text);
}

.doc-nav a[aria-current] {
  background: var(--dp-accent-soft);
  color: var(--dp-accent);
  font-weight: 600;
}

.doc-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
}

.doc h1 {
  margin: 0;
  font-size: 28px;
  letter-spacing: -0.03em;
  line-height: 1.2;
}

.doc h2 {
  margin: 0 0 12px;
  font-size: 19px;
  letter-spacing: -0.02em;
}

.doc h3 {
  margin: 22px 0 8px;
  font-size: 14px;
}

.doc h4 {
  margin: 16px 0 6px;
  color: var(--dp-text-2);
  font-size: 12px;
  font-weight: 600;
}

.doc h4:first-child {
  margin-top: 0;
}

.doc p {
  margin: 0 0 12px;
  color: var(--dp-text-2);
}

.doc-head p {
  margin: 8px 0 0;
}

.doc section {
  margin-top: 44px;
  scroll-margin-top: 24px;
}

.doc ul {
  display: grid;
  gap: 4px;
  margin: 16px 0 0;
  padding-left: 18px;
  color: var(--dp-text-2);
}

.doc p code,
.doc-params code {
  padding: 2px 5px;
  border-radius: 5px;
  background: var(--dp-panel-3);
  color: var(--dp-text);
  font-size: 0.92em;
}

.doc-button {
  display: inline-flex;
  min-height: 36px;
  flex: none;
  align-items: center;
  gap: 7px;
  padding: 0 12px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  background: transparent;
  color: var(--dp-text);
  font: inherit;
  font-size: 12.5px;
  cursor: pointer;
}

.doc-button:hover {
  border-color: var(--dp-line-strong);
}

.doc-code {
  position: relative;
  margin-bottom: 8px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  background: var(--dp-bg);
}

.doc-code pre {
  max-height: 420px;
  margin: 0;
  padding: 12px 46px 12px 14px;
  overflow: auto;
  font-size: 12.5px;
  line-height: 1.55;
}

.doc-code button {
  position: absolute;
  top: 6px;
  right: 6px;
  display: grid;
  width: 32px;
  height: 32px;
  place-items: center;
  border: 0;
  border-radius: 7px;
  background: var(--dp-panel-2);
  color: var(--dp-text-2);
  cursor: pointer;
}

.doc-code button:hover {
  color: var(--dp-text);
}

.doc-errors {
  display: grid;
  grid-template-columns: auto 1fr;
  gap: 6px 16px;
  margin: 0;
}

.doc-errors dt {
  font-variant-numeric: tabular-nums;
  font-weight: 600;
}

.doc-errors dd {
  margin: 0;
  color: var(--dp-text-2);
}

.doc-read {
  margin-bottom: 6px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  background: var(--dp-panel-2);
}

.doc-read summary {
  display: flex;
  min-height: 42px;
  align-items: center;
  gap: 10px;
  padding: 6px 14px;
  border-radius: 10px;
  cursor: pointer;
  list-style: none;
}

.doc-read summary::-webkit-details-marker {
  display: none;
}

.doc-read summary > span:first-child {
  color: var(--dp-accent);
  font-size: 11px;
  font-weight: 700;
}

.doc-read summary code {
  flex: 1;
  min-width: 0;
  font-size: 13px;
  overflow-wrap: anywhere;
}

.doc-read summary .iconify {
  color: var(--dp-text-2);
  transition: transform 0.15s ease;
}

.doc-read[open] summary .iconify {
  transform: rotate(180deg);
}

.doc-read__body {
  padding: 14px;
  border-top: 1px solid var(--dp-line);
}

.doc .doc-params {
  margin: 0;
  padding: 0;
  list-style: none;
}

.doc-params li {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 10px;
}

.doc .doc-note {
  margin-top: 32px;
  font-size: 13px;
}

@media (max-width: 760px) {
  .doc {
    display: block;
    padding: 28px 16px 64px;
  }

  .doc-nav {
    position: static;
    display: flex;
    flex-wrap: wrap;
    margin-bottom: 28px;
  }

  .doc-head {
    flex-direction: column;
  }
}
</style>
