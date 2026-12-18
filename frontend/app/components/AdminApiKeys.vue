<script setup lang="ts">
/**
 * Administration › Clés API : liste, création, accès et suppression. La clé
 * complète n'est montrée qu'une fois, juste après sa création.
 */
export interface ApiKey {
  id: number
  name: string
  prefix: string
  /** `stock` (catégorie), `stock.commandes` (partie), ou `['*']` pour tout. */
  scopes: string[]
  created_by: string
  created_at: string
  last_used_at: string | null
}
interface Scope {
  key: string
  label: string
  help: string
  parts: { key: string; label: string; help: string; routes: string[] }[]
}
export interface ApiKeysData {
  keys: ApiKey[]
  scopes: Scope[]
}

const props = defineProps<{ data: ApiKeysData }>()
const emit = defineEmits<{ changed: [] }>()
const toast = useAppToast()

const ALL = '*'
const isFull = (key: ApiKey) => key.scopes.includes(ALL)
/** Accès d'une clé, par catégorie : « Hôpital », « Stock : Commandes », « RH : 8/19 ». */
const accessLabels = (key: ApiKey) =>
  props.data.scopes.flatMap((scope) => {
    if (key.scopes.includes(scope.key)) return [scope.label]
    const parts = scope.parts.filter((part) => key.scopes.includes(part.key))
    if (!parts.length) return []
    return parts.length > 3
      ? [`${scope.label} : ${parts.length}/${scope.parts.length}`]
      : [`${scope.label} : ${parts.map((part) => part.label).join(', ')}`]
  })
const formatDate = (value: string) =>
  new Intl.DateTimeFormat('fr-FR', { dateStyle: 'medium' }).format(new Date(value))
const formatMoment = (value: string) =>
  new Intl.DateTimeFormat('fr-FR', { dateStyle: 'medium', timeStyle: 'short' }).format(
    new Date(value),
  )

function errorMessage(cause: unknown, fallback: string) {
  const detail = (cause as { data?: { detail?: unknown } } | null)?.data?.detail
  return typeof detail === 'string' ? detail : fallback
}

// --- Création et modification ---
const formVisible = ref(false)
const editing = ref<ApiKey | null>(null)
const name = ref('')
/** Parties cochées ; une catégorie est cochée quand toutes les siennes le sont. */
const chosen = ref<string[]>([])
const saving = ref(false)
const nameInput = useTemplateRef<HTMLInputElement>('nameInput')

const allParts = computed(() =>
  props.data.scopes.flatMap((scope) => scope.parts.map((part) => part.key)),
)
const everything = computed({
  get: () => chosen.value.length === allParts.value.length,
  set: (on) => {
    chosen.value = on ? [...allParts.value] : []
  },
})
const countIn = (scope: Scope) =>
  scope.parts.filter((part) => chosen.value.includes(part.key)).length
function toggleScope(scope: Scope, on: boolean) {
  const keys = scope.parts.map((part) => part.key)
  chosen.value = chosen.value.filter((key) => !keys.includes(key))
  if (on) chosen.value.push(...keys)
}

/** Catégories dépliées ; une recherche déplie celles qu'elle trouve. */
const opened = ref<string[]>([])
const search = ref('')
const plain = (text: string) =>
  text
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/’/g, "'")
    .toLowerCase()
const shownScopes = computed(() => {
  const query = plain(search.value.trim())
  return props.data.scopes.flatMap((scope) => {
    const all = !query || plain(scope.label).includes(query)
    const parts = all
      ? scope.parts
      : scope.parts.filter((part) => plain(part.label).includes(query))
    return parts.length
      ? [{ scope, parts, open: !!query || opened.value.includes(scope.key) }]
      : []
  })
})
function toggleOpen(key: string) {
  opened.value = opened.value.includes(key)
    ? opened.value.filter((other) => other !== key)
    : [...opened.value, key]
}

