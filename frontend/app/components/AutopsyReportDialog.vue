<script setup lang="ts">
/**
 * Rapport d'autopsie d'un défunt : grande fenêtre ouverte par-dessus la Morgue
 * (pas de page à part). Brouillon enregistré sur le serveur, aperçu PDF, puis
 * génération du PDF rangé dans les Documents.
 */
import ConfirmDialog from '~/components/ConfirmDialog.vue'
import AutopsyBodyDiagram from '~/components/AutopsyBodyDiagram.vue'

/** Défunt de la Morgue concerné (champs utiles ici seulement). */
interface AutopsyEntry {
  id: number
  identity: string
  death_date: string
  report_document_id: number | null
}

interface AutopsyStaff {
  name: string
  role: string
}

interface AutopsyWound {
  points: { x: number; y: number }[]
  description: string
}

interface AutopsyReportData {
  report_date: string
  examiner_name: string
  patient_name: string
  patient_cid: string
  autopsy_at: string
  staff: AutopsyStaff[]
  beacon: string
  beacon_at: string
  intervention_report: string
  body: 'male' | 'female'
  wounds: AutopsyWound[]
  external: {
    eyes: string
    nose_ears: string
    neck_mobility: string
    struggle_marks: string
    under_nails: string
    skin: string
  }
  blood: { group: string; toxicology: string; medication: string; alcohol: string }
  systems: {
    brain: string
    respiratory: string
    cardiovascular: string
    digestive: string
  }
  post_autopsy: string
  death_cause: string
  manner: '' | 'accidental' | 'criminal'
  medical_error: '' | 'excluded' | 'revealed'
  events_history: string
  death_at: string
  signature: string
}

export interface AutopsyReportOut {
  entry_id: number
  data: AutopsyReportData
  saved: boolean
  has_map: boolean
  document_id: number | null
  document_name: string | null
  generated_at: string | null
  generated_by: string | null
  updated_at: string | null
  updated_by: string | null
}

const MAX_STAFF = 10
const MAX_MAP_BYTES = 10 * 1024 * 1024
const MAP_TYPES = ['image/png', 'image/jpeg', 'image/webp']
const STAFF_ROLES = [
  'Médecin sur intervention',
  'Tentative de réanimation & constat du décès',
  'Autopsie',
]

const EXTERNAL_FIELDS: { key: keyof AutopsyReportData['external']; label: string }[] = [
  { key: 'eyes', label: 'Yeux' },
  { key: 'nose_ears', label: 'Nez et oreilles' },
  { key: 'neck_mobility', label: 'Mobilité du cou' },
  { key: 'struggle_marks', label: 'Traces de lutte' },
  { key: 'under_nails', label: 'Sous les ongles' },
  { key: 'skin', label: 'Peau' },
]
const BLOOD_FIELDS: { key: keyof AutopsyReportData['blood']; label: string }[] = [
  { key: 'group', label: 'Groupe sanguin' },
  { key: 'toxicology', label: 'Toxicologie' },
  { key: 'medication', label: 'Médicaments' },
  { key: 'alcohol', label: 'Alcool' },
]
const SYSTEM_FIELDS: { key: keyof AutopsyReportData['systems']; label: string }[] = [
  { key: 'brain', label: 'Cerveau' },
  { key: 'respiratory', label: 'Système respiratoire' },
  { key: 'cardiovascular', label: 'Système cardiovasculaire' },
  { key: 'digestive', label: 'Système digestif' },
]
const MANNERS: { value: AutopsyReportData['manner']; label: string }[] = [
  { value: '', label: 'Non précisé' },
  { value: 'accidental', label: 'Accidentelles' },
  { value: 'criminal', label: 'Criminelles' },
]
const MEDICAL_ERRORS: { value: AutopsyReportData['medical_error']; label: string }[] = [
  { value: '', label: 'Non précisé' },
  { value: 'excluded', label: 'Écartée' },
  { value: 'revealed', label: 'Révélée' },
]

/** Libellés des champs, pour lire les erreurs de validation (422). */
const FIELD_LABELS: Record<string, string> = {
  report_date: 'Date d’édition',
  examiner_name: 'Émetteur',
  patient_name: 'Nom du patient',
  patient_cid: 'CID',
  autopsy_at: 'Date et heure de l’autopsie',
  staff: 'Personnel intervenant',
  name: 'nom',
  role: 'rôle',
  beacon: 'Balise',
  beacon_at: 'Date et heure de la balise',
  intervention_report: 'Rapport d’intervention',
  body: 'Schéma du corps',
  wounds: 'Blessure',
  description: 'description',
  points: 'point',
  x: 'position',
  y: 'position',
  external: 'Examen externe',
  blood: 'Prélèvement sanguin',
  systems: 'Contrôles internes',
  post_autopsy: 'Après l’autopsie',
  death_cause: 'Cause du décès',
  manner: 'Raisons du décès',
  medical_error: 'Erreur médicale',
  events_history: 'Historique des évènements',
  death_at: 'Date et heure du décès',
  signature: 'Signature',
  file: 'Capture de la carte',
  ...Object.fromEntries(
    [...EXTERNAL_FIELDS, ...BLOOD_FIELDS, ...SYSTEM_FIELDS].map((field) => [
      field.key,
      field.label,
    ]),
  ),
}

const props = defineProps<{ entry: AutopsyEntry | null }>()
const visible = defineModel<boolean>('visible', { default: false })
const emit = defineEmits<{ (e: 'saved', report: AutopsyReportOut): void }>()

const toast = useAppToast()

const report = ref<AutopsyReportOut | null>(null)
const data = ref<AutopsyReportData | null>(null)
/** Contenu enregistré sur le serveur, pour repérer les modifications en cours. */
const savedSnapshot = ref('')
const loadError = ref('')
/** Erreurs de la dernière action, affichées dans la fenêtre. */
const errors = ref<string[]>([])
type Busy = '' | 'load' | 'save' | 'preview' | 'generate' | 'map'
const busy = ref<Busy>('')
/** Change après chaque envoi de capture : l'aperçu ne reprend pas l'ancienne image. */
const mapVersion = ref(Date.now())
const mapDragOver = ref(false)
const fileInput = ref<HTMLInputElement | null>(null)
const panel = ref<HTMLElement | null>(null)

const dirty = computed(
  () => data.value !== null && JSON.stringify(data.value) !== savedSnapshot.value,
)
const baseUrl = computed(() =>
  props.entry ? `/api/hospital/morgue/${props.entry.id}/autopsy-report` : '',
)
const mapUrl = computed(() => `${baseUrl.value}/map?v=${mapVersion.value}`)
const hasDocument = computed(() =>
  report.value
    ? (report.value.document_id ?? null) !== null
    : (props.entry?.report_document_id ?? null) !== null,
)
const title = computed(() => {
  const name = data.value?.patient_name.trim() || props.entry?.identity || ''
  return name ? `Rapport d’autopsie de ${name}` : 'Rapport d’autopsie'
})

/* ---------- Confirmation (fermeture, remplacement du PDF) ---------- */

