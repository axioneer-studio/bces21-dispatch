<script setup lang="ts">
definePageMeta({ layout: "dispatch" });
useHead({ title: "Direction" });

interface GradePermission {
  key: string;
  label: string;
}

interface Grade {
  id: number;
  name: string;
  level: number;
  color: string;
  permissions: string[];
  is_direction: boolean;
  google_sheets_info_enabled: boolean;
  /** Période d'essai : en formation initiale (CDD, Interne). */
  is_trial: boolean;
  /** En formation : en formation complémentaire (CDI, Résident). */
  is_training: boolean;
  employees_count: number;
  /** Grade de la Direction (= is_direction) : super-admin par son grade. */
  is_service_chief: boolean;
}

/** Compte de l'onglet Super-admins. */
interface SuperAdminAccount {
  id: number;
  name: string;
  discord_username: string;
  discord_avatar: string | null;
  employee_name: string | null;
  grade_name: string | null;
  grade_color: string | null;
  /** Statut du compte, donné ou retiré dans l'onglet. */
  is_super_admin: boolean;
  /** Direction : super-admin par son grade, même sans le statut du compte. */
  is_service_chief: boolean;
  /** Le compte connecté : son propre statut ne se change pas. */
  is_self: boolean;
  /** Rôles Discord spéciaux : super-admin automatique via le .env. */
  is_dev: boolean;
  is_staff_21: boolean;
}

interface DirectionSuperAdmins {
  accounts: SuperAdminAccount[];
  /** Grades « Fait partie de la Direction », du plus haut au plus bas. */
  direction_grade_names: string[];
  /** Employés actifs d'un grade de la Direction. */
  chief_count: number;
}

interface DirectionRadio {
  id: number;
  serial: string;
  employee_id: number | null;
  employee_name: string | null;
  is_on: boolean;
  is_loading: boolean;
  is_direction: boolean;
}

/** « radio » : fréquence BCES ; « shared » : fréquence commune, partagée avec les autres services. */
type FrequencyKind = "radio" | "shared";

interface FrequencySetting {
  kind: FrequencyKind;
  current: string | null;
  min: number | null;
  max: number | null;
}

type FrequencyField = "min" | "max" | "current";
type FrequencyForm = Record<FrequencyField, string>;

const FREQUENCY_LABELS: Record<FrequencyKind, string> = {
  radio: "Fréquence Radio BCES",
  shared: "Fréquence Radio Commune",
};
const FREQUENCY_FIELDS: { field: FrequencyField; label: string }[] = [
  { field: "min", label: "Borne basse" },
  { field: "max", label: "Borne haute" },
];

const requestHeaders = import.meta.server
  ? useRequestHeaders(["cookie"])
  : undefined;
const [
  { data: initialGrades },
  { data: permissionOptions },
  { data: initialRadios },
  { data: initialFrequencies },
  { data: initialSuperAdmins },
] = await Promise.all([
  useAsyncData("direction-grades", () =>
    $fetch<Grade[]>("/api/direction/grades", {
      credentials: "include",
      headers: requestHeaders,
    }),
  ),
  useAsyncData("direction-grade-permissions", () =>
    $fetch<GradePermission[]>("/api/direction/permissions", {
      credentials: "include",
      headers: requestHeaders,
    }),
  ),
  useAsyncData("direction-radios", () =>
    $fetch<DirectionRadio[]>("/api/direction/radios", {
      credentials: "include",
      headers: requestHeaders,
    }),
  ),
  useAsyncData("direction-frequencies", () =>
    $fetch<FrequencySetting[]>("/api/direction/frequencies", {
      credentials: "include",
      headers: requestHeaders,
    }),
  ),
  // Onglet réservé à la Direction et aux super-admins : refusé (403)
  // pour les autres, il reste caché.
  useAsyncData("direction-super-admins", async () => {
    try {
      return await $fetch<DirectionSuperAdmins>("/api/direction/super-admins", {
        credentials: "include",
        headers: requestHeaders,
      });
    } catch {
      return null;
    }
  }),
]);

const directionSections = [
  "grades",
  "radios",
  "frequencies",
  "super-admins",
] as const;
const { active: activeSection, select: selectSection } = useHashTab(
  directionSections,
  "grades",
);

const superAdmins = ref<DirectionSuperAdmins | null>(
  initialSuperAdmins.value ?? null,
);
const canManageSuperAdmins = computed(() => superAdmins.value !== null);
const visibleSections = computed(() =>
  directionSections.filter(
    (section) => section !== "super-admins" || canManageSuperAdmins.value,
  ),
);
watch(activeSection, (section) => {
  if (section === "super-admins" && !canManageSuperAdmins.value)
    selectSection("grades");
});

function moveSectionTab(step: -1 | 1) {
  const sections = visibleSections.value;
  const index = sections.indexOf(activeSection.value);
  const next = sections[(index + step + sections.length) % sections.length];
  if (!next) return;
  selectSection(next);
  nextTick(() =>
    document.querySelector<HTMLElement>(`#direction-tab-${next}`)?.focus(),
  );
}

const grades = ref<Grade[]>(initialGrades.value ?? []);
const editingId = ref<number | null>(null);
const saving = ref(false);
const deletingGradeId = ref<number | null>(null);
const error = ref("");
const gradeDialog = ref<HTMLDialogElement | null>(null);
const gradeSearch = ref("");
const form = reactive({
  name: "",
  level: 1,
  color: "#46996d",
  permissions: [] as string[],
  is_direction: false,
  google_sheets_info_enabled: false,
  is_trial: false,
  is_training: false,
});
const visibleGrades = computed(() => {
  const query = gradeSearch.value.trim().toLocaleLowerCase("fr");
  if (!query) return grades.value;
  return grades.value.filter((grade) => {
    const permissions = grade.permissions.map(
      (key) =>
        permissionOptions.value?.find((permission) => permission.key === key)
          ?.label ?? key,
    );
    return [grade.name, String(grade.level), ...permissions]
      .join(" ")
      .toLocaleLowerCase("fr")
      .includes(query);
  });
});
const assignedEmployeeCount = computed(() =>
  grades.value.reduce((total, grade) => total + grade.employees_count, 0),
);

function messageFromError(cause: unknown, fallback: string) {
  if (typeof cause === "object" && cause !== null && "data" in cause) {
    const data = cause.data;
    if (
      typeof data === "object" &&
      data !== null &&
      "detail" in data &&
      typeof data.detail === "string"
    ) {
      return data.detail;
    }
  }
  return fallback;
}

// --- Super-admins : statut donné ou retiré par la Direction et les super-admins ---

const superAdminSearch = ref("");
const savingSuperAdminId = ref<number | null>(null);
/** Comptes qui ont les droits super-admin : par leur statut ou par la Direction. */
const superAdminCount = computed(
  () =>
    superAdmins.value?.accounts.filter(
      (account) => account.is_super_admin || account.is_service_chief,
    ).length ?? 0,
);
const visibleAccounts = computed(() => {
  const accounts = superAdmins.value?.accounts ?? [];
  const query = superAdminSearch.value.trim().toLocaleLowerCase("fr");
  if (!query) return accounts;
  return accounts.filter((account) =>
    [
      account.name,
      account.discord_username,
      account.employee_name ?? "",
      account.grade_name ?? "",
    ]
      .join(" ")
      .toLocaleLowerCase("fr")
      .includes(query),
  );
});

async function setSuperAdmin(account: SuperAdminAccount, event: Event) {
  const input = event.target as HTMLInputElement;
  if (savingSuperAdminId.value !== null) {
    input.checked = account.is_super_admin;
    return;
  }
  savingSuperAdminId.value = account.id;
  error.value = "";
  try {
    superAdmins.value = await $fetch<DirectionSuperAdmins>(
      `/api/direction/super-admins/${account.id}`,
      {
        method: "PUT",
        body: { is_super_admin: input.checked },
        credentials: "include",
      },
    );
  } catch (cause) {
    input.checked = account.is_super_admin;
    error.value = messageFromError(
      cause,
      "Modification du statut super-admin impossible.",
    );
  } finally {
    savingSuperAdminId.value = null;
  }
}

