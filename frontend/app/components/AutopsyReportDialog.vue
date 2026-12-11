<script setup lang="ts">
/**
 * Rapport d'autopsie d'un défunt : grande fenêtre ouverte par-dessus la Morgue
 * (pas de page à part). Brouillon enregistré sur le serveur, aperçu PDF, puis
 * génération du PDF rangé dans les Documents.
 */
import ConfirmDialog from "~/components/ConfirmDialog.vue";
import AutopsyBodyDiagram from "~/components/AutopsyBodyDiagram.vue";

/** Défunt de la Morgue concerné (champs utiles ici seulement). */
interface AutopsyEntry {
  id: number;
  identity: string;
  death_date: string;
  report_document_id: number | null;
}

interface AutopsyStaff {
  name: string;
  role: string;
}

interface AutopsyWound {
  x: number;
  y: number;
  description: string;
}

interface AutopsyReportData {
  report_date: string;
  examiner_name: string;
  patient_name: string;
  patient_cid: string;
  autopsy_at: string;
  staff: AutopsyStaff[];
  beacon: string;
  beacon_at: string;
  intervention_report: string;
  body: "male" | "female";
  wounds: AutopsyWound[];
  external: {
    eyes: string;
    nose_ears: string;
    neck_mobility: string;
    struggle_marks: string;
    under_nails: string;
    skin: string;
  };
  blood: { group: string; toxicology: string; medication: string; alcohol: string };
  systems: { brain: string; respiratory: string; cardiovascular: string; digestive: string };
  post_autopsy: string;
  death_cause: string;
  manner: "" | "accidental" | "criminal";
  medical_error: "" | "excluded" | "revealed";
  events_history: string;
  death_at: string;
  signature: string;
}

export interface AutopsyReportOut {
  entry_id: number;
  data: AutopsyReportData;
  saved: boolean;
  has_map: boolean;
  document_id: number | null;
  document_name: string | null;
  generated_at: string | null;
  generated_by: string | null;
  updated_at: string | null;
  updated_by: string | null;
}

const MAX_STAFF = 10;
const MAX_MAP_BYTES = 10 * 1024 * 1024;
const MAP_TYPES = ["image/png", "image/jpeg", "image/webp"];
const STAFF_ROLES = [
  "Médecin sur intervention",
  "Tentative de réanimation & constat du décès",
  "Autopsie",
];

const EXTERNAL_FIELDS: { key: keyof AutopsyReportData["external"]; label: string }[] = [
  { key: "eyes", label: "Yeux" },
  { key: "nose_ears", label: "Nez et oreilles" },
  { key: "neck_mobility", label: "Mobilité du cou" },
  { key: "struggle_marks", label: "Traces de lutte" },
  { key: "under_nails", label: "Sous les ongles" },
  { key: "skin", label: "Peau" },
];
const BLOOD_FIELDS: { key: keyof AutopsyReportData["blood"]; label: string }[] = [
  { key: "group", label: "Groupe sanguin" },
  { key: "toxicology", label: "Toxicologie" },
  { key: "medication", label: "Médicaments" },
  { key: "alcohol", label: "Alcool" },
];
const SYSTEM_FIELDS: { key: keyof AutopsyReportData["systems"]; label: string }[] = [
  { key: "brain", label: "Cerveau" },
  { key: "respiratory", label: "Système respiratoire" },
  { key: "cardiovascular", label: "Système cardiovasculaire" },
  { key: "digestive", label: "Système digestif" },
];
const MANNERS: { value: AutopsyReportData["manner"]; label: string }[] = [
  { value: "", label: "Non précisé" },
  { value: "accidental", label: "Accidentelles" },
  { value: "criminal", label: "Criminelles" },
];
const MEDICAL_ERRORS: { value: AutopsyReportData["medical_error"]; label: string }[] = [
  { value: "", label: "Non précisé" },
  { value: "excluded", label: "Écartée" },
  { value: "revealed", label: "Révélée" },
];

/** Libellés des champs, pour lire les erreurs de validation (422). */
const FIELD_LABELS: Record<string, string> = {
  report_date: "Date d’édition",
  examiner_name: "Émetteur",
  patient_name: "Nom du patient",
  patient_cid: "CID",
  autopsy_at: "Date et heure de l’autopsie",
  staff: "Personnel intervenant",
  name: "nom",
  role: "rôle",
  beacon: "Balise",
  beacon_at: "Date et heure de la balise",
  intervention_report: "Rapport d’intervention",
  body: "Schéma du corps",
  wounds: "Blessure",
  description: "description",
  x: "position",
  y: "position",
  external: "Examen externe",
  blood: "Prélèvement sanguin",
  systems: "Contrôles internes",
  post_autopsy: "Après l’autopsie",
  death_cause: "Cause du décès",
  manner: "Raisons du décès",
  medical_error: "Erreur médicale",
  events_history: "Historique des évènements",
  death_at: "Date et heure du décès",
  signature: "Signature",
  file: "Capture de la carte",
  ...Object.fromEntries(
    [...EXTERNAL_FIELDS, ...BLOOD_FIELDS, ...SYSTEM_FIELDS].map((field) => [
      field.key,
      field.label,
    ]),
  ),
};

const props = defineProps<{ entry: AutopsyEntry | null }>();
const visible = defineModel<boolean>("visible", { default: false });
const emit = defineEmits<{ (e: "saved", report: AutopsyReportOut): void }>();

const toast = useAppToast();