const confirmVisible = ref(false)
const confirmTitle = ref('Confirmation')
const confirmMessage = ref('')
const confirmLabel = ref('Confirmer')
const confirmDanger = ref(false)
let confirmResolve: ((value: boolean) => void) | null = null

function ask(options: {
  title: string
  message: string
  label: string
  danger?: boolean
}): Promise<boolean> {
  confirmTitle.value = options.title
  confirmMessage.value = options.message
  confirmLabel.value = options.label
  confirmDanger.value = options.danger ?? false
  return new Promise((resolve) => {
    confirmResolve = resolve
    confirmVisible.value = true
  })
}

function answer(value: boolean) {
  confirmVisible.value = false
  confirmResolve?.(value)
  confirmResolve = null
}

/* ---------- Données ---------- */

function emptyData(): AutopsyReportData {
  return {
    report_date: '',
    examiner_name: '',
    patient_name: '',
    patient_cid: '',
    autopsy_at: '',
    staff: [],
    beacon: '',
    beacon_at: '',
    intervention_report: '',
    body: 'male',
    wounds: [],
    external: {
      eyes: '',
      nose_ears: '',
      neck_mobility: '',
      struggle_marks: '',
      under_nails: '',
      skin: '',
    },
    blood: { group: '', toxicology: '', medication: '', alcohol: '' },
    systems: { brain: '', respiratory: '', cardiovascular: '', digestive: '' },
    post_autopsy: '',
    death_cause: '',
    manner: '',
    medical_error: '',
    events_history: '',
    death_at: '',
    signature: '',
  }
}

const text = (value: unknown) => (typeof value === 'string' ? value : '')

/** Texte de chaque clé connue, les autres clés étant ignorées (le serveur les refuse). */
function texts<T extends Record<string, string>>(base: T, source: unknown): T {
  const object = (typeof source === 'object' && source !== null ? source : {}) as Record<
    string,
    unknown
  >
  return Object.fromEntries(Object.keys(base).map((key) => [key, text(object[key])])) as T
}

/** Champs absents remplacés par leur valeur par défaut, comme côté serveur. */
function normalize(raw: unknown): AutopsyReportData {
  const base = emptyData()
  const source = (typeof raw === 'object' && raw !== null ? raw : {}) as Record<
    string,
    any
  >
  const manner = MANNERS.find((option) => option.value === source.manner)?.value ?? ''
  const medicalError =
    MEDICAL_ERRORS.find((option) => option.value === source.medical_error)?.value ?? ''
  return {
    report_date: text(source.report_date),
    examiner_name: text(source.examiner_name),
    patient_name: text(source.patient_name),
    patient_cid: text(source.patient_cid),
    autopsy_at: text(source.autopsy_at),
    staff: Array.isArray(source.staff)
      ? source.staff.map((member: any) => ({
          name: text(member?.name),
          role: text(member?.role),
        }))
      : [],
    beacon: text(source.beacon),
    beacon_at: text(source.beacon_at),
    intervention_report: text(source.intervention_report),
    body: source.body === 'female' ? 'female' : 'male',
    wounds: Array.isArray(source.wounds)
      ? source.wounds
          .map((wound: any) => ({
            // Ancien format : un seul point `x`, `y` sur la blessure.
            points: (Array.isArray(wound?.points)
              ? wound.points
              : wound
                ? [wound]
                : []
            ).map((point: any) => ({
              x: Number(point?.x) || 0,
              y: Number(point?.y) || 0,
            })),
            description: text(wound?.description),
          }))
          .filter((wound: AutopsyWound) => wound.points.length)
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
  }
}

function applyReport(out: AutopsyReportOut) {
  const normalized = normalize(out.data)
  report.value = { ...out, data: normalized }
  data.value = normalized
  savedSnapshot.value = JSON.stringify(normalized)
}

/** Erreur de l'API : `detail` en texte, ou liste `{loc, msg}` pour une validation (422). */
async function errorMessages(cause: unknown, fallback: string): Promise<string[]> {
  let payload: unknown =
    typeof cause === 'object' && cause !== null && 'data' in cause ? cause.data : null
  // Réponse attendue en blob (aperçu PDF) : l'erreur JSON arrive aussi en blob.
  if (payload instanceof Blob) {
    try {
      payload = JSON.parse(await payload.text())
    } catch {
      payload = null
    }
  }
  if (typeof payload !== 'object' || payload === null || !('detail' in payload))
    return [fallback]
  const detail = payload.detail
  if (typeof detail === 'string' && detail) return [detail]
  if (Array.isArray(detail)) {
    const lines = detail
      .map((issue) => {
        if (typeof issue !== 'object' || issue === null) return ''
        const loc: unknown[] = Array.isArray(issue.loc) ? issue.loc : []
        const msg = String(issue.msg ?? '').replace(/^Value error, /, '')
        return `${locationLabel(loc)}${msg}`
      })
      .filter(Boolean)
    if (lines.length) return lines
  }
  return [fallback]
}

/** `["body", "data", "staff", 0, "name"]` devient « Personnel intervenant 1, nom : ». */
function locationLabel(loc: unknown[]) {
  const path = [...loc]
  // Préfixes de la requête : corps (`body`) ou paramètres (`query`), puis `data`.
  if (path[0] === 'body' || path[0] === 'query') path.shift()
  if (path[0] === 'data') path.shift()
  const parts: string[] = []
  for (const part of path) {
    if (typeof part === 'number') {
      parts.push(String(part + 1))
      continue
    }
    const key = String(part)
    parts.push(FIELD_LABELS[key] ?? key)
  }
  if (!parts.length) return ''
  // Numéro collé au libellé qui précède : « Blessure 3 », « Personnel intervenant 2 ».
  const text = parts.reduce(
    (acc, part, i) =>
      i === 0 ? part : /^\d+$/.test(part) ? `${acc} ${part}` : `${acc}, ${part}`,
    '',
  )
  return `${text} : `
}

async function fail(cause: unknown, fallback: string) {
  errors.value = await errorMessages(cause, fallback)
  toast.error(errors.value.length > 1 ? fallback : errors.value[0]!)
}

async function load() {
  if (!props.entry) return
  busy.value = 'load'
  loadError.value = ''
  errors.value = []
  report.value = null
  data.value = null
  try {
    const out = await $fetch<AutopsyReportOut>(baseUrl.value, { credentials: 'include' })
    applyReport(out)
    mapVersion.value = Date.now()
  } catch (cause) {
    loadError.value = (
      await errorMessages(cause, 'Impossible de charger le rapport d’autopsie.')
    )[0]!
  } finally {
    busy.value = ''
  }
}

watch(
  () => [visible.value, props.entry?.id] as const,
  ([open]) => {
    if (!open) return
    void load()
    void nextTick(() => panel.value?.focus())
  },
  { immediate: true },
)

/* ---------- Actions ---------- */

async function saveDraft() {
  if (busy.value || !data.value) return
  busy.value = 'save'
  errors.value = []
  try {
    const out = await $fetch<AutopsyReportOut>(baseUrl.value, {
      method: 'PUT',
      credentials: 'include',
      body: { data: data.value },
    })
    applyReport(out)
    toast.success('Brouillon du rapport enregistré.')
  } catch (cause) {
    await fail(cause, 'Impossible d’enregistrer le brouillon.')
  } finally {
    busy.value = ''
  }
}

