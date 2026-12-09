<script setup lang="ts">
import { agentDisplayName, type Agent } from "~/utils/agent";
import { useDispatchStore } from "~/composables/useDispatchStore";
import { fetchSnapshot } from "~/composables/useDispatchApi";
import { useTileDetail } from "~/composables/useTileDetail";

interface ProfileTraining {
  id: number;
  name: string;
  emoji: string | null;
  category: string;
  status: "lead" | "second" | "validated" | "in_progress" | string;
}

interface EmployeeProfile {
  id: number;
  first_name: string;
  last_name: string;
  display_name: string | null;
  phone: string | null;
  birth_date: string | null;
  age: number | null;
  grade_name: string | null;
  grade_color: string | null;
  competencies: string[];
  avatar_url: string | null;
  /** Description du compte lié, choisie dans Ma tuile. */
  profile_message: string | null;
  trainings: ProfileTraining[];
  astreinte_validated: boolean;
  can_validate_astreinte: boolean;
}

const STATUS_LABELS: Record<string, string> = {
  lead: "Responsable",
  second: "Second",
  validated: "Validé",
  in_progress: "En cours",
};

/** Ordre d'affichage des statuts de formation. */
const STATUS_ORDER: Record<string, number> = {
  lead: 0,
  second: 1,
  validated: 2,
  in_progress: 3,
};

const CATEGORY_LABELS: Record<string, string> = {
  pole: "Pôles",
  specialty: "Spécialités",
};

const { employeeId, close, slotKind } = useTileDetail();
const dispatchStore = useDispatchStore();

const spectator = useSpectator();
const astreintePending = computed(() =>
  !spectator.value &&
  employeeId.value !== null &&
  slotKind.value === "astreinte" &&
  profile.value?.can_validate_astreinte === true,
);

const astreinteError = ref("");

async function validateAstretien() {
  if (employeeId.value === null) return;
  astreinteError.value = "";
  try {
    const result = await dispatchStore.validateAstretien(employeeId.value);
    if (profile.value) profile.value.astreinte_validated = result.astreinte_validated;
    // Rafraîchir le snapshot pour que l'icône disparaisse immédiatement des tuiles.
    const snap = await fetchSnapshot();
    dispatchStore.applySnapshot(snap);
    // Le snapshot ne contient pas les employés : actualiser aussi leur état
    // pour retirer l’icône de la tuile après chaque validation.
    await refreshNuxtData("dispatch-employees");
  } catch (cause: any) {
    astreinteError.value = cause?.data?.detail || "Validation impossible.";
  }
}

const profile = ref<EmployeeProfile | null>(null);
const loading = ref(false);
const error = ref("");
const avatarFailed = ref(false);
const closeButton = ref<HTMLButtonElement | null>(null);

const visible = computed(() => employeeId.value !== null);

const tileName = computed(() =>
  profile.value ? agentDisplayName(profile.value as unknown as Agent) : "",
);
const fullName = computed(() =>
  profile.value
    ? [profile.value.first_name, profile.value.last_name]
        .filter(Boolean)
        .join(" ")
    : "",
);
const initials = computed(() =>
  fullName.value
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((word) => word[0]?.toLocaleUpperCase("fr"))
    .join(""),
);
const avatar = computed(() =>
  avatarFailed.value ? null : (profile.value?.avatar_url ?? null),
);

/** Date ISO (AAAA-MM-JJ) lue en UTC : pas de décalage d'un jour selon le fuseau. */
const birthDate = computed(() => {
  const value = profile.value?.birth_date;
  if (!value) return null;
  return new Intl.DateTimeFormat("fr-FR", {
    day: "numeric",
    month: "long",
    year: "numeric",
    timeZone: "UTC",
  }).format(new Date(`${value}T00:00:00Z`));
});

const trainingGroups = computed(() => {
  const groups = new Map<string, ProfileTraining[]>();
  for (const training of profile.value?.trainings ?? []) {
    const list = groups.get(training.category) ?? [];
    list.push(training);
    groups.set(training.category, list);
  }
  return [...groups.entries()].map(([category, trainings]) => ({
    category,
    label: CATEGORY_LABELS[category] ?? category,
    trainings: [...trainings].sort(
      (a, b) => (STATUS_ORDER[a.status] ?? 99) - (STATUS_ORDER[b.status] ?? 99),
    ),
  }));
});

