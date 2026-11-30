<script setup lang="ts">
import AgentTile from "~/components/AgentTile.vue";
import EmojiField from "~/components/EmojiField.vue";
import { agentDisplayName, type Agent } from "~/utils/agent";

/** Même limite que le back (MyTileUpdateRequest), en caractères réels. */
const MAX_LENGTH = 24;
/** L'image est recadrée au centre en carré de 256 px avant l'envoi (512 Ko au plus côté serveur). */
const AVATAR_SIZE = 256;
const MAX_SOURCE_BYTES = 10 * 1024 * 1024;

const visible = defineModel<boolean>("visible", { default: false });
const props = defineProps<{
  /** Image de profil actuelle du compte ; null : les initiales. */
  avatarUrl: string | null;
  /** Stockage des images (S3) configuré côté serveur ; sinon la section est masquée. */
  canUploadAvatar: boolean;
  /** Message court du compte, visible par tous dans le détail de sa tuile. */
  profileMessage: string | null;
  initials: string;
}>();
const emit = defineEmits<{
  "avatar-changed": [url: string | null];
  "profile-message-changed": [message: string | null];
}>();

/** Même limite que le back (ProfileMessageUpdateRequest), en caractères réels. */
const MESSAGE_MAX_LENGTH = 255;
const messageDraft = ref("");
const messageLength = computed(() => [...messageDraft.value.trim()].length);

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

// --- Image de profil : gardée en attente jusqu'à « Enregistrer » ---

const pendingImage = ref<Blob | null>(null);
const pendingPreview = ref<string | null>(null);
const removeImage = ref(false);
const preparing = ref(false);

const shownAvatar = computed(
  () => pendingPreview.value ?? (removeImage.value ? null : props.avatarUrl),
);
const imageChanged = computed(
  () => pendingImage.value !== null || removeImage.value,
);

function clearPendingImage() {
  if (pendingPreview.value) URL.revokeObjectURL(pendingPreview.value);
  pendingPreview.value = null;
  pendingImage.value = null;
  removeImage.value = false;
}

/** Recadrage au centre et réduction dans le navigateur ; un GIF animé devient fixe. */
async function toAvatarBlob(file: File): Promise<Blob> {
  const bitmap = await createImageBitmap(file);
  const side = Math.min(bitmap.width, bitmap.height);
  const canvas = document.createElement("canvas");
  canvas.width = AVATAR_SIZE;
  canvas.height = AVATAR_SIZE;
  const context = canvas.getContext("2d");
  if (!context) throw new Error("canvas indisponible");
  context.imageSmoothingQuality = "high";
  context.drawImage(
    bitmap,
    (bitmap.width - side) / 2,
    (bitmap.height - side) / 2,
    side,
    side,
    0,
    0,
    AVATAR_SIZE,
    AVATAR_SIZE,
  );
  bitmap.close();
  // Sans encodeur WebP (Safari), le navigateur rend du PNG, accepté aussi.
  const blob = await new Promise<Blob | null>((resolve) =>
    canvas.toBlob(resolve, "image/webp", 0.9),
  );
  if (!blob) throw new Error("encodage impossible");
  return blob;
}

async function onFileChosen(event: Event) {
  const target = event.target as HTMLInputElement;
  const file = target.files?.[0];
  target.value = "";
  if (!file) return;
  error.value = "";
  if (file.size > MAX_SOURCE_BYTES) {
    error.value = "Image trop lourde : 10 Mo au plus.";
    return;
  }
  preparing.value = true;
  try {
    const blob = await toAvatarBlob(file);
    clearPendingImage();
    pendingImage.value = blob;
    pendingPreview.value = URL.createObjectURL(blob);
  } catch {
    error.value = "Image illisible : choisissez un PNG, un JPEG ou un WebP.";
  } finally {
    preparing.value = false;
  }
}

function onRemoveImage() {
  clearPendingImage();
  removeImage.value = Boolean(props.avatarUrl);
}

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