function openForm(key?: ApiKey) {
  search.value = ''
  opened.value = []
  editing.value = key ?? null
  name.value = key?.name ?? ''
  chosen.value = key
    ? props.data.scopes.flatMap((scope) =>
        scope.parts
          .map((part) => part.key)
          .filter((part) =>
            [ALL, scope.key, part].some((access) => key.scopes.includes(access)),
          ),
      )
    : []
  formVisible.value = true
  nextTick(() => nameInput.value?.focus())
}

const token = ref('')
const tokenVisible = ref(false)

async function save() {
  if (saving.value || !name.value.trim() || !chosen.value.length) return
  saving.value = true
  const key = editing.value
  try {
    const saved = await $fetch<ApiKey & { token?: string }>(
      key ? `/api/admin/api-keys/${key.id}` : '/api/admin/api-keys',
      {
        method: key ? 'PATCH' : 'POST',
        body: { name: name.value, scopes: everything.value ? [ALL] : chosen.value },
        credentials: 'include',
      },
    )
    formVisible.value = false
    if (saved.token) {
      token.value = saved.token
      tokenVisible.value = true
    } else {
      toast.success('Clé API modifiée.')
    }
    emit('changed')
  } catch (cause) {
    toast.error(errorMessage(cause, 'Enregistrement de la clé API impossible.'))
  } finally {
    saving.value = false
  }
}

// --- Clé créée ---
const example = computed(() => {
  const parts = props.data.scopes.flatMap((scope) => scope.parts)
  const route = parts.find((part) => chosen.value.includes(part.key))?.routes[0] ?? ''
  const origin = import.meta.client ? window.location.origin : ''
  return `curl -H "Authorization: Bearer ${token.value}" ${origin}${route}`
})
/** À envoyer avec la clé : la page se lit sans compte. */
const docsLink = () => `${window.location.origin}/doc-api`
async function copy(text: string, message: string) {
  try {
    await navigator.clipboard.writeText(text)
    toast.success(message)
  } catch {
    toast.error('Copie impossible : sélectionnez le texte à la main.')
  }
}
// La clé ne reste pas en mémoire une fois la fenêtre fermée.
watch(tokenVisible, (visible) => {
  if (!visible) token.value = ''
})

// --- Suppression ---
const removing = ref<ApiKey | null>(null)
const deleting = ref(false)
async function remove() {
  const key = removing.value
  if (!key || deleting.value) return
  deleting.value = true
  try {
    await $fetch(`/api/admin/api-keys/${key.id}`, {
      method: 'DELETE',
      credentials: 'include',
    })
    removing.value = null
    emit('changed')
  } catch (cause) {
    toast.error(errorMessage(cause, 'Suppression de la clé API impossible.'))
  } finally {
    deleting.value = false
  }
}
</script>

