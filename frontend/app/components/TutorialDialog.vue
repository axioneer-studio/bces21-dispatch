<script setup lang="ts">
import { TUTORIALS } from '~/utils/tutorials'
import type { PageAccessUser } from '~/utils/pageAccess'

/** Choix d'un tutoriel : seuls ceux des pages auxquelles le compte a accès. */
const visible = defineModel<boolean>('visible', { default: false })

const tour = useTutorial()
const panel = ref<HTMLElement | null>(null)
const user = ref<PageAccessUser | null>(null)
const loading = ref(false)

const canSee = (page: string) => canSeePage(user.value, page)

const route = useRoute()
const search = ref('')

const PAGES = NAV_ITEMS

/** Page ouverte en ce moment : ses visites passent en tête. */
const currentPage = computed(
  () =>
    PAGES.find((item) => route.path === item.to || route.path.startsWith(`${item.to}/`))
      ?.page ?? null,
)

const normalize = (value: string) =>
  value.toLocaleLowerCase('fr').normalize('NFD').replace(/[̀-ͯ]/g, '')

const groups = computed(() => {
  const query = normalize(search.value.trim())
  const list = PAGES.map((item) => ({
    ...item,
    current: item.page === currentPage.value,
    tutorials: TUTORIALS.filter(
      (tutorial) =>
        tutorial.page === item.page &&
        (!query ||
          normalize(`${item.label} ${tutorial.title} ${tutorial.description}`).includes(
            query,
          )),
    ),
  })).filter((group) => group.tutorials.length && canSee(group.page))
  return [
    ...list.filter((group) => group.current),
    ...list.filter((group) => !group.current),
  ]
})

/** Visites suivies parmi celles que ce compte peut lancer. */
const progress = computed(() => {
  const available = TUTORIALS.filter((tutorial) => canSee(tutorial.page))
  return {
    done: available.filter((tutorial) => tour.done.value.includes(tutorial.id)).length,
    total: available.length,
  }
})

watch(visible, async (open) => {
  if (!open) return
  search.value = ''
  tour.loadDone()
  await nextTick()
  panel.value?.focus()
  loading.value = true
  try {
    user.value = await $fetch<PageAccessUser>('/api/me', { credentials: 'include' })
  } catch {
    user.value = null
  } finally {
    loading.value = false
  }
})

function close() {
  visible.value = false
}

function begin(id: string) {
  close()
  tour.start(id, canSee)
}

function stepCount(id: string) {
  const tutorial = TUTORIALS.find((item) => item.id === id)
  const count =
    tutorial?.steps.filter((step) => !step.requires || canSee(step.requires)).length ?? 0
  return `${count} étape${count > 1 ? 's' : ''}`
}
</script>

<template>
  <Teleport to="body">
    <div
      v-if="visible"
      class="tuto-overlay"
      @click.self="close"
      @keydown.esc.stop="close"
    >
      <section
        ref="panel"
        class="tuto-panel"
        role="dialog"
        aria-modal="true"
        aria-labelledby="tuto-title"
        tabindex="-1"
      >
        <header class="tuto-header">
          <div class="tuto-header__start">
            <div class="tuto-header__icon" aria-hidden="true">
              <Icon name="lucide:compass" size="18" />
            </div>
            <div class="tuto-header__info">
              <h2 id="tuto-title">Visites guidées</h2>
              <p>
                Choisissez ce que vous voulez découvrir : chaque étape vous montre
                l’endroit de la page concerné. Une visite ne modifie rien.
              </p>
            </div>
          </div>
          <span
            v-if="user && progress.total"
            class="tuto-progress"
            :title="`${progress.done} visite(s) suivie(s) sur ${progress.total}`"
          >
            <strong>{{ progress.done }}</strong>/{{ progress.total }}
            <small>vues</small>
          </span>
          <button type="button" class="tuto-close" aria-label="Fermer" @click="close">
            <Icon name="lucide:x" size="16" />
          </button>
        </header>

        <label v-if="user" class="tuto-search">
          <Icon name="lucide:search" size="14" aria-hidden="true" />
          <input
            v-model="search"
            type="search"
            placeholder="Rechercher une visite (lit, astreinte, rôle…)"
            aria-label="Rechercher une visite guidée"
          />
        </label>

        <div class="tuto-body">
          <p v-if="loading && !user" class="tuto-empty">Chargement…</p>
          <p v-else-if="!groups.length && search.trim()" class="tuto-empty">
            Aucune visite pour « {{ search.trim() }} ».
          </p>
          <p v-else-if="!groups.length" class="tuto-empty">
            Aucune visite guidée pour les pages auxquelles vous avez accès.
          </p>
          <section v-for="group in groups" :key="group.page" class="tuto-group">
            <h3>
              <Icon :name="group.icon" size="14" /> {{ group.label }}
              <span v-if="group.current" class="tuto-group__here">Cette page</span>
            </h3>
            <ul>
              <li v-for="tutorial in group.tutorials" :key="tutorial.id">
                <button type="button" class="tuto-card" @click="begin(tutorial.id)">
                  <span class="tuto-card__icon" aria-hidden="true"
                    ><Icon :name="tutorial.icon" size="16"
                  /></span>
                  <span class="tuto-card__text">
                    <strong>{{ tutorial.title }}</strong>
                    <small>{{ tutorial.description }}</small>
                  </span>
                  <span class="tuto-card__meta">
                    <span
                      v-if="tour.done.value.includes(tutorial.id)"
                      class="tuto-card__done"
                      title="Déjà suivi"
                      ><Icon name="lucide:check" size="12" /> Vu</span
                    >
                    <small>{{ stepCount(tutorial.id) }}</small>
                  </span>
                </button>
              </li>
            </ul>
          </section>
        </div>
      </section>
    </div>
  </Teleport>