const report = ref<AutopsyReportOut | null>(null);
const data = ref<AutopsyReportData | null>(null);
/** Contenu enregistré sur le serveur, pour repérer les modifications en cours. */
const savedSnapshot = ref("");
const loadError = ref("");
/** Erreurs de la dernière action, affichées dans la fenêtre. */
const errors = ref<string[]>([]);
type Busy = "" | "load" | "save" | "preview" | "generate" | "map";
const busy = ref<Busy>("");
/** Change après chaque envoi de capture : l'aperçu ne reprend pas l'ancienne image. */
const mapVersion = ref(Date.now());
const mapDragOver = ref(false);
const fileInput = ref<HTMLInputElement | null>(null);
const panel = ref<HTMLElement | null>(null);

const dirty = computed(
  () => data.value !== null && JSON.stringify(data.value) !== savedSnapshot.value,
);
const baseUrl = computed(() =>
  props.entry ? `/api/hospital/morgue/${props.entry.id}/autopsy-report` : "",
);
const mapUrl = computed(() => `${baseUrl.value}/map?v=${mapVersion.value}`);
const hasDocument = computed(() =>
  report.value
    ? (report.value.document_id ?? null) !== null
    : (props.entry?.report_document_id ?? null) !== null,
);
const title = computed(() => {
  const name = data.value?.patient_name.trim() || props.entry?.identity || "";
  return name ? `Rapport d’autopsie de ${name}` : "Rapport d’autopsie";
});

/* ---------- Confirmation (fermeture, remplacement du PDF) ---------- */

const confirmVisible = ref(false);
const confirmTitle = ref("Confirmation");
const confirmMessage = ref("");
const confirmLabel = ref("Confirmer");
const confirmDanger = ref(false);
let confirmResolve: ((value: boolean) => void) | null = null;

function ask(options: {
  title: string;
  message: string;
  label: string;
  danger?: boolean;
}): Promise<boolean> {
  confirmTitle.value = options.title;
  confirmMessage.value = options.message;
  confirmLabel.value = options.label;
  confirmDanger.value = options.danger ?? false;
  return new Promise((resolve) => {
    confirmResolve = resolve;
    confirmVisible.value = true;
  });
}

function answer(value: boolean) {
  confirmVisible.value = false;
  confirmResolve?.(value);
  confirmResolve = null;
}

/* ---------- Données ---------- */

function emptyData(): AutopsyReportData {
  return {
    report_date: "",
    examiner_name: "",
    patient_name: "",
    patient_cid: "",
    autopsy_at: "",
    staff: [],
    beacon: "",
    beacon_at: "",
    intervention_report: "",
    body: "male",
    wounds: [],
    external: {
      eyes: "",
      nose_ears: "",
      neck_mobility: "",
      struggle_marks: "",
      under_nails: "",
      skin: "",
    },
    blood: { group: "", toxicology: "", medication: "", alcohol: "" },
    systems: { brain: "", respiratory: "", cardiovascular: "", digestive: "" },
    post_autopsy: "",
    death_cause: "",
    manner: "",
    medical_error: "",
    events_history: "",
    death_at: "",
    signature: "",
  };
}

const text = (value: unknown) => (typeof value === "string" ? value : "");

/** Texte de chaque clé connue, les autres clés étant ignorées (le serveur les refuse). */
function texts<T extends Record<string, string>>(base: T, source: unknown): T {
  const object = (typeof source === "object" && source !== null ? source : {}) as Record<
    string,
    unknown
  >;
  return Object.fromEntries(
    Object.keys(base).map((key) => [key, text(object[key])]),
  ) as T;
}

/** Champs absents remplacés par leur valeur par défaut, comme côté serveur. */
function normalize(raw: unknown): AutopsyReportData {
  const base = emptyData();
  const source = (typeof raw === "object" && raw !== null ? raw : {}) as Record<string, any>;
  const manner = MANNERS.find((option) => option.value === source.manner)?.value ?? "";
  const medicalError =
    MEDICAL_ERRORS.find((option) => option.value === source.medical_error)?.value ?? "";
  return {
    report_date: text(source.report_date),
    examiner_name: text(source.examiner_name),
    patient_name: text(source.patient_name),
    patient_cid: text(source.patient_cid),
    autopsy_at: text(source.autopsy_at),
    staff: Array.isArray(source.staff)
      ? source.staff.map((member: any) => ({ name: text(member?.name), role: text(member?.role) }))
      : [],
    beacon: text(source.beacon),
    beacon_at: text(source.beacon_at),
    intervention_report: text(source.intervention_report),
    body: source.body === "female" ? "female" : "male",
    wounds: Array.isArray(source.wounds)
      ? source.wounds.map((wound: any) => ({
          x: Number(wound?.x) || 0,
          y: Number(wound?.y) || 0,
          description: text(wound?.description),
        }))
      : [],
    external: texts(base.external, source.external),
    blood: texts(base.blood, source.blood),
    systems: texts(base.systems, source.systems),
    post_autopsy: text(source.post_autopsy),
    death_cause: text(source.death_cause),
    manner,
    medical_error: medicalError,
    events_history: text(source.events_history),
    death_at: text(source.death_at),
    signature: text(source.signature),
  };
}

function applyReport(out: AutopsyReportOut) {
  const normalized = normalize(out.data);
  report.value = { ...out, data: normalized };
  data.value = normalized;
  savedSnapshot.value = JSON.stringify(normalized);
}

/** Erreur de l'API : `detail` en texte, ou liste `{loc, msg}` pour une validation (422). */
async function errorMessages(cause: unknown, fallback: string): Promise<string[]> {
  let payload: unknown =
    typeof cause === "object" && cause !== null && "data" in cause ? cause.data : null;
  // Réponse attendue en blob (aperçu PDF) : l'erreur JSON arrive aussi en blob.
  if (payload instanceof Blob) {
    try {
      payload = JSON.parse(await payload.text());
    } catch {
      payload = null;
    }
  }
  if (typeof payload !== "object" || payload === null || !("detail" in payload))
    return [fallback];
  const detail = payload.detail;
  if (typeof detail === "string" && detail) return [detail];
  if (Array.isArray(detail)) {
    const lines = detail
      .map((issue) => {
        if (typeof issue !== "object" || issue === null) return "";
        const loc: unknown[] = Array.isArray(issue.loc) ? issue.loc : [];
        const msg = String(issue.msg ?? "").replace(/^Value error, /, "");
        return `${locationLabel(loc)}${msg}`;
      })
      .filter(Boolean);
    if (lines.length) return lines;
  }
  return [fallback];
}

