<script setup lang="ts">
import AgentTile from "~/components/AgentTile.vue";
import EmojiField from "~/components/EmojiField.vue";
import { agentDisplayName, type Agent } from "~/utils/agent";

/** Même limite que le back (MyTileUpdateRequest), en caractères réels. */
const MAX_LENGTH = 24;

const visible = defineModel<boolean>("visible", { default: false });

const toast = useAppToast();
const panel = ref<HTMLElement | null>(null);
const input = ref<HTMLInputElement | null>(null);

const tile = ref<Agent | null>(null);
const loading = ref(false);
const saving = ref(false);
const draft = ref("");
const error = ref("");

/** Les emojis composés comptent plusieurs caractères, comme côté serveur. */
const length = computed(() => [...draft.value.trim()].length);
const cleaned = computed(() => draft.value.split(/\s+/).filter(Boolean).join(" "));

const previewAgent = computed<Agent | null>(() =>
  tile.value ? { ...tile.value, display_name: cleaned.value || null } : null,
);

async function load() {
  loading.value = true;
  error.value = "";
  try {
    tile.value = await $fetch<Agent | null>("/api/me/tile", {
      credentials: "include",
    });
    draft.value = tile.value?.display_name ?? "";
  } catch {
    tile.value = null;
    error.value = "Impossible de charger votre tuile.";
  } finally {
    loading.value = false;
  }
}

function insertEmoji(emoji: string) {
  if (!emoji) return;
  const field = input.value;
  const start = field?.selectionStart ?? draft.value.length;
  const end = field?.selectionEnd ?? draft.value.length;
  const before = draft.value.slice(0, start);
  const after = draft.value.slice(end);
  const spacer = before && !before.endsWith(" ") ? " " : "";
  draft.value = `${before}${spacer}${emoji}${after}`;
  const caret = before.length + spacer.length + emoji.length;
  void nextTick(() => {
    input.value?.focus();
    input.value?.setSelectionRange(caret, caret);
  });
}

/** Message de l'API : `detail` en texte (409, 404) ou liste de validation (422). */
function messageFromError(cause: unknown): string {
  const data =
    typeof cause === "object" && cause !== null && "data" in cause
      ? (cause.data as { detail?: unknown } | null)
      : null;
  const detail = data?.detail;
  if (typeof detail === "string") return detail;
  if (Array.isArray(detail) && typeof detail[0]?.msg === "string")
    return detail[0].msg.replace(/^Value error, /, "");
  return "Enregistrement impossible, réessayez.";
}

async function save(name: string | null) {
  if (saving.value) return;
  if (name === (tile.value?.display_name ?? null)) {
    close();
    return;
  }
  if (name && [...name].length > MAX_LENGTH) {
    error.value = `${MAX_LENGTH} caractères au plus.`;
    return;
  }
  saving.value = true;
  error.value = "";
  try {
    tile.value = await $fetch<Agent>("/api/me/tile", {
      method: "PATCH",
      body: { display_name: name },
      credentials: "include",
    });
    draft.value = tile.value.display_name ?? "";
    toast.success(
      tile.value.display_name
        ? `Votre tuile affiche maintenant « ${agentDisplayName(tile.value)} ».`
        : "Votre tuile affiche de nouveau votre prénom.",
    );
    visible.value = false;
  } catch (failure) {
    error.value = messageFromError(failure);
  } finally {
    saving.value = false;
  }
}

function close() {
  visible.value = false;
}

watch(visible, async (isVisible) => {
  if (!isVisible) return;
  await load();
  await nextTick();
  (input.value ?? panel.value)?.focus();
});
</script>

<template>
  <Teleport to="body">
    <div
      v-if="visible"
      class="tile-overlay"
      @click.self="close"
      @keydown.esc="close"
    >
      <section
        ref="panel"
        class="tile-panel"
        role="dialog"
        aria-modal="true"
        aria-labelledby="tile-title"
        tabindex="-1"
      >
        <header class="tile-header">
          <div class="tile-header__start">
            <div class="tile-header__icon" aria-hidden="true">
              <Icon name="lucide:id-card" size="18" />
            </div>
            <div class="tile-header__info">
              <h2 id="tile-title">Ma tuile</h2>
              <p>
                Le nom affiché sur votre tuile du Dispatch, visible par tout le
                monde.
              </p>
            </div>
          </div>
          <button
            type="button"
            class="tile-close"
            aria-label="Fermer"
            @click="close"
          >
            <Icon name="lucide:x" size="16" />
          </button>
        </header>

        <form
          id="tile-form"
          class="tile-body"
          novalidate
          @submit.prevent="save(cleaned || null)"
        >
          <p v-if="loading" class="tile-note">Chargement…</p>
          <p v-else-if="!tile" class="tile-note">
            Aucune tuile n'est liée à votre compte.
          </p>
          <template v-else>
            <div class="tile-preview" aria-label="Aperçu de votre tuile">
              <AgentTile v-if="previewAgent" :agent="previewAgent" />
              <small>Aperçu</small>
            </div>

            <div class="tile-fields">
              <label class="tile-field">
                <span class="tile-field__label">
                  Nom affiché
                  <small :class="{ 'is-over': length > MAX_LENGTH }"
                    >{{ length }}/{{ MAX_LENGTH }}</small
                  >
                </span>
                <input
                  ref="input"
                  v-model="draft"
                  type="text"
                  autocomplete="off"
                  :placeholder="tile.first_name"
                  :aria-invalid="length > MAX_LENGTH"
                />
              </label>
              <EmojiField
                model-value=""
                label="Emoji"
                @update:model-value="insertEmoji"
              />
            </div>
            <p class="tile-hint">
              Un nom remplace votre prénom. Des emojis seuls s'ajoutent après
              lui (« {{ tile.first_name }} 🚑 »). Vide : votre prénom, suivi de
              l'initiale de votre nom si quelqu'un porte le même. Votre nom aux
              Ressources humaines ne change pas.
            </p>
            <p v-if="error" class="tile-error" role="alert">{{ error }}</p>
          </template>
        </form>

        <footer class="tile-footer">
          <button
            v-if="tile?.display_name"
            type="button"
            class="tile-button tile-button--ghost tile-button--start"
            :disabled="saving"
            @click="save(null)"
          >
            <Icon name="lucide:rotate-ccw" size="14" /> Revenir à mon prénom
          </button>
          <button
            type="button"
            class="tile-button tile-button--ghost"
            @click="close"
          >
            Annuler
          </button>
          <button
            v-if="tile"
            type="submit"
            form="tile-form"
            class="tile-button tile-button--primary"
            :disabled="saving"
          >
            {{ saving ? "Enregistrement…" : "Enregistrer" }}
          </button>
        </footer>
      </section>
    </div>
  </Teleport>