</template>

<style scoped>
.tuto-overlay {
  position: fixed;
  inset: 0;
  z-index: 1000;
  display: grid;
  place-items: center;
  padding: 24px;
  background: rgba(5, 8, 11, 0.72);
  backdrop-filter: blur(8px);
}

.tuto-panel {
  display: flex;
  flex-direction: column;
  width: min(620px, 100%);
  max-height: min(760px, 92vh);
  border: 1px solid var(--dp-line-strong);
  border-radius: 16px;
  overflow: hidden;
  background: var(--dp-panel);
  box-shadow: 0 24px 80px rgba(0, 0, 0, 0.55);
}

.tuto-panel:focus {
  outline: none;
}

.tuto-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 18px 22px;
  border-bottom: 1px solid var(--dp-line);
  background: var(--dp-panel-2);
}

.tuto-header__start {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
}

.tuto-header__icon {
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

.tuto-header__info {
  min-width: 0;
}

.tuto-header h2 {
  margin: 0;
  color: var(--dp-text);
  font-size: 17px;
  font-weight: 700;
  letter-spacing: -0.02em;
}

.tuto-header p {
  margin: 3px 0 0;
  color: var(--dp-text-2);
  font-size: 12px;
  line-height: 1.4;
}

.tuto-close {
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

.tuto-close:hover {
  border-color: var(--dp-line-strong);
  color: var(--dp-text);
  background: var(--dp-panel-3);
}

.tuto-progress {
  display: inline-flex;
  align-items: baseline;
  gap: 3px;
  flex-shrink: 0;
  margin-left: auto;
  padding: 5px 10px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  color: var(--dp-text-2);
  font-size: 12px;
  font-variant-numeric: tabular-nums;
}

.tuto-progress strong {
  color: var(--dp-accent);
  font-size: 13px;
}

.tuto-progress small {
  margin-left: 2px;
  color: var(--dp-text-dim);
  font-size: 11px;
}

.tuto-search {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 14px 22px 0;
  padding: 0 12px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  color: var(--dp-text-dim);
  background: var(--dp-panel-2);
}

.tuto-search:focus-within {
  border-color: var(--dp-accent-line);
}

.tuto-search input {
  flex: 1;
  min-width: 0;
  height: 36px;
  border: 0;
  outline: none;
  color: var(--dp-text);
  background: transparent;
  font: inherit;
  font-size: 13px;
}

.tuto-group__here {
  margin-left: 4px;
  padding: 2px 7px;
  border: 1px solid var(--dp-accent-line);
  border-radius: 999px;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
  font-size: 10px;
  letter-spacing: 0.04em;
}

.tuto-body {
  display: grid;
  gap: 18px;
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 16px 22px 20px;
}

.tuto-empty {
  margin: 0;
  color: var(--dp-text-2);
  font-size: 12px;
}

.tuto-group h3 {
  display: flex;
  align-items: center;
  gap: 7px;
  margin: 0 0 8px;
  color: var(--dp-text-2);
  font-size: 11px;
  font-weight: 700;
  letter-spacing: 0.04em;
  text-transform: uppercase;
}

.tuto-group ul {
  display: grid;
  gap: 8px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.tuto-card {
  display: flex;
  align-items: center;
  gap: 12px;
  width: 100%;
  padding: 10px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  color: var(--dp-text);
  background: var(--dp-panel-2);
  font: inherit;
  text-align: left;
  cursor: pointer;
  transition:
    border-color 0.15s ease,
    background 0.15s ease;
}

.tuto-card:hover,
.tuto-card:focus-visible {
  border-color: var(--dp-accent-line);
  background: var(--dp-panel-3);
}

.tuto-card:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}

.tuto-card__icon {
  display: grid;
  place-items: center;
  flex-shrink: 0;
  width: 32px;
  height: 32px;
  border-radius: 9px;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}

.tuto-card__text {
  display: grid;
  flex: 1;
  gap: 2px;
  min-width: 0;
}

.tuto-card__text strong {
  font-size: 13px;
}

.tuto-card__text small {
  color: var(--dp-text-2);
  font-size: 11.5px;
  line-height: 1.4;
}

.tuto-card__meta {
  display: grid;
  justify-items: end;
  gap: 3px;
  flex-shrink: 0;
}

.tuto-card__meta small {
  color: var(--dp-text-dim);
  font-size: 11px;
}

.tuto-card__done {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  color: var(--dp-accent);
  font-size: 11px;
  font-weight: 600;
}
</style>