<template>
  <div class="api-keys">
    <header class="api-keys__head">
      <span class="api-keys__icon"><Icon name="lucide:key-round" size="18" /></span>
      <div>
        <h2>Clés API</h2>
        <p>
          Pour qu’un bot ou un autre site lise les infos choisies, sans rien modifier.
        </p>
      </div>
      <NuxtLink to="/doc-api" target="_blank" class="api-button">
        <Icon name="lucide:book-open" size="14" /> Documentation
      </NuxtLink>
      <button type="button" class="api-button api-button--primary" @click="openForm()">
        <Icon name="lucide:plus" size="14" /> Nouvelle clé
      </button>
    </header>

    <ul v-if="data.keys.length" class="api-keys__list">
      <li v-for="key in data.keys" :key="key.id" class="api-key">
        <div class="api-key__main">
          <p class="api-key__name">
            <strong>{{ key.name }}</strong> <code>{{ key.prefix }}…</code>
          </p>
          <p class="api-key__scopes">
            <span v-if="isFull(key)" class="is-full">Accès à tout</span>
            <template v-else>
              <span v-for="label in accessLabels(key)" :key="label">{{ label }}</span>
            </template>
          </p>
          <p class="api-key__meta">
            Créée par {{ key.created_by }} le {{ formatDate(key.created_at) }} ·
            {{
              key.last_used_at
                ? `Utilisée le ${formatMoment(key.last_used_at)}`
                : 'Jamais utilisée'
            }}
          </p>
        </div>
        <button type="button" class="api-button" @click="openForm(key)">
          <Icon name="lucide:pencil" size="14" /> Modifier
        </button>
        <button
          type="button"
          class="api-button api-button--danger"
          :aria-label="`Supprimer ${key.name}`"
          title="Supprimer"
          @click="removing = key"
        >
          <Icon name="lucide:trash-2" size="14" />
        </button>
      </li>
    </ul>
    <p v-else class="api-keys__empty">Aucune clé API.</p>

    <ConfirmDialog
      v-model:visible="formVisible"
      :title="editing ? 'Modifier la clé API' : 'Nouvelle clé API'"
      message="Lecture seule : la clé ne peut rien modifier."
      :confirm-label="editing ? 'Enregistrer' : 'Créer la clé'"
      icon="lucide:key-round"
      wide
      :busy="saving"
      :close-on-confirm="false"
      :confirm-disabled="!name.trim() || !chosen.length"
      @confirm="save"
    >
      <template #content>
        <form class="api-form" @submit.prevent="save">
          <label class="api-form__name">
            <span>Nom</span>
            <input
              ref="nameInput"
              v-model="name"
              maxlength="64"
              autocomplete="off"
              placeholder="Ex. Dispatch LSES"
            />
          </label>
          <label class="api-scope api-scope--all">
            <input v-model="everything" type="checkbox" />
            <span>
              <strong>Tout</strong>
              <small>Toutes les infos du site, même celles ajoutées plus tard</small>
            </span>
          </label>
          <input
            v-model="search"
            type="search"
            class="api-form__search"
            placeholder="Rechercher un accès"
            aria-label="Rechercher un accès"
            @keydown.enter.prevent
          />
          <div class="api-form__scopes">
            <fieldset
              v-for="{ scope, parts, open } in shownScopes"
              :key="scope.key"
              class="api-group"
              :class="{ 'is-on': countIn(scope) }"
              :aria-label="scope.label"
            >
              <div class="api-group__head">
                <input
                  type="checkbox"
                  :aria-label="`Tout cocher : ${scope.label}`"
                  :checked="countIn(scope) === scope.parts.length"
                  :indeterminate="
                    countIn(scope) > 0 && countIn(scope) < scope.parts.length
                  "
                  @change="
                    toggleScope(scope, ($event.target as HTMLInputElement).checked)
                  "
                />
                <button
                  type="button"
                  :aria-expanded="open"
                  :disabled="!!search.trim()"
                  @click="toggleOpen(scope.key)"
                >
                  <strong>{{ scope.label }}</strong>
                  <small>{{ countIn(scope) }}/{{ scope.parts.length }}</small>
                  <Icon name="lucide:chevron-down" size="15" />
                </button>
                <InfoTip :label="scope.label" :text="scope.help" />
              </div>
              <div v-if="open" class="api-group__parts">
                <div v-for="part in parts" :key="part.key">
                  <label>
                    <input v-model="chosen" type="checkbox" :value="part.key" />
                    {{ part.label }}
                  </label>
                  <InfoTip :label="part.label" :text="part.help" />
                </div>
              </div>
            </fieldset>
            <p v-if="!shownScopes.length" class="api-form__none">Aucun accès trouvé.</p>
          </div>
        </form>
      </template>
    </ConfirmDialog>

    <ConfirmDialog
      v-model:visible="tokenVisible"
      title="Clé API créée"
      message="Copiez-la maintenant : elle ne sera plus jamais affichée."
      confirm-label="Copier la clé"
      cancel-label="Fermer"
      icon="lucide:key-round"
      :close-on-confirm="false"
      @confirm="copy(token, 'Clé copiée.')"
    >
      <template #content>
        <div class="api-token">
          <code>{{ token }}</code>
          <div class="api-token__example">
            <span>Exemple</span>
            <button
              type="button"
              class="api-button"
              @click="copy(example, 'Exemple copié.')"
            >
              <Icon name="lucide:copy" size="13" /> Copier
            </button>
          </div>
          <code class="api-token__command">{{ example }}</code>
          <button
            type="button"
            class="api-button"
            @click="copy(docsLink(), 'Lien de la documentation copié.')"
          >
            <Icon name="lucide:link" size="13" /> Copier le lien de la documentation
          </button>
        </div>
      </template>
    </ConfirmDialog>

    <ConfirmDialog
      :visible="Boolean(removing)"
      title="Supprimer la clé API"
      :message="`« ${removing?.name ?? ''} » ne marchera plus, tout de suite.`"
      confirm-label="Supprimer"
      danger
      icon="lucide:trash-2"
      :busy="deleting"
      :close-on-confirm="false"
      @confirm="remove"
      @cancel="removing = null"
    />
  </div>