async function preview() {
  if (busy.value || !data.value) return
  // Onglet ouvert tout de suite : ouvert après la réponse, il serait bloqué par le navigateur.
  const tab = window.open('', '_blank')
  busy.value = 'preview'
  errors.value = []
  try {
    const pdf = await $fetch<Blob>(`${baseUrl.value}/preview`, {
      method: 'POST',
      credentials: 'include',
      body: { data: data.value },
      responseType: 'blob',
    })
    const url = URL.createObjectURL(new Blob([pdf], { type: 'application/pdf' }))
    if (tab) tab.location.href = url
    else window.open(url, '_blank')
    setTimeout(() => URL.revokeObjectURL(url), 60_000)
  } catch (cause) {
    tab?.close()
    await fail(cause, 'Impossible de préparer l’aperçu du PDF.')
  } finally {
    busy.value = ''
  }
}

async function generate() {
  if (busy.value || !data.value) return
  if (
    hasDocument.value &&
    !(await ask({
      title: 'Générer le rapport',
      message: 'Le PDF existant sera remplacé. Continuer ?',
      label: 'Remplacer le PDF',
    }))
  )
    return
  busy.value = 'generate'
  errors.value = []
  try {
    const out = await $fetch<AutopsyReportOut>(`${baseUrl.value}/generate`, {
      method: 'POST',
      credentials: 'include',
      body: { data: data.value },
    })
    applyReport(out)
    toast.success(
      out.document_name
        ? `Rapport généré et rangé dans les Documents : « ${out.document_name} ».`
        : 'Rapport d’autopsie généré.',
    )
    emit('saved', out)
  } catch (cause) {
    await fail(cause, 'Impossible de générer le rapport d’autopsie.')
  } finally {
    busy.value = ''
  }
}

/* ---------- Capture de la carte ---------- */

async function uploadMap(file: File) {
  if (busy.value || !props.entry) return
  if (!MAP_TYPES.includes(file.type)) {
    toast.error('La capture doit être une image PNG, JPEG ou WebP.')
    return
  }
  if (file.size > MAX_MAP_BYTES) {
    toast.error('La capture ne doit pas dépasser 10 Mo.')
    return
  }
  busy.value = 'map'
  errors.value = []
  try {
    const form = new FormData()
    form.append('file', file, file.name || `carte.${file.type.split('/')[1]}`)
    const out = await $fetch<AutopsyReportOut>(`${baseUrl.value}/map`, {
      method: 'PUT',
      credentials: 'include',
      body: form,
    })
    if (report.value) report.value = { ...report.value, has_map: out.has_map }
    mapVersion.value = Date.now()
    toast.success('Capture de la carte enregistrée.')
  } catch (cause) {
    await fail(cause, 'Impossible d’enregistrer la capture de la carte.')
  } finally {
    busy.value = ''
  }
}

async function removeMap() {
  if (busy.value || !props.entry) return
  busy.value = 'map'
  errors.value = []
  try {
    const out = await $fetch<AutopsyReportOut>(`${baseUrl.value}/map`, {
      method: 'DELETE',
      credentials: 'include',
    })
    if (report.value) report.value = { ...report.value, has_map: out.has_map }
    toast.success('Capture de la carte retirée.')
  } catch (cause) {
    await fail(cause, 'Impossible de retirer la capture de la carte.')
  } finally {
    busy.value = ''
  }
}

function onFileChange(event: Event) {
  const input = event.target as HTMLInputElement
  const file = input.files?.[0]
  input.value = ''
  if (file) void uploadMap(file)
}

function imageFrom(list: DataTransfer | null): File | null {
  if (!list) return null
  for (const item of Array.from(list.items ?? [])) {
    if (item.kind === 'file' && item.type.startsWith('image/')) {
      const file = item.getAsFile()
      if (file) return file
    }
  }
  return null
}

/** Ctrl+V dans la fenêtre : une image du presse-papiers devient la capture de la carte. */
function onPaste(event: ClipboardEvent) {
  if (!visible.value || confirmVisible.value || !data.value) return
  // Dans un champ texte, un collage qui contient du texte (Word, Discord…)
  // colle le texte : l'image jointe n'est pas prise pour la carte.
  const target = event.target
  const inTextField =
    target instanceof HTMLInputElement ||
    target instanceof HTMLTextAreaElement ||
    (target instanceof HTMLElement && target.isContentEditable)
  if (inTextField && event.clipboardData?.types.includes('text/plain')) return
  const file = imageFrom(event.clipboardData)
  if (!file) return
  event.preventDefault()
  void uploadMap(file)
}

function onMapDrop(event: DragEvent) {
  mapDragOver.value = false
  const file = imageFrom(event.dataTransfer)
  if (file) void uploadMap(file)
}

/* ---------- Personnel et décès ---------- */

function addStaff() {
  if (!data.value || data.value.staff.length >= MAX_STAFF) return
  data.value.staff.push({ name: '', role: '' })
}

function removeStaff(index: number) {
  data.value?.staff.splice(index, 1)
}

function formatDate(value: string) {
  const [year, month, day] = value.split('-')
  return `${day}/${month}/${year}`
}

function formatDateTime(value: string | null) {
  if (!value) return ''
  const date = new Date(value)
  if (Number.isNaN(date.getTime())) return ''
  return date.toLocaleString('fr-FR', { dateStyle: 'short', timeStyle: 'short' })
}

/** Date du décès de la fiche, à compléter par l'heure. */
function fillDeathDate() {
  if (!data.value || !props.entry?.death_date) return
  const time = data.value.death_at.split('T')[1] || '00:00'
  data.value.death_at = `${props.entry.death_date}T${time}`
}

/* ---------- Fermeture ---------- */

async function close() {
  if (busy.value && busy.value !== 'load') return
  if (
    dirty.value &&
    !(await ask({
      title: 'Modifications non enregistrées',
      message: 'Les modifications du rapport seront perdues. Fermer quand même ?',
      label: 'Fermer sans enregistrer',
      danger: true,
    }))
  )
    return
  visible.value = false
}

const bodyDiagram = ref<{ cancelAdding: () => boolean } | null>(null)

/**
 * Échap : ferme la confirmation ouverte, sinon quitte l'ajout de points sur le
 * schéma, sinon ferme la fenêtre. Écouté à la capture pour passer avant la
 * confirmation, qui sinon se fermerait puis relancerait la fermeture.
 */
function onKeydown(event: KeyboardEvent) {
  if (!visible.value || event.key !== 'Escape') return
  event.preventDefault()
  event.stopPropagation()
  if (confirmVisible.value) answer(false)
  else if (bodyDiagram.value?.cancelAdding()) return
  else void close()
}

/** Clic sur le fond : seulement s'il y a commencé (pas une sélection de texte qui déborde). */
let pressedOnOverlay = false
function onOverlayPointerDown(event: PointerEvent) {
  pressedOnOverlay = event.target === event.currentTarget
}
function onOverlayClick(event: MouseEvent) {
  if (pressedOnOverlay && event.target === event.currentTarget) void close()
  pressedOnOverlay = false
}