async function load(id: number) {
  loading.value = true;
  error.value = "";
  profile.value = null;
  avatarFailed.value = false;
  try {
    const result = await $fetch<EmployeeProfile>(
      `/api/employees/${id}/profile`,
      { credentials: "include" },
    );
    // Une autre tuile a pu être ouverte entre-temps.
    if (employeeId.value === id) profile.value = result;
  } catch {
    if (employeeId.value === id)
      error.value = "Impossible de charger le détail de cette tuile.";
  } finally {
    if (employeeId.value === id) loading.value = false;
  }
}

watch(employeeId, async (id) => {
  if (id === null) return;
  await load(id);
  await nextTick();
  closeButton.value?.focus();
});
</script>

<template>
  <Teleport to="body">
    <div
      v-if="visible"
      class="td-overlay"
      @click.self="close"
      @keydown.esc="close"
    >
      <section
        class="td-card"
        data-tour="tile-detail"
        role="dialog"
        aria-modal="true"
        aria-labelledby="td-name"
        :style="
          profile?.grade_color
            ? { '--td-grade': profile.grade_color }
            : undefined
        "
      >
        <div class="td-banner" aria-hidden="true" />
        <button
          ref="closeButton"
          type="button"
          class="td-close"
          aria-label="Fermer"
          @click="close"
        >
          <Icon name="lucide:x" size="16" />
        </button>
        <button
          v-if="astreintePending && profile?.astreinte_validated !== true"
          type="button"
          class="td-close td-close--astreinte"
          aria-label="Valider l’astreinte"
          title="Valider l’astreinte"
          @click="validateAstretien"
        >
          <Icon name="lucide:shield-check" size="16" />
        </button>
        <span v-if="astreinteError" class="td-state td-state--error">{{ astreinteError }}</span>
        <span class="td-avatar" aria-hidden="true">
          <img
            v-if="avatar"
            :src="avatar"
            alt=""
            @error="avatarFailed = true"
          />
          <template v-else>{{ initials }}</template>
        </span>

        <div class="td-body">
          <p v-if="loading" class="td-state">Chargement…</p>
          <p v-else-if="error" class="td-state td-state--error" role="alert">
            {{ error }}
          </p>
          <template v-else-if="profile">
            <header class="td-identity">
              <h2 id="td-name">{{ tileName }}</h2>
              <p class="td-identity__line">
                <span>{{ fullName }}</span>
                <span v-if="profile.grade_name" class="td-grade">
                  <span class="td-grade__dot" />{{ profile.grade_name }}
                </span>
              </p>
              <p
                v-if="profile.competencies.length"
                class="td-badges"
                data-tour="tile-detail-competencies"
                aria-label="Compétences"
              >
                <span
                  v-for="(competency, index) in profile.competencies"
                  :key="`${competency}-${index}`"
                  >{{ competency }}</span
                >
              </p>
            </header>

            <section
              class="td-section"
              data-tour="tile-detail-info"
              aria-labelledby="td-info-title"
            >
              <h3 id="td-info-title">Informations</h3>
              <dl class="td-info">
                <div>
                  <dt><Icon name="lucide:phone" size="13" /> Téléphone</dt>
                  <dd :class="{ 'td-empty': !profile.phone }">
                    {{ profile.phone || "Non renseigné" }}
                  </dd>
                </div>
                <div>
                  <dt><Icon name="lucide:cake" size="13" /> Naissance</dt>
                  <dd v-if="birthDate">
                    {{ birthDate }}
                    <span class="td-age">· {{ profile.age }} ans</span>
                  </dd>
                  <dd v-else class="td-empty">Non renseignée</dd>
                </div>
              </dl>
            </section>

            <section
              v-if="profile.profile_message"
              class="td-section"
              aria-labelledby="td-message-title"
            >
              <h3 id="td-message-title">Description</h3>
              <p class="td-message">{{ profile.profile_message }}</p>
            </section>

            <section
              class="td-section td-section--trainings"
              data-tour="tile-detail-trainings"
              aria-labelledby="td-training-title"
            >
              <h3 id="td-training-title">Formations</h3>
              <p v-if="!trainingGroups.length" class="td-empty">
                Aucune formation.
              </p>
              <!-- Seule la liste défile ; les titres de groupe restent en haut. -->
              <div v-else class="td-trainings-scroll" tabindex="0">
                <div
                  v-for="group in trainingGroups"
                  :key="group.category"
                  class="td-group"
                >
                  <h4>{{ group.label }}</h4>
                  <ul class="td-trainings">
                    <li v-for="training in group.trainings" :key="training.id">
                      <span class="td-trainings__emoji" aria-hidden="true">
                        <template v-if="training.emoji">{{
                          training.emoji
                        }}</template>
                        <Icon v-else name="lucide:badge-check" size="15" />
                      </span>
                      <span class="td-trainings__name">{{
                        training.name
                      }}</span>
                      <span
                        class="td-status"
                        :class="`td-status--${training.status}`"
                        >{{
                          STATUS_LABELS[training.status] ?? training.status
                        }}</span
                      >
                    </li>
                  </ul>
                </div>
              </div>
            </section>
          </template>
        </div>
      </section>
    </div>
  </Teleport>