function resetForm() {
  editingId.value = null;
  form.name = "";
  form.level = 1;
  form.color = "#46996d";
  form.permissions = [];
  form.is_direction = false;
  form.google_sheets_info_enabled = false;
  form.is_trial = false;
  form.is_training = false;
}

async function openGradeDialog(grade?: Grade) {
  resetForm();
  error.value = "";
  if (grade) {
    editingId.value = grade.id;
    form.name = grade.name;
    form.level = grade.level;
    form.color = grade.color;
    form.permissions = [...grade.permissions];
    form.is_direction = grade.is_direction;
    form.google_sheets_info_enabled = grade.google_sheets_info_enabled;
    form.is_trial = grade.is_trial;
    form.is_training = grade.is_training;
  }
  await nextTick();
  if (!gradeDialog.value?.open) gradeDialog.value?.showModal();
  gradeDialog.value
    ?.querySelector<HTMLInputElement>('[autocomplete="off"]')
    ?.focus();
}

function closeGradeDialog() {
  if (saving.value) return;
  gradeDialog.value?.close();
}

function onGradeDialogClose() {
  resetForm();
}

async function saveGrade() {
  if (saving.value || !form.name.trim() || form.level < 1) return;
  saving.value = true;
  error.value = "";
  try {
    const payload = {
      name: form.name.trim(),
      level: Math.floor(form.level),
      color: form.color,
      permissions: [...new Set(form.permissions)],
      is_direction: form.is_direction,
      google_sheets_info_enabled: form.google_sheets_info_enabled,
      is_trial: form.is_trial,
      is_training: form.is_training,
    };
    const saved = editingId.value
      ? await $fetch<Grade>(`/api/direction/grades/${editingId.value}`, {
          method: "PATCH",
          body: payload,
          credentials: "include",
        })
      : await $fetch<Grade>("/api/direction/grades", {
          method: "POST",
          body: payload,
          credentials: "include",
        });
    const existingIndex = grades.value.findIndex(
      (grade) => grade.id === saved.id,
    );
    if (existingIndex < 0) grades.value.push(saved);
    else grades.value.splice(existingIndex, 1, saved);
    grades.value.sort(
      (a, b) => a.level - b.level || a.name.localeCompare(b.name, "fr"),
    );
    gradeDialog.value?.close();
  } catch (cause) {
    error.value = messageFromError(
      cause,
      "Enregistrement du grade impossible.",
    );
  } finally {
    saving.value = false;
  }
}

async function deleteGrade(grade: Grade) {
  if (!window.confirm(`Supprimer le grade « ${grade.name} » ?`)) return;
  if (deletingGradeId.value !== null) return;
  deletingGradeId.value = grade.id;
  error.value = "";
  try {
    await $fetch(`/api/direction/grades/${grade.id}`, {
      method: "DELETE",
      credentials: "include",
    });
    grades.value = grades.value.filter((item) => item.id !== grade.id);
    if (editingId.value === grade.id) closeGradeDialog();
  } catch (cause) {
    error.value = messageFromError(cause, "Suppression du grade impossible.");
  } finally {
    deletingGradeId.value = null;
  }
}

// --- Radios : seule la Direction voit le numéro de série complet ---

const radios = ref<DirectionRadio[]>(initialRadios.value ?? []);
const radioForm = reactive({ serial: "" });
const creatingRadio = ref(false);
const busyRadioId = ref<number | null>(null);
/** Numéro en cours de saisie, par radio. */
const serialDrafts = reactive<Record<number, string>>({});
const directionRadioCount = computed(
  () => radios.value.filter((radio) => radio.is_direction).length,
);

const radioStatusLabel = (radio: DirectionRadio) =>
  radio.is_on ? "ON" : radio.is_loading ? "Indisponible" : "OFF";
const radioStatusKey = (radio: DirectionRadio) =>
  radio.is_on ? "on" : radio.is_loading ? "standby" : "off";

/** Recharge la liste : le tri par numéro de série est fait par le serveur. */
async function refreshRadios() {
  radios.value = await $fetch<DirectionRadio[]>("/api/direction/radios", {
    credentials: "include",
  });
}

async function createRadio() {
  const serial = radioForm.serial.trim();
  if (creatingRadio.value || !serial) return;
  creatingRadio.value = true;
  error.value = "";
  try {
    await $fetch("/api/direction/radios", {
      method: "POST",
      body: { serial },
      credentials: "include",
    });
    radioForm.serial = "";
    await refreshRadios();
  } catch (cause) {
    error.value = messageFromError(cause, "Création de la radio impossible.");
  } finally {
    creatingRadio.value = false;
  }
}

async function updateRadio(
  radio: DirectionRadio,
  patch: Pick<DirectionRadio, "serial">,
) {
  if (busyRadioId.value !== null) return false;
  busyRadioId.value = radio.id;
  error.value = "";
  try {
    await $fetch(`/api/direction/radios/${radio.id}`, {
      method: "PATCH",
      body: patch,
      credentials: "include",
    });
    await refreshRadios();
    return true;
  } catch (cause) {
    error.value = messageFromError(
      cause,
      "Mise à jour de la radio impossible.",
    );
    return false;
  } finally {
    busyRadioId.value = null;
  }
}

async function commitSerial(radio: DirectionRadio) {
  const draft = serialDrafts[radio.id];
  if (draft === undefined) return;
  const serial = draft.trim();
  if (!serial || serial === radio.serial) {
    delete serialDrafts[radio.id];
    return;
  }
  // Le brouillon reste affiché si le numéro est refusé (doublon…), pour le corriger.
  if (await updateRadio(radio, { serial })) delete serialDrafts[radio.id];
}

function cancelSerial(radio: DirectionRadio, event: KeyboardEvent) {
  delete serialDrafts[radio.id];
  (event.target as HTMLInputElement).blur();
}

async function deleteRadio(radio: DirectionRadio) {
  if (busyRadioId.value !== null) return;
  if (!window.confirm(`Supprimer la radio ${radio.serial} ?`)) return;
  busyRadioId.value = radio.id;
  error.value = "";
  try {
    await $fetch(`/api/direction/radios/${radio.id}`, {
      method: "DELETE",
      credentials: "include",
    });
    radios.value = radios.value.filter((item) => item.id !== radio.id);
    delete serialDrafts[radio.id];
  } catch (cause) {
    error.value = messageFromError(
      cause,
      "Suppression de la radio impossible.",
    );
  } finally {
    busyRadioId.value = null;
  }
}

// --- Fréquences : bornes et valeur actuelle ---

const frequencySettings = ref<FrequencySetting[]>(
  initialFrequencies.value ?? [],
);
const frequencyForms = reactive<Partial<Record<FrequencyKind, FrequencyForm>>>(
  Object.fromEntries(
    frequencySettings.value.map((setting) => [
      setting.kind,
      formFromSetting(setting),
    ]),
  ),
);
const frequencyErrors = reactive<Partial<Record<FrequencyKind, string>>>({});
const editingFrequency = ref<FrequencyKind | null>(null);
const savingFrequency = ref<FrequencyKind | null>(null);

function formFromSetting(setting: FrequencySetting): FrequencyForm {
  return {
    min: setting.min?.toString() ?? "",
    max: setting.max?.toString() ?? "",
    current: setting.current ?? "",
  };
}

function onFrequencyInput(
  kind: FrequencyKind,
  field: FrequencyField,
  event: Event,
) {
  const input = event.target as HTMLInputElement;
  const digits = input.value.replace(/\D/g, "").slice(0, 5);
  input.value = digits;
  const form = frequencyForms[kind];
  if (form) form[field] = digits;
  delete frequencyErrors[kind];
}

function frequencyProblem(form: FrequencyForm): string {
  if (!form.min || !form.max) return "Renseignez les deux bornes.";
  const [low, high] = [Number(form.min), Number(form.max)];
  if (low > high)
    return "La borne basse doit être inférieure ou égale à la borne haute.";
  return "";
}