/** `["body", "data", "staff", 0, "name"]` devient « Personnel intervenant 1, nom : ». */
function locationLabel(loc: unknown[]) {
  const path = [...loc];
  // Préfixes de la requête : corps (`body`) ou paramètres (`query`), puis `data`.
  if (path[0] === "body" || path[0] === "query") path.shift();
  if (path[0] === "data") path.shift();
  const parts: string[] = [];
  for (const part of path) {
    if (typeof part === "number") {
      parts.push(String(part + 1));
      continue;
    }
    const key = String(part);
    parts.push(FIELD_LABELS[key] ?? key);
  }
  if (!parts.length) return "";
  // Numéro collé au libellé qui précède : « Blessure 3 », « Personnel intervenant 2 ».
  const text = parts.reduce(
    (acc, part, i) => (i === 0 ? part : /^\d+$/.test(part) ? `${acc} ${part}` : `${acc}, ${part}`),
    "",
  );
  return `${text} : `;
}

async function fail(cause: unknown, fallback: string) {
  errors.value = await errorMessages(cause, fallback);
  toast.error(errors.value.length > 1 ? fallback : errors.value[0]!);
}

async function load() {
  if (!props.entry) return;
  busy.value = "load";
  loadError.value = "";
  errors.value = [];
  report.value = null;
  data.value = null;
  try {
    const out = await $fetch<AutopsyReportOut>(baseUrl.value, { credentials: "include" });
    applyReport(out);
    mapVersion.value = Date.now();
  } catch (cause) {
    loadError.value = (await errorMessages(cause, "Impossible de charger le rapport d’autopsie."))[0]!;
  } finally {
    busy.value = "";
  }
}

watch(
  () => [visible.value, props.entry?.id] as const,
  ([open]) => {
    if (!open) return;
    void load();
    void nextTick(() => panel.value?.focus());
  },
  { immediate: true },
);

/* ---------- Actions ---------- */

async function saveDraft() {
  if (busy.value || !data.value) return;
  busy.value = "save";
  errors.value = [];
  try {
    const out = await $fetch<AutopsyReportOut>(baseUrl.value, {
      method: "PUT",
      credentials: "include",
      body: { data: data.value },
    });
    applyReport(out);
    toast.success("Brouillon du rapport enregistré.");
  } catch (cause) {
    await fail(cause, "Impossible d’enregistrer le brouillon.");
  } finally {
    busy.value = "";
  }
}

async function preview() {
  if (busy.value || !data.value) return;
  // Onglet ouvert tout de suite : ouvert après la réponse, il serait bloqué par le navigateur.
  const tab = window.open("", "_blank");
  busy.value = "preview";
  errors.value = [];
  try {
    const pdf = await $fetch<Blob>(`${baseUrl.value}/preview`, {
      method: "POST",
      credentials: "include",
      body: { data: data.value },
      responseType: "blob",
    });
    const url = URL.createObjectURL(new Blob([pdf], { type: "application/pdf" }));
    if (tab) tab.location.href = url;
    else window.open(url, "_blank");
    setTimeout(() => URL.revokeObjectURL(url), 60_000);
  } catch (cause) {
    tab?.close();
    await fail(cause, "Impossible de préparer l’aperçu du PDF.");
  } finally {
    busy.value = "";
  }
}

async function generate() {
  if (busy.value || !data.value) return;
  if (
    hasDocument.value &&
    !(await ask({
      title: "Générer le rapport",
      message: "Le PDF existant sera remplacé. Continuer ?",
      label: "Remplacer le PDF",
    }))
  )
    return;
  busy.value = "generate";
  errors.value = [];
  try {
    const out = await $fetch<AutopsyReportOut>(`${baseUrl.value}/generate`, {
      method: "POST",
      credentials: "include",
      body: { data: data.value },
    });
    applyReport(out);
    toast.success(
      out.document_name
        ? `Rapport généré et rangé dans les Documents : « ${out.document_name} ».`
        : "Rapport d’autopsie généré.",
    );
    emit("saved", out);
  } catch (cause) {
    await fail(cause, "Impossible de générer le rapport d’autopsie.");
  } finally {
    busy.value = "";
  }
}

/* ---------- Capture de la carte ---------- */

async function uploadMap(file: File) {
  if (busy.value || !props.entry) return;
  if (!MAP_TYPES.includes(file.type)) {
    toast.error("La capture doit être une image PNG, JPEG ou WebP.");
    return;
  }
  if (file.size > MAX_MAP_BYTES) {
    toast.error("La capture ne doit pas dépasser 10 Mo.");
    return;
  }
  busy.value = "map";
  errors.value = [];
  try {
    const form = new FormData();
    form.append("file", file, file.name || `carte.${file.type.split("/")[1]}`);
    const out = await $fetch<AutopsyReportOut>(`${baseUrl.value}/map`, {
      method: "PUT",
      credentials: "include",
      body: form,
    });
    if (report.value) report.value = { ...report.value, has_map: out.has_map };
    mapVersion.value = Date.now();
    toast.success("Capture de la carte enregistrée.");
  } catch (cause) {
    await fail(cause, "Impossible d’enregistrer la capture de la carte.");
  } finally {
    busy.value = "";
  }
}

