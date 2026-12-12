<script setup lang="ts">
import type { Agent } from '~/utils/agent'

/**
 * Tuile temporaire (renfort LSES…) : créée et modifiée depuis le Dispatch,
 * sans passer par les Ressources humaines. Nom, téléphone et emojis de la
 * tuile ; les emojis courants s'ajoutent d'un clic.
 */
const { visible, agent, close } = useTemporaryTile()
const toast = useAppToast()

const form = reactive({
  first_name: '',
  last_name: '',
  phone: '',
  emojis: [] as string[],
})
const customEmoji = ref('')
const saving = ref(false)
const error = ref('')
const deleteVisible = ref(false)
const deleting = ref(false)
const firstInput = ref<HTMLInputElement | null>(null)

const editing = computed(() => agent.value !== null)
const title = computed(() =>
  editing.value ? 'Modifier la tuile temporaire' : 'Nouvelle tuile temporaire',
)

// --- Emojis proposés en un clic (réglables pour tout le monde) ---

const palette = ref<string[]>([])
const editingPalette = ref(false)
const savingPalette = ref(false)

async function loadPalette() {
  try {
    palette.value = (
      await $fetch<{ emojis: string[] }>('/api/dispatch/temporary-tiles/emojis', {
        credentials: 'include',
      })
    ).emojis
  } catch {
    palette.value = []
  }
}

async function savePalette(next: string[]) {
  if (savingPalette.value) return
  savingPalette.value = true
  try {
    palette.value = (
      await $fetch<{ emojis: string[] }>('/api/dispatch/temporary-tiles/emojis', {
        method: 'PUT',
        body: { emojis: next },
        credentials: 'include',
      })
    ).emojis
  } catch (cause) {
    toast.error(apiError(cause, 'Mise à jour de la liste impossible.'))
  } finally {
    savingPalette.value = false
  }
}

function removeFromPalette(emoji: string) {
  void savePalette(palette.value.filter((item) => item !== emoji))
}

/** Les emojis saisis à la main rejoignent la liste proposée. */
function addTypedToPalette() {
  const typed = splitEmojis(customEmoji.value)
  if (!typed.length) return
  void savePalette([...palette.value, ...typed.filter((e) => !palette.value.includes(e))])
  customEmoji.value = ''
}

// --- Emojis de la tuile ---

/** Découpe « 🚑🩺 ⭐ » en emojis (graphèmes), espaces ignorés. */
function splitEmojis(value: string): string[] {
  const segmenter = new Intl.Segmenter('fr', { granularity: 'grapheme' })
  return [...segmenter.segment(value)].map((part) => part.segment.trim()).filter(Boolean)
}

function toggleEmoji(emoji: string) {
  const index = form.emojis.indexOf(emoji)
  if (index >= 0) form.emojis.splice(index, 1)
  else form.emojis.push(emoji)
}

function addCustom() {
  for (const emoji of splitEmojis(customEmoji.value)) {
    if (!form.emojis.includes(emoji)) form.emojis.push(emoji)
  }
  customEmoji.value = ''
}

function removeEmoji(index: number) {
  form.emojis.splice(index, 1)
}

// --- Ouverture, enregistrement, suppression ---

function fill(target: Agent | null) {
  form.first_name = target?.first_name ?? ''
  form.last_name = target?.last_name ?? ''
  form.phone = target?.phone ?? ''
  form.emojis = [...(target?.competencies ?? [])]
  customEmoji.value = ''
  error.value = ''
  editingPalette.value = false
}

watch(visible, async (open) => {
  if (!open) return
  fill(agent.value)
  void loadPalette()
  await nextTick()
  firstInput.value?.focus()
})

function apiError(cause: unknown, fallback: string) {
  const detail = (cause as { data?: { detail?: unknown } } | null)?.data?.detail
  return typeof detail === 'string' && detail ? detail : fallback
}

async function save() {
  if (saving.value) return
  if (!form.first_name.trim()) {
    error.value = 'Le prénom est obligatoire.'
    return
  }
  if (customEmoji.value.trim()) addCustom()
  saving.value = true
  error.value = ''
  const body = {
    first_name: form.first_name.trim(),
    last_name: form.last_name.trim(),
    phone: form.phone.trim() || null,
    emojis: form.emojis,
  }
  try {
    await $fetch(
      editing.value
        ? `/api/dispatch/temporary-tiles/${agent.value!.id}`
        : '/api/dispatch/temporary-tiles',
      {
        method: editing.value ? 'PUT' : 'POST',
        body,
        credentials: 'include',
      },
    )
    toast.success(
      editing.value
        ? 'Tuile modifiée.'
        : 'Tuile temporaire ajoutée dans Hors service BCES.',
    )
    await refreshNuxtData('dispatch-employees')
    close()
  } catch (cause) {
    error.value = apiError(cause, 'Enregistrement impossible.')
  } finally {
    saving.value = false
  }
}