/** Fermeture ou rechargement de l'onglet avec un brouillon non enregistré. */
function onBeforeUnload(event: BeforeUnloadEvent) {
  if (visible.value && dirty.value) event.preventDefault()
}

onMounted(() => {
  window.addEventListener('paste', onPaste)
  window.addEventListener('keydown', onKeydown, true)
  window.addEventListener('beforeunload', onBeforeUnload)
})
onBeforeUnmount(() => {
  window.removeEventListener('paste', onPaste)
  window.removeEventListener('keydown', onKeydown, true)
  window.removeEventListener('beforeunload', onBeforeUnload)
})

const status = computed(() => {
  if (dirty.value) return 'Modifications non enregistrées'
  const out = report.value
  if (!out) return ''
  if (out.generated_at)
    return `PDF généré le ${formatDateTime(out.generated_at)}${out.generated_by ? ` par ${out.generated_by}` : ''}`
  if (out.saved && out.updated_at)
    return `Brouillon enregistré le ${formatDateTime(out.updated_at)}${out.updated_by ? ` par ${out.updated_by}` : ''}`
  return 'Rapport pas encore enregistré'
})

/* ---------- Sommaire : sections, remplissage et section en cours ---------- */

type SectionId =
  | 'header'
  | 'patient'
  | 'intervention'
  | 'wounds'
  | 'external'
  | 'blood'
  | 'systems'
  | 'summary'

interface SectionInfo {
  id: SectionId
  label: string
  icon: string
  description: string
  /** Champs remplis / champs suivis. */
  done: number
  total: number
  /** Texte de l'indicateur (« 2/4 », « 3 blessures »…). */
  progress: string
}

const filled = (...values: string[]) =>
  values.filter((value) => value.trim() !== '').length

const sections = computed<SectionInfo[]>(() => {
  const d = data.value
  if (!d) return []
  const woundCount = d.wounds.length
  const list: Omit<SectionInfo, 'progress'>[] = [
    {
      id: 'header',
      label: 'En-tête',
      icon: 'lucide:heading',
      description: 'Date d’édition et médecin qui pratique l’autopsie.',
      done: filled(d.report_date, d.examiner_name),
      total: 2,
    },
    {
      id: 'patient',
      label: 'Patient',
      icon: 'lucide:user-round',
      description: 'Identité du défunt et personnel intervenant.',
      done:
        filled(d.patient_name, d.patient_cid, d.autopsy_at) + (d.staff.length ? 1 : 0),
      total: 4,
    },
    {
      id: 'intervention',
      label: 'Intervention',
      icon: 'lucide:siren',
      description: 'Balise, capture de la carte et récit de l’intervention.',
      done:
        filled(d.beacon, d.beacon_at, d.intervention_report) +
        (report.value?.has_map ? 1 : 0),
      total: 4,
    },
    {
      id: 'wounds',
      label: 'Blessures',
      icon: 'lucide:person-standing',
      description: 'Blessures placées sur le schéma du corps, avec leur description.',
      done: woundCount ? 1 : 0,
      total: 1,
    },
    {
      id: 'external',
      label: 'Examen externe',
      icon: 'lucide:scan-eye',
      description: 'Observations faites sur le corps avant les incisions.',
      done: filled(...EXTERNAL_FIELDS.map((field) => d.external[field.key])),
      total: EXTERNAL_FIELDS.length,
    },
    {
      id: 'blood',
      label: 'Prélèvement sanguin',
      icon: 'lucide:droplet',
      description: 'Résultats des analyses du sang prélevé.',
      done: filled(...BLOOD_FIELDS.map((field) => d.blood[field.key])),
      total: BLOOD_FIELDS.length,
    },
    {
      id: 'systems',
      label: 'Contrôles internes',
      icon: 'lucide:brain',
      description: 'Contrôle des systèmes après incision, puis actes post-autopsie.',
      done:
        filled(...SYSTEM_FIELDS.map((field) => d.systems[field.key])) +
        filled(d.post_autopsy),
      total: SYSTEM_FIELDS.length + 1,
    },
    {
      id: 'summary',
      label: 'Bilan',
      icon: 'lucide:clipboard-check',
      description: 'Cause et circonstances du décès, puis signature du rapport.',
      done: filled(
        d.death_cause,
        d.manner,
        d.medical_error,
        d.events_history,
        d.death_at,
        d.signature,
      ),
      total: 6,
    },
  ]
  return list.map((section) => ({
    ...section,
    progress:
      section.id === 'wounds'
        ? woundCount
          ? `${woundCount} blessure${woundCount > 1 ? 's' : ''}`
          : 'Aucune'
        : `${section.done}/${section.total}`,
  }))
})

const sectionById = computed(
  () =>
    Object.fromEntries(sections.value.map((section) => [section.id, section])) as Record<
      SectionId,
      SectionInfo
    >,
)

/** Remplissage global, en pourcentage. */
const completion = computed(() => {
  const total = sections.value.reduce((sum, section) => sum + section.total, 0)
  const done = sections.value.reduce((sum, section) => sum + section.done, 0)
  return total ? Math.round((done / total) * 100) : 0
})

function sectionState(section: SectionInfo) {
  if (section.done >= section.total) return 'is-complete'
  return section.done > 0 ? 'is-partial' : ''
}

/** Statut du rapport pour la pastille de l'en-tête. */
const reportBadge = computed(() => {
  if (hasDocument.value)
    return { label: 'PDF généré', icon: 'lucide:file-check', tone: 'done' }
  if (report.value?.saved)
    return { label: 'Brouillon', icon: 'lucide:file-pen', tone: 'draft' }
  return { label: 'Nouveau', icon: 'lucide:file-plus', tone: 'new' }
})

const body = ref<HTMLElement | null>(null)
const activeSection = ref<SectionId>('header')
let sectionObserver: IntersectionObserver | null = null

/** Suit la section visible en haut de la zone qui défile. */
function observeSections() {
  sectionObserver?.disconnect()
  sectionObserver = null
  const root = body.value
  if (!root || typeof IntersectionObserver === 'undefined') return
  sectionObserver = new IntersectionObserver(
    (records) => {
      const visible = records
        .filter((record) => record.isIntersecting)
        .sort((a, b) => a.boundingClientRect.top - b.boundingClientRect.top)
      const id = visible[0]?.target.getAttribute('data-section') as SectionId | null
      if (id) activeSection.value = id
    },
    { root, rootMargin: '-8% 0px -72% 0px' },
  )
  root
    .querySelectorAll('[data-section]')
    .forEach((element) => sectionObserver?.observe(element))
}

function goToSection(id: SectionId) {
  activeSection.value = id
  body.value
    ?.querySelector(`#autopsy-section-${id}`)
    ?.scrollIntoView({ behavior: 'smooth', block: 'start' })
}