async function removeMap() {
  if (busy.value || !props.entry) return;
  busy.value = "map";
  errors.value = [];
  try {
    const out = await $fetch<AutopsyReportOut>(`${baseUrl.value}/map`, {
      method: "DELETE",
      credentials: "include",
    });
    if (report.value) report.value = { ...report.value, has_map: out.has_map };
    toast.success("Capture de la carte retirée.");
  } catch (cause) {
    await fail(cause, "Impossible de retirer la capture de la carte.");
  } finally {
    busy.value = "";
  }
}

function onFileChange(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (file) void uploadMap(file);
}

function imageFrom(list: DataTransfer | null): File | null {
  if (!list) return null;
  for (const item of Array.from(list.items ?? [])) {
    if (item.kind === "file" && item.type.startsWith("image/")) {
      const file = item.getAsFile();
      if (file) return file;
    }
  }
  return null;
}

/** Ctrl+V dans la fenêtre : une image du presse-papiers devient la capture de la carte. */
function onPaste(event: ClipboardEvent) {
  if (!visible.value || confirmVisible.value || !data.value) return;
  // Dans un champ texte, un collage qui contient du texte (Word, Discord…)
  // colle le texte : l'image jointe n'est pas prise pour la carte.
  const target = event.target;
  const inTextField =
    target instanceof HTMLInputElement ||
    target instanceof HTMLTextAreaElement ||
    (target instanceof HTMLElement && target.isContentEditable);
  if (inTextField && event.clipboardData?.types.includes("text/plain")) return;
  const file = imageFrom(event.clipboardData);
  if (!file) return;
  event.preventDefault();
  void uploadMap(file);
}

function onMapDrop(event: DragEvent) {
  mapDragOver.value = false;
  const file = imageFrom(event.dataTransfer);
  if (file) void uploadMap(file);
}

/* ---------- Personnel et décès ---------- */

function addStaff() {
  if (!data.value || data.value.staff.length >= MAX_STAFF) return;
  data.value.staff.push({ name: "", role: "" });
}

function removeStaff(index: number) {
  data.value?.staff.splice(index, 1);
}

function formatDate(value: string) {
  const [year, month, day] = value.split("-");
  return `${day}/${month}/${year}`;
}

function formatDateTime(value: string | null) {
  if (!value) return "";
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return "";
  return date.toLocaleString("fr-FR", { dateStyle: "short", timeStyle: "short" });
}

/** Date du décès de la fiche, à compléter par l'heure. */
function fillDeathDate() {
  if (!data.value || !props.entry?.death_date) return;
  const time = data.value.death_at.split("T")[1] || "00:00";
  data.value.death_at = `${props.entry.death_date}T${time}`;
}

/* ---------- Fermeture ---------- */

async function close() {
  if (busy.value && busy.value !== "load") return;
  if (
    dirty.value &&
    !(await ask({
      title: "Modifications non enregistrées",
      message: "Les modifications du rapport seront perdues. Fermer quand même ?",
      label: "Fermer sans enregistrer",
      danger: true,
    }))
  )
    return;
  visible.value = false;
}

/**
 * Échap : ferme la confirmation ouverte, sinon la fenêtre. Écouté à la capture
 * pour passer avant la confirmation, qui sinon se fermerait puis relancerait la fermeture.
 */
function onKeydown(event: KeyboardEvent) {
  if (!visible.value || event.key !== "Escape") return;
  event.preventDefault();
  event.stopPropagation();
  if (confirmVisible.value) answer(false);
  else void close();
}

/** Clic sur le fond : seulement s'il y a commencé (pas une sélection de texte qui déborde). */
let pressedOnOverlay = false;
function onOverlayPointerDown(event: PointerEvent) {
  pressedOnOverlay = event.target === event.currentTarget;
}
function onOverlayClick(event: MouseEvent) {
  if (pressedOnOverlay && event.target === event.currentTarget) void close();
  pressedOnOverlay = false;
}

/** Fermeture ou rechargement de l'onglet avec un brouillon non enregistré. */
function onBeforeUnload(event: BeforeUnloadEvent) {
  if (visible.value && dirty.value) event.preventDefault();
}

onMounted(() => {
  window.addEventListener("paste", onPaste);
  window.addEventListener("keydown", onKeydown, true);
  window.addEventListener("beforeunload", onBeforeUnload);
});
onBeforeUnmount(() => {
  window.removeEventListener("paste", onPaste);
  window.removeEventListener("keydown", onKeydown, true);
  window.removeEventListener("beforeunload", onBeforeUnload);
});

const status = computed(() => {
  if (dirty.value) return "Modifications non enregistrées";
  const out = report.value;
  if (!out) return "";
  if (out.generated_at)
    return `PDF généré le ${formatDateTime(out.generated_at)}${out.generated_by ? ` par ${out.generated_by}` : ""}`;
  if (out.saved && out.updated_at)
    return `Brouillon enregistré le ${formatDateTime(out.updated_at)}${out.updated_by ? ` par ${out.updated_by}` : ""}`;
  return "Rapport pas encore enregistré";
});
</script>