async function remove() {
  if (!agent.value || deleting.value) return
  deleting.value = true
  try {
    await $fetch(`/api/dispatch/temporary-tiles/${agent.value.id}`, {
      method: 'DELETE',
      credentials: 'include',
    })
    toast.success('Tuile temporaire supprimée.')
    deleteVisible.value = false
    await refreshNuxtData('dispatch-employees')
    close()
  } catch (cause) {
    error.value = apiError(cause, 'Suppression impossible.')
    deleteVisible.value = false
  } finally {
    deleting.value = false
  }
}
</script>

<template>
  <ShareDialog
    :visible="visible"
    :title="title"
    :error="error"
    :busy="saving"
    :confirm-label="editing ? 'Enregistrer' : 'Ajouter'"
    @confirm="save"
    @update:visible="(open) => !open && close()"
  >
    <template #content>
      <form class="tt" @submit.prevent="save">
        <p class="tt__intro">
          <Icon name="lucide:user-round-plus" size="15" />
          <span>
            <strong>Renfort LSES</strong> : visible sur le Dispatch uniquement, sans fiche
            RH.
          </span>
        </p>

        <div class="tt__grid">
          <label>
            <span>Prénom <i>*</i></span>
            <input ref="firstInput" v-model="form.first_name" maxlength="64" required />
          </label>
          <label>
            <span>Nom</span>
            <input v-model="form.last_name" maxlength="64" />
          </label>
          <label class="tt__wide">
            <span>Téléphone</span>
            <input
              v-model="form.phone"
              maxlength="20"
              inputmode="tel"
              placeholder="555-…"
            />
          </label>
        </div>

        <section class="tt__emojis">
          <header>
            <span>Emojis de la tuile</span>
            <small>{{
              form.emojis.length
                ? 'Cliquez sur un emoji pour le retirer.'
                : 'Aucun pour l’instant.'
            }}</small>
          </header>
          <div class="tt__chosen">
            <button
              v-for="(emoji, index) in form.emojis"
              :key="`${emoji}-${index}`"
              type="button"
              class="tt__chip"
              :title="`Retirer ${emoji}`"
              @click="removeEmoji(index)"
            >
              {{ emoji }}
            </button>
          </div>

          <div class="tt__palette-head">
            <span>Ajout rapide</span>
            <button
              type="button"
              class="tt__link"
              @click="editingPalette = !editingPalette"
            >
              <Icon :name="editingPalette ? 'lucide:check' : 'lucide:pencil'" size="12" />
              {{ editingPalette ? 'Terminé' : 'Modifier la liste' }}
            </button>
          </div>
          <div class="tt__palette">
            <span v-for="emoji in palette" :key="emoji" class="tt__pick">
              <button
                type="button"
                class="tt__chip"
                :class="{ 'is-on': form.emojis.includes(emoji) }"
                :title="
                  form.emojis.includes(emoji)
                    ? `Retirer ${emoji} de la tuile`
                    : `Ajouter ${emoji} à la tuile`
                "
                @click="toggleEmoji(emoji)"
              >
                {{ emoji }}
              </button>
              <!-- Retirer de la liste : seulement en mode « Modifier la liste », par la croix. -->
              <button
                v-if="editingPalette"
                type="button"
                class="tt__chip-x"
                :disabled="savingPalette"
                :title="`Retirer ${emoji} de la liste`"
                :aria-label="`Retirer ${emoji} de la liste`"
                @click="removeFromPalette(emoji)"
              >
                <Icon name="lucide:x" size="10" />
              </button>
            </span>
            <span v-if="!palette.length" class="tt__empty">Aucun emoji proposé.</span>
          </div>

          <div class="tt__custom">
            <input
              v-model="customEmoji"
              maxlength="32"
              :placeholder="
                editingPalette ? 'Emoji à ajouter à la liste…' : 'Autre emoji…'
              "
              @keydown.enter.prevent="editingPalette ? addTypedToPalette() : addCustom()"
            />
            <button
              type="button"
              class="tt__add"
              :disabled="!customEmoji.trim() || savingPalette"
              @click="editingPalette ? addTypedToPalette() : addCustom()"
            >
              <Icon name="lucide:plus" size="13" />
              {{ editingPalette ? 'À la liste' : 'Ajouter' }}
            </button>
          </div>
        </section>

        <button
          v-if="editing"
          type="button"
          class="tt__delete"
          :disabled="deleting"
          @click="deleteVisible = true"
        >
          <Icon name="lucide:trash-2" size="14" /> Supprimer la tuile
        </button>
      </form>
    </template>
  </ShareDialog>

  <ConfirmDialog
    v-model:visible="deleteVisible"
    title="Supprimer la tuile temporaire ?"
    message="Elle est retirée du Dispatch, et sa radio éventuelle est libérée."
    confirm-label="Supprimer"
    cancel-label="Annuler"
    :busy="deleting"
    :close-on-confirm="false"
    danger
    @confirm="remove"
    @cancel="deleteVisible = false"
  />