</template>

<style scoped>
.td-overlay {
  position: fixed;
  inset: 0;
  z-index: 1000;
  display: grid;
  place-items: center;
  padding: 24px;
  background: rgba(5, 8, 11, 0.72);
  backdrop-filter: blur(8px);
}

.td-card {
  --td-grade: var(--dp-accent);
  position: relative;
  display: flex;
  flex-direction: column;
  width: min(420px, 100%);
  max-height: min(760px, 92vh);
  border: 1px solid var(--dp-line-strong);
  border-radius: 16px;
  overflow: hidden;
  background: var(--dp-panel);
  box-shadow: 0 24px 80px rgba(0, 0, 0, 0.55);
}

.td-banner {
  flex: 0 0 104px;
  background:
    radial-gradient(
      120% 140% at 0% 0%,
      color-mix(in srgb, var(--td-grade) 85%, white) 0%,
      transparent 60%
    ),
    linear-gradient(
      135deg,
      var(--td-grade),
      color-mix(in srgb, var(--td-grade) 35%, var(--dp-panel))
    );
}

.td-close {
  position: absolute;
  top: 10px;
  right: 10px;
  display: grid;
  place-items: center;
  width: 32px;
  height: 32px;
  border: 0;
  border-radius: 50%;
  color: #fff;
  background: rgba(0, 0, 0, 0.45);
  cursor: pointer;
}

.td-close:hover {
  background: rgba(0, 0, 0, 0.65);
}

.td-close--astreinte {
  right: 52px;
  background: var(--dp-warn);
}

.td-close--astreinte:hover:not(:disabled) {
  background: color-mix(in srgb, var(--dp-warn) 80%, white);
}

.td-close:focus-visible {
  outline: 2px solid #fff;
  outline-offset: 2px;
}

.td-avatar {
  position: absolute;
  top: 58px;
  left: 18px;
  display: grid;
  place-items: center;
  width: 92px;
  height: 92px;
  overflow: hidden;
  border: 6px solid var(--dp-panel);
  border-radius: 50%;
  color: var(--dp-accent);
  background: color-mix(in srgb, var(--dp-accent) 22%, var(--dp-panel));
  font-size: 28px;
  font-weight: 700;
}

.td-avatar img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

/* La carte ne défile pas : la liste des formations prend la place qui reste
   et défile seule. Sur un écran très bas, le corps défile en dernier recours. */
.td-body {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 12px;
  min-height: 0;
  overflow-y: auto;
  padding: 56px 16px 16px;
}

.td-body > * {
  flex-shrink: 0;
}

.td-state {
  margin: 0;
  padding: 8px 2px;
  color: var(--dp-text-2);
  font-size: 13px;
}

.td-state--error {
  color: color-mix(in srgb, var(--dp-danger) 55%, var(--dp-lift));
}

.td-identity {
  display: grid;
  gap: 4px;
  padding: 0 4px;
}

.td-identity h2 {
  margin: 0;
  overflow-wrap: anywhere;
  color: var(--dp-text);
  font-size: 21px;
  font-weight: 800;
  letter-spacing: -0.01em;
}

.td-identity__line {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px 10px;
  margin: 0;
  color: var(--dp-text-2);
  font-size: 13px;
}

.td-grade {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 2px 8px;
  border: 1px solid color-mix(in srgb, var(--td-grade) 45%, transparent);
  border-radius: 999px;
  color: var(--dp-text);
  background: color-mix(in srgb, var(--td-grade) 14%, transparent);
  font-size: 11px;
  font-weight: 650;
}

.td-grade__dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--td-grade);
}

.td-badges {
  display: inline-flex;
  flex-wrap: wrap;
  gap: 2px;
  justify-self: start;
  margin: 4px 0 0;
  padding: 3px 6px;
  border: 1px solid var(--dp-line);
  border-radius: 8px;
  background: var(--dp-bg);
  font-size: 15px;
  line-height: 1.2;
}