<template>
  <Teleport to="body">
    <div
      v-if="visible && entry"
      class="autopsy-overlay"
      @pointerdown="onOverlayPointerDown"
      @click="onOverlayClick"
    >
      <section
        ref="panel"
        class="autopsy-panel"
        role="dialog"
        aria-modal="true"
        aria-labelledby="autopsy-title"
        tabindex="-1"
      >
        <header class="autopsy-header">
          <div class="autopsy-header__start">
            <div class="autopsy-header__icon">
              <Icon name="lucide:file-pen-line" size="18" />
            </div>
            <div class="autopsy-header__info">
              <h2 id="autopsy-title">{{ title }}</h2>
              <p>
                Décès du {{ formatDate(entry.death_date) }}
                <template v-if="report?.document_name">
                  · PDF : {{ report.document_name }}</template
                >
              </p>
            </div>
          </div>
          <a
            v-if="report?.document_id"
            class="autopsy-button autopsy-button--ghost"
            :href="`/api/documents/files/${report.document_id}/download?inline=true`"
            target="_blank"
            rel="noopener"
          >
            <Icon name="lucide:file-text" size="14" /> Ouvrir le PDF
          </a>
          <button
            type="button"
            class="autopsy-close"
            aria-label="Fermer"
            :disabled="busy !== '' && busy !== 'load'"
            @click="close"
          >
            <Icon name="lucide:x" size="16" />
          </button>
        </header>

        <div class="autopsy-body">
          <div v-if="busy === 'load'" class="autopsy-state">
            <Icon name="lucide:loader-circle" size="20" class="autopsy-spin" />
            Chargement du rapport…
          </div>
          <div v-else-if="loadError" class="autopsy-state autopsy-state--error" role="alert">
            <Icon name="lucide:circle-alert" size="20" />
            <p>{{ loadError }}</p>
            <button type="button" class="autopsy-button" @click="load">
              <Icon name="lucide:rotate-cw" size="14" /> Réessayer
            </button>
          </div>

          <form v-else-if="data" class="autopsy-form" @submit.prevent="saveDraft">
            <!-- En-tête -->
            <section class="autopsy-section">
              <h3><Icon name="lucide:heading" size="15" /> En-tête</h3>
              <div class="autopsy-grid">
                <label
                  >Date d’édition
                  <input v-model="data.report_date" type="date" />
                </label>
                <label
                  >Émetteur (médecin qui pratique l’autopsie)
                  <input
                    v-model="data.examiner_name"
                    type="text"
                    maxlength="120"
                    placeholder="Dr. Prénom NOM"
                  />
                </label>
              </div>
            </section>

            <!-- Patient -->
            <section class="autopsy-section">
              <h3><Icon name="lucide:user-round" size="15" /> Patient</h3>
              <div class="autopsy-grid autopsy-grid--3">
                <label
                  >Nom du patient
                  <input v-model="data.patient_name" type="text" maxlength="120" />
                </label>
                <label
                  >CID
                  <input
                    v-model="data.patient_cid"
                    type="text"
                    maxlength="32"
                    placeholder="829-10462"
                  />
                </label>
                <label
                  >Date et heure de l’autopsie
                  <input v-model="data.autopsy_at" type="datetime-local" />
                </label>
              </div>

              <div class="autopsy-staff">
                <div class="autopsy-subhead">
                  <span>Personnel intervenant</span>
                  <button
                    type="button"
                    class="autopsy-button"
                    :disabled="data.staff.length >= MAX_STAFF"
                    @click="addStaff"
                  >
                    <Icon name="lucide:user-plus" size="14" /> Ajouter
                  </button>
                </div>
                <datalist id="autopsy-staff-roles">
                  <option v-for="role in STAFF_ROLES" :key="role" :value="role" />
                </datalist>
                <ul v-if="data.staff.length" class="autopsy-staff__list">
                  <li v-for="(member, index) in data.staff" :key="index" class="autopsy-staff__row">
                    <input
                      v-model="member.name"
                      type="text"
                      maxlength="120"
                      placeholder="Nom"
                      :aria-label="`Nom de l’intervenant ${index + 1}`"
                    />
                    <input
                      v-model="member.role"
                      type="text"
                      maxlength="120"
                      list="autopsy-staff-roles"
                      placeholder="Rôle (ex. Médecin sur intervention)"
                      :aria-label="`Rôle de l’intervenant ${index + 1}`"
                    />
                    <button
                      type="button"
                      class="autopsy-icon-button autopsy-icon-button--danger"
                      :aria-label="`Retirer l’intervenant ${index + 1}`"
                      title="Retirer"
                      @click="removeStaff(index)"
                    >
                      <Icon name="lucide:trash-2" size="14" />
                    </button>
                  </li>
                </ul>
                <p v-else class="autopsy-muted">Aucun intervenant.</p>
              </div>
            </section>

            <!-- Rapport d'intervention -->
            <section class="autopsy-section">
              <h3><Icon name="lucide:siren" size="15" /> Rapport d’intervention</h3>
              <div class="autopsy-grid">
                <label
                  >Balise
                  <input v-model="data.beacon" type="text" maxlength="32" placeholder="1087" />
                </label>
                <label
                  >Date et heure de la balise
                  <input v-model="data.beacon_at" type="datetime-local" />
                </label>
              </div>

              <div class="autopsy-map">
                <div class="autopsy-subhead">
                  <span>Capture de la carte</span>
                  <div class="autopsy-map__actions">
                    <input
                      ref="fileInput"
                      type="file"
                      accept="image/png,image/jpeg,image/webp"
                      hidden
                      @change="onFileChange"
                    />
                    <button
                      type="button"
                      class="autopsy-button"
                      :disabled="busy !== ''"
                      @click="fileInput?.click()"
                    >
                      <Icon name="lucide:upload" size="14" />
                      {{ report?.has_map ? "Remplacer" : "Envoyer une image" }}
                    </button>
                    <button
                      v-if="report?.has_map"
                      type="button"
                      class="autopsy-button autopsy-button--danger"
                      :disabled="busy !== ''"
                      @click="removeMap"
                    >
                      <Icon name="lucide:image-off" size="14" /> Retirer
                    </button>
                  </div>
                </div>
                <div
                  class="autopsy-map__zone"
                  :class="{ 'is-over': mapDragOver, 'is-busy': busy === 'map' }"
                  @dragover.prevent="mapDragOver = true"
                  @dragleave="mapDragOver = false"
                  @drop.prevent="onMapDrop"
                >
                  <img
                    v-if="report?.has_map"
                    :src="mapUrl"
                    alt="Capture de la carte jointe au rapport"
                    class="autopsy-map__image"
                  />
                  <p v-else class="autopsy-muted">
                    <Icon name="lucide:clipboard-paste" size="16" />
                    Collez une capture avec <kbd>Ctrl</kbd>+<kbd>V</kbd>, glissez une image ici
                    ou envoyez un fichier (PNG, JPEG ou WebP, 10 Mo au plus).
                  </p>
                  <div v-if="busy === 'map'" class="autopsy-map__loading">
                    <Icon name="lucide:loader-circle" size="20" class="autopsy-spin" />
                  </div>
                </div>
              </div>

              <label class="autopsy-field"
                >Récit de l’intervention
                <textarea v-model="data.intervention_report" rows="6" maxlength="4000"></textarea>
              </label>
            </section>

            <!-- Schéma et blessures -->
            <section class="autopsy-section">
              <h3><Icon name="lucide:person-standing" size="15" /> Schéma et blessures</h3>
              <AutopsyBodyDiagram v-model:body="data.body" v-model:wounds="data.wounds" />
            </section>

            <!-- Examen externe -->
            <section class="autopsy-section">
              <h3><Icon name="lucide:scan-eye" size="15" /> Examen externe</h3>
              <div class="autopsy-grid">
                <label v-for="field in EXTERNAL_FIELDS" :key="field.key"
                  >{{ field.label }}
                  <input v-model="data.external[field.key]" type="text" maxlength="120" />
                </label>
              </div>
            </section>

            <!-- Prélèvement sanguin -->
            <section class="autopsy-section">
              <h3><Icon name="lucide:droplet" size="15" /> Prélèvement sanguin</h3>
              <div class="autopsy-grid">
                <label v-for="field in BLOOD_FIELDS" :key="field.key"
                  >{{ field.label }}
                  <input v-model="data.blood[field.key]" type="text" maxlength="120" />
                </label>
              </div>
            </section>

            <!-- Contrôles internes -->
            <section class="autopsy-section">
              <h3><Icon name="lucide:brain" size="15" /> Contrôles internes</h3>
              <div class="autopsy-grid">
                <label v-for="field in SYSTEM_FIELDS" :key="field.key"
                  >{{ field.label }}
                  <textarea v-model="data.systems[field.key]" rows="3" maxlength="4000"></textarea>
                </label>
              </div>
              <label class="autopsy-field"
                >Après l’autopsie
                <textarea v-model="data.post_autopsy" rows="2" maxlength="4000"></textarea>
              </label>
            </section>

            <!-- Bilan -->
            <section class="autopsy-section">
              <h3><Icon name="lucide:clipboard-check" size="15" /> Bilan</h3>
              <label class="autopsy-field"
                >Cause du décès
                <textarea v-model="data.death_cause" rows="3" maxlength="4000"></textarea>
              </label>
              <div class="autopsy-grid">
                <fieldset class="autopsy-choice">
                  <legend>Les raisons du décès semblent…</legend>
                  <label v-for="option in MANNERS" :key="option.value || 'none'">
                    <input v-model="data.manner" type="radio" name="autopsy-manner" :value="option.value" />
                    {{ option.label }}
                  </label>
                </fieldset>
                <fieldset class="autopsy-choice">
                  <legend>Hypothèse d’une erreur médicale</legend>
                  <label v-for="option in MEDICAL_ERRORS" :key="option.value || 'none'">
                    <input
                      v-model="data.medical_error"
                      type="radio"
                      name="autopsy-medical-error"
                      :value="option.value"
                    />
                    {{ option.label }}
                  </label>
                </fieldset>
              </div>
              <label class="autopsy-field"
                >Historique probable des évènements
                <textarea v-model="data.events_history" rows="4" maxlength="4000"></textarea>
              </label>
              <div class="autopsy-grid">
                <label
                  >Date et heure du décès
                  <input v-model="data.death_at" type="datetime-local" />
                  <button
                    v-if="entry.death_date && !data.death_at.startsWith(entry.death_date)"
                    type="button"
                    class="autopsy-link"
                    @click="fillDeathDate"
                  >
                    Reprendre la date de la fiche ({{ formatDate(entry.death_date) }})
                  </button>
                </label>
                <label
                  >Signature
                  <input
                    v-model="data.signature"
                    type="text"
                    maxlength="120"
                    placeholder="Dr. Prénom Nom"
                  />
                  <span v-if="data.signature" class="autopsy-signature">{{ data.signature }}</span>
                </label>
              </div>
            </section>
          </form>
        </div>

        <footer v-if="data" class="autopsy-footer">
          <div v-if="errors.length" class="autopsy-errors" role="alert">
            <Icon name="lucide:circle-alert" size="15" />
            <ul>
              <li v-for="(message, index) in errors" :key="index">{{ message }}</li>
            </ul>
            <button
              type="button"
              class="autopsy-icon-button"
              aria-label="Masquer les erreurs"
              @click="errors = []"
            >
              <Icon name="lucide:x" size="14" />
            </button>
          </div>
          <div class="autopsy-footer__bar">
            <span class="autopsy-status" :class="{ 'is-dirty': dirty }">{{ status }}</span>
            <div class="autopsy-footer__actions">
              <button
                type="button"
                class="autopsy-button"
                :disabled="busy !== ''"
                @click="saveDraft"
              >
                <Icon
                  :name="busy === 'save' ? 'lucide:loader-circle' : 'lucide:save'"
                  size="14"
                  :class="{ 'autopsy-spin': busy === 'save' }"
                />
                Enregistrer le brouillon
              </button>
              <button
                type="button"
                class="autopsy-button"
                :disabled="busy !== ''"
                @click="preview"
              >
                <Icon
                  :name="busy === 'preview' ? 'lucide:loader-circle' : 'lucide:eye'"
                  size="14"
                  :class="{ 'autopsy-spin': busy === 'preview' }"
                />
                Aperçu PDF
              </button>
              <button
                type="button"
                class="autopsy-button autopsy-button--primary"
                :disabled="busy !== ''"
                @click="generate"
              >
                <Icon
                  :name="busy === 'generate' ? 'lucide:loader-circle' : 'lucide:file-check'"
                  size="14"
                  :class="{ 'autopsy-spin': busy === 'generate' }"
                />
                Générer le rapport
              </button>
            </div>
          </div>
        </footer>
      </section>
    </div>
  </Teleport>

  <ConfirmDialog
    :visible="confirmVisible"
    :title="confirmTitle"
    :message="confirmMessage"
    :confirm-label="confirmLabel"
    :danger="confirmDanger"
    @confirm="answer(true)"
    @cancel="answer(false)"
  />