/** Enregistre l'image, le nom puis le message, chacun seulement s'il a changé. */
async function save(name: string | null) {
  if (saving.value || preparing.value) return;
  const nameChanged = name !== (tile.value?.display_name ?? null);
  const message = messageDraft.value.trim() || null;
  const messageChanged = message !== (props.profileMessage ?? null);
  if (!nameChanged && !imageChanged.value && !messageChanged) {
    close();
    return;
  }
  if (nameChanged && name && [...name].length > MAX_LENGTH) {
    error.value = `${MAX_LENGTH} caractères au plus.`;
    return;
  }
  if (messageLength.value > MESSAGE_MAX_LENGTH) {
    error.value = `Message : ${MESSAGE_MAX_LENGTH} caractères au plus.`;
    return;
  }
  saving.value = true;
  error.value = "";
  const done: string[] = [];
  try {
    if (pendingImage.value) {
      const result = await $fetch<{ avatar_url: string | null }>(
        "/api/me/avatar",
        {
          method: "PUT",
          body: pendingImage.value,
          headers: { "Content-Type": pendingImage.value.type || "image/png" },
          credentials: "include",
        },
      );
      emit("avatar-changed", result.avatar_url);
      clearPendingImage();
      done.push("Image de profil enregistrée.");
    } else if (removeImage.value) {
      await $fetch("/api/me/avatar", {
        method: "DELETE",
        credentials: "include",
      });
      emit("avatar-changed", null);
      clearPendingImage();
      done.push("Image de profil retirée.");
    }
    if (nameChanged) {
      tile.value = await $fetch<Agent>("/api/me/tile", {
        method: "PATCH",
        body: { display_name: name },
        credentials: "include",
      });
      draft.value = tile.value.display_name ?? "";
      done.push(
        tile.value.display_name
          ? `Votre tuile affiche maintenant « ${agentDisplayName(tile.value)} ».`
          : "Votre tuile affiche de nouveau votre prénom.",
      );
    }
    if (messageChanged) {
      const result = await $fetch<{ profile_message: string | null }>(
        "/api/me/profile-message",
        {
          method: "PUT",
          body: { message },
          credentials: "include",
        },
      );
      emit("profile-message-changed", result.profile_message);
      messageDraft.value = result.profile_message ?? "";
      done.push(
        result.profile_message ? "Message enregistré." : "Message retiré.",
      );
    }
    toast.success(done.join(" "));
    visible.value = false;
  } catch (failure) {
    error.value = messageFromError(failure);
    if (done.length) toast.success(done.join(" "));
  } finally {
    saving.value = false;
  }
}

function close() {
  visible.value = false;
}

watch(visible, async (isVisible) => {
  clearPendingImage();
  if (!isVisible) return;
  messageDraft.value = props.profileMessage ?? "";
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
            <div v-if="props.canUploadAvatar" class="tile-avatar">
              <span class="tile-avatar__image" aria-hidden="true">
                <img v-if="shownAvatar" :src="shownAvatar" alt="" />
                <template v-else>{{ props.initials }}</template>
              </span>
              <div class="tile-avatar__info">
                <span class="tile-field__label">Image de profil</span>
                <div class="tile-avatar__actions">
                  <!-- Champ fichier dans sa label : le navigateur ouvre l'explorateur
                       lui-même, sans click() en JavaScript (refusé par certains). -->
                  <label
                    class="tile-button tile-avatar__pick"
                    :class="{ 'is-disabled': preparing || saving }"
                  >
                    <input
                      class="tile-avatar__file"
                      type="file"
                      accept="image/png,image/jpeg,image/webp,image/gif,image/avif"
                      :disabled="preparing || saving"
                      @change="onFileChosen"
                    />
                    <Icon
                      :name="preparing ? 'lucide:loader-circle' : 'lucide:image-up'"
                      size="14"
                      :class="{ 'tile-spin': preparing }"
                    />
                    {{ shownAvatar ? "Changer" : "Choisir une image" }}
                  </label>
                  <button
                    v-if="shownAvatar"
                    type="button"
                    class="tile-button tile-button--ghost"
                    :disabled="preparing || saving"
                    @click="onRemoveImage"
                  >
                    <Icon name="lucide:trash-2" size="14" /> Retirer
                  </button>
                </div>
              </div>
            </div>

            <div class="tile-preview" aria-label="Aperçu de votre tuile">
              <AgentTile
                v-if="previewAgent"
                :agent="previewAgent"
                :detail="false"
              />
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
            <label class="tile-field">
              <span class="tile-field__label">
                Message
                <small
                  :class="{ 'is-over': messageLength > MESSAGE_MAX_LENGTH }"
                  >{{ messageLength }}/{{ MESSAGE_MAX_LENGTH }}</small
                >
              </span>
              <textarea
                v-model="messageDraft"
                class="tile-field__message"
                rows="3"
                :aria-invalid="messageLength > MESSAGE_MAX_LENGTH"
              />
            </label>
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

.tile-avatar {
  display: flex;
  align-items: center;
  gap: 14px;
}

.tile-avatar__image {
  display: grid;
  place-items: center;
  flex: 0 0 64px;
  width: 64px;
  height: 64px;
  overflow: hidden;
  border: 1px solid var(--dp-line-strong);
  border-radius: 50%;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
  font-size: 20px;
  font-weight: 700;
}

.tile-avatar__image img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.tile-avatar__info {
  display: grid;
  gap: 6px;
  min-width: 0;
}

.tile-avatar__actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.tile-avatar__pick {
  position: relative;
}

.tile-avatar__pick.is-disabled {
  cursor: not-allowed;
  opacity: 0.55;
}

.tile-avatar__pick:focus-within {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}

/* Invisible mais présent : il reste joignable au clavier (Tab, puis Espace). */
.tile-avatar__file {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip-path: inset(50%);
  opacity: 0;
  white-space: nowrap;
}

.tile-spin {
  animation: tile-spin 1s linear infinite;
}

@keyframes tile-spin {
  to {
    transform: rotate(360deg);
  }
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

.tile-field__message {
  min-height: 72px;
  padding: 8px 10px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 13px;
  line-height: 1.45;
  resize: vertical;
}

.tile-field input[aria-invalid="true"],
.tile-field__message[aria-invalid="true"] {
  border-color: var(--dp-danger-line);
}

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
.tile-field input:focus-visible,
.tile-field__message:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}
</style>