async function saveFrequency(kind: FrequencyKind) {
  editingFrequency.value = null;
  const form = frequencyForms[kind];
  const saved = frequencySettings.value.find(
    (setting) => setting.kind === kind,
  );
  if (!form || !saved) return;
  const savedForm = formFromSetting(saved);
  if (form.min === savedForm.min && form.max === savedForm.max) return;
  const problem = frequencyProblem(form);
  if (problem) {
    frequencyErrors[kind] = problem;
    return;
  }
  savingFrequency.value = kind;
  try {
    const updated = await $fetch<FrequencySetting>(
      `/api/direction/frequencies/${kind}`,
      {
        method: "PUT",
        body: { min: Number(form.min), max: Number(form.max) },
        credentials: "include",
      },
    );
    frequencySettings.value = frequencySettings.value.map((setting) =>
      setting.kind === kind ? updated : setting,
    );
    frequencyForms[kind] = formFromSetting(updated);
    delete frequencyErrors[kind];
  } catch (cause) {
    frequencyErrors[kind] = messageFromError(
      cause,
      "Enregistrement de la fréquence impossible.",
    );
  } finally {
    savingFrequency.value = null;
  }
}

function onFrequencyFocusOut(kind: FrequencyKind, event: FocusEvent) {
  if (
    (event.currentTarget as HTMLElement).contains(
      event.relatedTarget as Node | null,
    )
  )
    return;
  saveFrequency(kind);
}
/*
 * Tout se met à jour en direct (cf. useLiveRefresh). Les grades et les radios
 * se modifient dans des fenêtres à part : on remplace simplement les listes.
 * Une fréquence en cours de saisie garde ce qui a été tapé.
 */
function fetchDirection<T>(path: string) {
  return $fetch<T>(path, { credentials: "include" });
}

function applyFrequencies(fresh: FrequencySetting[]) {
  const previous = new Map(frequencySettings.value.map((item) => [item.kind, item]));
  for (const setting of fresh) {
    const form = frequencyForms[setting.kind];
    const before = previous.get(setting.kind);
    const untouched =
      !form ||
      !before ||
      JSON.stringify(form) === JSON.stringify(formFromSetting(before));
    if (untouched && editingFrequency.value !== setting.kind)
      frequencyForms[setting.kind] = formFromSetting(setting);
  }
  frequencySettings.value = fresh;
}

async function refreshDirection() {
  await Promise.allSettled([
    fetchDirection<Grade[]>("/api/direction/grades").then((fresh) => {
      grades.value = fresh;
    }),
    fetchDirection<GradePermission[]>("/api/direction/permissions").then((fresh) => {
      permissionOptions.value = fresh;
    }),
    refreshRadios(),
    fetchDirection<FrequencySetting[]>("/api/direction/frequencies").then(applyFrequencies),
    superAdmins.value !== null
      ? fetchDirection<DirectionSuperAdmins>("/api/direction/super-admins").then((fresh) => {
          superAdmins.value = fresh;
        })
      : Promise.resolve(),
  ]);
}

useLiveRefresh(refreshDirection, {
  paths: ["/api/employee", "/api/direction", "/api/admin/users", "/api/me", "/api/dispatch/radios"],
});
</script>