</template>

<style scoped>
.autopsy-overlay {
  position: fixed;
  inset: 0;
  z-index: 1000;
  display: grid;
  place-items: center;
  padding: clamp(8px, 2vw, 20px);
  background: rgba(5, 8, 11, 0.72);
  backdrop-filter: blur(8px);
  animation: autopsy-overlay-in 0.2s ease-out;
}
.autopsy-panel {
  display: flex;
  width: min(1180px, 100%);
  height: 100%;
  flex-direction: column;
  overflow: hidden;
  border: 1px solid var(--dp-line-strong);
  border-radius: 16px;
  color: var(--dp-text);
  background: var(--dp-panel);
  box-shadow: 0 24px 80px rgba(0, 0, 0, 0.55);
  animation: autopsy-panel-in 0.28s cubic-bezier(0.16, 1, 0.3, 1);
}
.autopsy-panel:focus {
  outline: none;
}

.autopsy-header {
  display: flex;
  flex-shrink: 0;
  align-items: center;
  gap: 12px;
  padding: 16px 20px;
  border-bottom: 1px solid var(--dp-line);
  background: var(--dp-panel-2);
}
.autopsy-header__start {
  display: flex;
  flex: 1;
  min-width: 0;
  align-items: center;
  gap: 12px;
}
.autopsy-header__icon {
  display: grid;
  width: 40px;
  height: 40px;
  flex-shrink: 0;
  place-items: center;
  border: 1px solid var(--dp-accent-line);
  border-radius: 10px;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.autopsy-header__info {
  min-width: 0;
}
.autopsy-header h2 {
  margin: 0;
  overflow: hidden;
  font-size: 17px;
  font-weight: 700;
  letter-spacing: -0.02em;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.autopsy-header p {
  margin: 3px 0 0;
  overflow: hidden;
  color: var(--dp-text-2);
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.autopsy-close {
  display: grid;
  width: 34px;
  height: 34px;
  flex-shrink: 0;
  place-items: center;
  border: 1px solid var(--dp-line);
  border-radius: 8px;
  color: var(--dp-text-2);
  background: transparent;
  cursor: pointer;
}
.autopsy-close:hover:not(:disabled) {
  border-color: var(--dp-line-strong);
  color: var(--dp-text);
  background: var(--dp-panel-3);
}
.autopsy-close:disabled {
  opacity: 0.6;
  cursor: not-allowed;
}

.autopsy-body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  overscroll-behavior: contain;
}
.autopsy-state {
  display: grid;
  min-height: 240px;
  justify-items: center;
  align-content: center;
  gap: 10px;
  padding: 24px;
  color: var(--dp-text-2);
  font-size: 12px;
  text-align: center;
}
.autopsy-state p {
  margin: 0;
}
.autopsy-state--error {
  color: var(--dp-danger);
}

.autopsy-form {
  display: grid;
  gap: 16px;
  padding: clamp(14px, 2.5vw, 24px);
}
.autopsy-section {
  display: grid;
  gap: 14px;
  padding: 16px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
}
.autopsy-section h3 {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0;
  color: var(--dp-text);
  font-size: 13px;
  font-weight: 700;
  letter-spacing: 0.02em;
  text-transform: uppercase;
}
.autopsy-section h3 > :first-child {
  color: var(--dp-accent);
}
.autopsy-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  align-items: start;
  gap: 12px;
}
.autopsy-grid--3 {
  grid-template-columns: repeat(3, minmax(0, 1fr));
}
.autopsy-grid > label,
.autopsy-field {
  display: grid;
  align-content: start;
  gap: 6px;
  color: var(--dp-text-2);
  font-size: 11px;
  font-weight: 650;
}
.autopsy-form input:not([type="checkbox"]):not([type="radio"]),
.autopsy-form textarea {
  width: 100%;
  min-height: 38px;
  padding: 0 11px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 12px;
  font-weight: 400;
}
.autopsy-form textarea {
  padding: 9px 11px;
  line-height: 1.45;
  resize: vertical;
}
.autopsy-form input::placeholder,
.autopsy-form textarea::placeholder {
  color: var(--dp-text-dim);
}
.autopsy-form input:focus-visible,
.autopsy-form textarea:focus-visible {
  border-color: var(--dp-accent);
  outline: 2px solid color-mix(in srgb, var(--dp-accent) 14%, transparent);
  outline-offset: 0;
}
.autopsy-subhead {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  color: var(--dp-text-2);
  font-size: 11px;
  font-weight: 650;
}
.autopsy-muted {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: center;
  gap: 6px;
  margin: 0;
  color: var(--dp-text-dim);
  font-size: 11px;
  text-align: center;
}
.autopsy-muted kbd {
  padding: 1px 5px;
  border: 1px solid var(--dp-line-strong);
  border-radius: 4px;
  font: inherit;
  font-size: 10px;
}

.autopsy-staff {
  display: grid;
  gap: 8px;
}
.autopsy-staff__list {
  display: grid;
  gap: 6px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.autopsy-staff__row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1.3fr) auto;
  gap: 8px;
}