</template>

<style scoped>
.api-keys__head {
  display: flex;
  align-items: center;
  gap: 12px;
  margin-bottom: 22px;
}

.api-keys__head > div {
  flex: 1;
  min-width: 0;
}

.api-keys__head h2 {
  margin: 0;
  font-size: 20px;
  letter-spacing: -0.02em;
}

.api-keys__head p {
  margin: 4px 0 0;
  color: var(--dp-text-2);
  font-size: 13px;
  line-height: 1.5;
}

.api-keys__icon {
  display: grid;
  width: 44px;
  height: 44px;
  flex: none;
  place-items: center;
  border: 1px solid var(--dp-accent-line);
  border-radius: 13px;
  background: var(--dp-accent-soft);
  color: var(--dp-accent);
}

.api-button {
  display: inline-flex;
  min-height: 36px;
  flex: none;
  align-items: center;
  justify-content: center;
  gap: 7px;
  padding: 0 12px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  background: transparent;
  color: var(--dp-text-2);
  font: inherit;
  font-size: 12px;
  font-weight: 600;
  text-decoration: none;
  cursor: pointer;
}

.api-button:hover {
  border-color: var(--dp-line-strong);
  color: var(--dp-text);
}

.api-button--primary,
.api-button--primary:hover {
  border-color: transparent;
  background: var(--dp-accent);
  color: color-mix(in srgb, var(--dp-accent) 15%, var(--dp-on-accent));
}

.api-button--danger,
.api-button--danger:hover {
  background: var(--dp-danger-soft);
  color: var(--dp-danger);
}

.api-keys__list {
  display: grid;
  gap: 8px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.api-key {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 14px 16px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
}

.api-key__main {
  display: grid;
  flex: 1;
  min-width: 0;
  gap: 8px;
}

.api-key p {
  margin: 0;
}

.api-key__name {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 4px 10px;
  font-size: 14px;
  overflow-wrap: anywhere;
}

.api-key__name code,
.api-key__meta {
  color: var(--dp-text-2);
  font-size: 12px;
}

.api-key__scopes {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
}

.api-key__scopes span {
  padding: 3px 8px;
  border: 1px solid var(--dp-line);
  border-radius: 6px;
  font-size: 11.5px;
}

.api-key__scopes .is-full {
  border-color: var(--dp-warn-line);
  background: var(--dp-warn-soft);
  color: var(--dp-warn);
}

.api-keys__empty {
  margin: 0;
  padding: 48px 24px;
  border: 1px dashed var(--dp-line-strong);
  border-radius: 14px;
  color: var(--dp-text-2);
  font-size: 13px;
  text-align: center;
}

.api-form,
.api-token {
  display: grid;
  min-height: 0;
  gap: 14px;
  padding: 18px 20px;
  overflow-y: auto;
}

.api-form__name {
  display: grid;
  gap: 6px;
  color: var(--dp-text-2);
  font-size: 12px;
}

.api-form__name input,
.api-form__search {
  min-height: 40px;
  padding: 0 12px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  background: var(--dp-bg);
  color: var(--dp-text);
  font: inherit;
  font-size: 14px;
}

.api-form__name input:focus-visible,
.api-form__search:focus-visible {
  border-color: var(--dp-accent);
  outline: 0;
}

.api-form__scopes {
  display: grid;
  gap: 8px;
}

.api-form__none {
  margin: 0;
  padding: 20px;
  color: var(--dp-text-2);
  font-size: 13px;
  text-align: center;
}

.api-group {
  min-width: 0;
  margin: 0;
  padding: 0;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
}

.api-group.is-on {
  border-color: var(--dp-accent-line);
}

.api-group__head {
  display: flex;
  align-items: center;
  padding: 0 8px 0 12px;
}

.api-group__head > button {
  display: flex;
  flex: 1;
  align-items: center;
  gap: 10px;
  min-height: 40px;
  padding: 0 12px 0 10px;
  border: 0;
  border-radius: 9px;
  background: none;
  color: var(--dp-text);
  font: inherit;
  text-align: left;
  cursor: pointer;
}

.api-group__head > button:disabled {
  cursor: default;
}

.api-group__head > button:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: -2px;
}