</template>

<style scoped>
.tt {
  display: grid;
  gap: 14px;
}
.tt__intro {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0;
  padding: 9px 12px;
  border: 1px solid var(--dp-info-line);
  border-radius: 10px;
  background: var(--dp-info-soft);
  color: var(--dp-text-2);
  font-size: 12px;
  line-height: 1.45;
}
.tt__intro strong {
  color: var(--dp-text);
}
.tt__intro :deep(.iconify) {
  flex: 0 0 auto;
  color: var(--dp-info);
}
.tt__grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
}
.tt__wide {
  grid-column: 1 / -1;
}
.tt__grid label {
  display: grid;
  gap: 5px;
  color: var(--dp-text-2);
  font-size: 11px;
  font-weight: 650;
}
.tt__grid i {
  color: var(--dp-danger);
  font-style: normal;
}
.tt input {
  width: 100%;
  height: 36px;
  padding: 0 10px;
  border: 1px solid var(--dp-line);
  border-radius: 8px;
  outline: 0;
  color: var(--dp-text);
  background: var(--dp-bg);
  font-size: 13px;
}
.tt input:focus {
  border-color: var(--dp-accent-line);
}

.tt__emojis {
  display: grid;
  gap: 8px;
  padding: 12px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
}
.tt__emojis header {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 8px;
  color: var(--dp-text);
  font-size: 12px;
  font-weight: 700;
}
.tt__emojis small {
  color: var(--dp-text-dim);
  font-size: 11px;
  font-weight: 400;
}
.tt__chosen,
.tt__palette {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
  min-height: 34px;
}
.tt__chosen {
  padding: 5px;
  border: 1px dashed var(--dp-line-strong);
  border-radius: 8px;
  background: var(--dp-bg);
}
.tt__chip {
  position: relative;
  display: inline-grid;
  min-width: 32px;
  height: 32px;
  place-items: center;
  padding: 0 6px;
  border: 1px solid var(--dp-line);
  border-radius: 8px;
  background: var(--dp-panel-3);
  font-size: 17px;
  line-height: 1;
  cursor: pointer;
}
.tt__chip:hover:not(:disabled) {
  border-color: var(--dp-accent-line);
}
.tt__chip.is-on {
  border-color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.tt__pick {
  position: relative;
  display: inline-flex;
}
.tt__chip-x {
  position: absolute;
  top: -6px;
  right: -6px;
  display: grid;
  width: 16px;
  height: 16px;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 50%;
  color: #fff;
  background: var(--dp-danger);
  cursor: pointer;
}
.tt__palette-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-top: 4px;
  color: var(--dp-text-2);
  font-size: 11px;
  font-weight: 650;
}
.tt__link {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  border: 0;
  color: var(--dp-accent);
  background: none;
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
}
.tt__empty {
  align-self: center;
  color: var(--dp-text-dim);
  font-size: 11px;
  font-style: italic;
}
.tt__custom {
  display: flex;
  gap: 6px;
}
.tt__add {
  display: inline-flex;
  flex: 0 0 auto;
  align-items: center;
  gap: 5px;
  padding: 0 12px;
  border: 1px solid var(--dp-accent-line);
  border-radius: 8px;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
}
.tt__add:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}
.tt__delete {
  display: inline-flex;
  justify-self: start;
  align-items: center;
  gap: 6px;
  padding: 7px 12px;
  border: 1px solid var(--dp-danger-line);
  border-radius: 8px;
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
}
</style>