</template>

<style scoped>
.tile-overlay {
  position: fixed;
  inset: 0;
  z-index: 1000;
  display: grid;
  place-items: center;
  padding: 24px;
  background: rgba(5, 8, 11, 0.72);
  backdrop-filter: blur(8px);
}

.tile-panel {
  display: flex;
  flex-direction: column;
  width: min(480px, 100%);
  max-height: min(720px, 92vh);
  border: 1px solid var(--dp-line-strong);
  border-radius: 16px;
  overflow: hidden;
  background: var(--dp-panel);
  box-shadow: 0 24px 80px rgba(0, 0, 0, 0.55);
}

.tile-panel:focus {
  outline: none;
}

.tile-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 18px 22px;
  border-bottom: 1px solid var(--dp-line);
  background: var(--dp-panel-2);
}

.tile-header__start {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
}

.tile-header__icon {
  display: grid;
  place-items: center;
  flex-shrink: 0;
  width: 40px;
  height: 40px;
  border: 1px solid var(--dp-accent-line);
  border-radius: 10px;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}

.tile-header h2 {
  margin: 0;
  color: var(--dp-text);
  font-size: 17px;
  font-weight: 700;
  letter-spacing: -0.02em;
}

.tile-header p {
  margin: 3px 0 0;
  color: var(--dp-text-2);
  font-size: 12px;
  line-height: 1.4;
}

.tile-close {
  display: grid;
  place-items: center;
  flex-shrink: 0;
  width: 34px;
  height: 34px;
  border: 1px solid var(--dp-line);
  border-radius: 8px;
  color: var(--dp-text-2);
  background: transparent;
  cursor: pointer;
}

.tile-close:hover {
  border-color: var(--dp-line-strong);
  color: var(--dp-text);
  background: var(--dp-panel-3);
}

.tile-body {
  display: grid;
  align-content: start;
  gap: 14px;
  min-height: 0;
  overflow-y: auto;
  padding: 18px 22px;
}

.tile-preview {
  display: grid;
  justify-items: center;
  gap: 6px;
  padding: 16px;
  border: 1px dashed var(--dp-line-strong);
  border-radius: 12px;
  background: var(--dp-bg);
}

.tile-preview small {
  color: var(--dp-text-dim);
  font-size: 10px;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}

.tile-fields {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 64px;
  align-items: end;
  gap: 8px 10px;
}

.tile-field {
  display: grid;
  gap: 5px;
}

.tile-field__label {
  display: flex;
  justify-content: space-between;
  color: var(--dp-text-2);
  font-size: 10px;
}

.tile-field__label small {
  color: var(--dp-text-dim);
  font-variant-numeric: tabular-nums;
}

.tile-field__label small.is-over {
  color: var(--dp-danger);
  font-weight: 700;
}

.tile-field input {
  min-height: 36px;
  padding: 0 10px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 13px;
}

.tile-field input[aria-invalid="true"] {
  border-color: var(--dp-danger-line);
}

.tile-hint,
.tile-note {
  margin: 0;
  color: var(--dp-text-2);
  font-size: 11px;
  line-height: 1.45;
}

.tile-error {
  margin: 0;
  padding: 8px 10px;
  border: 1px solid var(--dp-danger-line);
  border-radius: 8px;
  color: var(--dp-text);
  background: var(--dp-danger-soft);
  font-size: 12px;
}

.tile-footer {
  display: flex;
  justify-content: flex-end;
  flex-wrap: wrap;
  gap: 8px;
  padding: 14px 22px;
  border-top: 1px solid var(--dp-line);
  background: var(--dp-panel-2);
}

.tile-button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: 36px;
  padding: 0 14px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 12px;
  font-weight: 650;
  white-space: nowrap;
  cursor: pointer;
}

.tile-button:hover:not(:disabled) {
  border-color: var(--dp-line-strong);
  background: var(--dp-panel-3);
}

.tile-button:disabled {
  cursor: not-allowed;
  opacity: 0.55;
}

.tile-button--ghost {
  color: var(--dp-text-2);
  background: transparent;
}

.tile-button--start {
  margin-right: auto;
}

.tile-button--primary {
  border-color: transparent;
  color: color-mix(in srgb, var(--dp-accent) 15%, black);
  background: var(--dp-accent);
}

.tile-button--primary:hover:not(:disabled) {
  border-color: transparent;
  background: var(--dp-accent);
  filter: brightness(1.08);
}

.tile-button:focus-visible,
.tile-close:focus-visible,
.tile-field input:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}
</style>