watch(
  () =>
    visible.value && data.value !== null && busy.value !== 'load'
      ? props.entry?.id
      : null,
  (id) => {
    if (id == null) {
      sectionObserver?.disconnect()
      sectionObserver = null
      return
    }
    activeSection.value = 'header'
    void nextTick(observeSections)
  },
)
onBeforeUnmount(() => sectionObserver?.disconnect())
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
              <span class="autopsy-header__eyebrow">Morgue · Rapport d’autopsie</span>
              <h2 id="autopsy-title">
                {{ data?.patient_name.trim() || entry.identity }}
              </h2>
              <div class="autopsy-header__meta">
                <span class="autopsy-chip">
                  <Icon name="lucide:calendar-x" size="12" />
                  Décès du {{ formatDate(entry.death_date) }}
                </span>
                <span v-if="data?.patient_cid.trim()" class="autopsy-chip">
                  <Icon name="lucide:id-card" size="12" />
                  {{ data.patient_cid.trim() }}
                </span>
                <span
                  class="autopsy-chip"
                  :class="`autopsy-chip--${reportBadge.tone}`"
                  :title="report?.document_name ?? undefined"
                >
                  <Icon :name="reportBadge.icon" size="12" />
                  {{ reportBadge.label }}
                </span>
              </div>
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

        <div ref="body" class="autopsy-body">
          <div v-if="busy === 'load'" class="autopsy-state">
            <Icon name="lucide:loader-circle" size="20" class="autopsy-spin" />
            Chargement du rapport…
          </div>
          <div
            v-else-if="loadError"
            class="autopsy-state autopsy-state--error"
            role="alert"
          >
            <Icon name="lucide:circle-alert" size="20" />
            <p>{{ loadError }}</p>
            <button type="button" class="autopsy-button" @click="load">
              <Icon name="lucide:rotate-cw" size="14" /> Réessayer
            </button>
          </div>

          <div v-else-if="data" class="autopsy-layout">
            <nav class="autopsy-nav" aria-label="Sections du rapport">
              <div class="autopsy-nav__progress">
                <div class="autopsy-nav__progress-text">
                  <span>Rempli</span>
                  <strong>{{ completion }} %</strong>
                </div>
                <div
                  class="autopsy-nav__bar"
                  role="progressbar"
                  :aria-valuenow="completion"
                  aria-valuemin="0"
                  aria-valuemax="100"
                  aria-label="Remplissage du rapport"
                >
                  <span :style="{ width: `${completion}%` }"></span>
                </div>
              </div>
              <ol class="autopsy-nav__list">
                <li v-for="(section, index) in sections" :key="section.id">
                  <button
                    type="button"
                    class="autopsy-nav__item"
                    :class="[
                      sectionState(section),
                      { 'is-active': activeSection === section.id },
                    ]"
                    :aria-current="activeSection === section.id ? 'step' : undefined"
                    @click="goToSection(section.id)"
                  >
                    <span class="autopsy-nav__step" aria-hidden="true">
                      <Icon
                        v-if="section.done >= section.total"
                        name="lucide:check"
                        size="12"
                      />
                      <template v-else>{{ index + 1 }}</template>
                    </span>
                    <span class="autopsy-nav__label">{{ section.label }}</span>
                    <span class="autopsy-nav__count">{{ section.progress }}</span>
                  </button>
                </li>
              </ol>
            </nav>

            <form class="autopsy-form" @submit.prevent="saveDraft">
              <!-- En-tête -->
              <section
                id="autopsy-section-header"
                class="autopsy-section"
                data-section="header"
              >
                <header class="autopsy-section__head">
                  <span class="autopsy-section__icon"
                    ><Icon name="lucide:heading" size="16"
                  /></span>
                  <div class="autopsy-section__title">
                    <h3>En-tête</h3>
                    <p>{{ sectionById.header.description }}</p>
                  </div>
                  <span
                    class="autopsy-section__progress"
                    :class="sectionState(sectionById.header)"
                    >{{ sectionById.header.progress }}</span
                  >
                </header>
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
              <section
                id="autopsy-section-patient"
                class="autopsy-section"
                data-section="patient"
              >
                <header class="autopsy-section__head">
                  <span class="autopsy-section__icon"
                    ><Icon name="lucide:user-round" size="16"
                  /></span>
                  <div class="autopsy-section__title">
                    <h3>Patient</h3>
                    <p>{{ sectionById.patient.description }}</p>
                  </div>
                  <span
                    class="autopsy-section__progress"
                    :class="sectionState(sectionById.patient)"
                    >{{ sectionById.patient.progress }}</span
                  >
                </header>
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
                    <li
                      v-for="(member, index) in data.staff"
                      :key="index"
                      class="autopsy-staff__row"
                    >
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
              <section
                id="autopsy-section-intervention"
                class="autopsy-section"
                data-section="intervention"
              >
                <header class="autopsy-section__head">
                  <span class="autopsy-section__icon"
                    ><Icon name="lucide:siren" size="16"
                  /></span>
                  <div class="autopsy-section__title">
                    <h3>Rapport d’intervention</h3>
                    <p>{{ sectionById.intervention.description }}</p>
                  </div>
                  <span
                    class="autopsy-section__progress"
                    :class="sectionState(sectionById.intervention)"
                    >{{ sectionById.intervention.progress }}</span
                  >
                </header>
                <div class="autopsy-grid">
                  <label
                    >Balise
                    <input
                      v-model="data.beacon"
                      type="text"
                      maxlength="32"
                      placeholder="1087"
                    />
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
                        {{ report?.has_map ? 'Remplacer' : 'Envoyer une image' }}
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
                      Collez une capture avec <kbd>Ctrl</kbd>+<kbd>V</kbd>, glissez une
                      image ici ou envoyez un fichier (PNG, JPEG ou WebP, 10 Mo au plus).
                    </p>
                    <div v-if="busy === 'map'" class="autopsy-map__loading">
                      <Icon name="lucide:loader-circle" size="20" class="autopsy-spin" />
                    </div>
                  </div>
                </div>

                <label class="autopsy-field"
                  >Récit de l’intervention
                  <textarea
                    v-model="data.intervention_report"
                    rows="6"
                    maxlength="4000"
                  ></textarea>
                </label>
              </section>

              <!-- Schéma et blessures -->
              <section
                id="autopsy-section-wounds"
                class="autopsy-section"
                data-section="wounds"
              >
                <header class="autopsy-section__head">
                  <span class="autopsy-section__icon"
                    ><Icon name="lucide:person-standing" size="16"
                  /></span>
                  <div class="autopsy-section__title">
                    <h3>Schéma et blessures</h3>
                    <p>{{ sectionById.wounds.description }}</p>
                  </div>
                  <span
                    class="autopsy-section__progress"
                    :class="sectionState(sectionById.wounds)"
                    >{{ sectionById.wounds.progress }}</span
                  >
                </header>
                <AutopsyBodyDiagram
                  ref="bodyDiagram"
                  v-model:body="data.body"
                  v-model:wounds="data.wounds"
                />
              </section>

              <!-- Examen externe -->
              <section
                id="autopsy-section-external"
                class="autopsy-section"
                data-section="external"
              >
                <header class="autopsy-section__head">
                  <span class="autopsy-section__icon"
                    ><Icon name="lucide:scan-eye" size="16"
                  /></span>
                  <div class="autopsy-section__title">
                    <h3>Examen externe</h3>
                    <p>{{ sectionById.external.description }}</p>
                  </div>
                  <span
                    class="autopsy-section__progress"
                    :class="sectionState(sectionById.external)"
                    >{{ sectionById.external.progress }}</span
                  >
                </header>
                <div class="autopsy-grid">
                  <label v-for="field in EXTERNAL_FIELDS" :key="field.key"
                    >{{ field.label }}
                    <input
                      v-model="data.external[field.key]"
                      type="text"
                      maxlength="120"
                    />
                  </label>
                </div>
              </section>

              <!-- Prélèvement sanguin -->
              <section
                id="autopsy-section-blood"
                class="autopsy-section"
                data-section="blood"
              >
                <header class="autopsy-section__head">
                  <span class="autopsy-section__icon"
                    ><Icon name="lucide:droplet" size="16"
                  /></span>
                  <div class="autopsy-section__title">
                    <h3>Prélèvement sanguin</h3>
                    <p>{{ sectionById.blood.description }}</p>
                  </div>
                  <span
                    class="autopsy-section__progress"
                    :class="sectionState(sectionById.blood)"
                    >{{ sectionById.blood.progress }}</span
                  >
                </header>
                <div class="autopsy-grid">
                  <label v-for="field in BLOOD_FIELDS" :key="field.key"
                    >{{ field.label }}
                    <input v-model="data.blood[field.key]" type="text" maxlength="120" />
                  </label>
                </div>
              </section>

              <!-- Contrôles internes -->
              <section
                id="autopsy-section-systems"
                class="autopsy-section"
                data-section="systems"
              >
                <header class="autopsy-section__head">
                  <span class="autopsy-section__icon"
                    ><Icon name="lucide:brain" size="16"
                  /></span>
                  <div class="autopsy-section__title">
                    <h3>Contrôles internes</h3>
                    <p>{{ sectionById.systems.description }}</p>
                  </div>
                  <span
                    class="autopsy-section__progress"
                    :class="sectionState(sectionById.systems)"
                    >{{ sectionById.systems.progress }}</span
                  >
                </header>
                <div class="autopsy-grid">
                  <label v-for="field in SYSTEM_FIELDS" :key="field.key"
                    >{{ field.label }}
                    <textarea
                      v-model="data.systems[field.key]"
                      rows="3"
                      maxlength="4000"
                    ></textarea>
                  </label>
                </div>
                <label class="autopsy-field"
                  >Après l’autopsie
                  <textarea
                    v-model="data.post_autopsy"
                    rows="2"
                    maxlength="4000"
                  ></textarea>
                </label>
              </section>

              <!-- Bilan -->
              <section
                id="autopsy-section-summary"
                class="autopsy-section"
                data-section="summary"
              >
                <header class="autopsy-section__head">
                  <span class="autopsy-section__icon"
                    ><Icon name="lucide:clipboard-check" size="16"
                  /></span>
                  <div class="autopsy-section__title">
                    <h3>Bilan</h3>
                    <p>{{ sectionById.summary.description }}</p>
                  </div>
                  <span
                    class="autopsy-section__progress"
                    :class="sectionState(sectionById.summary)"
                    >{{ sectionById.summary.progress }}</span
                  >
                </header>
                <label class="autopsy-field"
                  >Cause du décès
                  <textarea
                    v-model="data.death_cause"
                    rows="3"
                    maxlength="4000"
                  ></textarea>
                </label>
                <div class="autopsy-grid">
                  <fieldset class="autopsy-choice">
                    <legend>Les raisons du décès semblent…</legend>
                    <div class="autopsy-segmented">
                      <label
                        v-for="option in MANNERS"
                        :key="option.value || 'none'"
                        :class="{ 'is-checked': data.manner === option.value }"
                      >
                        <input
                          v-model="data.manner"
                          type="radio"
                          name="autopsy-manner"
                          :value="option.value"
                        />
                        {{ option.label }}
                      </label>
                    </div>
                  </fieldset>
                  <fieldset class="autopsy-choice">
                    <legend>Hypothèse d’une erreur médicale</legend>
                    <div class="autopsy-segmented">
                      <label
                        v-for="option in MEDICAL_ERRORS"
                        :key="option.value || 'none'"
                        :class="{ 'is-checked': data.medical_error === option.value }"
                      >
                        <input
                          v-model="data.medical_error"
                          type="radio"
                          name="autopsy-medical-error"
                          :value="option.value"
                        />
                        {{ option.label }}
                      </label>
                    </div>
                  </fieldset>
                </div>
                <label class="autopsy-field"
                  >Historique probable des évènements
                  <textarea
                    v-model="data.events_history"
                    rows="4"
                    maxlength="4000"
                  ></textarea>
                </label>
                <div class="autopsy-grid">
                  <label
                    >Date et heure du décès
                    <input v-model="data.death_at" type="datetime-local" />
                    <button
                      v-if="
                        entry.death_date && !data.death_at.startsWith(entry.death_date)
                      "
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
                    <span
                      class="autopsy-signature"
                      :class="{ 'is-empty': !data.signature }"
                      >{{ data.signature || 'Aperçu de la signature' }}</span
                    >
                  </label>
                </div>
              </section>
            </form>
          </div>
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
            <span class="autopsy-status" :class="{ 'is-dirty': dirty }">
              <span class="autopsy-status__dot" aria-hidden="true"></span>
              {{ status }}
            </span>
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
                  :name="
                    busy === 'generate' ? 'lucide:loader-circle' : 'lucide:file-check'
                  "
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
/* ---------- Fenêtre ---------- */
.autopsy-overlay {
  position: fixed;
  inset: 0;
  z-index: 1000;
  display: grid;
  place-items: center;
  padding: clamp(8px, 2vw, 24px);
  background: rgba(5, 8, 11, 0.74);
  backdrop-filter: blur(8px);
  animation: autopsy-overlay-in 0.2s ease-out;
}
.autopsy-panel {
  display: flex;
  width: min(1240px, 100%);
  height: 100%;
  flex-direction: column;
  overflow: hidden;
  border: 1px solid var(--dp-line-strong);
  border-radius: 18px;
  color: var(--dp-text);
  background: var(--dp-bg);
  box-shadow: 0 28px 90px rgba(0, 0, 0, 0.6);
  animation: autopsy-panel-in 0.28s cubic-bezier(0.16, 1, 0.3, 1);
}
.autopsy-panel:focus {
  outline: none;
}