<template>
  <main class="direction-page">
    <header class="direction-header">
      <div>
        <p class="direction-eyebrow">BCES · ORGANISATION DU SERVICE</p>
        <h1>Direction</h1>
        <p>
          Définissez la hiérarchie des grades, les capacités opérationnelles
          associées et le parc de radios.
        </p>
      </div>
      <div class="direction-header__actions">
        <div
          v-if="activeSection === 'grades'"
          class="direction-overview"
          aria-label="Résumé de la hiérarchie"
        >
          <div class="direction-count">
            <Icon name="lucide:shield" size="18" /><strong>{{
              grades.length
            }}</strong
            ><span>grades</span>
          </div>
          <div class="direction-count direction-count--muted">
            <Icon name="lucide:users-round" size="18" /><strong>{{
              assignedEmployeeCount
            }}</strong
            ><span>agents classés</span>
          </div>
        </div>
        <div
          v-else-if="activeSection === 'radios'"
          class="direction-overview"
          aria-label="Résumé des radios"
        >
          <div class="direction-count">
            <Icon name="lucide:radio" size="18" /><strong>{{
              radios.length
            }}</strong
            ><span>radios</span>
          </div>
          <div class="direction-count direction-count--muted">
            <Icon name="lucide:radio-tower" size="18" /><strong>{{
              directionRadioCount
            }}</strong
            ><span>radios Direction</span>
          </div>
        </div>
        <div
          v-else-if="activeSection === 'frequencies'"
          class="direction-overview"
          aria-label="Résumé des fréquences"
        >
          <div class="direction-count">
            <Icon name="lucide:radio" size="18" /><strong>{{
              frequencySettings.length
            }}</strong
            ><span>fréquences</span>
          </div>
        </div>
        <div
          v-else-if="activeSection === 'super-admins' && superAdmins"
          class="direction-overview"
          aria-label="Résumé des super-admins"
        >
          <div class="direction-count">
            <Icon name="lucide:shield-check" size="18" /><strong>{{
              superAdminCount
            }}</strong
            ><span>super-admin{{ superAdminCount > 1 ? "s" : "" }}</span>
          </div>
          <div class="direction-count direction-count--muted">
            <Icon name="lucide:users-round" size="18" /><strong>{{
              superAdmins.accounts.length
            }}</strong
            ><span>comptes</span>
          </div>
        </div>
        <button
          v-if="activeSection === 'grades'"
          type="button"
          class="direction-button direction-button--primary direction-add"
          data-tour="direction-add-grade"
          @click="openGradeDialog()"
        >
          <Icon name="lucide:plus" size="17" /> Ajouter un grade
        </button>
      </div>
    </header>

    <nav
      class="direction-nav"
      data-tour="direction-tabs"
      role="tablist"
      aria-label="Sections de la Direction"
      @keydown.left.prevent="moveSectionTab(-1)"
      @keydown.right.prevent="moveSectionTab(1)"
    >
      <button
        id="direction-tab-grades"
        type="button"
        role="tab"
        :aria-selected="activeSection === 'grades'"
        aria-controls="direction-grades"
        :tabindex="activeSection === 'grades' ? 0 : -1"
        :class="{ 'is-active': activeSection === 'grades' }"
        @click="selectSection('grades')"
      >
        <Icon name="lucide:shield" size="16" /> Grades
        <span>{{ grades.length }}</span>
      </button>
      <button
        id="direction-tab-radios"
        type="button"
        role="tab"
        :aria-selected="activeSection === 'radios'"
        aria-controls="direction-radios"
        :tabindex="activeSection === 'radios' ? 0 : -1"
        :class="{ 'is-active': activeSection === 'radios' }"
        @click="selectSection('radios')"
      >
        <Icon name="lucide:mic" size="16" /> Radios
        <span>{{ radios.length }}</span>
      </button>
      <button
        id="direction-tab-frequencies"
        type="button"
        role="tab"
        :aria-selected="activeSection === 'frequencies'"
        aria-controls="direction-frequencies"
        :tabindex="activeSection === 'frequencies' ? 0 : -1"
        :class="{ 'is-active': activeSection === 'frequencies' }"
        @click="selectSection('frequencies')"
      >
        <Icon name="lucide:radio" size="16" /> Fréquences
        <span>{{ frequencySettings.length }}</span>
      </button>
      <button
        v-if="canManageSuperAdmins"
        id="direction-tab-super-admins"
        data-tour="direction-tab-super-admins"
        type="button"
        role="tab"
        :aria-selected="activeSection === 'super-admins'"
        aria-controls="direction-super-admins"
        :tabindex="activeSection === 'super-admins' ? 0 : -1"
        :class="{ 'is-active': activeSection === 'super-admins' }"
        @click="selectSection('super-admins')"
      >
        <Icon name="lucide:shield-check" size="16" /> Super-admins
        <span>{{ superAdminCount }}</span>
      </button>
    </nav>

    <div
      v-if="error && !gradeDialog?.open"
      class="direction-error"
      role="alert"
    >
      <Icon name="lucide:circle-alert" size="17" /><span>{{ error }}</span>
      <button type="button" aria-label="Fermer" @click="error = ''">
        <Icon name="lucide:x" size="15" />
      </button>
    </div>

    <dialog
      ref="gradeDialog"
      class="direction-dialog"
      aria-labelledby="direction-dialog-title"
      @click.self="closeGradeDialog"
      @keydown.esc.prevent="closeGradeDialog"
      @cancel.prevent="closeGradeDialog"
      @close="onGradeDialogClose"
    >
      <form class="direction-dialog__content" @submit.prevent="saveGrade">
        <header class="direction-dialog__header">
          <div class="direction-dialog__icon">
            <Icon
              :name="
                editingId ? 'lucide:shield-ellipsis' : 'lucide:shield-plus'
              "
              size="19"
            />
          </div>
          <div>
            <p class="direction-eyebrow">BCES · ORGANISATION DU SERVICE</p>
            <h2 id="direction-dialog-title">
              {{ editingId ? "Modifier un grade" : "Ajouter un grade" }}
            </h2>
            <p>
              Définissez son niveau hiérarchique et ses permissions
              opérationnelles.
            </p>
          </div>
          <button
            type="button"
            class="direction-dialog__close"
            aria-label="Fermer la fenêtre"
            :disabled="saving"
            @click="closeGradeDialog"
          >
            <Icon name="lucide:x" size="18" />
          </button>
        </header>
        <div
          v-if="error"
          class="direction-error direction-dialog__error"
          role="alert"
        >
          <Icon name="lucide:circle-alert" size="17" /><span>{{ error }}</span>
        </div>
        <div class="direction-form">
          <label>
            <span>Nom du grade</span>
            <input
              v-model="form.name"
              required
              maxlength="64"
              autocomplete="off"
              placeholder="Ex. Médecin-chef"
            />
          </label>
          <label>
            <span>Niveau hiérarchique</span>
            <input
              v-model.number="form.level"
              type="number"
              min="1"
              step="1"
              required
            />
          </label>
          <label class="direction-color-field">
            <span>Couleur du grade</span>
            <span class="direction-color-control">
              <input
                v-model="form.color"
                type="color"
                aria-label="Couleur du grade"
              />
              <code>{{ form.color.toUpperCase() }}</code>
            </span>
          </label>
          <label class="direction-check direction-grade-direction">
            <input v-model="form.is_direction" type="checkbox" />
            <span
              >Fait partie de la Direction
              <small
                >(super-admin par son grade, peut recevoir une radio
                Direction)</small
              ></span
            >
          </label>
          <label class="direction-check direction-grade-direction">
            <input v-model="form.google_sheets_info_enabled" type="checkbox" />
            <span>
              Déclencher le texte Google Sheets
              <small>
                Le texte automatique s’affiche seulement si tous les grades
                représentés dans le Dispatch sont activés.
              </small>
            </span>
          </label>
          <label class="direction-check direction-grade-direction">
            <input
              v-model="form.is_training"
              type="checkbox"
              @change="form.is_training && (form.is_trial = false)"
            />
            <span
              >En formation <small>(En formation complémentaire)</small></span
            >
          </label>
          <label class="direction-check direction-grade-direction">
            <input
              v-model="form.is_trial"
              type="checkbox"
              @change="form.is_trial && (form.is_training = false)"
            />
            <span>Période d’essai <small>(En formation initiale)</small></span>
          </label>
          <fieldset>
            <legend>Permissions opérationnelles</legend>
            <label
              v-for="permission in permissionOptions"
              :key="permission.key"
            >
              <input
                v-model="form.permissions"
                type="checkbox"
                :value="permission.key"
              />
              <span>{{ permission.label }}</span>
            </label>
            <p v-if="!permissionOptions?.length" class="direction-muted">
              Aucune permission disponible.
            </p>
          </fieldset>
        </div>
        <footer class="direction-dialog__footer">
          <button
            type="button"
            class="direction-button"
            :disabled="saving"
            @click="closeGradeDialog"
          >
            Annuler
          </button>
          <button
            class="direction-button direction-button--primary"
            type="submit"
            :disabled="
              saving ||
              !form.name.trim() ||
              !Number.isInteger(form.level) ||
              form.level < 1
            "
          >
            <Icon
              :name="saving ? 'lucide:loader-circle' : 'lucide:save'"
              size="15"
              :class="{ 'direction-spin': saving }"
            />
            {{
              saving
                ? "Enregistrement…"
                : editingId
                  ? "Enregistrer le grade"
                  : "Créer le grade"
            }}
          </button>
        </footer>
      </form>
    </dialog>

    <section
      id="direction-grades"
      v-show="activeSection === 'grades'"
      class="direction-section"
      role="tabpanel"
      aria-labelledby="direction-tab-grades"
    >
      <div class="direction-section__heading">
        <div>
          <h2>Hiérarchie des grades</h2>
          <p>
            Les grades attribués à des employés ne peuvent être supprimés
            qu’après réattribution.
          </p>
        </div>
        <label class="direction-search">
          <Icon name="lucide:search" size="15" />
          <input
            v-model="gradeSearch"
            type="search"
            aria-label="Rechercher un grade"
            placeholder="Rechercher un grade"
          />
        </label>
      </div>
      <article
        v-for="grade in visibleGrades"
        :key="grade.id"
        class="direction-grade"
        data-tour="direction-grade"
      >
        <div
          class="direction-grade__level"
          :style="{ '--grade-color': grade.color }"
        >
          <span>Niveau</span><strong>{{ grade.level }}</strong>
        </div>
        <div class="direction-grade__main">
          <div class="direction-grade__title">
            <span
              class="direction-grade__swatch"
              :style="{ backgroundColor: grade.color }"
            ></span>
            <h3>{{ grade.name }}</h3>
            <code>{{ grade.color.toUpperCase() }}</code
            ><span
              v-if="grade.is_direction"
              class="direction-grade__badge direction-grade__badge--chief"
              title="Fait partie de la Direction : super-admin par son grade, peut recevoir une radio Direction."
              ><Icon name="lucide:crown" size="11" /> Direction</span
            ><span v-if="grade.is_training" class="direction-grade__badge"
              ><Icon name="lucide:graduation-cap" size="11" /> En
              formation</span
            ><span v-if="grade.is_trial" class="direction-grade__badge"
              ><Icon name="lucide:graduation-cap" size="11" /> Période
              d’essai</span
            ><span
              >{{ grade.employees_count }} employé{{
                grade.employees_count > 1 ? "s" : ""
              }}</span
            >
          </div>
          <div class="direction-permissions" data-tour="direction-grade-permissions">
            <span v-for="key in grade.permissions" :key="key">
              {{
                permissionOptions?.find((permission) => permission.key === key)
                  ?.label ?? key
              }}
            </span>
            <small v-if="!grade.permissions.length"
              >Aucune permission opérationnelle</small
            >
          </div>
        </div>
        <div class="direction-actions" data-tour="direction-grade-actions">
          <button
            type="button"
            class="direction-button"
            @click="openGradeDialog(grade)"
          >
            <Icon name="lucide:pencil" size="14" /> Modifier
          </button>
          <button
            type="button"
            class="direction-button direction-button--danger"
            :disabled="deletingGradeId !== null"
            @click="deleteGrade(grade)"
          >
            <Icon name="lucide:trash-2" size="14" />
            {{ deletingGradeId === grade.id ? "Suppression…" : "Supprimer" }}
          </button>
        </div>
      </article>
      <div v-if="!visibleGrades.length" class="direction-empty">
        <Icon
          :name="gradeSearch ? 'lucide:search-x' : 'lucide:shield'"
          size="21"
        />
        <p>
          {{
            gradeSearch
              ? "Aucun grade ne correspond à cette recherche."
              : "Aucun grade n’est configuré."
          }}
        </p>
        <button
          v-if="gradeSearch"
          type="button"
          class="direction-button"
          @click="gradeSearch = ''"
        >
          Effacer la recherche
        </button>
        <button
          v-else
          type="button"
          class="direction-button direction-button--primary"
          @click="openGradeDialog()"
        >
          Ajouter le premier grade
        </button>
      </div>
    </section>

    <section
      id="direction-radios"
      v-show="activeSection === 'radios'"
      class="direction-section"
      role="tabpanel"
      aria-labelledby="direction-tab-radios"
    >
      <div class="direction-section__heading">
        <div>
          <h2>Parc de radios</h2>
          <p>
            Le Dispatch n’affiche que les deux premiers caractères du numéro de
            série (ex. 0VXXXXX). L’affectation et l’état se gèrent depuis le
            Dispatch.
          </p>
        </div>
      </div>

      <form class="direction-radio-create" data-tour="direction-radio-create" @submit.prevent="createRadio">
        <label>
          <span>Numéro de série</span>
          <input
            v-model="radioForm.serial"
            required
            maxlength="16"
            autocomplete="off"
            spellcheck="false"
            placeholder="Ex. 0Va4ZeS"
          />
        </label>
        <button
          class="direction-button direction-button--primary"
          type="submit"
          :disabled="creatingRadio || !radioForm.serial.trim()"
        >
          <Icon
            :name="creatingRadio ? 'lucide:loader-circle' : 'lucide:plus'"
            size="15"
            :class="{ 'direction-spin': creatingRadio }"
          />
          {{ creatingRadio ? "Ajout…" : "Ajouter la radio" }}
        </button>
      </form>

      <div v-if="radios.length" class="direction-radio-cols" aria-hidden="true">
        <span>Numéro de série</span><span>Porteur</span><span>État</span
        ><span />
      </div>
      <article v-for="radio in radios" :key="radio.id" class="direction-radio" data-tour="direction-radio">
        <input
          class="direction-radio__serial"
          :value="serialDrafts[radio.id] ?? radio.serial"
          maxlength="16"
          autocomplete="off"
          spellcheck="false"
          aria-label="Numéro de série"
          :disabled="busyRadioId === radio.id"
          @input="
            serialDrafts[radio.id] = ($event.target as HTMLInputElement).value
          "
          @blur="commitSerial(radio)"
          @keydown.enter.prevent="($event.target as HTMLInputElement).blur()"
          @keydown.esc="cancelSerial(radio, $event)"
        />
        <span
          class="direction-radio__holder"
          :class="{ 'direction-muted': !radio.employee_name }"
        >
          <span>{{ radio.employee_name ?? "-" }}</span>
          <span v-if="radio.is_direction" class="direction-grade__badge"
            ><Icon name="lucide:radio-tower" size="11" /> Direction</span
          >
        </span>
        <span
          class="direction-radio__status"
          data-tour="direction-radio-status"
          :data-status="radioStatusKey(radio)"
          >{{ radioStatusLabel(radio) }}</span
        >
        <button
          type="button"
          class="direction-button direction-button--danger"
          :disabled="busyRadioId !== null"
          :aria-label="`Supprimer la radio ${radio.serial}`"
          data-tour="direction-radio-delete"
          @click="deleteRadio(radio)"
        >
          <Icon name="lucide:trash-2" size="14" />
        </button>
      </article>
      <div v-if="!radios.length" class="direction-empty">
        <Icon name="lucide:radio" size="21" />
        <p>Aucune radio n’est enregistrée.</p>
      </div>
    </section>

    <section
      id="direction-frequencies"
      v-show="activeSection === 'frequencies'"
      class="direction-section"
      role="tabpanel"
      aria-labelledby="direction-tab-frequencies"
    >
      <div class="direction-section__heading">
        <div>
          <h2>Fréquences radio</h2>
          <p>
            Définissez les bornes min/max de chaque fréquence. Dans le Dispatch,
            double-cliquez sur une fréquence pour la saisir ou en générer une
            aléatoirement dans cette plage.
          </p>
        </div>
      </div>
      <div
        v-for="setting in frequencySettings"
        :key="setting.kind"
        class="direction-frequency"
        data-tour="direction-frequency"
        @focusin="editingFrequency = setting.kind"
        @focusout="onFrequencyFocusOut(setting.kind, $event)"
      >
        <span class="direction-frequency__label">{{
          FREQUENCY_LABELS[setting.kind]
        }}</span>
        <div class="direction-frequency__fields">
          <template v-for="(item, index) in FREQUENCY_FIELDS" :key="item.field">
            <span
              v-if="index > 0"
              class="direction-frequency__sep"
              aria-hidden="true"
              >&lt;</span
            >
            <input
              class="direction-frequency__input"
              :class="{
                'direction-frequency__input--current': item.field === 'current',
                'direction-frequency__input--invalid':
                  frequencyErrors[setting.kind],
              }"
              type="text"
              inputmode="numeric"
              pattern="[0-9]*"
              maxlength="5"
              autocomplete="off"
              :value="frequencyForms[setting.kind]?.[item.field] ?? ''"
              :placeholder="item.field === 'current' ? 'Aucune' : '?'"
              :aria-label="`${FREQUENCY_LABELS[setting.kind]} : ${item.label}`"
              :disabled="savingFrequency === setting.kind"
              @input="onFrequencyInput(setting.kind, item.field, $event)"
              @keydown.enter.prevent="
                ($event.target as HTMLInputElement).blur()
              "
            />
          </template>
          <Icon
            v-if="savingFrequency === setting.kind"
            name="lucide:loader-circle"
            size="14"
            class="direction-spin"
          />
        </div>
        <p
          v-if="frequencyErrors[setting.kind]"
          class="direction-frequency__error"
          role="alert"
        >
          {{ frequencyErrors[setting.kind] }}
        </p>
      </div>
      <div v-if="!frequencySettings.length" class="direction-empty">
        <Icon name="lucide:radio" size="21" />
        <p>Aucune fréquence configurée.</p>
      </div>
    </section>

    <section
      v-if="superAdmins"
      id="direction-super-admins"
      v-show="activeSection === 'super-admins'"
      class="direction-section"
      role="tabpanel"
      aria-labelledby="direction-tab-super-admins"
    >
      <div class="direction-section__heading">
        <div>
          <h2>Super-admins</h2>
          <p>
            La Direction<template
              v-if="superAdmins.direction_grade_names.length"
            >
              (grade{{ superAdmins.direction_grade_names.length > 1 ? "s" : "" }}
              « {{ superAdmins.direction_grade_names.join(" », « ") }} »)</template
            >
            est super-admin par son grade. Un compte coché garde le statut
            quel que soit son grade, même s’il quitte la Direction. Votre
            propre statut ne se change pas ici.
          </p>
        </div>
        <label class="direction-search">
          <Icon name="lucide:search" size="15" />
          <input
            v-model="superAdminSearch"
            type="search"
            aria-label="Rechercher un compte"
            placeholder="Rechercher un compte"
          />
        </label>
      </div>

      <p
        v-if="!superAdmins.direction_grade_names.length"
        class="direction-muted direction-chief-note"
      >
        Aucun grade ne fait partie de la Direction : cochez « Fait partie de la
        Direction » sur un grade, dans l’onglet Grades.
      </p>
      <p
        v-else-if="!superAdmins.chief_count"
        class="direction-muted direction-chief-note"
      >
        Personne n’a un grade de la Direction pour l’instant.
      </p>

      <div
        v-if="visibleAccounts.length"
        class="direction-account-cols"
        aria-hidden="true"
      >
        <span>Compte</span><span>Tuile</span><span>Super-admin</span>
      </div>
      <article
        v-for="account in visibleAccounts"
        :key="account.id"
        class="direction-account"
        data-tour="direction-account"
      >
        <div class="direction-account__name">
          <strong>{{ account.name }}</strong>
          <small>@{{ account.discord_username }}</small>
        </div>
        <div
          class="direction-account__tile"
          :class="{ 'direction-muted': !account.employee_name }"
        >
          <span>{{ account.employee_name ?? "Aucune tuile liée" }}</span>
          <span
            v-if="account.grade_name"
            class="direction-account__grade"
            :style="{ '--grade-color': account.grade_color ?? 'var(--dp-line)' }"
            >{{ account.grade_name }}</span
          >
        </div>
        <div class="direction-account__status">
          <span
            v-if="account.is_service_chief"
            class="direction-grade__badge direction-grade__badge--chief"
            title="Direction : super-admin par son grade, même sans le statut du compte."
            ><Icon name="lucide:crown" size="11" /> Direction</span
          >
          <span
            v-if="account.is_dev"
            class="direction-grade__badge direction-grade__badge--dev"
            title="Dev : super-admin automatique via le .env."
            ><Icon name="lucide:code-2" size="11" /> Dev</span
          >
          <span
            v-if="account.is_staff_21"
            class="direction-grade__badge direction-grade__badge--staff-21"
            title="Staff 21 : super-admin automatique via le .env."
            ><Icon name="lucide:users" size="11" /> Staff 21</span
          >
          <span v-if="account.is_self" class="direction-account__self"
            >Votre compte{{ account.is_super_admin ? " · super-admin" : "" }}</span
          >
          <label
            v-else
            class="direction-check"
            data-tour="direction-account-toggle"
            :title="
              account.is_service_chief
                ? 'Statut du compte : il le garde s’il quitte la Direction.'
                : undefined
            "
          >
            <input
              type="checkbox"
              :checked="account.is_super_admin"
              :disabled="savingSuperAdminId !== null"
              :aria-label="`Super-admin : ${account.name}`"
              @change="setSuperAdmin(account, $event)"
            />
            <Icon
              v-if="savingSuperAdminId === account.id"
              name="lucide:loader-circle"
              size="13"
              class="direction-spin"
            />
            Super-admin
          </label>
        </div>
      </article>
      <div v-if="!visibleAccounts.length" class="direction-empty">
        <Icon
          :name="superAdminSearch ? 'lucide:search-x' : 'lucide:users-round'"
          size="21"
        />
        <p>
          {{
            superAdminSearch
              ? "Aucun compte ne correspond à cette recherche."
              : "Aucun compte validé."
          }}
        </p>
      </div>
    </section>
  </main>