.autopsy-map {
  display: grid;
  gap: 8px;
}
.autopsy-map__actions {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.autopsy-map__zone {
  position: relative;
  display: grid;
  min-height: 120px;
  place-items: center;
  padding: 10px;
  border: 1px dashed var(--dp-line-strong);
  border-radius: 10px;
  background: var(--dp-bg);
  transition: border-color 0.16s ease;
}
.autopsy-map__zone.is-over {
  border-color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.autopsy-map__image {
  display: block;
  max-width: 100%;
  max-height: 420px;
  border-radius: 6px;
  object-fit: contain;
}
.autopsy-map__loading {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  border-radius: 10px;
  color: var(--dp-text);
  background: color-mix(in srgb, var(--dp-panel) 70%, transparent);
}

.autopsy-choice {
  display: flex;
  flex-wrap: wrap;
  gap: 6px 14px;
  margin: 0;
  padding: 10px 12px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  background: var(--dp-bg);
}
.autopsy-choice legend {
  padding: 0 4px;
  color: var(--dp-text-2);
  font-size: 11px;
  font-weight: 650;
}
.autopsy-choice label {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: var(--dp-text);
  font-size: 12px;
  cursor: pointer;
}
.autopsy-choice input {
  margin: 0;
  accent-color: var(--dp-accent);
}
.autopsy-link {
  justify-self: start;
  padding: 0;
  border: 0;
  color: var(--dp-accent);
  background: transparent;
  font: inherit;
  font-size: 11px;
  font-weight: 600;
  text-decoration: underline;
  cursor: pointer;
}
.autopsy-signature {
  color: var(--dp-text);
  font-family: "Brush Script MT", "Segoe Script", cursive;
  font-size: 22px;
  font-weight: 400;
}

.autopsy-button {
  display: inline-flex;
  min-height: 36px;
  align-items: center;
  justify-content: center;
  gap: 6px;
  padding: 0 12px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  color: var(--dp-text-2);
  background: transparent;
  font: inherit;
  font-size: 12px;
  font-weight: 650;
  text-decoration: none;
  white-space: nowrap;
  cursor: pointer;
  transition:
    background 0.16s ease,
    border-color 0.16s ease,
    color 0.16s ease;
}
.autopsy-button:hover:not(:disabled) {
  border-color: var(--dp-line-strong);
  color: var(--dp-text);
  background: var(--dp-panel-3);
}
.autopsy-button:focus-visible,
.autopsy-icon-button:focus-visible,
.autopsy-close:focus-visible,
.autopsy-link:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}
.autopsy-button:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}
.autopsy-button--primary {
  border-color: transparent;
  color: color-mix(in srgb, var(--dp-accent) 15%, var(--dp-on-accent));
  background: var(--dp-accent);
}
.autopsy-button--primary:hover:not(:disabled) {
  filter: brightness(1.08);
  color: color-mix(in srgb, var(--dp-accent) 15%, var(--dp-on-accent));
  background: var(--dp-accent);
}
.autopsy-button--danger {
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}
.autopsy-button--ghost {
  flex-shrink: 0;
}
.autopsy-icon-button {
  display: grid;
  width: 38px;
  height: 38px;
  flex-shrink: 0;
  place-items: center;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  color: var(--dp-text-2);
  background: transparent;
  cursor: pointer;
}
.autopsy-icon-button--danger {
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}