.api-group__head strong {
  flex: 1;
  font-size: 13px;
  font-weight: 600;
}

.api-group__head small {
  color: var(--dp-text-2);
  font-size: 11.5px;
  font-variant-numeric: tabular-nums;
}

.api-group__head > button svg,
.api-group__head > button .iconify {
  color: var(--dp-text-2);
  transition: transform 0.15s;
}

.api-group__head [aria-expanded='true'] svg,
.api-group__head [aria-expanded='true'] .iconify {
  transform: rotate(180deg);
}

.api-group__parts {
  display: grid;
  grid-template-columns: 1fr 1fr;
  padding: 2px 6px 8px 28px;
}

.api-group__parts > div {
  display: flex;
  align-items: center;
  min-width: 0;
  padding-right: 4px;
  border-radius: 7px;
}

.api-group__parts label {
  display: flex;
  flex: 1;
  min-width: 0;
  align-items: center;
  gap: 10px;
  padding: 6px 10px;
  color: var(--dp-text-2);
  font-size: 12.5px;
  cursor: pointer;
}

.api-group__parts > div:hover {
  background: var(--dp-panel-3);
}

.api-group__parts label:has(input:checked) {
  color: var(--dp-text);
}

.api-scope {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 11px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  cursor: pointer;
}

.api-scope:hover {
  border-color: var(--dp-line-strong);
}

.api-scope:has(input:checked) {
  border-color: var(--dp-accent-line);
  background: var(--dp-accent-soft);
}

.api-scope:has(input:focus-visible) {
  outline: 2px solid var(--dp-accent);
  outline-offset: 1px;
}

.api-group input,
.api-scope input {
  width: 16px;
  height: 16px;
  flex: none;
  margin: 0;
  accent-color: var(--dp-accent);
  cursor: pointer;
}

.api-scope input {
  margin-top: 1px;
  outline: 0;
}

.api-scope span {
  display: grid;
  gap: 3px;
}

.api-scope strong {
  font-size: 13px;
  font-weight: 600;
}

.api-scope small {
  color: var(--dp-text-2);
  font-size: 11.5px;
  line-height: 1.4;
}

.api-token > code {
  padding: 12px 14px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  background: var(--dp-bg);
  font-size: 13px;
  overflow-wrap: anywhere;
  user-select: all;
}

.api-token__example {
  display: flex;
  align-items: center;
  justify-content: space-between;
  color: var(--dp-text-2);
  font-size: 12px;
}

.api-token > .api-token__command {
  color: var(--dp-text-2);
  font-size: 12px;
}

@media (max-width: 640px) {
  .api-group__parts {
    grid-template-columns: 1fr;
  }

  .api-keys__head,
  .api-key {
    flex-wrap: wrap;
  }

  .api-key__main {
    flex-basis: 100%;
  }
}
</style>