/* ---------- En-tête ---------- */
.autopsy-header {
  position: relative;
  display: flex;
  flex-shrink: 0;
  align-items: center;
  gap: 14px;
  padding: 18px 22px;
  border-bottom: 1px solid var(--dp-line);
  background:
    radial-gradient(
      120% 140% at 0% 0%,
      color-mix(in srgb, var(--dp-accent) 12%, transparent),
      transparent 55%
    ),
    var(--dp-panel);
}
.autopsy-header__start {
  display: flex;
  flex: 1;
  min-width: 0;
  align-items: center;
  gap: 14px;
}
.autopsy-header__icon {
  display: grid;
  width: 46px;
  height: 46px;
  flex-shrink: 0;
  place-items: center;
  border: 1px solid var(--dp-accent-line);
  border-radius: 12px;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.autopsy-header__info {
  display: grid;
  min-width: 0;
  gap: 4px;
}
.autopsy-header__eyebrow {
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}
.autopsy-header h2 {
  margin: 0;
  overflow: hidden;
  font-size: 19px;
  font-weight: 750;
  letter-spacing: -0.02em;
  line-height: 1.2;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.autopsy-header__meta {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.autopsy-chip {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 3px 8px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  color: var(--dp-text-2);
  background: var(--dp-bg);
  font-size: 11px;
  font-weight: 600;
  white-space: nowrap;
}
.autopsy-chip--done {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.autopsy-chip--draft {
  border-color: color-mix(in srgb, var(--dp-warn) 45%, transparent);
  color: var(--dp-warn);
  background: color-mix(in srgb, var(--dp-warn) 12%, transparent);
}
.autopsy-close {
  display: grid;
  width: 36px;
  height: 36px;
  flex-shrink: 0;
  place-items: center;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  color: var(--dp-text-2);
  background: var(--dp-bg);
  cursor: pointer;
  transition:
    background 0.16s ease,
    color 0.16s ease;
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

/* ---------- Corps : sommaire + formulaire ---------- */
.autopsy-body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  overscroll-behavior: contain;
  scroll-padding-top: 20px;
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
.autopsy-layout {
  display: grid;
  grid-template-columns: 220px minmax(0, 1fr);
  align-items: start;
  gap: 22px;
  padding: 22px;
}

.autopsy-nav {
  position: sticky;
  top: 22px;
  display: grid;
  gap: 14px;
  padding: 14px;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background: var(--dp-panel);
}
.autopsy-nav__progress {
  display: grid;
  gap: 7px;
}
.autopsy-nav__progress-text {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.autopsy-nav__progress-text strong {
  color: var(--dp-text);
  font-size: 13px;
  letter-spacing: 0;
}
.autopsy-nav__bar {
  height: 6px;
  overflow: hidden;
  border-radius: 999px;
  background: var(--dp-bg);
}
.autopsy-nav__bar span {
  display: block;
  height: 100%;
  border-radius: inherit;
  background: var(--dp-accent);
  transition: width 0.3s ease;
}
.autopsy-nav__list {
  display: grid;
  gap: 2px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.autopsy-nav__item {
  display: grid;
  width: 100%;
  grid-template-columns: 22px minmax(0, 1fr) auto;
  align-items: center;
  gap: 9px;
  padding: 7px 8px;
  border: 1px solid transparent;
  border-radius: 9px;
  color: var(--dp-text-2);
  background: transparent;
  font: inherit;
  font-size: 12px;
  font-weight: 600;
  text-align: left;
  cursor: pointer;
  transition:
    background 0.16s ease,
    color 0.16s ease,
    border-color 0.16s ease;
}
.autopsy-nav__item:hover {
  color: var(--dp-text);
  background: var(--dp-panel-2);
}
.autopsy-nav__item.is-active {
  border-color: var(--dp-accent-line);
  color: var(--dp-text);
  background: var(--dp-accent-soft);
}
.autopsy-nav__item:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 1px;
}
.autopsy-nav__step {
  display: grid;
  width: 22px;
  height: 22px;
  place-items: center;
  border: 1px solid var(--dp-line-strong);
  border-radius: 50%;
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 750;
}
.autopsy-nav__item.is-partial .autopsy-nav__step {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
}
.autopsy-nav__item.is-complete .autopsy-nav__step {
  border-color: var(--dp-accent);
  color: var(--dp-on-accent);
  background: var(--dp-accent);
}
.autopsy-nav__item.is-active .autopsy-nav__step {
  border-color: var(--dp-accent);
}
.autopsy-nav__label {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.autopsy-nav__count {
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 650;
  font-variant-numeric: tabular-nums;
}

/* ---------- Sections ---------- */
.autopsy-form {
  display: grid;
  min-width: 0;
  gap: 18px;
}
.autopsy-section {
  display: grid;
  gap: 16px;
  padding: 18px 20px 20px;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background: var(--dp-panel);
  scroll-margin-top: 22px;
}
.autopsy-section__head {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) auto;
  align-items: center;
  gap: 12px;
  padding-bottom: 14px;
  border-bottom: 1px solid var(--dp-line);
}
.autopsy-section__icon {
  display: grid;
  width: 34px;
  height: 34px;
  place-items: center;
  border: 1px solid var(--dp-accent-line);
  border-radius: 10px;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.autopsy-section__title {
  display: grid;
  min-width: 0;
  gap: 2px;
}
.autopsy-section__title h3 {
  margin: 0;
  color: var(--dp-text);
  font-size: 14px;
  font-weight: 700;
  letter-spacing: -0.01em;
}
.autopsy-section__title p {
  margin: 0;
  color: var(--dp-text-dim);
  font-size: 11.5px;
}
.autopsy-section__progress {
  padding: 3px 9px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  color: var(--dp-text-dim);
  background: var(--dp-bg);
  font-size: 11px;
  font-weight: 650;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}
.autopsy-section__progress.is-partial {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
}
.autopsy-section__progress.is-complete {
  border-color: transparent;
  color: var(--dp-on-accent);
  background: var(--dp-accent);
}

/* ---------- Champs ---------- */
.autopsy-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  align-items: start;
  gap: 14px 16px;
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
  font-size: 11.5px;
  font-weight: 650;
}
.autopsy-form input:not([type='checkbox']):not([type='radio']),
.autopsy-form textarea {
  width: 100%;
  min-height: 40px;
  padding: 0 12px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 13px;
  font-weight: 450;
  transition:
    border-color 0.16s ease,
    background 0.16s ease,
    box-shadow 0.16s ease;
}
.autopsy-form textarea {
  padding: 10px 12px;
  line-height: 1.5;
  resize: vertical;
}
.autopsy-form input:not([type='checkbox']):not([type='radio']):hover,
.autopsy-form textarea:hover {
  border-color: var(--dp-line-strong);
}
.autopsy-form input::placeholder,
.autopsy-form textarea::placeholder {
  color: var(--dp-text-dim);
}
.autopsy-form input:focus-visible,
.autopsy-form textarea:focus-visible {
  border-color: var(--dp-accent);
  outline: none;
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--dp-accent) 18%, transparent);
}
.autopsy-form input[type='date'],
.autopsy-form input[type='datetime-local'] {
  color-scheme: dark;
}
.autopsy-subhead {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  color: var(--dp-text-2);
  font-size: 11.5px;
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
  font-size: 12px;
  text-align: center;
}
.autopsy-muted kbd {
  padding: 1px 6px;
  border: 1px solid var(--dp-line-strong);
  border-bottom-width: 2px;
  border-radius: 5px;
  color: var(--dp-text-2);
  background: var(--dp-panel);
  font: inherit;
  font-size: 10px;
  font-weight: 650;
}

/* Personnel intervenant */
.autopsy-staff {
  display: grid;
  gap: 10px;
  padding: 14px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
}
.autopsy-staff__list {
  display: grid;
  gap: 8px;
  margin: 0;
  padding: 0;
  list-style: none;
  counter-reset: staff;
}
.autopsy-staff__row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1.3fr) auto;
  gap: 8px;
}

/* Capture de la carte */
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
  min-height: 132px;
  place-items: center;
  padding: 14px;
  border: 1.5px dashed var(--dp-line-strong);
  border-radius: 12px;
  background:
    repeating-linear-gradient(
      -45deg,
      transparent 0 10px,
      color-mix(in srgb, var(--dp-line) 35%, transparent) 10px 11px
    ),
    var(--dp-bg);
  transition:
    border-color 0.16s ease,
    background 0.16s ease;
}
.autopsy-map__zone.is-over {
  border-color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.autopsy-map__image {
  display: block;
  max-width: 100%;
  max-height: 420px;
  border-radius: 8px;
  object-fit: contain;
}
.autopsy-map__loading {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  border-radius: 12px;
  color: var(--dp-text);
  background: color-mix(in srgb, var(--dp-panel) 70%, transparent);
}

/* Choix (bilan) : boutons segmentés */
.autopsy-choice {
  display: grid;
  gap: 8px;
  min-width: 0;
  margin: 0;
  padding: 0;
  border: 0;
}
.autopsy-choice legend {
  margin-bottom: 6px;
  padding: 0;
  color: var(--dp-text-2);
  font-size: 11.5px;
  font-weight: 650;
}
.autopsy-segmented {
  display: flex;
  padding: 3px;
  border: 1px solid var(--dp-line);
  border-radius: 11px;
  background: var(--dp-bg);
}
.autopsy-segmented label {
  position: relative;
  display: grid;
  flex: 1;
  min-height: 34px;
  place-items: center;
  padding: 0 10px;
  border-radius: 8px;
  color: var(--dp-text-2);
  font-size: 12px;
  font-weight: 650;
  text-align: center;
  cursor: pointer;
  transition:
    background 0.16s ease,
    color 0.16s ease;
}
.autopsy-segmented label:hover {
  color: var(--dp-text);
}
.autopsy-segmented label.is-checked {
  color: var(--dp-text);
  background: var(--dp-panel-3);
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.35);
}
.autopsy-segmented input {
  position: absolute;
  width: 1px;
  height: 1px;
  opacity: 0;
  pointer-events: none;
}
.autopsy-segmented label:has(input:focus-visible) {
  outline: 2px solid var(--dp-accent);
  outline-offset: 1px;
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
  text-underline-offset: 2px;
  cursor: pointer;
}
.autopsy-signature {
  display: grid;
  min-height: 56px;
  place-items: center;
  padding: 6px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  color: var(--dp-text);
  background:
    linear-gradient(
      transparent calc(100% - 14px),
      var(--dp-line) calc(100% - 14px) calc(100% - 13px),
      transparent calc(100% - 13px)
    ),
    var(--dp-panel-2);
  font-family: 'Brush Script MT', 'Segoe Script', cursive;
  font-size: 24px;
  font-weight: 400;
  line-height: 1.2;
}
.autopsy-signature.is-empty {
  color: var(--dp-text-dim);
  font-family: inherit;
  font-size: 11px;
  font-weight: 500;
}

/* ---------- Boutons ---------- */
.autopsy-button {
  display: inline-flex;
  min-height: 36px;
  align-items: center;
  justify-content: center;
  gap: 7px;
  padding: 0 13px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  color: var(--dp-text-2);
  background: var(--dp-bg);
  font: inherit;
  font-size: 12px;
  font-weight: 650;
  text-decoration: none;
  white-space: nowrap;
  cursor: pointer;
  transition:
    background 0.16s ease,
    border-color 0.16s ease,
    color 0.16s ease,
    filter 0.16s ease;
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
  box-shadow: 0 6px 18px color-mix(in srgb, var(--dp-accent) 28%, transparent);
}
.autopsy-button--primary:hover:not(:disabled) {
  filter: brightness(1.08);
  border-color: transparent;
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
  width: 40px;
  height: 40px;
  flex-shrink: 0;
  place-items: center;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  color: var(--dp-text-2);
  background: transparent;
  cursor: pointer;
}
.autopsy-icon-button--danger {
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}
.autopsy-icon-button--danger:hover {
  border-color: var(--dp-danger-line);
}

/* ---------- Barre du bas (toujours visible) ---------- */
.autopsy-footer {
  display: grid;
  flex-shrink: 0;
  gap: 10px;
  padding: 14px 22px;
  border-top: 1px solid var(--dp-line);
  background: var(--dp-panel);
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
  display: inline-flex;
  align-items: center;
  gap: 8px;
  color: var(--dp-text-dim);
  font-size: 11.5px;
}
.autopsy-status__dot {
  width: 8px;
  height: 8px;
  flex-shrink: 0;
  border-radius: 50%;
  background: var(--dp-accent);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--dp-accent) 20%, transparent);
}
.autopsy-status.is-dirty {
  color: var(--dp-warn);
  font-weight: 650;
}
.autopsy-status.is-dirty .autopsy-status__dot {
  background: var(--dp-warn);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--dp-warn) 22%, transparent);
}
.autopsy-errors {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  max-height: 120px;
  overflow-y: auto;
  padding: 9px 11px;
  border: 1px solid var(--dp-danger-line);
  border-radius: 10px;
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

/* ---------- Écrans étroits : sommaire en bandeau ---------- */
@media (max-width: 960px) {
  .autopsy-layout {
    grid-template-columns: minmax(0, 1fr);
    gap: 14px;
    padding: 0 14px 18px;
  }
  .autopsy-nav {
    top: 0;
    z-index: 2;
    margin: 0 -14px;
    padding: 10px 14px;
    border-width: 0 0 1px;
    border-radius: 0;
    background: color-mix(in srgb, var(--dp-panel) 94%, transparent);
    backdrop-filter: blur(8px);
  }
  .autopsy-nav__progress {
    display: none;
  }
  .autopsy-nav__list {
    display: flex;
    gap: 6px;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .autopsy-nav__item {
    grid-template-columns: 22px auto;
    padding: 5px 10px 5px 6px;
    border-color: var(--dp-line);
    border-radius: 999px;
    white-space: nowrap;
  }
  .autopsy-nav__count {
    display: none;
  }
  .autopsy-section {
    scroll-margin-top: 64px;
  }
  .autopsy-grid--3 {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}
@media (max-width: 640px) {
  .autopsy-header {
    padding: 14px 16px;
  }
  .autopsy-header__icon {
    display: none;
  }
  .autopsy-section {
    padding: 14px;
  }
  .autopsy-section__head {
    grid-template-columns: minmax(0, 1fr) auto;
  }
  .autopsy-section__icon,
  .autopsy-section__title p {
    display: none;
  }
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
  .autopsy-footer {
    padding: 12px 14px;
  }
  .autopsy-footer__actions,
  .autopsy-footer__actions > button {
    width: 100%;
  }
}
</style>