.td-section {
  display: grid;
  gap: 10px;
  padding: 12px 14px;
  border-radius: 12px;
  background: var(--dp-bg);
}

.td-section h3 {
  margin: 0;
  color: var(--dp-text);
  font-size: 12px;
  font-weight: 700;
}

.td-info {
  display: grid;
  gap: 10px;
  margin: 0;
}

.td-info > div {
  display: grid;
  gap: 2px;
}

.td-info dt {
  display: flex;
  align-items: center;
  gap: 6px;
  color: var(--dp-text-dim);
  font-size: 11px;
  font-weight: 600;
}

.td-info dd {
  margin: 0;
  color: var(--dp-text);
  font-size: 13px;
  overflow-wrap: anywhere;
}

.td-age {
  color: var(--dp-text-2);
}

.td-message {
  margin: 0;
  color: var(--dp-text);
  font-size: 13px;
  line-height: 1.5;
  white-space: pre-line;
  overflow-wrap: anywhere;
}

.td-empty {
  margin: 0;
  color: var(--dp-text-dim);
  font-size: 13px;
  font-style: italic;
}

.td-body > .td-section--trainings {
  display: flex;
  flex: 1 1 auto;
  flex-direction: column;
  min-height: 9rem;
}

.td-section--trainings h3 {
  flex-shrink: 0;
}

.td-trainings-scroll {
  display: grid;
  align-content: start;
  gap: 10px;
  flex: 1;
  min-height: 0;
  margin-right: -6px;
  padding-right: 6px;
  overflow-y: auto;
  overscroll-behavior: contain;
}

.td-trainings-scroll:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
  border-radius: 6px;
}

.td-group {
  display: grid;
  gap: 6px;
}

/* Le titre du groupe reste visible pendant qu'on fait défiler ses formations. */
.td-group h4 {
  position: sticky;
  top: 0;
  z-index: 1;
  margin: 0;
  padding: 2px 0 4px;
  color: var(--dp-text-dim);
  background: var(--dp-bg);
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}

.td-trainings {
  display: grid;
  gap: 4px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.td-trainings li {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 6px 8px;
  border-radius: 8px;
  background: var(--dp-panel-2);
}

.td-trainings__emoji {
  display: grid;
  place-items: center;
  flex: 0 0 22px;
  color: var(--dp-text-2);
  font-size: 16px;
}

.td-trainings__name {
  flex: 1;
  min-width: 0;
  color: var(--dp-text);
  font-size: 13px;
  font-weight: 600;
  overflow-wrap: anywhere;
}

.td-status {
  flex-shrink: 0;
  padding: 1px 8px;
  border: 1px solid var(--dp-line-strong);
  border-radius: 999px;
  color: var(--dp-text-2);
  font-size: 10px;
  font-weight: 700;
}

.td-status--lead {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}

.td-status--second {
  border-color: var(--dp-info-line);
  color: oklch(from var(--dp-info) 0.755 0.129 h);
  background: var(--dp-info-soft);
}

.td-status--in_progress {
  border-color: var(--dp-warn-line);
  color: oklch(from var(--dp-warn) 0.843 0.106 h);
  background: var(--dp-warn-soft);
}

.td-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  padding: 6px 12px;
  border: 1px solid var(--dp-line-strong);
  border-radius: 8px;
  background: var(--dp-bg);
  color: var(--dp-text);
  font-size: 12px;
  font-weight: 650;
  cursor: pointer;
  min-height: 34px;
}

.td-btn:hover:not(:disabled) {
  background: var(--dp-bg-hover);
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
}

.td-btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.td-btn--validate {
  border-color: var(--dp-success-line);
  color: var(--dp-success);
  background: var(--dp-success-soft);
}

.td-btn--validate:hover:not(:disabled) {
  background: var(--dp-success);
  color: #ffffff;
  border-color: var(--dp-success-line);
}

.td-btn--inline {
  padding: 2px 8px;
  font-size: 11px;
  min-height: auto;
  margin-left: 8px;
  vertical-align: middle;
}

@media (max-width: 480px) {
  .td-overlay {
    padding: 12px;
  }
}
</style>

<style>
/* Preset à fond clair : les couleurs d'état, assez foncées, à la place des teintes éclaircies. */
:root[data-scheme="light"] .td-status--second {
  color: var(--dp-info);
}

:root[data-scheme="light"] .td-status--in_progress {
  color: var(--dp-warn);
}
</style>
