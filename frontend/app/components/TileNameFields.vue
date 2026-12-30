<script setup lang="ts">
/**
 * Surnom et emojis d'une tuile, chacun son champ, enregistrés dans un seul
 * texte (« Doc 🚑🩺 »). Sert dans Ma tuile et dans la fiche des Ressources humaines.
 */
import {
  TILE_NICKNAME_MAX_LENGTH,
  emojisIn,
  joinTileName,
  splitTileName,
  tileNicknameLength,
} from '~/utils/agent'

defineProps<{ firstName: string }>()
const model = defineModel<string>({ required: true })

const toast = useAppToast()
const input = useTemplateRef<HTMLInputElement>('input')
const nickname = ref('')
const emojis = ref<string[]>([])

const joined = computed(() => joinTileName(nickname.value, emojis.value))
const length = computed(() => tileNicknameLength(nickname.value))

watch(
  model,
  (text) => {
    if (text === joined.value) return
    const saved = splitTileName(text)
    nickname.value = saved.nickname
    emojis.value = saved.emojis
  },
  { immediate: true },
)
watch(joined, (text) => (model.value = text))

/** Emojis tapés à la fin du surnom : ils passent dans la liste. */
function moveEmojis() {
  const typed = splitTileName(nickname.value)
  nickname.value = typed.nickname
  emojis.value.push(...typed.emojis)
}

function addEmojis(text: string) {
  const added = emojisIn(text)
  if (added.length) emojis.value.push(...added)
  else if (text) toast.error('Aucun emoji reconnu dans ce texte.')
}

defineExpose({ focus: () => input.value?.focus() })
</script>

<template>
  <div class="tile-name">
    <label class="tile-name__field">
      <span class="tile-name__label">
        Surnom
        <small :class="{ 'is-over': length > TILE_NICKNAME_MAX_LENGTH }"
          >{{ length }}/{{ TILE_NICKNAME_MAX_LENGTH }}</small
        >
      </span>
      <input
        ref="input"
        v-model="nickname"
        type="text"
        autocomplete="off"
        :placeholder="`${firstName} (prénom)`"
        :aria-invalid="length > TILE_NICKNAME_MAX_LENGTH"
        @change="moveEmojis"
      />
    </label>
    <div class="tile-name__field">
      <span class="tile-name__label">
        Emojis
        <button
          v-if="emojis.length"
          type="button"
          class="tile-emojis__clear"
          @click="emojis = []"
        >
          Tout retirer ({{ emojis.length }})
        </button>
      </span>
      <div class="tile-emojis__list">
        <button
          v-for="(emoji, index) in emojis"
          :key="index"
          type="button"
          :aria-label="`Retirer ${emoji}`"
          title="Cliquez pour retirer"
          @click="emojis.splice(index, 1)"
        >
          {{ emoji }}
        </button>
        <small v-if="!emojis.length">Aucun emoji</small>
        <EmojiPicker label="Ajouter un emoji" multiple @update:model-value="addEmojis">
          Ajouter
        </EmojiPicker>
      </div>
    </div>
  </div>
</template>

<style scoped>
.tile-name {
  display: grid;
  gap: 14px;
}
.tile-name__field {
  display: grid;
  min-width: 0;
  align-content: start;
  gap: 5px;
}
.tile-name__label {
  display: flex;
  justify-content: space-between;
  color: var(--dp-text-2);
  font-size: 10px;
}
.tile-name__label small {
  color: var(--dp-text-dim);
  font-size: 10px;
  font-variant-numeric: tabular-nums;
}
.tile-name__label small.is-over {
  color: var(--dp-danger);
  font-weight: 700;
}
.tile-name__field > input {
  width: 100%;
  min-height: 38px;
  padding: 0 10px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 13px;
}
.tile-name__field > input:focus-visible {
  border-color: var(--dp-accent);
  outline: 0;
}
.tile-name__field > input[aria-invalid='true'] {
  border-color: var(--dp-danger-line);
}
.tile-emojis__list {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 2px;
  min-height: 38px;
  max-height: 130px;
  overflow-y: auto;
  padding: 2px 6px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  background: var(--dp-bg);
}
.tile-emojis__list small {
  padding-left: 4px;
  color: var(--dp-text-dim);
  font-size: 11px;
}
.tile-emojis__list > button {
  display: grid;
  width: 30px;
  height: 30px;
  place-items: center;
  padding: 0;
  border: 1px solid transparent;
  border-radius: 7px;
  background: transparent;
  font-size: 18px;
  line-height: 1;
  cursor: pointer;
}
.tile-emojis__list > button:hover,
.tile-emojis__list > button:focus-visible {
  border-color: var(--dp-danger-line);
  outline: 0;
  background: var(--dp-danger-soft);
}
.tile-emojis__clear {
  padding: 0;
  border: 0;
  color: var(--dp-text-2);
  background: none;
  font: inherit;
  cursor: pointer;
}
.tile-emojis__clear:hover {
  color: var(--dp-danger);
}

.tile-emojis__list .emoji-picker {
  --emoji-size: 28px;
  --emoji-width: 86px;
  --emoji-radius: 7px;
  margin-left: auto;
}
</style>