</template>

<style scoped>
.direction-page {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: clamp(22px, 4vw, 48px);
  background: var(--dp-bg);
}
.direction-header,
.direction-section,
.direction-error {
  width: 100%;
  margin-right: 0;
  margin-left: 0;
}
.direction-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 24px;
  margin-bottom: 22px;
}
.direction-eyebrow {
  margin-bottom: 9px;
  color: var(--dp-accent);
  font-size: 10px;
  font-weight: 800;
  letter-spacing: 0.15em;
}
.direction-header h1 {
  margin: 0;
  font-size: clamp(28px, 3.2vw, 38px);
  letter-spacing: -0.04em;
}
.direction-header p,
.direction-section__heading p {
  margin: 9px 0 0;
  color: var(--dp-text-2);
  font-size: 13px;
  line-height: 1.6;
}
.direction-count {
  display: grid;
  min-width: 126px;
  grid-template-columns: auto auto;
  align-items: center;
  gap: 3px 10px;
  padding: 14px 16px;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background:
    linear-gradient(145deg, color-mix(in srgb, var(--dp-lift) 2.5%, transparent), transparent 70%),
    var(--dp-panel);
  color: var(--dp-accent);
}
.direction-count strong {
  color: var(--dp-text);
  font-size: 21px;
  font-variant-numeric: tabular-nums;
}
.direction-count span {
  grid-column: 2;
  color: var(--dp-text-2);
  font-size: 11px;
}
.direction-overview {
  display: flex;
  gap: 8px;
}
.direction-count--muted {
  color: var(--dp-text-dim);
}
.direction-section {
  margin-bottom: 18px;
  padding: clamp(18px, 2.5vw, 28px);
  border: 1px solid var(--dp-line);
  border-radius: 18px;
  background: var(--dp-panel);
  box-shadow: 0 16px 40px rgba(0, 0, 0, 0.14);
}
.direction-section__heading {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 18px;
  margin-bottom: 20px;
}
.direction-section h2 {
  margin: 0;
  font-size: 20px;
  letter-spacing: -0.02em;
}
.direction-form {
  display: grid;
  grid-template-columns: minmax(200px, 1fr) 150px;
  align-items: end;
  gap: 12px;
}
.direction-form > label {
  display: grid;
  gap: 6px;
  color: var(--dp-text-2);
  font-size: 10px;
  font-weight: 650;
}
.direction-form input:not([type="checkbox"]) {
  width: 100%;
  min-height: 40px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  padding: 0 11px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 12px;
}
.direction-color-field {
  min-width: 0;
}
.direction-color-control {
  display: flex;
  min-height: 36px;
  align-items: center;
  gap: 8px;
}
.direction-color-control input[type="color"] {
  width: 48px;
  min-height: 32px;
  padding: 3px;
  cursor: pointer;
}
.direction-color-control code,
.direction-grade__title code {
  color: var(--dp-text-dim);
  font-size: 10px;
}
.direction-form fieldset {
  display: grid;
  grid-column: 1 / -1;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 260px), 1fr));
  gap: 11px 16px;
  margin: 0;
  padding: 14px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
}
.direction-form legend {
  padding: 0 6px;
  color: var(--dp-text-dim);
  font-size: 10px;
}
.direction-form fieldset label {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  color: var(--dp-text-2);
  font-size: 11px;
  line-height: 1.5;
}
.direction-button {
  display: inline-flex;
  min-height: 38px;
  align-items: center;
  justify-content: center;
  gap: 7px;
  padding: 0 12px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  color: var(--dp-text-2);
  background: transparent;
  font-size: 10px;
  font-weight: 650;
  cursor: pointer;
  transition:
    background 0.16s ease,
    border-color 0.16s ease,
    transform 0.16s ease;
}
.direction-button--primary {
  justify-self: start;
  color: color-mix(in srgb, var(--dp-accent) 15%, var(--dp-on-accent));
  border-color: transparent;
  background: var(--dp-accent);
}
.direction-button--danger {
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}
.direction-button:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}
.direction-grade {
  display: grid;
  grid-template-columns: 58px minmax(0, 1fr) auto;
  align-items: center;
  gap: 16px;
  padding: 16px;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background: var(--dp-panel-2);
}
.direction-grade + .direction-grade {
  margin-top: 10px;
}
.direction-grade__level {
  display: grid;
  width: 58px;
  height: 58px;
  place-content: center;
  justify-items: center;
  border: 1px solid color-mix(in srgb, var(--grade-color) 60%, transparent);
  border-radius: 14px;
  color: var(--grade-color);
  background: color-mix(in srgb, var(--grade-color) 16%, transparent);
}
.direction-grade__level span {
  font-size: 9px;
}
.direction-grade__level strong {
  font-size: 21px;
}
.direction-grade__main {
  min-width: 0;
}
.direction-grade__title {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 10px;
}
.direction-grade__title h3 {
  margin: 0;
  font-size: 15px;
}
.direction-grade__title > span:last-child {
  padding: 4px 8px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  color: var(--dp-text-2);
  background: color-mix(in srgb, var(--dp-lift) 2.5%, transparent);
  font-size: 10px;
}
.direction-grade__swatch {
  width: 11px;
  height: 11px;
  border: 1px solid color-mix(in srgb, var(--dp-lift) 25%, transparent);
  border-radius: 50%;
}
.direction-permissions {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 10px;
}
.direction-permissions > span {
  padding: 4px 9px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  color: var(--dp-text-2);
  background: color-mix(in srgb, var(--dp-lift) 2.5%, transparent);
  font-size: 10px;
}
.direction-permissions small,
.direction-muted {
  color: var(--dp-text-dim);
  font-size: 11px;
}
.direction-actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: 7px;
}
.direction-empty {
  display: grid;
  min-height: 170px;
  justify-items: center;
  align-content: center;
  gap: 10px;
  padding: 24px;
  border: 1px dashed var(--dp-line-strong);
  border-radius: 14px;
  color: var(--dp-text-dim);
  text-align: center;
  font-size: 12px;
}
.direction-search {
  display: flex;
  min-width: min(280px, 100%);
  min-height: 42px;
  align-items: center;
  gap: 9px;
  padding: 0 12px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  color: var(--dp-text-dim);
  background: var(--dp-bg);
}
.direction-search:focus-within {
  border-color: var(--dp-accent-line);
}
.direction-search input {
  width: 100%;
  min-width: 0;
  min-height: 38px;
  border: 0;
  outline: 0;
  color: var(--dp-text);
  background: transparent;
  font: inherit;
  font-size: 12px;
}
.direction-empty {
  display: grid;
  justify-items: center;
  gap: 9px;
}
.direction-empty p {
  margin: 0;
}
.direction-button--primary {
  text-decoration: none;
}
.direction-page {
  background:
    radial-gradient(
      ellipse at 86% 0,
      color-mix(in srgb, var(--dp-accent) 11%, transparent),
      transparent 40%
    ),
    var(--dp-bg);
}
.direction-header {
  padding: clamp(22px, 3vw, 34px);
  border: 1px solid var(--dp-line);
  border-radius: 22px;
  background:
    linear-gradient(110deg, color-mix(in srgb, var(--dp-accent) 12%, transparent), transparent 72%),
    var(--dp-panel);
  box-shadow: 0 18px 48px rgba(0, 0, 0, 0.16);
}
.direction-header h1 {
  letter-spacing: -0.03em;
}
.direction-header__actions {
  display: flex;
  align-items: center;
  gap: 10px;
}
.direction-add {
  min-height: 42px;
  padding: 0 16px;
  font-size: 11px;
  white-space: nowrap;
}
.direction-section {
  background:
    linear-gradient(145deg, color-mix(in srgb, var(--dp-lift) 2.5%, transparent), transparent 55%),
    var(--dp-panel);
}
.direction-grade {
  transition:
    border-color 0.16s ease,
    background 0.16s ease,
    transform 0.16s ease;
}
.direction-grade:hover {
  transform: translateY(-1px);
  border-color: var(--dp-line-strong);
  background: var(--dp-panel-2);
}
.direction-form input:focus-visible,
.direction-search:focus-within {
  outline: 2px solid color-mix(in srgb, var(--dp-accent) 24%, transparent);
  outline-offset: 1px;
}
.direction-button:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}
.direction-button:hover:not(:disabled) {
  border-color: var(--dp-line-strong);
  color: var(--dp-text);
  background-color: var(--dp-panel-3);
}
.direction-button--primary:hover:not(:disabled) {
  filter: brightness(1.08);
  color: color-mix(in srgb, var(--dp-accent) 15%, var(--dp-on-accent));
  background: var(--dp-accent);
}
.direction-dialog {
  position: fixed;
  inset: 50% auto auto 50%;
  width: min(760px, calc(100vw - 28px));
  max-width: 760px;
  max-height: min(90dvh, 820px);
  margin: 0;
  padding: 0;
  overflow: auto;
  transform: translate(-50%, -50%);
  border: 1px solid var(--dp-line-strong);
  border-radius: 18px;
  color: var(--dp-text);
  background: var(--dp-panel);
  box-shadow: 0 24px 80px rgba(0, 0, 0, 0.55);
}
.direction-dialog::backdrop {
  background: rgba(5, 8, 11, 0.76);
  backdrop-filter: blur(5px);
}
.direction-dialog__content {
  display: grid;
  gap: 18px;
  margin: 0;
  padding: clamp(18px, 4vw, 28px);
}
.direction-dialog__header {
  display: grid;
  grid-template-columns: 42px minmax(0, 1fr) 34px;
  align-items: start;
  gap: 13px;
  padding-bottom: 17px;
  border-bottom: 1px solid var(--dp-line);
}
.direction-dialog__icon {
  display: grid;
  width: 42px;
  height: 42px;
  place-items: center;
  border: 1px solid var(--dp-accent-line);
  border-radius: 12px;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.direction-dialog__header .direction-eyebrow {
  margin: 1px 0 5px;
}
.direction-dialog__header h2 {
  margin: 0;
  color: var(--dp-text);
  font-size: 19px;
  letter-spacing: -0.02em;
}
.direction-dialog__header p:last-child {
  margin: 5px 0 0;
  color: var(--dp-text-2);
  font-size: 11px;
  line-height: 1.5;
}
.direction-dialog__close {
  display: grid;
  width: 34px;
  height: 34px;
  place-items: center;
  border: 1px solid var(--dp-line);
  color: var(--dp-text-2);
  background: transparent;
  cursor: pointer;
}
.direction-dialog__close:hover:not(:disabled) {
  color: var(--dp-text);
  background: var(--dp-panel-3);
}
.direction-dialog__close:disabled {
  opacity: 0.5;
  cursor: wait;
}
.direction-dialog .direction-form {
  gap: 14px;
}
.direction-dialog .direction-form > label {
  font-size: 11px;
}
.direction-dialog .direction-form input:not([type="checkbox"]) {
  min-height: 40px;
  font-size: 12px;
}
.direction-dialog .direction-form fieldset {
  gap: 12px 16px;
}
.direction-dialog .direction-form fieldset label {
  line-height: 1.5;
}
.direction-dialog__error {
  width: 100%;
  margin: 0;
}
.direction-dialog__footer {
  display: flex;
  justify-content: flex-end;
  gap: 9px;
  padding-top: 15px;
  border-top: 1px solid var(--dp-line);
}
.direction-dialog__footer .direction-button {
  min-height: 40px;
  padding: 0 14px;
  font-size: 11px;
}
.direction-dialog[open] {
  animation: direction-dialog-in 0.16s ease-out;
}
@keyframes direction-dialog-in {
  from {
    opacity: 0;
    transform: translate(-50%, calc(-50% + 8px)) scale(0.99);
  }
  to {
    opacity: 1;
    transform: translate(-50%, -50%) scale(1);
  }
}
.direction-nav {
  display: flex;
  gap: 6px;
  width: 100%;
  margin: 0 0 16px;
  padding: 7px;
  overflow-x: auto;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background: var(--dp-panel);
}
.direction-nav button {
  display: inline-flex;
  min-height: 42px;
  align-items: center;
  gap: 8px;
  padding: 0 14px;
  border: 1px solid transparent;
  border-radius: 9px;
  color: var(--dp-text-2);
  background: transparent;
  font: inherit;
  font-size: 11px;
  font-weight: 650;
  cursor: pointer;
  white-space: nowrap;
  transition:
    background 0.15s ease,
    color 0.15s ease;
}
.direction-nav button:hover {
  color: var(--dp-text);
  background: var(--dp-panel-2);
}
.direction-nav button.is-active {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.direction-nav button:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: -2px;
}
/* Compteurs des onglets. Pas les icônes : elles se dessinent avec leur fond. */
.direction-nav button span:not(.iconify) {
  display: grid;
  min-width: 20px;
  height: 20px;
  place-items: center;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  color: var(--dp-text);
  background: var(--dp-panel-3);
  font-size: 9px;
  font-variant-numeric: tabular-nums;
}
.direction-nav button.is-active span:not(.iconify) {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: color-mix(in srgb, var(--dp-accent) 13%, transparent);
}
.direction-radio-create {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  gap: 12px;
  margin-bottom: 18px;
  padding: 14px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
}
.direction-radio-create > label:first-child {
  display: grid;
  flex: 1 1 220px;
  gap: 6px;
  color: var(--dp-text-2);
  font-size: 10px;
  font-weight: 650;
}
.direction-radio-create input:not([type="checkbox"]),
.direction-radio__serial {
  width: 100%;
  min-width: 0;
  min-height: 38px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  padding: 0 11px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font-family: ui-monospace, "SFMono-Regular", monospace;
  font-size: 12px;
}
.direction-radio-create input:focus-visible,
.direction-radio__serial:focus-visible {
  outline: 2px solid color-mix(in srgb, var(--dp-accent) 24%, transparent);
  outline-offset: 1px;
  border-color: var(--dp-accent-line);
}
.direction-check {
  display: inline-flex;
  min-height: 38px;
  align-items: center;
  gap: 8px;
  color: var(--dp-text-2);
  font-size: 11px;
  cursor: pointer;
}
.direction-check input {
  accent-color: var(--dp-accent);
}
.direction-radio-cols,
.direction-radio {
  display: grid;
  grid-template-columns: minmax(120px, 1fr) minmax(0, 1.4fr) 100px 40px;
  align-items: center;
  gap: 12px;
}
.direction-radio-cols {
  padding: 0 12px 8px;
  color: var(--dp-text-dim);
  font-size: 9px;
  font-weight: 700;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}
.direction-radio {
  padding: 10px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
}
.direction-radio + .direction-radio {
  margin-top: 8px;
}
.direction-radio__serial {
  min-height: 34px;
  background: transparent;
  border-color: transparent;
}
.direction-radio__serial:hover:not(:disabled) {
  border-color: var(--dp-line-strong);
  background: var(--dp-bg);
}
.direction-radio__holder {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 8px;
  color: var(--dp-text);
  font-size: 12px;
  font-weight: 600;
}
.direction-radio__holder > span:first-child {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.direction-radio__holder .direction-grade__badge {
  flex-shrink: 0;
}
.direction-radio__status {
  justify-self: start;
  padding: 4px 9px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 700;
}
.direction-radio__status[data-status="on"] {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.direction-radio__status[data-status="standby"] {
  border-color: var(--dp-warn-line);
  color: var(--dp-warn);
  background: var(--dp-warn-soft);
}
.direction-radio .direction-button {
  min-height: 34px;
  padding: 0;
}
.direction-form > label.direction-grade-direction {
  display: flex;
  grid-column: 1 / -1;
  min-height: 0;
  font-size: 11px;
}
.direction-grade-direction small {
  color: var(--dp-text-dim);
  font-weight: 400;
}
.direction-grade__badge {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 3px 8px;
  border: 1px solid color-mix(in srgb, var(--dp-info) 45%, transparent);
  border-radius: 999px;
  color: var(--dp-info);
  background: var(--dp-info-soft);
  font-size: 10px;
  font-weight: 650;
}
.direction-grade__badge--chief {
  border-color: var(--dp-warn-line);
  color: var(--dp-warn);
  background: var(--dp-warn-soft);
}
.direction-grade__badge--dev {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.direction-grade__badge--staff-21 {
  border-color: var(--dp-info-line);
  color: var(--dp-info);
  background: var(--dp-info-soft);
}
.direction-warning {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0 0 14px;
  padding: 10px 12px;
  border: 1px solid var(--dp-warn-line);
  border-radius: 12px;
  color: var(--dp-warn);
  background: var(--dp-warn-soft);
  font-size: 12px;
}
.direction-chief-note {
  margin: 0 0 14px;
  font-size: 12px;
}
.direction-account-cols,
.direction-account {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1.2fr) minmax(220px, auto);
  align-items: center;
  gap: 12px;
}
.direction-account-cols {
  padding: 0 12px 8px;
  color: var(--dp-text-dim);
  font-size: 9px;
  font-weight: 700;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}
.direction-account {
  padding: 10px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
}
.direction-account + .direction-account {
  margin-top: 8px;
}
.direction-account__name {
  display: grid;
  min-width: 0;
  gap: 2px;
}
.direction-account__name strong,
.direction-account__name small,
.direction-account__tile > span:first-child {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.direction-account__name strong {
  color: var(--dp-text);
  font-size: 12px;
}
.direction-account__name small {
  color: var(--dp-text-dim);
  font-size: 10px;
}
.direction-account__tile {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 8px;
  color: var(--dp-text-2);
  font-size: 12px;
}
.direction-account__grade {
  flex-shrink: 0;
  padding: 3px 8px;
  border: 1px solid color-mix(in srgb, var(--grade-color) 55%, transparent);
  border-radius: 999px;
  color: var(--dp-text);
  background: color-mix(in srgb, var(--grade-color) 18%, transparent);
  font-size: 10px;
  font-weight: 650;
}
.direction-account__status {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: flex-end;
  gap: 10px;
}
.direction-account__self {
  color: var(--dp-text-dim);
  font-size: 11px;
}
@media (max-width: 760px) {
  .direction-account-cols {
    display: none;
  }
  .direction-account {
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
  }
  .direction-account__status {
    justify-content: flex-start;
  }
}
@media (max-width: 760px) {
  .direction-radio-cols {
    display: none;
  }
  .direction-radio {
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 8px;
  }
  .direction-radio__serial,
  .direction-radio__holder {
    grid-column: 1 / -1;
  }
  .direction-radio .direction-button {
    width: 40px;
  }
}
.direction-error {
  display: flex;
  align-items: center;
  gap: 9px;
  margin-bottom: 14px;
  padding: 12px 14px;
  border: 1px solid var(--dp-danger-line);
  border-radius: 12px;
  color: color-mix(in srgb, var(--dp-danger) 50%, var(--dp-lift));
  background: var(--dp-danger-soft);
  font-size: 12px;
}
.direction-error span {
  flex: 1;
}
.direction-error button {
  color: inherit;
}
.direction-spin {
  animation: direction-spin 1s linear infinite;
}
@keyframes direction-spin {
  to {
    transform: rotate(360deg);
  }
}

.direction-frequency {
  display: grid;
  grid-template-columns: minmax(160px, 220px) auto;
  align-items: center;
  gap: 6px 16px;
  margin-bottom: 12px;
  padding: 10px 14px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  background: var(--dp-panel-2);
}
.direction-frequency__label {
  color: var(--dp-text-2);
  font-size: 11px;
  font-weight: 650;
}
.direction-frequency__fields {
  display: flex;
  align-items: center;
  gap: 8px;
}
.direction-frequency__sep {
  color: var(--dp-text-dim);
  font-size: 12px;
  font-weight: 700;
}
.direction-frequency__input {
  width: 64px;
  min-height: 36px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  padding: 0 8px;
  color: var(--dp-text-2);
  background: var(--dp-bg);
  font: inherit;
  font-size: 12px;
  font-variant-numeric: tabular-nums;
  text-align: center;
}
.direction-frequency__input--current {
  width: 76px;
  border-color: var(--dp-accent-line);
  color: var(--dp-text);
  font-weight: 700;
}
.direction-frequency__input:focus {
  border-color: var(--dp-accent-line);
  outline: 2px solid color-mix(in srgb, var(--dp-accent) 24%, transparent);
  outline-offset: 1px;
}
.direction-frequency__input--invalid {
  border-color: var(--dp-danger);
}
.direction-frequency__input:disabled {
  opacity: 0.6;
  cursor: wait;
}
.direction-frequency__error {
  grid-column: 1 / -1;
  margin: 6px 0 0;
  color: var(--dp-danger);
  font-size: 10px;
}

@media (max-width: 760px) {
  .direction-page {
    padding: 22px 18px;
  }
  .direction-header {
    align-items: flex-start;
    flex-direction: column;
  }
  .direction-header__actions {
    width: 100%;
    flex-wrap: wrap;
  }
  .direction-overview {
    flex: 1;
  }
  .direction-count {
    flex: 1;
  }
  .direction-add {
    width: 100%;
  }
  .direction-section__heading {
    align-items: flex-start;
    flex-direction: column;
  }
  .direction-search {
    width: 100%;
  }
  .direction-grade {
    grid-template-columns: 48px minmax(0, 1fr);
    align-items: start;
    gap: 12px;
    padding: 13px;
  }
  .direction-grade__level {
    width: 48px;
    height: 48px;
  }
  .direction-actions {
    grid-column: 2;
    width: auto;
    justify-content: flex-start;
    padding-left: 0;
  }
  .direction-form {
    grid-template-columns: 1fr;
  }
  .direction-form fieldset {
    grid-column: auto;
  }
  .direction-dialog {
    width: calc(100vw - 20px);
    max-height: 92dvh;
  }
  .direction-dialog__header {
    grid-template-columns: 36px minmax(0, 1fr) 32px;
    gap: 9px;
  }
  .direction-dialog__icon {
    width: 36px;
    height: 36px;
  }
  .direction-dialog__footer {
    flex-direction: column-reverse;
  }
  .direction-dialog__footer > button {
    width: 100%;
  }
}
</style>