/* Barre du bas toujours visible : la fenêtre défile au-dessus. */
.autopsy-footer {
  display: grid;
  flex-shrink: 0;
  gap: 10px;
  padding: 12px 20px;
  border-top: 1px solid var(--dp-line);
  background: var(--dp-panel-2);
}
.autopsy-footer__bar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}
.autopsy-footer__actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}
.autopsy-status {
  color: var(--dp-text-dim);
  font-size: 11px;
}
.autopsy-status.is-dirty {
  color: var(--dp-warn);
  font-weight: 650;
}
.autopsy-errors {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  max-height: 120px;
  overflow-y: auto;
  padding: 8px 10px;
  border: 1px solid var(--dp-danger-line);
  border-radius: 9px;
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
  font-size: 12px;
}
.autopsy-errors ul {
  flex: 1;
  margin: 0;
  padding: 0;
  list-style: none;
}
.autopsy-errors .autopsy-icon-button {
  width: 26px;
  height: 26px;
  border: 0;
  color: inherit;
}

.autopsy-spin {
  animation: autopsy-spin 0.8s linear infinite;
}
@keyframes autopsy-spin {
  to {
    transform: rotate(360deg);
  }
}
@keyframes autopsy-overlay-in {
  from {
    opacity: 0;
  }
}
@keyframes autopsy-panel-in {
  from {
    opacity: 0;
    transform: translateY(12px);
  }
}

@media (max-width: 860px) {
  .autopsy-grid--3 {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}
@media (max-width: 640px) {
  .autopsy-grid,
  .autopsy-grid--3 {
    grid-template-columns: 1fr;
  }
  .autopsy-staff__row {
    grid-template-columns: minmax(0, 1fr) auto;
  }
  .autopsy-staff__row input:nth-child(2) {
    grid-column: 1;
    grid-row: 2;
  }
  .autopsy-header .autopsy-button--ghost {
    display: none;
  }
  .autopsy-footer__actions,
  .autopsy-footer__actions > button {
    width: 100%;
  }
}
</style>
