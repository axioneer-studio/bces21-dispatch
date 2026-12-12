<script setup lang="ts">
import ConfirmDialog from '~/components/ConfirmDialog.vue'

definePageMeta({ layout: 'dispatch' })
useHead({ title: 'Documents' })

/**
 * Documents de l'hôpital : dossiers et fichiers de tout format (stockés sur le
 * S3). Tout le monde lit, ouvre, télécharge et cherche ; les super-admins et
 * les rôles « Gérer l'hôpital » (Direction comprise) ajoutent, renomment,
 * déplacent, remplacent et suppriment.
 *
 * La recherche lit le nom, les dossiers et le contenu (PDF, Word, Excel…),
 * sans accents ni majuscules, tolère une faute de frappe et accepte
 * "expression exacte" et type:pdf.
 */

interface DocFolder {
  id: number
  name: string
  parent_id: number | null
  /**
   * Grades, rôles et pôles autorisés. Les trois vides : ouvert à tous ; sinon,
   * visible avec un des grades, un des rôles ou un des pôles (sous-dossiers et
   * fichiers compris).
   */
  grade_ids: number[]
  role_ids: number[]
  pole_ids: number[]
  /** Ceux qui voient le dossier peuvent en modifier le contenu (sous-dossiers compris). */
  members_can_edit: boolean
  created_by: string | null
  created_at: string
  updated_at: string
}

interface DocFile {
  id: number
  folder_id: number | null
  name: string
  extension: string
  content_type: string
  size: number
  content_indexed: boolean
  /** Image ou PDF scanné pas encore lu par OCR (en arrière-plan). */
  ocr_pending: boolean
  previewable: boolean
  created_by: string | null
  updated_by: string | null
  created_at: string
  updated_at: string
}

interface DocumentsPage {
  folders: DocFolder[]
  documents: DocFile[]
  can_manage: boolean
  /** Sans can_manage : dossiers dont ce compte peut modifier le contenu. */
  editable_folder_ids?: number[]
  max_upload_bytes: number
  grades: DocGrade[]
  roles: DocRole[]
  poles: DocPole[]
}

interface DocGrade {
  id: number
  name: string
  color: string
}

interface DocRole {
  id: number
  name: string
}

/** Pôle ou spécialité (formation générale). */
interface DocPole {
  id: number
  name: string
  emoji: string | null
}

interface SearchResult {
  kind: 'document' | 'folder'
  id: number
  name: string
  path: string[]
  folder_id: number | null
  snippet: string | null
  score: number
  /** Mots trouvés par le serveur (fautes de frappe corrigées), à surligner. */
  matched: string[]
  document: DocFile | null
}

interface SearchResponse {
  query: string
  results: SearchResult[]
  total: number
}

type Item = { kind: 'folder'; folder: DocFolder } | { kind: 'file'; file: DocFile }

const toast = useAppToast()
const route = useRoute()
const router = useRouter()

const folders = ref<DocFolder[]>([])
const documents = ref<DocFile[]>([])
const canManage = ref(false)
/** Dossiers « les membres peuvent modifier » (et leurs sous-dossiers) que ce compte voit. */
const editableFolderIds = ref(new Set<number>())

/**
 * Ajouter, renommer, déplacer, supprimer dans ce dossier (null : la racine).
 * Le serveur vérifie de nouveau (sous-dossiers cachés, accès…).
 */
function canEditIn(folderId: number | null) {
  return canManage.value || (folderId !== null && editableFolderIds.value.has(folderId))
}
/** Modifier cet élément : il faut pouvoir modifier là où il est rangé. */
function canEditItem(item: Item) {
  return canEditIn(parentOf(item))
}
const canEditHere = computed(() => canEditIn(currentFolderId.value))
const maxUploadBytes = ref(50 * 1024 * 1024)
const loaded = ref(false)
const loadError = ref('')

function messageFromError(cause: unknown, fallback: string) {
  if (typeof cause === 'object' && cause !== null && 'data' in cause) {
    const data = (cause as { data?: unknown }).data
    if (
      typeof data === 'object' &&
      data !== null &&
      'detail' in data &&
      typeof (data as { detail: unknown }).detail === 'string'
    ) {
      return (data as { detail: string }).detail
    }
  }
  return fallback
}

async function load() {
  try {
    const data = await $fetch<DocumentsPage>('/api/documents', {
      credentials: 'include',
    })
    folders.value = data.folders
    documents.value = data.documents
    canManage.value = data.can_manage
    editableFolderIds.value = new Set(data.editable_folder_ids ?? [])
    maxUploadBytes.value = data.max_upload_bytes
    grades.value = data.grades
    roles.value = data.roles ?? []
    poles.value = data.poles ?? []
    loadError.value = ''
    if (currentFolderId.value !== null && !folderById.value.has(currentFolderId.value)) {
      openFolder(null)
    }
  } catch (cause) {
    loadError.value = messageFromError(cause, 'Impossible de charger les documents.')
  } finally {
    loaded.value = true
  }
  if (searchQuery.value.trim()) void runSearch()
}

onMounted(load)
useLiveRefresh(load, { paths: ['/api/documents'] })

// --- Dossiers ---

const folderById = computed(
  () => new Map(folders.value.map((folder) => [folder.id, folder])),
)

const childrenOf = computed(() => {
  const map = new Map<number | null, DocFolder[]>()
  for (const folder of folders.value) {
    const list = map.get(folder.parent_id) ?? []
    list.push(folder)
    map.set(folder.parent_id, list)
  }
  for (const list of map.values()) list.sort((a, b) => a.name.localeCompare(b.name, 'fr'))
  return map
})

const filesIn = computed(() => {
  const map = new Map<number | null, DocFile[]>()
  for (const file of documents.value) {
    const list = map.get(file.folder_id) ?? []
    list.push(file)
    map.set(file.folder_id, list)
  }
  for (const list of map.values()) list.sort((a, b) => a.name.localeCompare(b.name, 'fr'))
  return map
})

/** Nombre de fichiers d'un dossier, sous-dossiers compris. */
function deepFileCount(folderId: number): number {
  let total = filesIn.value.get(folderId)?.length ?? 0
  for (const child of childrenOf.value.get(folderId) ?? [])
    total += deepFileCount(child.id)
  return total
}

const currentFolderId = computed<number | null>(() => {
  const raw = route.query.dossier
  const id = typeof raw === 'string' ? Number(raw) : NaN
  return Number.isInteger(id) && id > 0 ? id : null
})

function openFolder(id: number | null) {
  const query = { ...route.query }
  if (id === null) delete query.dossier
  else query.dossier = String(id)
  void router.push({ query })
  if (id !== null) {
    for (const ancestor of ancestors(id)) expanded.value.add(ancestor.id)
  }
}

function ancestors(id: number | null): DocFolder[] {
  const chain: DocFolder[] = []
  const seen = new Set<number>()
  let current = id === null ? undefined : folderById.value.get(id)
  while (current && !seen.has(current.id)) {
    seen.add(current.id)
    chain.unshift(current)
    current =
      current.parent_id === null ? undefined : folderById.value.get(current.parent_id)
  }
  return chain
}

const breadcrumb = computed(() => ancestors(currentFolderId.value))

// --- Vues (comme le Finder) : Liste, Icônes, Colonnes ---

type ViewMode = 'list' | 'icons' | 'large' | 'columns'
const VIEW_OPTIONS: { value: ViewMode; label: string; icon: string }[] = [
  { value: 'list', label: 'Liste', icon: 'lucide:list' },
  { value: 'icons', label: 'Icônes', icon: 'lucide:layout-grid' },
  { value: 'large', label: 'Grandes icônes', icon: 'lucide:layout-dashboard' },
  { value: 'columns', label: 'Colonnes', icon: 'lucide:columns-3' },
]
const VIEW_STORAGE_KEY = 'bces:documents-view'
const viewMode = ref<ViewMode>('list')
onMounted(() => {
  const saved = localStorage.getItem(VIEW_STORAGE_KEY)
  if (VIEW_OPTIONS.some((option) => option.value === saved))
    viewMode.value = saved as ViewMode
})
watch(viewMode, (value) => localStorage.setItem(VIEW_STORAGE_KEY, value))

// Tri (en-têtes de la vue Liste, appliqué aux trois vues). Dossiers d'abord.
type SortKey = 'name' | 'size' | 'date'
const SORT_COLUMNS: { key: SortKey; label: string }[] = [
  { key: 'name', label: 'Nom' },
  { key: 'size', label: 'Taille' },
  { key: 'date', label: 'Modifié' },
]
const sortKey = ref<SortKey>('name')
const sortAsc = ref(true)
function sortBy(key: SortKey) {
  if (sortKey.value === key) sortAsc.value = !sortAsc.value
  else {
    sortKey.value = key
    sortAsc.value = key === 'name' // Taille et date : les plus gros / récents d'abord.
  }
}

function itemName(item: Item) {
  return item.kind === 'folder' ? item.folder.name : item.file.name
}
function itemDate(item: Item) {
  return item.kind === 'folder' ? item.folder.updated_at : item.file.updated_at
}
function itemSize(item: Item) {
  return item.kind === 'folder' ? -1 : item.file.size
}

function compareItems(a: Item, b: Item) {
  if (a.kind !== b.kind) return a.kind === 'folder' ? -1 : 1
  let result = 0
  if (sortKey.value === 'size') result = itemSize(a) - itemSize(b)
  else if (sortKey.value === 'date') result = itemDate(a).localeCompare(itemDate(b))
  if (!result)
    result = itemName(a).localeCompare(itemName(b), 'fr', {
      numeric: true,
      sensitivity: 'base',
    })
  return sortAsc.value ? result : -result
}

function itemsIn(folderId: number | null): Item[] {
  return [
    ...(childrenOf.value.get(folderId) ?? []).map(
      (folder) => ({ kind: 'folder', folder }) as Item,
    ),
    ...(filesIn.value.get(folderId) ?? []).map(
      (file) => ({ kind: 'file', file }) as Item,
    ),
  ].sort(compareItems)
}

const currentItems = computed<Item[]>(() => itemsIn(currentFolderId.value))

// Colonnes : la racine, puis un dossier par niveau du chemin ouvert.
const selectedFileId = ref<number | null>(null)
const columns = computed(() => {
  const path = [null, ...breadcrumb.value.map((folder) => folder.id)]
  return path.map((id, index) => ({
    id,
    items: itemsIn(id),
    openId: (path[index + 1] ?? null) as number | null,
  }))
})
const selectedFile = computed(() => {
  const file = documents.value.find((item) => item.id === selectedFileId.value)
  return file && file.folder_id === currentFolderId.value ? file : null
})

function selectInColumn(columnId: number | null, item: Item) {
  if (item.kind === 'folder') {
    selectedFileId.value = null
    openFolder(item.folder.id)
    return
  }
  if (columnId !== currentFolderId.value) openFolder(columnId)
  selectedFileId.value = item.file.id
}

/** Clic sur un élément : dossier ouvert, fichier ouvert (ou choisi en Colonnes). */
function activate(item: Item) {
  if (item.kind === 'folder') openFolder(item.folder.id)
  else openFile(item.file)
}

function itemTitle(item: Item) {
  if (item.kind === 'folder') return `Ouvrir le dossier ${item.folder.name}`
  return `Aperçu de ${item.file.name}`
}
function itemIcon(item: Item) {
  return item.kind === 'folder' ? 'lucide:folder' : fileIcon(item.file)
}
function itemTone(item: Item) {
  return item.kind === 'folder' ? 'folder' : fileTone(item.file)
}
function folderSummary(folder: DocFolder) {
  const count = deepFileCount(folder.id)
  return `${count} fichier${count > 1 ? 's' : ''}`
}
function isImage(file: DocFile) {
  return file.previewable && file.content_type.startsWith('image/')
}

/** Grandes icônes : la première page des PDF s'affiche en aperçu. */
function isPdfPreview(file: DocFile) {
  return file.previewable && file.content_type === 'application/pdf'
}

// --- Menu contextuel : clic droit, ou bouton « … » ---

const menu = ref<{
  x: number
  y: number
  item: Item | null
  folderId: number | null
  /** Clic droit sur un élément sélectionné : actions sur toute la sélection. */
  group: Item[] | null
} | null>(null)
const menuElement = ref<HTMLElement | null>(null)

function placeMenu(
  x: number,
  y: number,
  item: Item | null,
  folderId: number | null,
  group: Item[] | null = null,
) {
  menu.value = { x, y, item, folderId, group }
  nextTick(() => {
    const element = menuElement.value
    if (!element || !menu.value) return
    const rect = element.getBoundingClientRect()
    // Reste dans la fenêtre.
    menu.value.x = Math.max(8, Math.min(x, window.innerWidth - rect.width - 8))
    menu.value.y = Math.max(8, Math.min(y, window.innerHeight - rect.height - 8))
    element.querySelector<HTMLButtonElement>('button')?.focus()
  })
}

/** Élément dans une sélection de plusieurs : menu de groupe ; sinon la
 * sélection est abandonnée pour cet élément seul. */
function menuGroup(item: Item) {
  if (isSelected(item) && selectionCount.value > 1) return selectedItems.value
  if (selectionCount.value) clearSelection()
  return null
}

function openMenu(event: MouseEvent, item: Item) {
  event.preventDefault()
  event.stopPropagation()
  const group = menuGroup(item)
  if (!group && item.kind === 'file' && viewMode.value === 'columns')
    selectedFileId.value = item.file.id
  placeMenu(event.clientX, event.clientY, item, null, group)
}

function openMenuFromButton(event: MouseEvent, item: Item) {
  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect()
  placeMenu(rect.right - 200, rect.bottom + 4, item, null, menuGroup(item))
}

/** Clic droit sur le fond : nouveau dossier, ajout de fichiers (gestionnaires). */
function openBackgroundMenu(
  event: MouseEvent,
  folderId: number | null = currentFolderId.value,
) {
  if (!canEditIn(folderId)) return
  event.preventDefault()
  placeMenu(event.clientX, event.clientY, null, folderId)
}

function closeMenu() {
  menu.value = null
}

type MenuState = NonNullable<typeof menu.value>

/** Ferme le menu puis lance l'action sur ce qu'il visait (lu avant fermeture). */
function runMenu(action: (state: MenuState) => unknown) {
  const state = menu.value
  closeMenu()
  if (state) action(state)
}

function onDocumentPointer(event: PointerEvent) {
  if (menu.value && !menuElement.value?.contains(event.target as Node)) closeMenu()
}
onMounted(() => {
  document.addEventListener('pointerdown', onDocumentPointer, true)
  window.addEventListener('resize', closeMenu)
  window.addEventListener('blur', closeMenu)
})
onBeforeUnmount(() => {
  document.removeEventListener('pointerdown', onDocumentPointer, true)
  window.removeEventListener('resize', closeMenu)
  window.removeEventListener('blur', closeMenu)
})
watch(currentFolderId, closeMenu)

// Arborescence de gauche : dossiers dépliés.
const expanded = ref(new Set<number>())
function toggleExpanded(id: number) {
  const next = new Set(expanded.value)
  if (next.has(id)) next.delete(id)
  else next.add(id)
  expanded.value = next
}

const treeRows = computed(() => {
  const rows: { folder: DocFolder; depth: number; hasChildren: boolean }[] = []
  const walk = (parentId: number | null, depth: number) => {
    for (const folder of childrenOf.value.get(parentId) ?? []) {
      const hasChildren = Boolean(childrenOf.value.get(folder.id)?.length)
      rows.push({ folder, depth, hasChildren })
      if (hasChildren && expanded.value.has(folder.id)) walk(folder.id, depth + 1)
    }
  }
  walk(null, 0)
  return rows
})

// --- Affichage ---

const FILE_ICONS: Record<string, string> = {
  pdf: 'lucide:file-text',
  doc: 'lucide:file-text',
  docx: 'lucide:file-text',
  odt: 'lucide:file-text',
  rtf: 'lucide:file-text',
  txt: 'lucide:file-text',
  md: 'lucide:file-text',
  xls: 'lucide:file-spreadsheet',
  xlsx: 'lucide:file-spreadsheet',
  ods: 'lucide:file-spreadsheet',
  csv: 'lucide:file-spreadsheet',
  ppt: 'lucide:presentation',
  pptx: 'lucide:presentation',
  odp: 'lucide:presentation',
  png: 'lucide:file-image',
  jpg: 'lucide:file-image',
  jpeg: 'lucide:file-image',
  gif: 'lucide:file-image',
  webp: 'lucide:file-image',
  svg: 'lucide:file-image',
  mp3: 'lucide:file-audio',
  wav: 'lucide:file-audio',
  ogg: 'lucide:file-audio',
  mp4: 'lucide:file-video',
  webm: 'lucide:file-video',
  mov: 'lucide:file-video',
  zip: 'lucide:file-archive',
  rar: 'lucide:file-archive',
  '7z': 'lucide:file-archive',
  json: 'lucide:file-code',
  xml: 'lucide:file-code',
  html: 'lucide:file-code',
}

function fileIcon(file: DocFile) {
  return FILE_ICONS[file.extension] ?? 'lucide:file'
}

function fileTone(file: DocFile) {
  if (file.extension === 'pdf') return 'pdf'
  if (['doc', 'docx', 'odt', 'rtf'].includes(file.extension)) return 'doc'
  if (['xls', 'xlsx', 'ods', 'csv'].includes(file.extension)) return 'sheet'
  if (['ppt', 'pptx', 'odp'].includes(file.extension)) return 'slides'
  if (file.content_type.startsWith('image/')) return 'image'
  return 'other'
}

function formatSize(bytes: number) {
  if (bytes < 1024) return `${bytes} o`
  if (bytes < 1024 * 1024)
    return `${(bytes / 1024).toFixed(bytes < 10 * 1024 ? 1 : 0)} Ko`
  return `${(bytes / (1024 * 1024)).toFixed(1)} Mo`
}

const dateFormatter = new Intl.DateTimeFormat('fr-FR', {
  day: '2-digit',
  month: '2-digit',
  year: 'numeric',
  hour: '2-digit',
  minute: '2-digit',
})
function formatDate(value: string) {
  return dateFormatter.format(new Date(value))
}

function fileUrl(file: DocFile, inline: boolean) {
  return `/api/documents/files/${file.id}/download${inline ? '?inline=true' : ''}`
}

/** Ouvrir : dans la visionneuse, avec les autres fichiers de son dossier. */
function openFile(file: DocFile, list?: DocFile[]) {
  openViewer(file, list)
}

function openInTab(file: DocFile) {
  window.open(fileUrl(file, true), '_blank', 'noopener')
}

// --- Visionneuse (fenêtre, plein écran quittable avec Échap) ---

type ViewerKind = 'image' | 'pdf' | 'video' | 'audio' | 'text' | 'none'
const MAX_TEXT_PREVIEW = 512 * 1024

const viewerDialog = ref<HTMLDialogElement | null>(null)
const viewerStage = ref<HTMLElement | null>(null)
const viewerList = ref<DocFile[]>([])
const viewerIndex = ref(0)
const viewerText = ref<string | null>(null)
const viewerTextTruncated = ref(false)
const viewerLoading = ref(false)
const viewerError = ref('')
/** Plein écran du navigateur (écran entier)… */
const viewerNativeFullscreen = ref(false)
/** …ou, s'il est refusé (page intégrée, navigateur), toute la fenêtre. */
const viewerExpanded = ref(false)
const viewerFullscreen = computed(
  () => viewerNativeFullscreen.value || viewerExpanded.value,
)
const viewerOpen = ref(false)

const viewerFile = computed(() => viewerList.value[viewerIndex.value] ?? null)

function viewerKind(file: DocFile | null): ViewerKind {
  if (!file || !file.previewable) return 'none'
  if (file.content_type === 'application/pdf') return 'pdf'
  if (file.content_type.startsWith('image/')) return 'image'
  if (file.content_type.startsWith('video/')) return 'video'
  if (file.content_type.startsWith('audio/')) return 'audio'
  if (file.content_type.startsWith('text/')) return 'text'
  return 'none'
}

function openViewer(file: DocFile, list?: DocFile[]) {
  const siblings =
    list ??
    itemsIn(file.folder_id).flatMap((item) => (item.kind === 'file' ? [item.file] : []))
  viewerList.value = siblings.some((item) => item.id === file.id) ? siblings : [file]
  viewerIndex.value = Math.max(
    0,
    viewerList.value.findIndex((item) => item.id === file.id),
  )
  viewerOpen.value = true
  if (!viewerDialog.value?.open) viewerDialog.value?.showModal()
}

async function closeViewer() {
  if (document.fullscreenElement) await document.exitFullscreen().catch(() => undefined)
  viewerDialog.value?.close()
}

function onViewerClosed() {
  viewerOpen.value = false
  viewerExpanded.value = false
  viewerText.value = null
  viewerError.value = ''
}

function stepViewer(step: -1 | 1) {
  const count = viewerList.value.length
  if (count < 2) return
  viewerIndex.value = (viewerIndex.value + step + count) % count
}

async function toggleFullscreen() {
  if (viewerFullscreen.value) {
    viewerExpanded.value = false
    if (document.fullscreenElement) await document.exitFullscreen().catch(() => undefined)
    return
  }
  const stage = viewerStage.value
  // Refusé, ou sans réponse (certaines pages intégrées ne répondent jamais) :
  // la visionneuse prend toute la fenêtre à la place.
  const fallback = () => {
    if (document.fullscreenElement !== stage) viewerExpanded.value = true
  }
  if (!stage || !document.fullscreenEnabled) {
    fallback()
    return
  }
  const timer = setTimeout(fallback, 500)
  try {
    await stage.requestFullscreen()
  } catch {
    clearTimeout(timer)
    fallback()
  }
}

function onFullscreenChange() {
  viewerNativeFullscreen.value = Boolean(
    document.fullscreenElement && document.fullscreenElement === viewerStage.value,
  )
  // Le vrai plein écran a fini par venir : plus besoin du mode de secours.
  if (viewerNativeFullscreen.value) viewerExpanded.value = false
}

/**
 * Échap : quitte d'abord le plein écran (le navigateur s'en charge pour le
 * vrai plein écran), sinon ferme la visionneuse.
 */
function onViewerCancel(event: Event) {
  event.preventDefault()
  if (document.fullscreenElement) return
  if (viewerExpanded.value) {
    viewerExpanded.value = false
    return
  }
  void closeViewer()
}

function onViewerKeydown(event: KeyboardEvent) {
  // Échap en plein écran de secours : sortir sans fermer (avant l'événement
  // « cancel » de la fenêtre, que Chrome n'annule pas toujours).
  if (event.key === 'Escape' && viewerExpanded.value && !document.fullscreenElement) {
    event.preventDefault()
    viewerExpanded.value = false
    return
  }
  const target = event.target as HTMLElement | null
  if (target?.closest('video, audio, input, textarea')) return
  if (event.key === 'ArrowLeft') {
    event.preventDefault()
    stepViewer(-1)
  } else if (event.key === 'ArrowRight') {
    event.preventDefault()
    stepViewer(1)
  } else if (event.key.toLowerCase() === 'f' && !event.ctrlKey && !event.metaKey) {
    event.preventDefault()
    void toggleFullscreen()
  }
}

watch(viewerFile, async (file) => {
  viewerText.value = null
  viewerTextTruncated.value = false
  viewerError.value = ''
  if (!file || !viewerOpen.value || viewerKind(file) !== 'text') return
  viewerLoading.value = true
  try {
    const response = await fetch(fileUrl(file, true), { credentials: 'include' })
    if (!response.ok) throw new Error(String(response.status))
    const text = await response.text()
    if (viewerFile.value?.id !== file.id) return
    viewerTextTruncated.value = text.length > MAX_TEXT_PREVIEW
    viewerText.value = text.slice(0, MAX_TEXT_PREVIEW)
  } catch {
    if (viewerFile.value?.id === file.id)
      viewerError.value = 'Impossible de lire ce fichier.'
  } finally {
    if (viewerFile.value?.id === file.id) viewerLoading.value = false
  }
})

// Fichier supprimé ou modifié par quelqu'un d'autre : la visionneuse suit.
watch(documents, (list) => {
  if (!viewerOpen.value) return
  const byId = new Map(list.map((file) => [file.id, file]))
  const current = viewerFile.value
  const next = viewerList.value.flatMap((file) => {
    const fresh = byId.get(file.id)
    return fresh ? [fresh] : []
  })
  if (!next.length) {
    void closeViewer()
    return
  }
  viewerList.value = next
  const index = current ? next.findIndex((file) => file.id === current.id) : -1
  viewerIndex.value = index >= 0 ? index : Math.min(viewerIndex.value, next.length - 1)
})

onMounted(() => document.addEventListener('fullscreenchange', onFullscreenChange))
onBeforeUnmount(() =>
  document.removeEventListener('fullscreenchange', onFullscreenChange),
)

function downloadFile(file: DocFile) {
  const link = document.createElement('a')
  link.href = fileUrl(file, false)
  link.download = file.name
  document.body.append(link)
  link.click()
  link.remove()
}

// --- Recherche ---

const searchQuery = ref(typeof route.query.q === 'string' ? route.query.q : '')
const searchResults = ref<SearchResult[]>([])
const searchTotal = ref(0)
const searching = ref(false)
const headerSearch = ref<{ focus: () => void } | null>(null)
const searchActive = computed(() => searchQuery.value.trim().length > 0)
let searchTimer: ReturnType<typeof setTimeout> | null = null
let searchToken = 0

async function runSearch() {
  const query = searchQuery.value.trim()
  const token = ++searchToken
  if (!query) {
    searchResults.value = []
    searchTotal.value = 0
    searching.value = false
    return
  }
  searching.value = true
  try {
    const data = await $fetch<SearchResponse>('/api/documents/search', {
      query: { q: query },
      credentials: 'include',
    })
    if (token !== searchToken) return
    searchResults.value = data.results
    searchTotal.value = data.total
  } catch (cause) {
    if (token !== searchToken) return
    toast.error(messageFromError(cause, 'Recherche impossible.'))
  } finally {
    if (token === searchToken) searching.value = false
  }
}

watch(searchQuery, (value) => {
  if (searchTimer) clearTimeout(searchTimer)
  searchTimer = setTimeout(() => void runSearch(), 220)
  const query = { ...route.query }
  if (value.trim()) query.q = value
  else delete query.q
  void router.replace({ query })
})

// Ctrl+K et « / » : gérés par la recherche du header (AppHeaderSearch).
onMounted(() => {
  if (searchActive.value) void runSearch()
})

function clearSearch() {
  searchQuery.value = ''
  headerSearch.value?.focus()
}

/** Lettres sans accent, une par caractère : les positions restent alignées. */
function plainChar(char: string) {
  const base = char.normalize('NFD').replace(/[̀-ͯ]/g, '')
  return base.length === 1 ? base.toLowerCase() : char.toLowerCase()
}

const searchWords = computed(() =>
  searchQuery.value
    .replace(/\b(type|ext|format):\S+/gi, ' ')
    .replace(/"/g, ' ')
    .split(/\s+/)
    .map((word) =>
      [...word]
        .map(plainChar)
        .join('')
        .replace(/[^a-z0-9]/g, ''),
    )
    .filter((word) => word.length >= 2),
)

/** Morceaux d'un texte, les mots cherchés marqués (sans tenir compte des accents). */
function highlight(text: string, found: string[] = []): { text: string; hit: boolean }[] {
  const words = [
    ...new Set([...searchWords.value, ...found.filter((word) => word.length >= 2)]),
  ]
  if (!words.length) return [{ text, hit: false }]
  const chars = [...text]
  const plain = chars.map(plainChar).join('')
  if (plain.length !== chars.length) return [{ text, hit: false }]
  const marks = new Array<boolean>(chars.length).fill(false)
  for (const word of words) {
    let index = plain.indexOf(word)
    while (index !== -1) {
      for (let i = index; i < index + word.length; i++) marks[i] = true
      index = plain.indexOf(word, index + word.length)
    }
  }
  const parts: { text: string; hit: boolean }[] = []
  chars.forEach((char, i) => {
    const last = parts[parts.length - 1]
    if (last && last.hit === marks[i]) last.text += char
    else parts.push({ text: char, hit: marks[i] ?? false })
  })
  return parts
}

function openResult(result: SearchResult) {
  if (result.kind === 'folder') {
    searchQuery.value = ''
    openFolder(result.id)
  } else if (result.document) {
    const found = searchResults.value.flatMap((item) =>
      item.document ? [item.document] : [],
    )
    openFile(result.document, found)
  }
}

function showInFolder(result: SearchResult) {
  searchQuery.value = ''
  openFolder(result.folder_id)
}

// --- Envoi de fichiers ---

const uploadInput = ref<HTMLInputElement | null>(null)
/** Dossier qui reçoit le prochain envoi (par défaut : le dossier ouvert). */
const uploadFolderId = ref<number | null>(null)
const replaceInput = ref<HTMLInputElement | null>(null)
const uploading = ref(0)
const dragDepth = ref(0)
const dropActive = computed(
  () => dragDepth.value > 0 && canEditHere.value && !searchActive.value,
)

function pickFiles(folderId: number | null = currentFolderId.value) {
  uploadFolderId.value = folderId
  uploadInput.value?.click()
}

async function onPicked(event: Event) {
  const input = event.target as HTMLInputElement
  const files = [...(input.files ?? [])]
  input.value = ''
  await uploadFiles(files, uploadFolderId.value)
}

async function uploadFiles(
  files: File[],
  folderId: number | null = currentFolderId.value,
) {
  if (!files.length || !canEditIn(folderId)) return
  const tooBig = files.filter((file) => file.size > maxUploadBytes.value)
  for (const file of tooBig) {
    toast.error(
      `« ${file.name} » est trop lourd : ${formatSize(maxUploadBytes.value)} au plus.`,
    )
  }
  const accepted = files.filter((file) => file.size <= maxUploadBytes.value)
  // Par paquets de 10 : une seule requête énorme échouerait en bloc.
  for (let i = 0; i < accepted.length; i += 10) {
    const batch = accepted.slice(i, i + 10)
    const form = new FormData()
    for (const file of batch) form.append('files', file, file.name)
    if (folderId !== null) form.append('folder_id', String(folderId))
    uploading.value += batch.length
    try {
      const created = await $fetch<DocFile[]>('/api/documents/files', {
        method: 'POST',
        body: form,
        credentials: 'include',
      })
      documents.value = [...documents.value, ...created]
      toast.success(
        created.length > 1
          ? `${created.length} fichiers ajoutés.`
          : `« ${created[0]?.name} » ajouté.`,
      )
    } catch (cause) {
      toast.error(messageFromError(cause, 'Envoi impossible.'))
    } finally {
      uploading.value -= batch.length
    }
  }
}

function hasFiles(event: DragEvent) {
  return Boolean(event.dataTransfer?.types.includes('Files'))
}
function onDragEnter(event: DragEvent) {
  if (!hasFiles(event)) return
  dragDepth.value += 1
}
function onDragLeave(event: DragEvent) {
  if (!hasFiles(event)) return
  dragDepth.value = Math.max(0, dragDepth.value - 1)
}
function onDragOver(event: DragEvent) {
  if (hasFiles(event) && canEditHere.value) event.preventDefault()
}
async function onDrop(event: DragEvent) {
  if (!hasFiles(event)) return
  event.preventDefault()
  dragDepth.value = 0
  if (!canEditHere.value || searchActive.value) return
  await uploadDropped(event, currentFolderId.value)
}

// --- Dossiers glissés depuis le bureau ---
// Un dossier déposé arrive dans dataTransfer.files comme un faux fichier
// illisible, qui ferait échouer tout l'envoi. On passe par les entrées du
// glisser-déposer : chaque dossier est recréé ici, avec son contenu.

/** Fichiers et dossiers déposés. À lire avant tout `await` : le navigateur
 *  vide dataTransfer dès que l'événement est fini. */
function droppedEntries(event: DragEvent) {
  const files: File[] = []
  const directories: FileSystemDirectoryEntry[] = []
  const items = [...(event.dataTransfer?.items ?? [])].filter(
    (item) => item.kind === 'file',
  )
  const entries = items.map((item) => item.webkitGetAsEntry?.() ?? null)
  if (!entries.some((entry) => entry?.isDirectory)) {
    // Pas de dossier (ou navigateur sans entrées) : les fichiers tels quels.
    files.push(...(event.dataTransfer?.files ?? []))
    return { files, directories }
  }
  entries.forEach((entry, index) => {
    if (entry?.isDirectory) directories.push(entry as FileSystemDirectoryEntry)
    else {
      const file = items[index]!.getAsFile()
      if (file) files.push(file)
    }
  })
  return { files, directories }
}

function readDirectory(directory: FileSystemDirectoryEntry): Promise<FileSystemEntry[]> {
  const reader = directory.createReader()
  const all: FileSystemEntry[] = []
  // readEntries rend les entrées par paquets (100 dans Chrome) : jusqu'au vide.
  return new Promise((resolve, reject) => {
    const next = () =>
      reader.readEntries((batch) => {
        if (!batch.length) return resolve(all)
        all.push(...batch)
        next()
      }, reject)
    next()
  })
}

function entryFile(entry: FileSystemFileEntry): Promise<File> {
  return new Promise((resolve, reject) => entry.file(resolve, reject))
}

/** Dossier du même nom déjà là (on le complète), sinon créé. */
async function folderFor(name: string, parentId: number | null): Promise<DocFolder> {
  const existing = folders.value.find(
    (folder) =>
      folder.parent_id === parentId && folder.name.toLowerCase() === name.toLowerCase(),
  )
  if (existing) return existing
  const folder = await $fetch<DocFolder>('/api/documents/folders', {
    method: 'POST',
    body: { name, parent_id: parentId },
    credentials: 'include',
  })
  folders.value = [...folders.value, folder]
  return folder
}

async function uploadDirectory(
  directory: FileSystemDirectoryEntry,
  parentId: number | null,
) {
  const folder = await folderFor(directory.name, parentId)
  const entries = await readDirectory(directory)
  const files = await Promise.all(
    entries
      .filter((entry) => entry.isFile)
      .map((entry) => entryFile(entry as FileSystemFileEntry)),
  )
  await uploadFiles(files, folder.id)
  for (const entry of entries) {
    if (entry.isDirectory)
      await uploadDirectory(entry as FileSystemDirectoryEntry, folder.id)
  }
}

async function uploadDropped(event: DragEvent, folderId: number | null) {
  const { files, directories } = droppedEntries(event)
  await uploadFiles(files, folderId)
  for (const directory of directories) {
    try {
      await uploadDirectory(directory, folderId)
    } catch (cause) {
      toast.error(messageFromError(cause, `Dossier « ${directory.name} » non envoyé.`))
    }
  }
}

const replacing = ref<DocFile | null>(null)
function pickReplacement(file: DocFile) {
  replacing.value = file
  replaceInput.value?.click()
}
async function onReplacementPicked(event: Event) {
  const input = event.target as HTMLInputElement
  const picked = input.files?.[0]
  input.value = ''
  const target = replacing.value
  replacing.value = null
  if (!picked || !target) return
  if (picked.size > maxUploadBytes.value) {
    toast.error(`Fichier trop lourd : ${formatSize(maxUploadBytes.value)} au plus.`)
    return
  }
  const form = new FormData()
  form.append('file', picked, picked.name)
  uploading.value += 1
  try {
    const updated = await $fetch<DocFile>(`/api/documents/files/${target.id}/content`, {
      method: 'PUT',
      body: form,
      credentials: 'include',
    })
    documents.value = documents.value.map((file) =>
      file.id === updated.id ? updated : file,
    )
    toast.success(`« ${updated.name} » remplacé par la nouvelle version.`)
  } catch (cause) {
    toast.error(messageFromError(cause, 'Remplacement impossible.'))
  } finally {
    uploading.value -= 1
  }
}

// --- Nom : nouveau dossier, renommer ---

const nameVisible = ref(false)
const nameInput = ref<HTMLInputElement | null>(null)
const nameTarget = ref<Item | null>(null)
const nameValue = ref('')
/** Dossier parent d'un nouveau dossier. */
const newFolderParentId = ref<number | null>(null)
const nameError = ref('')
const savingName = ref(false)

function openNewFolder(parentId: number | null = currentFolderId.value) {
  newFolderParentId.value = parentId
  nameTarget.value = null
  nameValue.value = ''
  nameError.value = ''
  nameVisible.value = true
  nextTick(() => nameInput.value?.focus())
}

function openRename(item: Item) {
  nameTarget.value = item
  nameValue.value = item.kind === 'folder' ? item.folder.name : item.file.name
  nameError.value = ''
  nameVisible.value = true
  nextTick(() => {
    const input = nameInput.value
    if (!input) return
    input.focus()
    // Fichier : le nom sélectionné sans l'extension (« M. Dupont » n'en a pas).
    const ext = item.kind === 'file' ? item.file.extension : ''
    const end = ext ? input.value.length - ext.length - 1 : input.value.length
    input.setSelectionRange(0, end > 0 ? end : input.value.length)
  })
}

function closeNameDialog() {
  if (savingName.value) return
  nameVisible.value = false
}

const nameTitle = computed(() =>
  !nameTarget.value
    ? 'Nouveau dossier'
    : nameTarget.value.kind === 'folder'
      ? 'Renommer le dossier'
      : 'Renommer le fichier',
)
const nameMessage = computed(() => {
  if (nameTarget.value) return `« ${itemName(nameTarget.value)} »`
  const parent =
    newFolderParentId.value === null
      ? 'Documents'
      : (folderById.value.get(newFolderParentId.value)?.name ?? 'Documents')
  return `Dans « ${parent} ».`
})

async function saveName() {
  const name = nameValue.value.trim()
  if (!name) {
    nameError.value = 'Le nom est vide.'
    return
  }
  savingName.value = true
  nameError.value = ''
  try {
    const target = nameTarget.value
    if (!target) {
      const folder = await $fetch<DocFolder>('/api/documents/folders', {
        method: 'POST',
        body: { name, parent_id: newFolderParentId.value },
        credentials: 'include',
      })
      folders.value = [...folders.value, folder]
      toast.success(`Dossier « ${folder.name} » créé.`)
    } else if (target.kind === 'folder') {
      const folder = await $fetch<DocFolder>(
        `/api/documents/folders/${target.folder.id}`,
        {
          method: 'PATCH',
          body: { name },
          credentials: 'include',
        },
      )
      folders.value = folders.value.map((item) => (item.id === folder.id ? folder : item))
    } else {
      const file = await $fetch<DocFile>(`/api/documents/files/${target.file.id}`, {
        method: 'PATCH',
        body: { name },
        credentials: 'include',
      })
      documents.value = documents.value.map((item) => (item.id === file.id ? file : item))
    }
    nameVisible.value = false
    if (searchActive.value) void runSearch()
  } catch (cause) {
    nameError.value = messageFromError(cause, 'Enregistrement impossible.')
  } finally {
    savingName.value = false
  }
}

// --- Accès par grade, rôle ou pôle (dossiers) ---

type AccessKind = 'grades' | 'roles' | 'poles'

interface AccessOption {
  id: number
  name: string
  /** Pastille (grades). */
  color?: string
  /** Emoji affiché devant le nom (pôles). */
  emoji?: string | null
}

interface AccessSection {
  kind: AccessKind
  label: string
  singular: string
  plural: string
  options: AccessOption[]
}

const ACCESS_KINDS: AccessKind[] = ['grades', 'roles', 'poles']
const ACCESS_FIELDS = {
  grades: 'grade_ids',
  roles: 'role_ids',
  poles: 'pole_ids',
} as const

const grades = ref<DocGrade[]>([])
const roles = ref<DocRole[]>([])
const poles = ref<DocPole[]>([])
const accessVisible = ref(false)
const accessFolder = ref<DocFolder | null>(null)
const accessIds = reactive<Record<AccessKind, number[]>>({
  grades: [],
  roles: [],
  poles: [],
})
const accessError = ref('')
const savingAccess = ref(false)
/** Ceux qui voient le dossier peuvent en modifier le contenu. */
const accessMembersCanEdit = ref(false)

const accessSections = computed<AccessSection[]>(() => [
  {
    kind: 'grades',
    label: 'Grades',
    singular: 'grade',
    plural: 'grades',
    options: grades.value.map((grade) => ({
      id: grade.id,
      name: grade.name,
      color: grade.color,
    })),
  },
  {
    kind: 'roles',
    label: 'Rôles',
    singular: 'rôle',
    plural: 'rôles',
    options: roles.value.map((role) => ({ id: role.id, name: role.name })),
  },
  {
    kind: 'poles',
    label: 'Pôles',
    singular: 'pôle',
    plural: 'pôles',
    options: poles.value.map((pole) => ({
      id: pole.id,
      name: pole.name,
      emoji: pole.emoji,
    })),
  },
])

function optionLabel(option: AccessOption) {
  return option.emoji ? `${option.emoji} ${option.name}` : option.name
}

function folderAccessIds(folder: DocFolder, kind: AccessKind): number[] {
  return folder[ACCESS_FIELDS[kind]] ?? []
}

function isRestricted(folder: DocFolder) {
  return ACCESS_KINDS.some((kind) => folderAccessIds(folder, kind).length > 0)
}

/** Dossier restreint (lui-même ou un de ses parents). */
function restrictedBy(folderId: number | null): DocFolder | null {
  const seen = new Set<number>()
  let current = folderId === null ? undefined : folderById.value.get(folderId)
  while (current && !seen.has(current.id)) {
    if (isRestricted(current)) return current
    seen.add(current.id)
    current =
      current.parent_id === null ? undefined : folderById.value.get(current.parent_id)
  }
  return null
}

/** « Grades : A, B · Rôles : C · Pôles : 🩺 D » (seulement les listes remplies). */
function accessNames(folder: DocFolder) {
  return accessSections.value
    .map((section) => {
      const ids = folderAccessIds(folder, section.kind)
      if (!ids.length) return ''
      const names = ids
        .map((id) => section.options.find((option) => option.id === id))
        .filter((option): option is AccessOption => Boolean(option))
        .map(optionLabel)
        .join(', ')
      return `${section.label} : ${names || `${ids.length} ${ids.length > 1 ? section.plural : section.singular}`}`
    })
    .filter(Boolean)
    .join(' · ')
}

function lockTitle(folder: DocFolder) {
  const source = restrictedBy(folder.id)
  if (!source) return ''
  const names = accessNames(source) || 'certains comptes'
  return source.id === folder.id
    ? `Réservé à : ${names}`
    : `Réservé à : ${names} (hérité de « ${source.name} »)`
}

/** « 2 grades, 1 rôle et 1 pôle » : ce qui est coché dans la fenêtre. */
const accessSummary = computed(() => {
  const parts = accessSections.value
    .filter((section) => accessIds[section.kind].length)
    .map((section) => {
      const count = accessIds[section.kind].length
      return `${count} ${count > 1 ? section.plural : section.singular}`
    })
  if (!parts.length) return ''
  return parts.length > 1
    ? `${parts.slice(0, -1).join(', ')} et ${parts[parts.length - 1]}`
    : parts[0]
})
const accessEmpty = computed(() => ACCESS_KINDS.every((kind) => !accessIds[kind].length))

const accessSelects: Partial<Record<AccessKind, HTMLElement | null>> = {}
let accessSearchInput: HTMLInputElement | null = null
const openAccessSelect = ref<AccessKind | null>(null)
const accessSearch = ref('')

function selectedOptions(section: AccessSection) {
  return section.options.filter((option) => accessIds[section.kind].includes(option.id))
}

function filteredOptions(section: AccessSection) {
  const query = accessSearch.value.trim().toLocaleLowerCase('fr')
  return query
    ? section.options.filter((option) =>
        option.name.toLocaleLowerCase('fr').includes(query),
      )
    : section.options
}

function openSelect(kind: AccessKind) {
  openAccessSelect.value = kind
  accessSearch.value = ''
  nextTick(() => accessSearchInput?.focus())
}

function setAccessSearchInput(el: unknown) {
  accessSearchInput = el as HTMLInputElement | null
}

function setAccessSelect(kind: AccessKind, el: unknown) {
  accessSelects[kind] = el as HTMLElement | null
}

function toggleSelect(kind: AccessKind) {
  if (openAccessSelect.value === kind) openAccessSelect.value = null
  else openSelect(kind)
}

function toggleAccess(kind: AccessKind, id: number) {
  accessIds[kind] = accessIds[kind].includes(id)
    ? accessIds[kind].filter((item) => item !== id)
    : [...accessIds[kind], id]
}

function clearAccess() {
  for (const kind of ACCESS_KINDS) accessIds[kind] = []
}

/** Clic hors de la liste ouverte : elle se referme. */
function onAccessSelectOutside(event: PointerEvent) {
  const kind = openAccessSelect.value
  if (kind && !accessSelects[kind]?.contains(event.target as Node)) {
    openAccessSelect.value = null
  }
}
onMounted(() => document.addEventListener('pointerdown', onAccessSelectOutside, true))
onBeforeUnmount(() =>
  document.removeEventListener('pointerdown', onAccessSelectOutside, true),
)

function openAccess(folder: DocFolder) {
  accessFolder.value = folder
  for (const kind of ACCESS_KINDS) accessIds[kind] = [...folderAccessIds(folder, kind)]
  accessMembersCanEdit.value = folder.members_can_edit
  accessError.value = ''
  openAccessSelect.value = null
  accessVisible.value = true
}

function closeAccessDialog() {
  if (savingAccess.value) return
  openAccessSelect.value = null
  accessVisible.value = false
}

async function saveAccess() {
  const folder = accessFolder.value
  if (!folder) return
  savingAccess.value = true
  accessError.value = ''
  try {
    const saved = await $fetch<DocFolder>(`/api/documents/folders/${folder.id}`, {
      method: 'PATCH',
      body: {
        grade_ids: accessIds.grades,
        role_ids: accessIds.roles,
        pole_ids: accessIds.poles,
        members_can_edit: accessMembersCanEdit.value,
      },
      credentials: 'include',
    })
    folders.value = folders.value.map((item) => (item.id === saved.id ? saved : item))
    toast.success(
      isRestricted(saved)
        ? `« ${saved.name} » est réservé à : ${accessNames(saved)}.`
        : `« ${saved.name} » est ouvert à tous.`,
    )
    accessVisible.value = false
  } catch (cause) {
    accessError.value = messageFromError(cause, 'Enregistrement impossible.')
  } finally {
    savingAccess.value = false
  }
}

// --- Déplacer ---

const moveVisible = ref(false)
/** Éléments à déplacer : un seul, ou la sélection. */
const moveTargets = ref<Item[]>([])
const moveDestination = ref<number | null>(null)
const moveError = ref('')
const moving = ref(false)

/** Un dossier et tous ses sous-dossiers. */
function descendantIds(folderId: number): Set<number> {
  const found = new Set<number>()
  const stack = [folderId]
  while (stack.length) {
    const id = stack.pop()!
    if (found.has(id)) continue
    found.add(id)
    for (const child of childrenOf.value.get(id) ?? []) stack.push(child.id)
  }
  return found
}

/** Destinations possibles : tous les dossiers, sauf les dossiers déplacés et leurs sous-dossiers. */
const moveOptions = computed(() => {
  const excluded = new Set<number>()
  for (const target of moveTargets.value) {
    if (target.kind === 'folder')
      for (const id of descendantIds(target.folder.id)) excluded.add(id)
  }
  const options: { id: number | null; label: string; depth: number }[] = [
    { id: null, label: 'Documents (racine)', depth: 0 },
  ]
  const walk = (parentId: number | null, depth: number) => {
    for (const folder of childrenOf.value.get(parentId) ?? []) {
      if (excluded.has(folder.id)) continue
      options.push({ id: folder.id, label: folder.name, depth })
      walk(folder.id, depth + 1)
    }
  }
  walk(null, 1)
  return options
})

function openMove(target: Item | Item[]) {
  const items = Array.isArray(target) ? target : [target]
  if (!items.length) return
  moveTargets.value = items
  const parents = new Set(items.map(parentOf))
  const start = parents.size === 1 ? parentOf(items[0]!) : null
  moveDestination.value = canEditIn(start)
    ? start
    : (moveOptions.value.find((option) => canEditIn(option.id))?.id ?? null)
  moveError.value = ''
  moveVisible.value = true
}

const moveTitle = computed(() => {
  const items = moveTargets.value
  return items.length === 1
    ? `Déplacer « ${itemName(items[0]!)} »`
    : `Déplacer ${items.length} éléments`
})

function closeMoveDialog() {
  if (moving.value) return
  moveVisible.value = false
}

/** Range un fichier ou un dossier dans `destination` (null : la racine). */
async function moveItem(target: Item, destination: number | null) {
  if (target.kind === 'folder') {
    const folder = await $fetch<DocFolder>(`/api/documents/folders/${target.folder.id}`, {
      method: 'PATCH',
      body: { parent_id: destination },
      credentials: 'include',
    })
    folders.value = folders.value.map((item) => (item.id === folder.id ? folder : item))
  } else {
    const file = await $fetch<DocFile>(`/api/documents/files/${target.file.id}`, {
      method: 'PATCH',
      body: { folder_id: destination },
      credentials: 'include',
    })
    documents.value = documents.value.map((item) => (item.id === file.id ? file : item))
  }
  if (searchActive.value) void runSearch()
}

/** Plusieurs éléments d'un coup (tout ou rien côté serveur). */
async function moveItems(items: Item[], destination: number | null) {
  if (items.length === 1) {
    await moveItem(items[0]!, destination)
    return
  }
  const result = await $fetch<{ folders: DocFolder[]; documents: DocFile[] }>(
    '/api/documents/bulk/move',
    {
      method: 'POST',
      body: {
        folder_ids: items.flatMap((item) =>
          item.kind === 'folder' ? [item.folder.id] : [],
        ),
        document_ids: items.flatMap((item) =>
          item.kind === 'file' ? [item.file.id] : [],
        ),
        destination_id: destination,
      },
      credentials: 'include',
    },
  )
  const movedFolders = new Map(result.folders.map((folder) => [folder.id, folder]))
  const movedFiles = new Map(result.documents.map((file) => [file.id, file]))
  folders.value = folders.value.map((folder) => movedFolders.get(folder.id) ?? folder)
  documents.value = documents.value.map((file) => movedFiles.get(file.id) ?? file)
  if (searchActive.value) void runSearch()
}

function movedMessage(items: Item[], destination: number | null) {
  const place =
    destination === null ? 'Documents' : folderById.value.get(destination)?.name
  return items.length === 1
    ? `« ${itemName(items[0]!)} » déplacé dans « ${place} ».`
    : `${items.length} éléments déplacés dans « ${place} ».`
}

async function saveMove() {
  const targets = moveTargets.value
  if (!targets.length) return
  moving.value = true
  moveError.value = ''
  try {
    await moveItems(targets, moveDestination.value)
    moveVisible.value = false
    toast.success(movedMessage(targets, moveDestination.value))
    if (targets.length > 1) clearSelection()
  } catch (cause) {
    moveError.value = messageFromError(cause, 'Déplacement impossible.')
  } finally {
    moving.value = false
  }
}

// --- Glisser-déposer : ranger dans un dossier ---
// Fichiers et dossiers se glissent sur un dossier (liste, icônes, colonnes,
// arborescence, chemin) pour y être déplacés. Des fichiers venus de
// l'ordinateur, lâchés sur un dossier, y sont envoyés.

const DRAG_TYPE = 'application/x-bces-document'
/** Éléments glissés : celui saisi, ou toute la sélection s'il en fait partie. */
const dragItems = ref<Item[]>([])
/** Dossier survolé qui accepte le dépôt (null : racine ; undefined : aucun). */
const dropTargetId = ref<number | null | undefined>(undefined)
let springTimer: ReturnType<typeof setTimeout> | null = null

function parentOf(item: Item) {
  return item.kind === 'folder' ? item.folder.parent_id : item.file.folder_id
}

function isDragged(item: Item) {
  const key = itemKey(item)
  return dragItems.value.some((dragged) => itemKey(dragged) === key)
}

/** Étiquette « 3 éléments » sous le pointeur pendant un glissé groupé. */
function setGroupDragImage(event: DragEvent, count: number) {
  const badge = document.createElement('div')
  badge.textContent = `${count} éléments`
  Object.assign(badge.style, {
    position: 'fixed',
    top: '-100px',
    left: '-100px',
    padding: '6px 12px',
    borderRadius: '999px',
    background: '#16a34a',
    color: '#fff',
    font: '600 12px system-ui, sans-serif',
    whiteSpace: 'nowrap',
  })
  document.body.append(badge)
  event.dataTransfer?.setDragImage(badge, -12, -12)
  setTimeout(() => badge.remove(), 0)
}

function onItemDragStart(event: DragEvent, item: Item) {
  if (!canEditItem(item) || !event.dataTransfer) {
    event.preventDefault()
    return
  }
  closeMenu()
  const group =
    isSelected(item) && selectionCount.value > 1 && selectedItems.value.every(canEditItem)
  if (!group && selectionCount.value && !isSelected(item)) clearSelection()
  const items = group ? selectedItems.value : [item]
  dragItems.value = items
  event.dataTransfer.effectAllowed = 'move'
  event.dataTransfer.setData(DRAG_TYPE, items.map(itemKey).join(','))
  event.dataTransfer.setData('text/plain', items.map(itemName).join('\n'))
  if (group) setGroupDragImage(event, items.length)
}

function onItemDragEnd() {
  dragItems.value = []
  clearDropTarget()
}

function clearDropTarget() {
  dropTargetId.value = undefined
  if (springTimer) clearTimeout(springTimer)
  springTimer = null
}

/** « move » : élément de la page ; « upload » : fichiers de l'ordinateur. */
function dropKind(event: DragEvent, folderId: number | null): 'move' | 'upload' | null {
  if (!canEditIn(folderId)) return null
  const items = dragItems.value
  if (items.length) {
    if (items.every((item) => parentOf(item) === folderId)) return null // Déjà rangés là.
    const intoItself = items.some(
      (item) =>
        item.kind === 'folder' &&
        folderId !== null &&
        descendantIds(item.folder.id).has(folderId),
    )
    return intoItself ? null : 'move' // Un dossier ne va pas dans lui-même.
  }
  return hasFiles(event) ? 'upload' : null
}

function onTargetOver(event: DragEvent, folderId: number | null) {
  const kind = dropKind(event, folderId)
  if (!kind) return // Le parent (colonne, panneau) peut accepter à sa place.
  event.preventDefault()
  event.stopPropagation()
  if (event.dataTransfer)
    event.dataTransfer.dropEffect = kind === 'move' ? 'move' : 'copy'
  if (dropTargetId.value === folderId) return
  clearDropTarget()
  dropTargetId.value = folderId
  // Arborescence : un dossier replié survolé un instant se déplie.
  if (
    folderId !== null &&
    childrenOf.value.has(folderId) &&
    !expanded.value.has(folderId)
  ) {
    springTimer = setTimeout(() => {
      if (dropTargetId.value === folderId)
        expanded.value = new Set([...expanded.value, folderId])
    }, 700)
  }
}

function onTargetLeave(event: DragEvent, folderId: number | null) {
  const into = event.relatedTarget as Node | null
  if (into && (event.currentTarget as HTMLElement).contains(into)) return
  if (dropTargetId.value === folderId) clearDropTarget()
}

async function onTargetDrop(event: DragEvent, folderId: number | null) {
  const kind = dropKind(event, folderId)
  if (!kind) return
  event.preventDefault()
  event.stopPropagation()
  clearDropTarget()
  dragDepth.value = 0
  if (kind === 'upload') {
    await uploadDropped(event, folderId)
    return
  }
  const items = dragItems.value
  dragItems.value = []
  if (!items.length) return
  try {
    await moveItems(items, folderId)
    toast.success(movedMessage(items, folderId))
    if (items.length > 1) clearSelection()
  } catch (cause) {
    toast.error(messageFromError(cause, 'Déplacement impossible.'))
  }
}

// --- Supprimer ---

const deleteVisible = ref(false)
/** Éléments à supprimer : un seul, ou la sélection. */
const deleteTargets = ref<Item[]>([])
const deleteTarget = computed(() =>
  deleteTargets.value.length === 1 ? deleteTargets.value[0]! : null,
)
const deleteBusy = ref(false)

const deleteTitle = computed(() => {
  const count = deleteTargets.value.length
  if (count > 1) return `Supprimer ${count} éléments ?`
  const target = deleteTarget.value
  if (!target) return 'Supprimer ?'
  return target.kind === 'folder'
    ? `Supprimer le dossier « ${target.folder.name} » ?`
    : `Supprimer « ${target.file.name} » ?`
})

/** Contenu total : fichiers (sous-dossiers compris) et dossiers. */
function deleteSummary(items: Item[]) {
  let files = 0
  let subfolders = 0
  for (const item of items) {
    if (item.kind === 'file') files += 1
    else {
      files += deepFileCount(item.folder.id)
      subfolders += descendantIds(item.folder.id).size
    }
  }
  return { files, subfolders }
}

const deleteMessage = computed(() => {
  if (deleteTargets.value.length > 1) {
    const { files, subfolders } = deleteSummary(deleteTargets.value)
    const parts = []
    if (files) parts.push(`${files} fichier${files > 1 ? 's' : ''}`)
    if (subfolders) parts.push(`${subfolders} dossier${subfolders > 1 ? 's' : ''}`)
    return `Tout est supprimé définitivement : ${parts.join(' et ')}, contenu des dossiers compris.`
  }
  const target = deleteTarget.value
  if (!target) return ''
  if (target.kind === 'file') return 'Le fichier est supprimé définitivement.'
  const count = deepFileCount(target.folder.id)
  const subfolders =
    folders.value.filter((folder) =>
      ancestors(folder.id).some((ancestor) => ancestor.id === target.folder.id),
    ).length - 1
  const parts = []
  if (count) parts.push(`${count} fichier${count > 1 ? 's' : ''}`)
  if (subfolders > 0) parts.push(`${subfolders} sous-dossier${subfolders > 1 ? 's' : ''}`)
  return parts.length
    ? `Tout son contenu est supprimé définitivement : ${parts.join(' et ')}.`
    : 'Le dossier est vide.'
})

function askDelete(target: Item | Item[]) {
  const items = Array.isArray(target) ? target : [target]
  if (!items.length) return
  deleteTargets.value = items
  deleteVisible.value = true
}

async function confirmDelete() {
  const targets = deleteTargets.value
  const target = deleteTarget.value
  if (!targets.length) return
  deleteBusy.value = true
  try {
    if (targets.length > 1) {
      // Dossier ouvert supprimé avec la sélection : on remonte à leur parent.
      const removed = new Set(
        targets.flatMap((item) =>
          item.kind === 'folder' ? [...descendantIds(item.folder.id)] : [],
        ),
      )
      const result = await $fetch<{ message: string }>('/api/documents/bulk/delete', {
        method: 'POST',
        body: {
          folder_ids: targets.flatMap((item) =>
            item.kind === 'folder' ? [item.folder.id] : [],
          ),
          document_ids: targets.flatMap((item) =>
            item.kind === 'file' ? [item.file.id] : [],
          ),
        },
        credentials: 'include',
      })
      toast.success(result.message)
      clearSelection()
      if (currentFolderId.value !== null && removed.has(currentFolderId.value)) {
        openFolder(parentOf(targets[0]!))
      }
    } else if (!target) {
      return
    } else if (target.kind === 'folder') {
      const result = await $fetch<{ message: string }>(
        `/api/documents/folders/${target.folder.id}`,
        {
          method: 'DELETE',
          credentials: 'include',
        },
      )
      toast.success(result.message)
      if (
        currentFolderId.value !== null &&
        ancestors(currentFolderId.value).some((folder) => folder.id === target.folder.id)
      ) {
        openFolder(target.folder.parent_id)
      }
    } else {
      await $fetch(`/api/documents/files/${target.file.id}`, {
        method: 'DELETE',
        credentials: 'include',
      })
      toast.success(`« ${target.file.name} » supprimé.`)
    }
    deleteVisible.value = false
    await load()
  } catch (cause) {
    toast.error(messageFromError(cause, 'Suppression impossible.'))
  } finally {
    deleteBusy.value = false
  }
}

function itemKey(item: Item) {
  return item.kind === 'folder' ? `folder-${item.folder.id}` : `file-${item.file.id}`
}

// --- Sélection multiple ---
// Ctrl (⌘ sur Mac) + clic ajoute ou retire, Maj + clic prend une plage, les
// cases à cocher font de même. Tant qu'une sélection existe (Liste, Icônes),
// un simple clic ajoute ou retire. Ctrl+A : tout le dossier ; Échap : vider ;
// Suppr : supprimer. La sélection reste dans un seul dossier à la fois.

const selectedKeys = ref(new Set<string>())
const selectionFolderId = ref<number | null>(null)
const selectionAnchor = ref<string | null>(null)

const itemByKey = computed(() => {
  const map = new Map<string, Item>()
  for (const folder of folders.value)
    map.set(`folder-${folder.id}`, { kind: 'folder', folder })
  for (const file of documents.value) map.set(`file-${file.id}`, { kind: 'file', file })
  return map
})

/** Éléments sélectionnés encore présents (un autre a pu en supprimer). */
const selectedItems = computed<Item[]>(() =>
  [...selectedKeys.value]
    .flatMap((key) => {
      const item = itemByKey.value.get(key)
      return item && parentOf(item) === selectionFolderId.value ? [item] : []
    })
    .sort(compareItems),
)
const selectionCount = computed(() => selectedItems.value.length)
const allSelected = computed(
  () =>
    selectionCount.value > 0 &&
    selectionCount.value === itemsIn(selectionFolderId.value).length,
)

function isSelected(item: Item) {
  return (
    selectedKeys.value.has(itemKey(item)) && parentOf(item) === selectionFolderId.value
  )
}

function clearSelection() {
  selectedKeys.value = new Set()
  selectionAnchor.value = null
}

function toggleSelected(item: Item) {
  const folderId = parentOf(item)
  const next =
    selectionFolderId.value === folderId ? new Set(selectedKeys.value) : new Set<string>()
  const key = itemKey(item)
  if (next.has(key)) next.delete(key)
  else next.add(key)
  selectedKeys.value = next
  selectionFolderId.value = folderId
  selectionAnchor.value = key
}

/** Maj + clic : de l'élément de départ jusqu'à celui-ci, dans l'ordre affiché. */
function selectRange(item: Item) {
  const folderId = parentOf(item)
  const list = itemsIn(folderId)
  const keys = list.map(itemKey)
  const end = keys.indexOf(itemKey(item))
  const anchor =
    selectionFolderId.value === folderId && selectionAnchor.value
      ? keys.indexOf(selectionAnchor.value)
      : -1
  const start = anchor >= 0 ? anchor : end
  const [from, to] = start <= end ? [start, end] : [end, start]
  selectedKeys.value = new Set(keys.slice(from, to + 1))
  selectionFolderId.value = folderId
  if (anchor < 0) selectionAnchor.value = itemKey(item)
}

function selectAll(folderId: number | null = currentFolderId.value) {
  selectedKeys.value = new Set(itemsIn(folderId).map(itemKey))
  selectionFolderId.value = folderId
  selectionAnchor.value = null
}

/** Clic sur un élément (Liste, Icônes) : sélection, sinon ouverture. */
function onItemClick(event: MouseEvent | KeyboardEvent, item: Item) {
  if (event.shiftKey) selectRange(item)
  else if (event.ctrlKey || event.metaKey || selectionCount.value > 0)
    toggleSelected(item)
  else activate(item)
}

/** Clic en vue Colonnes : simple clic = naviguer, Ctrl et Maj = sélection. */
function onColumnClick(event: MouseEvent, columnId: number | null, item: Item) {
  if (event.shiftKey) selectRange(item)
  else if (event.ctrlKey || event.metaKey) toggleSelected(item)
  else {
    clearSelection()
    selectInColumn(columnId, item)
  }
}

watch(currentFolderId, () => {
  // Liste et Icônes : la sélection appartient au dossier quitté.
  if (viewMode.value !== 'columns') clearSelection()
})
watch(searchActive, clearSelection)
watch(viewMode, clearSelection)

function selectionIds(items: Item[]) {
  return {
    folders: items.flatMap((item) => (item.kind === 'folder' ? [item.folder.id] : [])),
    files: items.flatMap((item) => (item.kind === 'file' ? [item.file.id] : [])),
  }
}

/** Un fichier : tel quel ; plusieurs éléments ou un dossier : un ZIP. */
async function downloadItems(items: Item[]) {
  if (items.length === 1 && items[0]!.kind === 'file') {
    downloadFile(items[0]!.file)
    return
  }
  const { folders: folderIds, files } = selectionIds(items)
  const query = new URLSearchParams()
  for (const id of folderIds) query.append('folders', String(id))
  for (const id of files) query.append('files', String(id))
  // Vérifié d'abord (trop lourd, élément supprimé entre-temps…) : une erreur
  // s'affiche ici au lieu de remplacer la page par celle de l'API.
  try {
    await $fetch(`/api/documents/archive?${query}&check=true`, { credentials: 'include' })
  } catch (cause) {
    toast.error(messageFromError(cause, 'Téléchargement impossible.'))
    return
  }
  const link = document.createElement('a')
  link.href = `/api/documents/archive?${query}`
  link.download = ''
  document.body.append(link)
  link.click()
  link.remove()
  toast.success('Préparation du ZIP… le téléchargement démarre dans un instant.')
}

function anyDialogOpen() {
  return Boolean(document.querySelector('dialog[open]')) || deleteVisible.value
}

function onSelectionKeys(event: KeyboardEvent) {
  const target = event.target as HTMLElement | null
  const typing =
    target instanceof HTMLInputElement ||
    target instanceof HTMLTextAreaElement ||
    target?.isContentEditable
  if (typing || anyDialogOpen() || searchActive.value) return
  if (event.key.toLowerCase() === 'a' && (event.ctrlKey || event.metaKey)) {
    event.preventDefault()
    selectAll(
      viewMode.value === 'columns'
        ? (selectionFolderId.value ?? currentFolderId.value)
        : currentFolderId.value,
    )
  } else if (event.key === 'Escape' && selectionCount.value && !menu.value) {
    clearSelection()
  } else if (
    (event.key === 'Delete' || event.key === 'Backspace') &&
    selectionCount.value &&
    selectedItems.value.every(canEditItem)
  ) {
    event.preventDefault()
    askDelete(selectedItems.value)
  }
}
onMounted(() => window.addEventListener('keydown', onSelectionKeys))
onBeforeUnmount(() => window.removeEventListener('keydown', onSelectionKeys))

/** Un seul élément sélectionné (clic sur le fond d'une ligne). */
function selectOnly(item: Item) {
  selectedKeys.value = new Set([itemKey(item)])
  selectionFolderId.value = parentOf(item)
  selectionAnchor.value = itemKey(item)
}

// --- Sélection au lasso (Liste, Icônes, Colonnes) ---
// Clic maintenu sur le fond (hors nom de fichier, vignette ou bouton) puis
// glisser : un rectangle sélectionne ce qu'il touche, comme sur Mac et
// Windows. Ctrl, ⌘ ou Maj : ajoute à la sélection en cours. Le panneau (ou
// la colonne) défile tout seul quand le pointeur approche du bord. En vue
// Colonnes, le rectangle reste dans la colonne où il commence.

const LASSO_IGNORE =
  ".documents-row__name, .documents-tile, .documents-column__item, .documents-table__head, button, input, a, [role='button']"
const LASSO_EDGE = 36

const lassoBox = ref<{ left: number; top: number; width: number; height: number } | null>(
  null,
)
let lasso: {
  container: HTMLElement
  scroller: HTMLElement
  startX: number
  startY: number
  scrollTop: number
  scrollLeft: number
  x: number
  y: number
  base: Set<string>
  /** Dossier dont on sélectionne les éléments. */
  folderId: number | null
  active: boolean
  row: Item | null
  additive: boolean
  toggle: boolean
} | null = null
let lassoFrame = 0
/** Clic qui suit un lasso : ne vide pas la sélection qu'il vient de faire. */
let suppressBackgroundClick = false

function onLassoDown(
  event: PointerEvent,
  folderId: number | null = currentFolderId.value,
) {
  if (event.button !== 0 || event.pointerType === 'touch') return
  const target = event.target as HTMLElement
  if (target.closest(LASSO_IGNORE)) return
  const container = event.currentTarget as HTMLElement
  // Une colonne défile seule ; la Liste et les Icônes défilent avec le panneau.
  const scroller = container.classList.contains('documents-column')
    ? container
    : ((container.closest('.documents-panel') as HTMLElement | null) ?? container)
  const rowElement = target.closest<HTMLElement>('[data-item-key]')
  const additive = event.ctrlKey || event.metaKey || event.shiftKey
  lasso = {
    container,
    scroller,
    startX: event.clientX,
    startY: event.clientY,
    scrollTop: scroller.scrollTop,
    scrollLeft: scroller.scrollLeft,
    x: event.clientX,
    y: event.clientY,
    base:
      additive && selectionFolderId.value === folderId
        ? new Set(selectedKeys.value)
        : new Set(),
    folderId,
    active: false,
    row: rowElement
      ? (itemByKey.value.get(rowElement.dataset.itemKey ?? '') ?? null)
      : null,
    additive,
    toggle: event.ctrlKey || event.metaKey,
  }
  closeMenu()
  event.preventDefault() // Pas de sélection de texte pendant le glissé.
  window.addEventListener('pointermove', onLassoMove)
  window.addEventListener('pointerup', onLassoUp)
  window.addEventListener('pointercancel', onLassoUp)
}

function onLassoMove(event: PointerEvent) {
  if (!lasso) return
  lasso.x = event.clientX
  lasso.y = event.clientY
  if (!lasso.active) {
    if (Math.hypot(lasso.x - lasso.startX, lasso.y - lasso.startY) < 5) return
    lasso.active = true
    lassoFrame = requestAnimationFrame(lassoTick)
  }
  updateLasso()
}

/** Défilement automatique près des bords, puis mise à jour du rectangle. */
function lassoTick() {
  if (!lasso?.active) return
  const box = lasso.scroller.getBoundingClientRect()
  let step = 0
  if (lasso.y > box.bottom - LASSO_EDGE)
    step = Math.min(24, (lasso.y - (box.bottom - LASSO_EDGE)) / 2)
  else if (lasso.y < box.top + LASSO_EDGE)
    step = -Math.min(24, (box.top + LASSO_EDGE - lasso.y) / 2)
  if (step) {
    lasso.scroller.scrollTop += step
    updateLasso()
  }
  lassoFrame = requestAnimationFrame(lassoTick)
}

function updateLasso() {
  if (!lasso?.active) return
  const box = lasso.scroller.getBoundingClientRect()
  // Point de départ suivi pendant le défilement.
  const startX = lasso.startX - (lasso.scroller.scrollLeft - lasso.scrollLeft)
  const startY = lasso.startY - (lasso.scroller.scrollTop - lasso.scrollTop)
  const x = Math.min(Math.max(lasso.x, box.left), box.right)
  const y = Math.min(Math.max(lasso.y, box.top), box.bottom)
  const left = Math.min(startX, x)
  const right = Math.max(startX, x)
  const top = Math.min(startY, y)
  const bottom = Math.max(startY, y)
  const shownTop = Math.max(top, box.top)
  const shownBottom = Math.min(bottom, box.bottom)
  lassoBox.value = {
    left,
    top: shownTop,
    width: right - left,
    height: Math.max(0, shownBottom - shownTop),
  }
  const next = new Set(lasso.base)
  for (const element of lasso.container.querySelectorAll<HTMLElement>(
    '[data-item-key]',
  )) {
    const rect = element.getBoundingClientRect()
    const hit =
      rect.left < right && rect.right > left && rect.top < bottom && rect.bottom > top
    const key = element.dataset.itemKey!
    // Ctrl / ⌘ : inverse ce que le rectangle touche ; sinon ajoute.
    if (hit) {
      if (lasso.toggle && lasso.base.has(key)) next.delete(key)
      else next.add(key)
    }
  }
  selectedKeys.value = next
  selectionFolderId.value = lasso.folderId
}

function onLassoUp() {
  window.removeEventListener('pointermove', onLassoMove)
  window.removeEventListener('pointerup', onLassoUp)
  window.removeEventListener('pointercancel', onLassoUp)
  cancelAnimationFrame(lassoFrame)
  const state = lasso
  lasso = null
  lassoBox.value = null
  if (!state) return
  if (state.active) {
    suppressBackgroundClick = true
    setTimeout(() => (suppressBackgroundClick = false), 0)
  } else if (state.row) {
    // Simple clic sur le fond d'une ligne : la sélectionne (comme l'Explorateur).
    if (state.additive && !state.toggle) selectRange(state.row)
    else if (state.toggle) toggleSelected(state.row)
    else selectOnly(state.row)
  }
}

function onBackgroundClick() {
  if (!suppressBackgroundClick) clearSelection()
}

onBeforeUnmount(onLassoUp)
</script>

<template>
  <main
    class="documents-page"
    @dragenter="onDragEnter"
    @dragleave="onDragLeave"
    @dragover="onDragOver"
    @drop="onDrop"
  >
    <!-- Recherche, droits et actions dans le header commun : plus d'en-tête dans la page. -->
    <AppHeaderResources>
      <span
        v-if="!canManage && loaded"
        class="documents-header__chip"
        :class="{ 'is-readonly': !canEditHere }"
        :title="
          canEditHere
            ? 'Vous pouvez modifier le contenu de ce dossier.'
            : 'Seuls les gestionnaires et les membres des dossiers ouverts à la modification peuvent modifier.'
        "
        ><Icon :name="canEditHere ? 'lucide:pencil' : 'lucide:eye'" size="12" />{{
          canEditHere ? 'Modifiable' : 'Lecture seule'
        }}</span
      >
      <AppHeaderSearch
        ref="headerSearch"
        v-model="searchQuery"
        data-tour="documents-search"
        width="420px"
        :busy="searching"
        placeholder="Rechercher dans les noms et le contenu…"
        label="Rechercher un document"
      >
        <template #hint>
          <span data-tour="documents-search-hint"
            >Sans accents ni majuscules, fautes de frappe tolérées.
            <code>"expression exacte"</code> · <code>type:pdf</code></span
          >
        </template>
      </AppHeaderSearch>
      <div
        v-if="canEditHere"
        class="documents-header__actions"
        data-tour="documents-manage"
      >
        <button type="button" class="documents-header__button" @click="openNewFolder()">
          <Icon name="lucide:folder-plus" size="14" /> Nouveau dossier
        </button>
        <button
          type="button"
          class="documents-header__button is-primary"
          :disabled="uploading > 0"
          @click="pickFiles()"
        >
          <Icon
            :name="uploading ? 'lucide:loader-circle' : 'lucide:upload'"
            size="14"
            :class="{ 'documents-spin': uploading }"
          />
          {{ uploading ? `Envoi (${uploading})…` : 'Ajouter des fichiers' }}
        </button>
      </div>
    </AppHeaderResources>
    <!-- Les champs fichier restent dans la page (le header n'est rendu qu'au navigateur). -->
    <input ref="uploadInput" type="file" multiple hidden @change="onPicked" />
    <input ref="replaceInput" type="file" hidden @change="onReplacementPicked" />

    <p v-if="loadError" class="documents-error" role="alert">
      <Icon name="lucide:triangle-alert" size="15" /> {{ loadError }}
    </p>

    <div class="documents-body">
      <!-- Arborescence -->
      <nav class="documents-tree" data-tour="documents-tree" aria-label="Dossiers">
        <button
          type="button"
          class="documents-tree__row"
          :class="{
            'is-current': currentFolderId === null && !searchActive,
            'is-drop-target': dropTargetId === null,
          }"
          @dragover="onTargetOver($event, null)"
          @dragleave="onTargetLeave($event, null)"
          @drop="onTargetDrop($event, null)"
          @click="
            () => {
              searchQuery = ''
              openFolder(null)
            }
          "
        >
          <Icon name="lucide:house" size="14" />
          <span>Documents</span>
          <small>{{ documents.length }}</small>
        </button>
        <div
          v-for="row in treeRows"
          :key="row.folder.id"
          class="documents-tree__line"
          :style="{ '--depth': row.depth }"
        >
          <button
            v-if="row.hasChildren"
            type="button"
            class="documents-tree__toggle"
            :aria-label="expanded.has(row.folder.id) ? 'Replier' : 'Déplier'"
            :aria-expanded="expanded.has(row.folder.id)"
            @click="toggleExpanded(row.folder.id)"
          >
            <Icon
              :name="
                expanded.has(row.folder.id)
                  ? 'lucide:chevron-down'
                  : 'lucide:chevron-right'
              "
              size="13"
            />
          </button>
          <span v-else class="documents-tree__toggle" aria-hidden="true"></span>
          <button
            type="button"
            class="documents-tree__row"
            :class="{
              'is-current': currentFolderId === row.folder.id && !searchActive,
              'is-drop-target': dropTargetId === row.folder.id,
            }"
            @dragover="onTargetOver($event, row.folder.id)"
            @dragleave="onTargetLeave($event, row.folder.id)"
            @drop="onTargetDrop($event, row.folder.id)"
            @click="
              () => {
                searchQuery = ''
                openFolder(row.folder.id)
              }
            "
          >
            <Icon
              :name="
                currentFolderId === row.folder.id ? 'lucide:folder-open' : 'lucide:folder'
              "
              size="14"
            />
            <span>{{ row.folder.name }}</span>
            <Icon
              v-if="isRestricted(row.folder)"
              name="lucide:lock"
              size="11"
              class="documents-lock"
              :title="lockTitle(row.folder)"
            />
            <small>{{ deepFileCount(row.folder.id) }}</small>
          </button>
        </div>
      </nav>

      <!-- Résultats de recherche -->
      <section v-if="searchActive" class="documents-panel" aria-live="polite">
        <header class="documents-panel__head">
          <h2>
            {{
              searching && !searchResults.length
                ? 'Recherche…'
                : `${searchTotal} résultat${searchTotal > 1 ? 's' : ''}`
            }}
          </h2>
          <small v-if="searchTotal > searchResults.length"
            >{{ searchResults.length }} premiers affichés : précisez la recherche.</small
          >
        </header>
        <p v-if="!searching && !searchResults.length" class="documents-empty">
          <Icon name="lucide:file-search" size="28" />
          Aucun document ne correspond à « {{ searchQuery.trim() }} ».
        </p>
        <ul v-else class="documents-results">
          <li v-for="result in searchResults" :key="`${result.kind}-${result.id}`">
            <button type="button" class="documents-result" @click="openResult(result)">
              <span
                class="documents-icon"
                :data-tone="result.document ? fileTone(result.document) : 'folder'"
              >
                <Icon
                  :name="result.document ? fileIcon(result.document) : 'lucide:folder'"
                  size="18"
                />
              </span>
              <span class="documents-result__text">
                <strong>
                  <template
                    v-for="(part, index) in highlight(result.name, result.matched)"
                    :key="index"
                    ><mark v-if="part.hit">{{ part.text }}</mark
                    ><template v-else>{{ part.text }}</template></template
                  >
                </strong>
                <small class="documents-result__path">
                  <Icon name="lucide:folder" size="11" />
                  {{ ['Documents', ...result.path].join(' › ') }}
                  <template v-if="result.document">
                    · {{ formatSize(result.document.size) }} ·
                    {{ formatDate(result.document.updated_at) }}</template
                  >
                </small>
                <span v-if="result.snippet" class="documents-result__snippet">
                  <template
                    v-for="(part, index) in highlight(result.snippet, result.matched)"
                    :key="index"
                    ><mark v-if="part.hit">{{ part.text }}</mark
                    ><template v-else>{{ part.text }}</template></template
                  >
                </span>
              </span>
            </button>
            <span class="documents-actions">
              <button
                v-if="result.document"
                type="button"
                title="Télécharger"
                :aria-label="`Télécharger ${result.name}`"
                @click="downloadFile(result.document)"
              >
                <Icon name="lucide:download" size="14" />
              </button>
              <button
                type="button"
                title="Afficher dans son dossier"
                :aria-label="`Afficher ${result.name} dans son dossier`"
                @click="showInFolder(result)"
              >
                <Icon name="lucide:folder-input" size="14" />
              </button>
            </span>
          </li>
        </ul>
      </section>

      <!-- Dossier courant : vues Liste, Icônes, Colonnes (comme le Finder) -->
      <section
        v-else
        class="documents-panel"
        :class="{ 'is-drop': dropActive, 'is-columns': viewMode === 'columns' }"
      >
        <header class="documents-panel__head">
          <nav
            class="documents-breadcrumb"
            data-tour="documents-breadcrumb"
            aria-label="Chemin"
          >
            <button
              type="button"
              :class="{ 'is-drop-target': dropTargetId === null }"
              @click="openFolder(null)"
              @dragover="onTargetOver($event, null)"
              @dragleave="onTargetLeave($event, null)"
              @drop="onTargetDrop($event, null)"
            >
              Documents
            </button>
            <template v-for="folder in breadcrumb" :key="folder.id">
              <Icon name="lucide:chevron-right" size="12" />
              <button
                type="button"
                :class="{ 'is-drop-target': dropTargetId === folder.id }"
                @click="openFolder(folder.id)"
                @dragover="onTargetOver($event, folder.id)"
                @dragleave="onTargetLeave($event, folder.id)"
                @drop="onTargetDrop($event, folder.id)"
              >
                {{ folder.name }}
              </button>
            </template>
          </nav>
          <div
            class="documents-views"
            data-tour="documents-views"
            role="radiogroup"
            aria-label="Affichage"
          >
            <button
              v-for="option in VIEW_OPTIONS"
              :key="option.value"
              type="button"
              role="radio"
              :aria-checked="viewMode === option.value"
              :class="{ 'is-active': viewMode === option.value }"
              :title="option.label"
              :aria-label="option.label"
              @click="viewMode = option.value"
            >
              <Icon :name="option.icon" size="15" />
            </button>
          </div>
          <!-- Sélection multiple : actions groupées, par-dessus l'en-tête
               (rien ne bouge pendant un lasso) -->
          <div
            v-if="selectionCount"
            class="documents-selection"
            role="toolbar"
            aria-label="Actions sur la sélection"
          >
            <button
              type="button"
              class="documents-selection__clear"
              title="Désélectionner (Échap)"
              aria-label="Désélectionner"
              @click="clearSelection"
            >
              <Icon name="lucide:x" size="14" />
            </button>
            <strong>
              {{ selectionCount }} sélectionné{{ selectionCount > 1 ? 's' : '' }}
            </strong>
            <button
              v-if="!allSelected"
              type="button"
              class="documents-selection__link"
              @click="selectAll(selectionFolderId)"
            >
              Tout sélectionner
            </button>
            <span class="documents-selection__spacer"></span>
            <button
              type="button"
              class="documents-button"
              @click="downloadItems(selectedItems)"
            >
              <Icon name="lucide:download" size="14" />
              {{
                selectionCount === 1 && selectedItems[0]?.kind === 'file'
                  ? 'Télécharger'
                  : 'Télécharger (ZIP)'
              }}
            </button>
            <template v-if="selectedItems.every(canEditItem)">
              <button
                type="button"
                class="documents-button"
                @click="openMove(selectedItems)"
              >
                <Icon name="lucide:folder-input" size="14" /> Déplacer
              </button>
              <button
                type="button"
                class="documents-button documents-button--danger"
                @click="askDelete(selectedItems)"
              >
                <Icon name="lucide:trash-2" size="14" /> Supprimer
              </button>
            </template>
          </div>
        </header>

        <div v-if="!loaded" class="documents-empty">
          <Icon name="lucide:loader-circle" size="24" class="documents-spin" />
          Chargement…
        </div>
        <div
          v-else-if="!currentItems.length && viewMode !== 'columns'"
          class="documents-empty"
          @contextmenu="openBackgroundMenu"
        >
          <Icon name="lucide:folder-open" size="28" />
          <template v-if="canEditHere">
            Dossier vide. Glissez des fichiers ici ou utilisez « Ajouter des fichiers ».
          </template>
          <template v-else>Dossier vide.</template>
        </div>

        <!-- Liste -->
        <div
          v-else-if="viewMode === 'list'"
          class="documents-table"
          role="table"
          aria-label="Contenu du dossier"
          :class="{ 'has-selection': selectionCount > 0 }"
          @pointerdown="onLassoDown"
          @click.self="onBackgroundClick"
          @contextmenu.self="openBackgroundMenu"
        >
          <div class="documents-table__head" role="row">
            <button
              v-for="column in SORT_COLUMNS"
              :key="column.key"
              type="button"
              role="columnheader"
              class="documents-sort"
              :class="{ 'is-active': sortKey === column.key }"
              :aria-sort="
                sortKey === column.key ? (sortAsc ? 'ascending' : 'descending') : 'none'
              "
              @click="sortBy(column.key)"
            >
              {{ column.label }}
              <Icon
                v-if="sortKey === column.key"
                :name="sortAsc ? 'lucide:chevron-up' : 'lucide:chevron-down'"
                size="12"
              />
            </button>
            <span role="columnheader"><span class="sr-only">Actions</span></span>
          </div>
          <div
            v-for="item in currentItems"
            :key="itemKey(item)"
            class="documents-row"
            data-tour="documents-item"
            role="row"
            :aria-selected="isSelected(item)"
            :class="{
              'is-checked': isSelected(item),
              'is-dragging': isDragged(item),
              'is-drop-target': item.kind === 'folder' && dropTargetId === item.folder.id,
            }"
            :data-item-key="itemKey(item)"
            @dragstart="onItemDragStart($event, item)"
            @dragend="onItemDragEnd"
            @dragover="item.kind === 'folder' && onTargetOver($event, item.folder.id)"
            @dragleave="item.kind === 'folder' && onTargetLeave($event, item.folder.id)"
            @drop="item.kind === 'folder' && onTargetDrop($event, item.folder.id)"
            @contextmenu="openMenu($event, item)"
          >
            <!-- div et non button : Firefox ne glisse pas un bouton. Seul le
                 nom se glisse : le reste de la ligne lance le lasso. -->
            <div
              class="documents-row__name"
              role="cell"
              tabindex="0"
              :draggable="canEditItem(item)"
              :title="itemTitle(item)"
              @click="onItemClick($event, item)"
              @keydown.enter.prevent="activate(item)"
              @keydown.space.prevent="toggleSelected(item)"
            >
              <input
                type="checkbox"
                class="documents-check"
                :checked="isSelected(item)"
                :aria-label="`Sélectionner ${itemName(item)}`"
                tabindex="-1"
                @click.stop="$event.shiftKey ? selectRange(item) : toggleSelected(item)"
              />
              <span class="documents-icon" :data-tone="itemTone(item)">
                <Icon :name="itemIcon(item)" size="18" />
              </span>
              <span class="documents-row__label">
                <strong
                  >{{ itemName(item)
                  }}<Icon
                    v-if="item.kind === 'folder' && restrictedBy(item.folder.id)"
                    name="lucide:lock"
                    size="11"
                    class="documents-lock"
                    :title="lockTitle(item.folder)"
                /></strong>
                <small v-if="item.kind === 'folder'">{{
                  folderSummary(item.folder)
                }}</small>
                <small v-else>
                  {{ item.file.updated_by ?? item.file.created_by ?? '' }}
                  <span
                    v-if="item.file.ocr_pending"
                    class="documents-tag"
                    title="Texte de l'image ou du scan en attente de lecture (OCR) : trouvé par son nom en attendant."
                    >lecture…</span
                  >
                  <span
                    v-else-if="!item.file.content_indexed"
                    class="documents-tag"
                    title="Contenu non lu par la recherche (image, archive, fichier protégé…) : trouvé par son nom seulement."
                    >nom seul</span
                  >
                </small>
              </span>
            </div>
            <span role="cell" class="documents-row__meta">
              {{ item.kind === 'file' ? formatSize(item.file.size) : '—' }}
            </span>
            <span role="cell" class="documents-row__meta">
              {{ formatDate(itemDate(item)) }}
            </span>
            <span role="cell" class="documents-actions">
              <button
                v-if="item.kind === 'file'"
                type="button"
                title="Télécharger"
                :aria-label="`Télécharger ${item.file.name}`"
                @click="downloadFile(item.file)"
              >
                <Icon name="lucide:download" size="14" />
              </button>
              <button
                type="button"
                title="Plus d’actions"
                data-tour="documents-item-menu"
                :aria-label="`Actions : ${itemName(item)}`"
                @click="openMenuFromButton($event, item)"
              >
                <Icon name="lucide:ellipsis" size="14" />
              </button>
            </span>
          </div>
        </div>

        <!-- Icônes -->
        <div
          v-else-if="viewMode === 'icons' || viewMode === 'large'"
          class="documents-grid"
          role="list"
          aria-label="Contenu du dossier"
          :class="{
            'has-selection': selectionCount > 0,
            'is-large': viewMode === 'large',
          }"
          @pointerdown="onLassoDown"
          @click.self="onBackgroundClick"
          @contextmenu.self="openBackgroundMenu"
        >
          <div
            v-for="item in currentItems"
            :key="itemKey(item)"
            class="documents-tile"
            data-tour="documents-item"
            role="listitem"
            :data-item-key="itemKey(item)"
            :aria-selected="isSelected(item)"
            :class="{
              'is-checked': isSelected(item),
              'is-dragging': isDragged(item),
              'is-drop-target': item.kind === 'folder' && dropTargetId === item.folder.id,
            }"
            :draggable="canEditItem(item)"
            @dragstart="onItemDragStart($event, item)"
            @dragend="onItemDragEnd"
            @dragover="item.kind === 'folder' && onTargetOver($event, item.folder.id)"
            @dragleave="item.kind === 'folder' && onTargetLeave($event, item.folder.id)"
            @drop="item.kind === 'folder' && onTargetDrop($event, item.folder.id)"
            @contextmenu="openMenu($event, item)"
          >
            <input
              type="checkbox"
              class="documents-check documents-tile__check"
              :checked="isSelected(item)"
              :aria-label="`Sélectionner ${itemName(item)}`"
              tabindex="-1"
              @click.stop="$event.shiftKey ? selectRange(item) : toggleSelected(item)"
            />
            <div
              class="documents-tile__open"
              role="button"
              tabindex="0"
              :title="itemTitle(item)"
              @click="onItemClick($event, item)"
              @keydown.enter.prevent="activate(item)"
              @keydown.space.prevent="toggleSelected(item)"
            >
              <span class="documents-tile__preview" :data-tone="itemTone(item)">
                <img
                  v-if="
                    viewMode === 'large' && item.kind === 'file' && isImage(item.file)
                  "
                  :src="fileUrl(item.file, true)"
                  :alt="item.file.name"
                  loading="lazy"
                  draggable="false"
                />
                <iframe
                  v-else-if="
                    viewMode === 'large' &&
                    item.kind === 'file' &&
                    isPdfPreview(item.file)
                  "
                  class="documents-tile__pdf"
                  :src="`${fileUrl(item.file, true)}#toolbar=0&navpanes=0&scrollbar=0&view=FitH`"
                  :title="`Aperçu de ${item.file.name}`"
                  loading="lazy"
                  tabindex="-1"
                ></iframe>
                <Icon
                  v-else
                  :name="itemIcon(item)"
                  :size="viewMode === 'large' ? 64 : 32"
                />
                <span v-if="item.kind === 'file'" class="documents-tile__ext">{{
                  item.file.extension || 'fichier'
                }}</span>
              </span>
              <strong
                >{{ itemName(item)
                }}<Icon
                  v-if="item.kind === 'folder' && restrictedBy(item.folder.id)"
                  name="lucide:lock"
                  size="11"
                  class="documents-lock"
                  :title="lockTitle(item.folder)"
              /></strong>
              <small>{{
                item.kind === 'folder'
                  ? folderSummary(item.folder)
                  : formatSize(item.file.size)
              }}</small>
            </div>
            <button
              type="button"
              class="documents-tile__more"
              data-tour="documents-item-menu"
              title="Plus d’actions"
              :aria-label="`Actions : ${itemName(item)}`"
              @click="openMenuFromButton($event, item)"
            >
              <Icon name="lucide:ellipsis" size="14" />
            </button>
          </div>
        </div>

        <!-- Colonnes -->
        <div v-else class="documents-columns" aria-label="Contenu par colonnes">
          <div
            v-for="column in columns"
            :key="column.id ?? 'root'"
            class="documents-column"
            role="listbox"
            :class="{ 'is-drop-target': dropTargetId === column.id }"
            :aria-label="
              column.id === null ? 'Documents' : folderById.get(column.id)?.name
            "
            @dragover="onTargetOver($event, column.id)"
            @dragleave="onTargetLeave($event, column.id)"
            @drop="onTargetDrop($event, column.id)"
            @pointerdown="onLassoDown($event, column.id)"
            @click.self="onBackgroundClick"
            @contextmenu.self="openBackgroundMenu($event, column.id)"
          >
            <p v-if="!column.items.length" class="documents-column__empty">Vide</p>
            <div
              v-for="item in column.items"
              :key="itemKey(item)"
              role="option"
              tabindex="0"
              class="documents-column__item"
              data-tour="documents-item"
              :data-item-key="itemKey(item)"
              :class="{
                'is-open': item.kind === 'folder' && column.openId === item.folder.id,
                'is-selected': item.kind === 'file' && selectedFileId === item.file.id,
                'is-checked': isSelected(item),
                'is-dragging': isDragged(item),
                'is-drop-target':
                  item.kind === 'folder' && dropTargetId === item.folder.id,
              }"
              :draggable="canEditItem(item)"
              @dragstart="onItemDragStart($event, item)"
              @dragend="onItemDragEnd"
              @dragover="item.kind === 'folder' && onTargetOver($event, item.folder.id)"
              @dragleave="item.kind === 'folder' && onTargetLeave($event, item.folder.id)"
              @drop="item.kind === 'folder' && onTargetDrop($event, item.folder.id)"
              :aria-selected="
                (item.kind === 'folder' && column.openId === item.folder.id) ||
                (item.kind === 'file' && selectedFileId === item.file.id)
              "
              :title="itemName(item)"
              @click="onColumnClick($event, column.id, item)"
              @dblclick="item.kind === 'file' && openFile(item.file)"
              @keydown.enter.prevent="
                item.kind === 'file'
                  ? openFile(item.file)
                  : selectInColumn(column.id, item)
              "
              @keydown.space.prevent="selectInColumn(column.id, item)"
              @contextmenu="openMenu($event, item)"
            >
              <Icon
                :name="itemIcon(item)"
                size="15"
                :data-tone="itemTone(item)"
                class="documents-column__icon"
              />
              <span>{{ itemName(item) }}</span>
              <Icon
                v-if="item.kind === 'folder' && restrictedBy(item.folder.id)"
                name="lucide:lock"
                size="11"
                class="documents-lock"
                :title="lockTitle(item.folder)"
              />
              <Icon
                v-if="item.kind === 'folder'"
                name="lucide:chevron-right"
                size="13"
                class="documents-column__chevron"
              />
            </div>
          </div>

          <!-- Aperçu du fichier choisi -->
          <aside
            v-if="selectedFile"
            class="documents-column documents-detail"
            aria-label="Aperçu"
          >
            <div class="documents-detail__preview" :data-tone="fileTone(selectedFile)">
              <img
                v-if="isImage(selectedFile)"
                :src="fileUrl(selectedFile, true)"
                :alt="selectedFile.name"
              />
              <iframe
                v-else-if="isPdfPreview(selectedFile)"
                :key="selectedFile.id"
                class="documents-tile__pdf"
                :src="`${fileUrl(selectedFile, true)}#toolbar=0&navpanes=0&scrollbar=0&view=FitH`"
                :title="`Aperçu de ${selectedFile.name}`"
                tabindex="-1"
              ></iframe>
              <Icon v-else :name="fileIcon(selectedFile)" size="56" />
            </div>
            <strong class="documents-detail__name">{{ selectedFile.name }}</strong>
            <dl class="documents-detail__info">
              <dt>Type</dt>
              <dd>{{ (selectedFile.extension || 'fichier').toUpperCase() }}</dd>
              <dt>Taille</dt>
              <dd>{{ formatSize(selectedFile.size) }}</dd>
              <dt>Modifié</dt>
              <dd>{{ formatDate(selectedFile.updated_at) }}</dd>
              <template v-if="selectedFile.updated_by">
                <dt>Par</dt>
                <dd>{{ selectedFile.updated_by }}</dd>
              </template>
              <dt>Ajouté</dt>
              <dd>
                {{ formatDate(selectedFile.created_at)
                }}<template v-if="selectedFile.created_by">
                  · {{ selectedFile.created_by }}</template
                >
              </dd>
              <dt>Recherche</dt>
              <dd>
                {{
                  selectedFile.ocr_pending
                    ? "Nom seul pour l'instant (lecture OCR en attente)"
                    : selectedFile.content_indexed
                      ? 'Nom et contenu'
                      : 'Nom seul'
                }}
              </dd>
            </dl>
            <div class="documents-detail__actions">
              <button
                type="button"
                class="documents-button documents-button--primary"
                @click="openFile(selectedFile)"
              >
                <Icon name="lucide:eye" size="14" /> Aperçu
              </button>
              <button
                type="button"
                class="documents-button"
                @click="openMenuFromButton($event, { kind: 'file', file: selectedFile })"
              >
                <Icon name="lucide:ellipsis" size="14" /> Actions
              </button>
            </div>
          </aside>
        </div>

        <div v-if="dropActive" class="documents-drop" aria-hidden="true">
          <Icon name="lucide:upload" size="30" />
          Déposer pour ajouter dans «
          {{ breadcrumb.length ? breadcrumb[breadcrumb.length - 1]?.name : 'Documents' }}
          »
        </div>
      </section>
    </div>

    <!-- Rectangle de sélection (lasso) -->
    <Teleport to="body">
      <div
        v-if="lassoBox"
        class="documents-lasso"
        aria-hidden="true"
        :style="{
          left: `${lassoBox.left}px`,
          top: `${lassoBox.top}px`,
          width: `${lassoBox.width}px`,
          height: `${lassoBox.height}px`,
        }"
      ></div>
    </Teleport>

    <!-- Menu contextuel (clic droit ou « … ») -->
    <Teleport to="body">
      <div
        v-if="menu"
        ref="menuElement"
        class="documents-menu"
        role="menu"
        :style="{ left: `${menu.x}px`, top: `${menu.y}px` }"
        @keydown.esc="closeMenu"
      >
        <template v-if="menu.group">
          <p class="documents-menu__title">
            {{ menu.group.length }} éléments sélectionnés
          </p>
          <button
            type="button"
            role="menuitem"
            @click="runMenu((m) => downloadItems(m.group!))"
          >
            <Icon name="lucide:download" size="14" /> Télécharger (ZIP)
          </button>
          <template v-if="menu.group.every(canEditItem)">
            <button
              type="button"
              role="menuitem"
              @click="runMenu((m) => openMove(m.group!))"
            >
              <Icon name="lucide:folder-input" size="14" /> Déplacer
            </button>
            <hr />
            <button
              type="button"
              role="menuitem"
              class="is-danger"
              @click="runMenu((m) => askDelete(m.group!))"
            >
              <Icon name="lucide:trash-2" size="14" /> Supprimer
            </button>
          </template>
          <hr />
          <button type="button" role="menuitem" @click="runMenu(() => clearSelection())">
            <Icon name="lucide:square-dashed" size="14" /> Désélectionner
          </button>
        </template>
        <template v-else-if="menu.item">
          <p class="documents-menu__title">{{ itemName(menu.item) }}</p>
          <button
            type="button"
            role="menuitem"
            @click="runMenu((m) => activate(m.item!))"
          >
            <Icon
              :name="menu.item.kind === 'folder' ? 'lucide:folder-open' : 'lucide:eye'"
              size="14"
            />
            {{ menu.item.kind === 'folder' ? 'Ouvrir' : 'Aperçu' }}
          </button>
          <button
            v-if="menu.item.kind === 'file' && menu.item.file.previewable"
            type="button"
            role="menuitem"
            @click="runMenu((m) => m.item!.kind === 'file' && openInTab(m.item!.file))"
          >
            <Icon name="lucide:external-link" size="14" /> Ouvrir dans un onglet
          </button>
          <button
            v-if="menu.item.kind === 'file'"
            type="button"
            role="menuitem"
            @click="runMenu((m) => m.item!.kind === 'file' && downloadFile(m.item!.file))"
          >
            <Icon name="lucide:download" size="14" /> Télécharger
          </button>
          <button
            v-if="menu.item.kind === 'folder'"
            type="button"
            role="menuitem"
            @click="runMenu((m) => downloadItems([m.item!]))"
          >
            <Icon name="lucide:download" size="14" /> Télécharger (ZIP)
          </button>
          <button
            type="button"
            role="menuitem"
            @click="runMenu((m) => toggleSelected(m.item!))"
          >
            <Icon name="lucide:square-check" size="14" />
            {{ isSelected(menu.item) ? 'Désélectionner' : 'Sélectionner' }}
          </button>
          <template v-if="canEditItem(menu.item)">
            <hr />
            <button
              v-if="menu.item.kind === 'file'"
              type="button"
              role="menuitem"
              @click="
                runMenu((m) => m.item!.kind === 'file' && pickReplacement(m.item!.file))
              "
            >
              <Icon name="lucide:file-up" size="14" /> Remplacer par une nouvelle version
            </button>
            <button
              type="button"
              role="menuitem"
              @click="runMenu((m) => openRename(m.item!))"
            >
              <Icon name="lucide:pencil" size="14" /> Renommer
            </button>
            <button
              type="button"
              role="menuitem"
              @click="runMenu((m) => openMove(m.item!))"
            >
              <Icon name="lucide:folder-input" size="14" /> Déplacer
            </button>
            <button
              v-if="menu.item.kind === 'folder' && canManage"
              type="button"
              role="menuitem"
              @click="
                runMenu((m) => m.item!.kind === 'folder' && openAccess(m.item!.folder))
              "
            >
              <Icon name="lucide:lock" size="14" /> Accès
            </button>
            <hr />
            <button
              type="button"
              role="menuitem"
              class="is-danger"
              @click="runMenu((m) => askDelete(m.item!))"
            >
              <Icon name="lucide:trash-2" size="14" /> Supprimer
            </button>
          </template>
        </template>
        <template v-else>
          <button
            type="button"
            role="menuitem"
            @click="runMenu((m) => openNewFolder(m.folderId))"
          >
            <Icon name="lucide:folder-plus" size="14" /> Nouveau dossier
          </button>
          <button
            type="button"
            role="menuitem"
            @click="runMenu((m) => pickFiles(m.folderId))"
          >
            <Icon name="lucide:upload" size="14" /> Ajouter des fichiers
          </button>
          <button
            v-if="itemsIn(menu.folderId).length"
            type="button"
            role="menuitem"
            @click="runMenu((m) => selectAll(m.folderId))"
          >
            <Icon name="lucide:list-checks" size="14" /> Tout sélectionner
          </button>
        </template>
      </div>
    </Teleport>

    <!-- Nouveau dossier / renommer : popup commune (ConfirmDialog). -->
    <ConfirmDialog
      v-model:visible="nameVisible"
      :title="nameTitle"
      :message="nameMessage"
      :icon="nameTarget ? 'lucide:pencil' : 'lucide:folder-plus'"
      :busy="savingName"
      :close-on-confirm="false"
      :confirm-label="nameTarget ? 'Renommer' : 'Créer'"
      cancel-label="Annuler"
      @confirm="saveName"
      @cancel="closeNameDialog"
    >
      <template #content>
        <form class="documents-popup-form" @submit.prevent="saveName">
          <label class="documents-popup-field">
            <span>{{ nameTarget ? 'Nouveau nom' : 'Nom du dossier' }}</span>
            <input
              ref="nameInput"
              v-model="nameValue"
              type="text"
              :maxlength="nameTarget?.kind === 'file' ? 200 : 120"
              :placeholder="nameTarget ? undefined : 'Ex. Procédures'"
              required
            />
          </label>
          <p v-if="nameError" class="documents-error" role="alert">{{ nameError }}</p>
        </form>
      </template>
    </ConfirmDialog>

    <!-- Accès par grade, rôle ou pôle : popup commune (ConfirmDialog). -->
    <ConfirmDialog
      v-model:visible="accessVisible"
      :title="`Accès à « ${accessFolder?.name ?? ''} »`"
      message="Qui peut voir ce dossier, ses sous-dossiers et ses fichiers."
      icon="lucide:lock"
      :busy="savingAccess"
      :close-on-confirm="false"
      confirm-label="Enregistrer"
      cancel-label="Annuler"
      @confirm="saveAccess"
      @cancel="closeAccessDialog"
    >
      <template #content>
        <form class="documents-access-form" @submit.prevent="saveAccess">
          <p class="documents-access__intro">
            Sans sélection, le dossier est ouvert à tous. Sinon, il est réservé à ceux qui
            ont un des grades, rôles ou pôles choisis. Les gestionnaires des documents
            voient toujours tout.
          </p>
          <p
            v-if="
              accessFolder &&
              accessFolder.parent_id !== null &&
              restrictedBy(accessFolder.parent_id)
            "
            class="documents-access__inherited"
          >
            <Icon name="lucide:info" size="13" />
            Déjà limité par « {{ restrictedBy(accessFolder.parent_id)!.name }} » :
            {{ accessNames(restrictedBy(accessFolder.parent_id)!) }}. Il faut passer les
            deux.
          </p>
          <template v-for="section in accessSections" :key="section.kind">
            <p v-if="!section.options.length" class="documents-muted">
              <template v-if="section.kind === 'grades'">
                Aucun grade défini : créez-les dans
                <NuxtLink to="/direction#grades">Direction › Grades</NuxtLink>.
              </template>
              <template v-else-if="section.kind === 'roles'">
                Aucun rôle défini : créez-les dans
                <NuxtLink to="/administration#roles">Administration › Rôles</NuxtLink>.
              </template>
              <template v-else>
                Aucun pôle défini : créez-les dans
                <NuxtLink to="/poles-specialites">Pôles et spécialités</NuxtLink>.
              </template>
            </p>
            <div
              v-else
              :ref="(el) => setAccessSelect(section.kind, el)"
              class="documents-multiselect"
              :class="{ 'is-open': openAccessSelect === section.kind }"
            >
              <span class="documents-field__label">{{ section.label }}</span>
              <div
                class="documents-multiselect__control"
                role="combobox"
                tabindex="0"
                aria-haspopup="listbox"
                :aria-label="section.label"
                :aria-expanded="openAccessSelect === section.kind"
                @click="toggleSelect(section.kind)"
                @keydown.enter.prevent="toggleSelect(section.kind)"
                @keydown.space.prevent="toggleSelect(section.kind)"
                @keydown.down.prevent="openSelect(section.kind)"
              >
                <span
                  v-if="!accessIds[section.kind].length"
                  class="documents-multiselect__placeholder"
                >
                  Aucun {{ section.singular }} coché
                </span>
                <span
                  v-for="option in selectedOptions(section)"
                  :key="option.id"
                  class="documents-multiselect__chip"
                  :style="option.color ? { '--chip': option.color } : undefined"
                >
                  {{ optionLabel(option) }}
                  <button
                    type="button"
                    :aria-label="`Retirer ${option.name}`"
                    @click.stop="toggleAccess(section.kind, option.id)"
                  >
                    <Icon name="lucide:x" size="11" />
                  </button>
                </span>
                <Icon
                  name="lucide:chevron-down"
                  size="15"
                  class="documents-multiselect__chevron"
                />
              </div>
              <div
                v-if="openAccessSelect === section.kind"
                class="documents-multiselect__panel"
              >
                <input
                  :ref="setAccessSearchInput"
                  v-model="accessSearch"
                  type="search"
                  class="documents-multiselect__search"
                  :placeholder="`Rechercher un ${section.singular}…`"
                  :aria-label="`Rechercher un ${section.singular}`"
                  @keydown.escape.stop.prevent="openAccessSelect = null"
                />
                <ul role="listbox" aria-multiselectable="true">
                  <li
                    v-for="option in filteredOptions(section)"
                    :key="option.id"
                    role="option"
                    :aria-selected="accessIds[section.kind].includes(option.id)"
                    :class="{
                      'is-selected': accessIds[section.kind].includes(option.id),
                    }"
                    @click="toggleAccess(section.kind, option.id)"
                  >
                    <span
                      v-if="option.color"
                      class="documents-access__dot"
                      :style="{ background: option.color }"
                    ></span>
                    <span
                      v-else-if="option.emoji"
                      class="documents-access__emoji"
                      aria-hidden="true"
                    >
                      {{ option.emoji }}
                    </span>
                    <span>{{ option.name }}</span>
                    <Icon
                      v-if="accessIds[section.kind].includes(option.id)"
                      name="lucide:check"
                      size="14"
                      class="documents-multiselect__check"
                    />
                  </li>
                  <li
                    v-if="!filteredOptions(section).length"
                    class="documents-multiselect__empty"
                  >
                    Aucun {{ section.singular }} trouvé.
                  </li>
                </ul>
              </div>
            </div>
          </template>
          <label class="documents-access__editors">
            <span>
              <strong>{{
                accessEmpty
                  ? 'Tout le monde peut modifier'
                  : 'Les membres peuvent modifier'
              }}</strong>
              <small>
                {{
                  accessEmpty
                    ? 'Tous ceux qui ont la page Documents'
                    : 'Ceux qui ont un des grades, rôles ou pôles choisis'
                }}
                pourront ajouter, renommer, déplacer et supprimer fichiers et
                sous-dossiers. Les rôles « Gérer l’hôpital » le peuvent toujours.
              </small>
            </span>
            <input v-model="accessMembersCanEdit" type="checkbox" role="switch" />
          </label>
          <p
            class="documents-access__summary"
            :class="accessEmpty ? 'is-open' : 'is-restricted'"
          >
            <Icon :name="accessEmpty ? 'lucide:lock-open' : 'lucide:lock'" size="13" />
            <template v-if="accessEmpty">
              Ouvert à tous{{ accessMembersCanEdit ? ', modifiable par tous' : '' }}.
            </template>
            <template v-else>
              Réservé à {{ accessSummary
              }}{{
                accessMembersCanEdit
                  ? ', qui peuvent aussi en modifier le contenu'
                  : ', en lecture seule'
              }}.
            </template>
          </p>
          <p v-if="accessError" class="documents-error" role="alert">{{ accessError }}</p>
        </form>
      </template>
      <template v-if="!accessEmpty" #footer-start>
        <button
          type="button"
          class="documents-access__clear"
          :disabled="savingAccess"
          @click="clearAccess"
        >
          <Icon name="lucide:lock-open" size="14" /> Ouvrir à tous
        </button>
      </template>
    </ConfirmDialog>

    <!-- Déplacer : popup commune (ConfirmDialog). -->
    <ConfirmDialog
      v-model:visible="moveVisible"
      :title="moveTitle"
      message="Choisissez le dossier de destination."
      icon="lucide:folder-input"
      :busy="moving"
      :close-on-confirm="false"
      confirm-label="Déplacer ici"
      cancel-label="Annuler"
      @confirm="saveMove"
      @cancel="closeMoveDialog"
    >
      <template #content>
        <form class="documents-popup-form" @submit.prevent="saveMove">
          <div class="documents-move" role="radiogroup" aria-label="Destination">
            <label
              v-for="option in moveOptions"
              :key="option.id ?? 'root'"
              class="documents-move__option"
              :class="{
                'is-selected': moveDestination === option.id,
                'is-disabled': !canEditIn(option.id),
              }"
              :style="{ '--depth': option.depth }"
              :title="
                canEditIn(option.id)
                  ? undefined
                  : 'Vous ne pouvez pas modifier ce dossier.'
              "
            >
              <input
                v-model="moveDestination"
                type="radio"
                name="documents-move"
                :value="option.id"
                :disabled="!canEditIn(option.id)"
              />
              <Icon
                :name="option.id === null ? 'lucide:house' : 'lucide:folder'"
                size="14"
              />
              {{ option.label }}
            </label>
          </div>
          <p v-if="moveError" class="documents-error" role="alert">{{ moveError }}</p>
        </form>
      </template>
    </ConfirmDialog>

    <!-- Visionneuse -->
    <dialog
      ref="viewerDialog"
      class="documents-viewer"
      :class="{ 'is-expanded': viewerExpanded }"
      aria-labelledby="documents-viewer-title"
      @cancel="onViewerCancel"
      @close="onViewerClosed"
      @keydown="onViewerKeydown"
      @click.self="closeViewer"
    >
      <section
        v-if="viewerFile"
        ref="viewerStage"
        class="documents-viewer__stage"
        :class="{ 'is-fullscreen': viewerFullscreen }"
      >
        <header class="documents-viewer__bar">
          <span class="documents-icon" :data-tone="fileTone(viewerFile)">
            <Icon :name="fileIcon(viewerFile)" size="16" />
          </span>
          <div class="documents-viewer__title">
            <h2 id="documents-viewer-title">{{ viewerFile.name }}</h2>
            <small>
              <span v-if="viewerFile.extension" class="documents-viewer__ext">{{
                viewerFile.extension
              }}</span>
              {{ formatSize(viewerFile.size) }} · {{ formatDate(viewerFile.updated_at) }}
            </small>
          </div>
          <!-- Précédent / suivant dans le dossier : dans la barre, plus par-dessus l'aperçu. -->
          <div v-if="viewerList.length > 1" class="documents-viewer__pager">
            <button
              type="button"
              title="Précédent (←)"
              aria-label="Fichier précédent"
              @click="stepViewer(-1)"
            >
              <Icon name="lucide:chevron-left" size="16" />
            </button>
            <span>{{ viewerIndex + 1 }} / {{ viewerList.length }}</span>
            <button
              type="button"
              title="Suivant (→)"
              aria-label="Fichier suivant"
              @click="stepViewer(1)"
            >
              <Icon name="lucide:chevron-right" size="16" />
            </button>
          </div>
          <div class="documents-viewer__tools">
            <button
              type="button"
              title="Télécharger"
              aria-label="Télécharger"
              @click="downloadFile(viewerFile)"
            >
              <Icon name="lucide:download" size="16" />
            </button>
            <button
              v-if="viewerFile.previewable"
              type="button"
              title="Ouvrir dans un onglet"
              aria-label="Ouvrir dans un onglet"
              @click="openInTab(viewerFile)"
            >
              <Icon name="lucide:external-link" size="16" />
            </button>
            <button
              type="button"
              :title="
                viewerFullscreen ? 'Quitter le plein écran (Échap)' : 'Plein écran (F)'
              "
              :aria-label="viewerFullscreen ? 'Quitter le plein écran' : 'Plein écran'"
              :aria-pressed="viewerFullscreen"
              @click="toggleFullscreen"
            >
              <Icon
                :name="viewerFullscreen ? 'lucide:minimize' : 'lucide:maximize'"
                size="16"
              />
            </button>
            <span class="documents-viewer__sep" aria-hidden="true"></span>
            <button
              type="button"
              class="documents-viewer__close"
              title="Fermer (Échap)"
              aria-label="Fermer"
              @click="closeViewer"
            >
              <Icon name="lucide:x" size="17" />
            </button>
          </div>
        </header>

        <div class="documents-viewer__content" :data-kind="viewerKind(viewerFile)">
          <img
            v-if="viewerKind(viewerFile) === 'image'"
            :key="`img-${viewerFile.id}`"
            :src="fileUrl(viewerFile, true)"
            :alt="viewerFile.name"
          />
          <iframe
            v-else-if="viewerKind(viewerFile) === 'pdf'"
            :key="`pdf-${viewerFile.id}`"
            :src="fileUrl(viewerFile, true)"
            :title="viewerFile.name"
          ></iframe>
          <video
            v-else-if="viewerKind(viewerFile) === 'video'"
            :key="`video-${viewerFile.id}`"
            :src="fileUrl(viewerFile, true)"
            controls
            preload="metadata"
          ></video>
          <div
            v-else-if="viewerKind(viewerFile) === 'audio'"
            class="documents-viewer__audio"
          >
            <Icon name="lucide:file-audio" size="56" />
            <audio
              :key="`audio-${viewerFile.id}`"
              :src="fileUrl(viewerFile, true)"
              controls
              preload="metadata"
            ></audio>
          </div>
          <div
            v-else-if="viewerKind(viewerFile) === 'text'"
            class="documents-viewer__text"
          >
            <p v-if="viewerLoading" class="documents-viewer__state">
              <Icon name="lucide:loader-circle" size="22" class="documents-spin" />
            </p>
            <p v-else-if="viewerError" class="documents-viewer__state">
              {{ viewerError }}
            </p>
            <template v-else>
              <pre>{{ viewerText }}</pre>
              <p v-if="viewerTextTruncated" class="documents-muted">
                Aperçu limité au début du fichier : téléchargez-le pour tout voir.
              </p>
            </template>
          </div>
          <div v-else class="documents-viewer__none">
            <span class="documents-tile__preview" :data-tone="fileTone(viewerFile)">
              <Icon :name="fileIcon(viewerFile)" size="44" />
              <span class="documents-tile__ext">{{
                viewerFile.extension || 'fichier'
              }}</span>
            </span>
            <strong>Pas d’aperçu pour ce format</strong>
            <p>Téléchargez le fichier pour l’ouvrir avec l’application adaptée.</p>
            <button
              type="button"
              class="documents-button documents-button--primary"
              @click="downloadFile(viewerFile)"
            >
              <Icon name="lucide:download" size="14" /> Télécharger
            </button>
          </div>
        </div>
      </section>
    </dialog>

    <ConfirmDialog
      v-model:visible="deleteVisible"
      :title="deleteTitle"
      :message="deleteMessage"
      confirm-label="Supprimer"
      danger
      :busy="deleteBusy"
      :close-on-confirm="false"
      @confirm="confirmDelete"
    />
  </main>
</template>

<style scoped>
.documents-page {
  position: relative;
  display: flex;
  flex: 1;
  min-height: 0;
  flex-direction: column;
  gap: 10px;
  overflow: auto;
  padding: 16px;
  background:
    radial-gradient(
      ellipse at 86% 0,
      color-mix(in srgb, var(--dp-accent) 11%, transparent),
      transparent 40%
    ),
    var(--dp-bg);
  color: var(--dp-text);
}
.documents-head {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  justify-content: space-between;
  gap: 12px;
}
.documents-head__title h1 {
  margin: 0;
  font-size: 20px;
}
.documents-head__title p {
  margin: 4px 0 0;
  color: var(--dp-text-dim);
  font-size: 12px;
}
.documents-head__actions {
  display: flex;
  gap: 8px;
}
.documents-button {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-height: 34px;
  padding: 0 12px;
  border: 1px solid var(--dp-line-strong);
  border-radius: 9px;
  color: var(--dp-text);
  background: var(--dp-panel);
  font: inherit;
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
}
.documents-button:hover:not(:disabled) {
  border-color: var(--dp-accent-line);
}
.documents-button:disabled {
  opacity: 0.6;
  cursor: progress;
}
.documents-button--primary {
  border-color: var(--dp-accent);
  color: var(--dp-on-accent);
  background: var(--dp-accent);
}
.documents-button--primary:hover:not(:disabled) {
  filter: brightness(1.08);
}
.documents-button--danger {
  color: var(--dp-danger);
}
.documents-button--danger:hover:not(:disabled) {
  border-color: var(--dp-danger);
  background: var(--dp-danger-soft);
}
.documents-spin {
  animation: documents-spin 0.9s linear infinite;
}
@keyframes documents-spin {
  to {
    transform: rotate(360deg);
  }
}

/* Recherche */
.documents-search {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 0 12px;
  border: 1px solid var(--dp-line-strong);
  border-radius: 12px;
  color: var(--dp-text-dim);
  background: var(--dp-panel);
  transition: border-color 0.12s;
}
.documents-search:focus-within,
.documents-search.is-active {
  border-color: var(--dp-accent);
  color: var(--dp-accent);
}
.documents-search input {
  flex: 1;
  min-width: 0;
  height: 44px;
  border: 0;
  outline: none;
  color: var(--dp-text);
  background: transparent;
  font: inherit;
  font-size: 14px;
}
.documents-search input::-webkit-search-cancel-button {
  display: none;
}
.documents-search kbd {
  padding: 2px 6px;
  border: 1px solid var(--dp-line);
  border-radius: 5px;
  color: var(--dp-text-dim);
  font-size: 10px;
  font-family: inherit;
}
.documents-search__clear {
  display: grid;
  place-items: center;
  width: 26px;
  height: 26px;
  border: 0;
  border-radius: 6px;
  color: var(--dp-text-dim);
  background: transparent;
  cursor: pointer;
}
.documents-search__clear:hover {
  color: var(--dp-text);
  background: var(--dp-bg);
}
.documents-search__hint {
  margin: -4px 0 0 4px;
  color: var(--dp-text-dim);
  font-size: 11px;
}
.documents-search__hint code {
  padding: 1px 5px;
  border-radius: 4px;
  background: var(--dp-panel);
  font-size: 10px;
}

.documents-error {
  display: flex;
  align-items: center;
  gap: 6px;
  margin: 0;
  color: var(--dp-danger);
  font-size: 12px;
}
.documents-muted {
  margin: 0;
  color: var(--dp-text-dim);
  font-size: 11px;
}

/* Corps : arborescence + contenu */
.documents-body {
  display: grid;
  flex: 1;
  min-height: 0;
  grid-template-columns: minmax(180px, 240px) minmax(0, 1fr);
  gap: 12px;
}
@media (max-width: 760px) {
  .documents-body {
    grid-template-columns: minmax(0, 1fr);
  }
  .documents-tree {
    max-height: 200px;
  }
}
.documents-tree {
  display: flex;
  flex-direction: column;
  gap: 1px;
  min-height: 0;
  overflow: auto;
  padding: 8px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel);
}
/* Racine « Documents » : pas étirée en hauteur par la colonne. */
.documents-tree > .documents-tree__row {
  flex: none;
}
.documents-tree__line {
  display: flex;
  flex: none;
  align-items: center;
  padding-left: calc(var(--depth) * 14px);
}
.documents-tree__toggle {
  display: grid;
  flex-shrink: 0;
  width: 18px;
  height: 18px;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 4px;
  color: var(--dp-text-dim);
  background: transparent;
  cursor: pointer;
}
.documents-tree__toggle:hover {
  color: var(--dp-text);
}
.documents-tree__row {
  display: flex;
  flex: 1;
  min-width: 0;
  align-items: center;
  gap: 7px;
  padding: 6px 8px;
  border: 0;
  border-radius: 7px;
  color: var(--dp-text-2);
  background: transparent;
  font: inherit;
  font-size: 12px;
  text-align: left;
  cursor: pointer;
}
.documents-tree__row span:not(.iconify) {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.documents-tree__row small {
  color: var(--dp-text-dim);
  font-size: 10px;
  font-variant-numeric: tabular-nums;
}
.documents-tree__row:hover {
  color: var(--dp-text);
  background: var(--dp-bg);
}
.documents-tree__row.is-current {
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
  font-weight: 600;
}

.documents-panel {
  position: relative;
  display: flex;
  min-height: 0;
  flex-direction: column;
  overflow: auto;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel);
}
.documents-panel.is-drop {
  border-color: var(--dp-accent);
}
/* Lasso : le tableau et la grille occupent le panneau, pour avoir du fond
   où commencer le rectangle. */
.documents-table {
  flex: 1;
  padding-bottom: 28px;
}
.documents-lasso {
  position: fixed;
  z-index: 60;
  border: 1px solid var(--dp-accent);
  border-radius: 3px;
  background: color-mix(in srgb, var(--dp-accent) 16%, transparent);
  pointer-events: none;
}

/* Sélection multiple. */
.documents-panel__head {
  position: relative;
}
.documents-selection {
  position: absolute;
  inset: 0;
  z-index: 2;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 14px;
  overflow: hidden;
  background:
    linear-gradient(
      color-mix(in srgb, var(--dp-accent) 12%, transparent),
      color-mix(in srgb, var(--dp-accent) 12%, transparent)
    ),
    var(--dp-panel);
  font-size: 12px;
  white-space: nowrap;
}
.documents-selection__clear,
.documents-selection__link {
  border: 0;
  color: var(--dp-text-2);
  background: transparent;
  font: inherit;
  cursor: pointer;
}
.documents-selection__clear {
  display: grid;
  place-items: center;
  width: 24px;
  height: 24px;
  border-radius: 6px;
}
.documents-selection__clear:hover {
  background: color-mix(in srgb, var(--dp-text) 10%, transparent);
}
.documents-selection__link {
  padding: 0;
  color: var(--dp-accent);
  text-decoration: underline;
  text-underline-offset: 2px;
}
.documents-selection__spacer {
  flex: 1;
}
.documents-selection .documents-button {
  padding-block: 5px;
  font-size: 12px;
}
.documents-check {
  flex: none;
  width: 15px;
  height: 15px;
  margin: 0;
  accent-color: var(--dp-accent);
  cursor: pointer;
  opacity: 0;
  transition: opacity 0.12s;
}
.documents-row:hover .documents-check,
.documents-tile:hover .documents-check,
.has-selection .documents-check,
.documents-check:checked,
.documents-check:focus-visible {
  opacity: 1;
}
.documents-tile__check {
  position: absolute;
  top: 8px;
  left: 8px;
  z-index: 1;
}
.documents-row,
.documents-tile,
.documents-column__item {
  user-select: none;
}
.documents-row.is-checked,
.documents-column__item.is-checked {
  background: color-mix(in srgb, var(--dp-accent) 16%, transparent);
}
.documents-tile.is-checked .documents-tile__open {
  border-color: color-mix(in srgb, var(--dp-accent) 55%, transparent);
  background: color-mix(in srgb, var(--dp-accent) 14%, transparent);
}

/* Glisser-déposer : élément déplacé, dossier qui le recevra. */
.is-dragging {
  opacity: 0.45;
}
.documents-tree__row.is-drop-target,
.documents-breadcrumb button.is-drop-target,
.documents-row.is-drop-target,
.documents-tile.is-drop-target .documents-tile__open,
.documents-column__item.is-drop-target,
.documents-column.is-drop-target {
  outline: 2px solid var(--dp-accent);
  outline-offset: -2px;
  background: color-mix(in srgb, var(--dp-accent) 14%, transparent);
}
.documents-row__name[draggable='true'],
.documents-tile[draggable='true'],
.documents-column__item[draggable='true'] {
  -webkit-user-drag: element;
}
.documents-panel__head {
  display: flex;
  align-items: baseline;
  gap: 10px;
  padding: 12px 14px;
  border-bottom: 1px solid var(--dp-line);
}
.documents-panel__head h2 {
  margin: 0;
  font-size: 13px;
}
.documents-panel__head small {
  color: var(--dp-text-dim);
  font-size: 11px;
}
.documents-breadcrumb {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px;
  color: var(--dp-text-dim);
}
.documents-breadcrumb button {
  padding: 2px 6px;
  border: 0;
  border-radius: 6px;
  color: var(--dp-text-2);
  background: transparent;
  font: inherit;
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
}
.documents-breadcrumb button:hover {
  color: var(--dp-text);
  background: var(--dp-bg);
}
.documents-breadcrumb button:last-child {
  color: var(--dp-text);
}

.documents-empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 10px;
  margin: 0;
  padding: 48px 16px;
  color: var(--dp-text-dim);
  font-size: 12px;
  text-align: center;
}

/* Tableau */
.documents-table__head,
.documents-row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 80px 130px 150px;
  align-items: center;
  gap: 10px;
  padding: 0 14px;
}
.documents-table__head {
  padding-top: 8px;
  padding-bottom: 6px;
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.04em;
}
.documents-row {
  border-top: 1px solid var(--dp-line);
}
.documents-row:hover {
  background: color-mix(in srgb, var(--dp-bg) 60%, transparent);
}
.documents-row__name {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 10px;
  padding: 8px 0;
  border: 0;
  color: inherit;
  background: transparent;
  font: inherit;
  text-align: left;
  cursor: pointer;
}
.documents-row__label {
  display: grid;
  min-width: 0;
  gap: 2px;
}
.documents-row__label strong {
  overflow: hidden;
  font-size: 13px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.documents-row__name:hover strong {
  color: var(--dp-accent);
}
.documents-row__label small {
  display: flex;
  align-items: center;
  gap: 6px;
  color: var(--dp-text-dim);
  font-size: 11px;
}
.documents-row__meta {
  color: var(--dp-text-dim);
  font-size: 11px;
  font-variant-numeric: tabular-nums;
}
.documents-tag {
  padding: 0 5px;
  border: 1px solid var(--dp-line-strong);
  border-radius: 999px;
  font-size: 9px;
}
@media (max-width: 760px) {
  .documents-table__head,
  .documents-row {
    grid-template-columns: minmax(0, 1fr) auto;
  }
  .documents-table__head > :nth-child(2),
  .documents-table__head > :nth-child(3),
  .documents-row__meta {
    display: none;
  }
}

.documents-icon {
  display: grid;
  flex-shrink: 0;
  width: 34px;
  height: 34px;
  place-items: center;
  border-radius: 9px;
  color: var(--dp-text-2);
  background: var(--dp-bg);
}
.documents-icon[data-tone='folder'] {
  color: var(--dp-warn);
  background: var(--dp-warn-soft);
}
.documents-icon[data-tone='pdf'] {
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}
.documents-icon[data-tone='doc'] {
  color: var(--dp-info);
  background: var(--dp-info-soft);
}
.documents-icon[data-tone='sheet'],
.documents-icon[data-tone='image'] {
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.documents-icon[data-tone='slides'] {
  color: var(--dp-warn);
  background: var(--dp-warn-soft);
}

.documents-actions {
  display: flex;
  justify-content: flex-end;
  gap: 2px;
}
.documents-actions button {
  display: grid;
  width: 28px;
  height: 28px;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 7px;
  color: var(--dp-text-dim);
  background: transparent;
  cursor: pointer;
}
.documents-actions button:hover {
  color: var(--dp-text);
  background: var(--dp-bg);
}
.documents-actions button.is-danger:hover {
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}

/* Résultats */
.documents-results {
  margin: 0;
  padding: 0;
  list-style: none;
}
.documents-results li {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  padding: 0 14px;
  border-top: 1px solid var(--dp-line);
}
.documents-results li:first-child {
  border-top: 0;
}
.documents-results li:hover {
  background: color-mix(in srgb, var(--dp-bg) 60%, transparent);
}
.documents-results .documents-actions {
  padding-top: 12px;
}
.documents-result {
  display: flex;
  flex: 1;
  min-width: 0;
  align-items: flex-start;
  gap: 12px;
  padding: 10px 0;
  border: 0;
  color: inherit;
  background: transparent;
  font: inherit;
  text-align: left;
  cursor: pointer;
}
.documents-result__text {
  display: grid;
  min-width: 0;
  gap: 3px;
}
.documents-result__text strong {
  font-size: 13px;
}
.documents-result:hover strong {
  color: var(--dp-accent);
}
.documents-result__path {
  display: flex;
  align-items: center;
  gap: 5px;
  color: var(--dp-text-dim);
  font-size: 11px;
}
.documents-result__snippet {
  color: var(--dp-text-2);
  font-size: 12px;
  line-height: 1.45;
}
.documents-results mark {
  border-radius: 3px;
  color: var(--dp-text);
  background: color-mix(in srgb, var(--dp-warn) 35%, transparent);
}

/* Dépôt */
.documents-drop {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  border-radius: 12px;
  color: var(--dp-accent);
  background: color-mix(in srgb, var(--dp-panel) 86%, var(--dp-accent));
  font-size: 13px;
  font-weight: 600;
  pointer-events: none;
}

/* Fenêtres */
.documents-dialog {
  position: fixed;
  inset: 50% auto auto 50%;
  width: min(460px, calc(100vw - 24px));
  max-height: 90dvh;
  margin: 0;
  overflow: auto;
  transform: translate(-50%, -50%);
  padding: 0;
  border: 1px solid var(--dp-line-strong);
  border-radius: 16px;
  color: var(--dp-text);
  background: var(--dp-panel);
  box-shadow: 0 24px 80px rgba(0, 0, 0, 0.55);
}
.documents-dialog::backdrop {
  background: rgba(0, 0, 0, 0.55);
}
.documents-dialog__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 14px 16px;
  border-bottom: 1px solid var(--dp-line);
}
.documents-dialog__head h2 {
  overflow: hidden;
  margin: 0;
  font-size: 14px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.documents-dialog__head button {
  display: grid;
  place-items: center;
  width: 28px;
  height: 28px;
  border: 0;
  border-radius: 7px;
  color: var(--dp-text-dim);
  background: transparent;
  cursor: pointer;
}
.documents-dialog__body {
  display: grid;
  gap: 10px;
  padding: 14px 16px;
}
.documents-dialog__foot {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  padding: 12px 16px;
  border-top: 1px solid var(--dp-line);
}
.documents-lock {
  flex: 0 0 auto;
  margin-left: 5px;
  color: var(--dp-warn);
  vertical-align: -1px;
}
.documents-multiselect {
  position: relative;
  display: grid;
  gap: 6px;
}
.documents-field__label {
  color: var(--dp-text-2);
  font-size: 11px;
  font-weight: 600;
}
.documents-multiselect__control {
  display: flex;
  min-height: 38px;
  flex-wrap: wrap;
  align-items: center;
  gap: 5px;
  padding: 5px 34px 5px 8px;
  border: 1px solid var(--dp-line-strong);
  border-radius: 8px;
  background: var(--dp-bg);
  cursor: pointer;
  position: relative;
}
.documents-multiselect__control:focus-visible,
.documents-multiselect.is-open .documents-multiselect__control {
  border-color: var(--dp-accent);
  outline: none;
}
.documents-multiselect__placeholder {
  padding-left: 2px;
  color: var(--dp-text-dim);
  font-size: 12px;
}
.documents-multiselect__chip {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 2px 4px 2px 8px;
  border: 1px solid color-mix(in srgb, var(--chip, var(--dp-text-2)) 55%, transparent);
  border-radius: 999px;
  color: var(--dp-text);
  background: color-mix(in srgb, var(--chip, var(--dp-text-2)) 18%, transparent);
  font-size: 11px;
  font-weight: 600;
}
.documents-multiselect__chip button {
  display: grid;
  width: 16px;
  height: 16px;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 50%;
  color: inherit;
  background: transparent;
  cursor: pointer;
}
.documents-multiselect__chip button:hover {
  background: color-mix(in srgb, var(--chip) 35%, transparent);
}
.documents-multiselect__chevron {
  position: absolute;
  top: 50%;
  right: 10px;
  color: var(--dp-text-dim);
  transform: translateY(-50%);
  transition: transform 0.15s ease;
}
.documents-multiselect.is-open .documents-multiselect__chevron {
  transform: translateY(-50%) rotate(180deg);
}
/* Dans le flux de la fenêtre (qui défile) : la liste n'est jamais coupée. */
/* La fenêtre des accès laisse déborder la liste des grades (sinon elle serait
   coupée et ferait défiler la fenêtre). */
.documents-dialog:has(.documents-multiselect),
.documents-dialog:has(.documents-multiselect) .documents-dialog__body {
  overflow: visible;
}
/* Par-dessus les champs suivants le temps de choisir, au lieu de les pousser. */
.documents-multiselect__panel {
  position: absolute;
  z-index: 30;
  top: calc(100% + 4px);
  right: 0;
  left: 0;
  display: grid;
  gap: 6px;
  padding: 6px;
  border: 1px solid var(--dp-line-strong);
  border-radius: 10px;
  background: var(--dp-panel);
  box-shadow: 0 12px 28px rgb(0 0 0 / 0.35);
}
.documents-multiselect__search {
  height: 32px;
  padding: 0 9px;
  border: 1px solid var(--dp-line);
  border-radius: 7px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 12px;
}
.documents-multiselect__search:focus {
  border-color: var(--dp-accent);
  outline: none;
}
.documents-multiselect__panel ul {
  display: grid;
  gap: 2px;
  max-height: 220px;
  margin: 0;
  padding: 0;
  overflow-y: auto;
  list-style: none;
}
.documents-multiselect__panel li {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 7px 8px;
  border-radius: 6px;
  color: var(--dp-text);
  font-size: 12px;
  cursor: pointer;
}
.documents-multiselect__panel li:hover {
  background: var(--dp-bg);
}
.documents-multiselect__panel li.is-selected {
  background: var(--dp-accent-soft);
}
.documents-multiselect__check {
  margin-left: auto;
  color: var(--dp-accent);
}
.documents-multiselect__panel li.documents-multiselect__empty {
  color: var(--dp-text-dim);
  cursor: default;
}
.documents-access__dot {
  width: 8px;
  height: 8px;
  flex: 0 0 8px;
  border-radius: 50%;
}
.documents-access__emoji {
  flex: 0 0 auto;
  line-height: 1;
}
.documents-access__summary,
.documents-access__inherited {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  margin: 0;
  color: var(--dp-text-2);
  font-size: 12px;
  line-height: 1.45;
}
/* Sur plusieurs lignes, l'icône garde sa taille, alignée sur la première. */
.documents-access__summary > .iconify,
.documents-access__inherited > .iconify {
  flex-shrink: 0;
  margin-top: 2px;
}
.documents-access__inherited {
  padding: 8px 10px;
  border: 1px solid var(--dp-warn-line);
  border-radius: 8px;
  color: var(--dp-warn);
  background: var(--dp-warn-soft);
}
.documents-access__editors {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  margin-top: 4px;
  padding: 10px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  cursor: pointer;
}
.documents-access__editors:has(input:checked) {
  border-color: var(--dp-accent-line);
  background: var(--dp-accent-soft);
}
.documents-access__editors input {
  margin-top: 2px;
  accent-color: var(--dp-accent);
}
.documents-access__editors span {
  display: grid;
  gap: 2px;
}
.documents-access__editors strong {
  font-size: 13px;
}
.documents-access__editors small {
  color: var(--dp-text-dim);
  font-size: 12px;
  line-height: 1.4;
}
.documents-move__option.is-disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.documents-access__clear {
  margin-right: auto;
}
.documents-field {
  display: grid;
  gap: 6px;
  font-size: 11px;
  font-weight: 600;
  color: var(--dp-text-2);
}
.documents-field input {
  height: 36px;
  padding: 0 10px;
  border: 1px solid var(--dp-line-strong);
  border-radius: 8px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 13px;
  font-weight: 400;
}
.documents-field input:focus {
  border-color: var(--dp-accent);
  outline: none;
}
.documents-move {
  display: grid;
  gap: 2px;
  max-height: 320px;
  overflow: auto;
}
.documents-move__option {
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 6px 8px 6px calc(8px + var(--depth) * 14px);
  border-radius: 7px;
  color: var(--dp-text-2);
  font-size: 12px;
  cursor: pointer;
}
.documents-move__option input {
  position: absolute;
  opacity: 0;
  pointer-events: none;
}
.documents-move__option:hover {
  background: var(--dp-bg);
}
.documents-move__option.is-selected {
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
  font-weight: 600;
}
.documents-move__option:has(input:focus-visible) {
  outline: 2px solid var(--dp-accent);
}
/* Choix de la vue */
.documents-panel__head {
  justify-content: space-between;
}
.documents-views {
  display: inline-flex;
  flex-shrink: 0;
  gap: 2px;
  padding: 2px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  background: var(--dp-bg);
}
.documents-views button {
  display: grid;
  width: 30px;
  height: 26px;
  place-items: center;
  border: 0;
  border-radius: 7px;
  color: var(--dp-text-dim);
  background: transparent;
  cursor: pointer;
}
.documents-views button:hover {
  color: var(--dp-text);
}
.documents-views button.is-active {
  color: var(--dp-text);
  background: var(--dp-panel);
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.35);
}

/* En-têtes triables (Liste) */
.documents-sort {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  padding: 0;
  border: 0;
  color: inherit;
  background: transparent;
  font: inherit;
  text-transform: inherit;
  letter-spacing: inherit;
  cursor: pointer;
}
.documents-sort:hover,
.documents-sort.is-active {
  color: var(--dp-text);
}

/* Icônes */
.documents-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(132px, 1fr));
  align-content: start;
  gap: 8px;
  flex: 1;
  padding: 12px;
}
.documents-tile {
  position: relative;
}
.documents-tile__open {
  display: flex;
  width: 100%;
  flex-direction: column;
  align-items: center;
  gap: 4px;
  padding: 10px 8px;
  border: 1px solid transparent;
  border-radius: 10px;
  color: inherit;
  background: transparent;
  font: inherit;
  text-align: center;
  cursor: pointer;
}
.documents-tile__open:hover,
.documents-tile__open:focus-visible {
  border-color: var(--dp-line-strong);
  background: var(--dp-bg);
  outline: none;
}
.documents-tile__preview {
  position: relative;
  display: grid;
  width: 88px;
  height: 88px;
  place-items: center;
  overflow: hidden;
  margin-bottom: 4px;
  border-radius: 12px;
  color: var(--dp-text-2);
  background: var(--dp-bg);
}
.documents-tile__preview img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}
/* Grandes icônes : vignettes larges pour mieux voir les aperçus. */
.documents-grid.is-large {
  grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
  gap: 12px;
}
.documents-grid.is-large .documents-tile__open {
  padding: 10px;
}
.documents-grid.is-large .documents-tile__preview {
  width: 100%;
  height: auto;
  aspect-ratio: 4 / 3;
  margin-bottom: 6px;
  border: 1px solid var(--dp-line);
}
.documents-grid.is-large .documents-tile__open strong {
  font-size: 13px;
}
.documents-tile__pdf {
  width: 100%;
  height: 100%;
  border: 0;
  background: #fff;
  /* Aperçu seulement : le clic ouvre le fichier comme sur les autres vignettes. */
  pointer-events: none;
}
.documents-tile__preview[data-tone='folder'] {
  color: var(--dp-warn);
  background: var(--dp-warn-soft);
}
.documents-tile__preview[data-tone='pdf'] {
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}
.documents-tile__preview[data-tone='doc'] {
  color: var(--dp-info);
  background: var(--dp-info-soft);
}
.documents-tile__preview[data-tone='sheet'] {
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.documents-tile__preview[data-tone='slides'] {
  color: var(--dp-warn);
  background: var(--dp-warn-soft);
}
.documents-tile__ext {
  position: absolute;
  right: 5px;
  bottom: 5px;
  padding: 0 5px;
  border-radius: 4px;
  color: var(--dp-text);
  background: color-mix(in srgb, var(--dp-panel) 85%, transparent);
  font-size: 9px;
  font-weight: 700;
  text-transform: uppercase;
}
.documents-tile__open strong {
  display: -webkit-box;
  max-width: 100%;
  overflow: hidden;
  font-size: 12px;
  font-weight: 600;
  line-height: 1.3;
  word-break: break-word;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
}
.documents-tile__open small {
  color: var(--dp-text-dim);
  font-size: 10px;
}
.documents-tile__more {
  position: absolute;
  top: 6px;
  right: 6px;
  display: grid;
  width: 24px;
  height: 24px;
  place-items: center;
  border: 0;
  border-radius: 6px;
  color: var(--dp-text-dim);
  background: var(--dp-panel);
  opacity: 0;
  cursor: pointer;
}
.documents-tile:hover .documents-tile__more,
.documents-tile__more:focus-visible {
  opacity: 1;
}
.documents-tile__more:hover {
  color: var(--dp-text);
}

/* Colonnes */
.documents-panel.is-columns {
  overflow: hidden;
}
.documents-columns {
  display: flex;
  flex: 1;
  min-height: 280px;
  overflow-x: auto;
}
.documents-column {
  display: flex;
  flex: 0 0 220px;
  flex-direction: column;
  gap: 1px;
  min-height: 0;
  overflow-y: auto;
  padding: 6px 6px 28px;
  border-right: 1px solid var(--dp-line);
}
.documents-column__empty {
  margin: 10px 8px;
  color: var(--dp-text-dim);
  font-size: 11px;
}
.documents-column__item {
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 5px 7px;
  border: 0;
  border-radius: 6px;
  color: var(--dp-text-2);
  background: transparent;
  font: inherit;
  font-size: 12px;
  text-align: left;
  cursor: pointer;
}
.documents-column__item > span:not(.iconify) {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.documents-column__item:hover {
  color: var(--dp-text);
  background: var(--dp-bg);
}
.documents-column__item.is-open {
  color: var(--dp-text);
  background: var(--dp-bg);
}
.documents-column__item.is-selected,
.documents-column:last-of-type .documents-column__item.is-open {
  color: var(--dp-on-accent);
  background: var(--dp-accent);
}
.documents-column__icon {
  flex-shrink: 0;
}
.documents-column__icon[data-tone='folder'] {
  color: var(--dp-warn);
}
.documents-column__icon[data-tone='pdf'] {
  color: var(--dp-danger);
}
.documents-column__icon[data-tone='doc'] {
  color: var(--dp-info);
}
.documents-column__icon[data-tone='sheet'],
.documents-column__icon[data-tone='image'] {
  color: var(--dp-accent);
}
.documents-column__item.is-selected .documents-column__chevron {
  color: inherit;
}
.documents-column__chevron {
  flex-shrink: 0;
  color: var(--dp-text-dim);
}
.documents-detail {
  flex: 1 0 260px;
  align-items: center;
  gap: 10px;
  padding: 18px 16px;
  border-right: 0;
  text-align: center;
}
.documents-detail__preview {
  display: grid;
  width: 140px;
  height: 140px;
  flex-shrink: 0;
  place-items: center;
  overflow: hidden;
  border-radius: 16px;
  color: var(--dp-text-2);
  background: var(--dp-bg);
}
.documents-detail__preview img {
  width: 100%;
  height: 100%;
  object-fit: contain;
}
.documents-detail__preview[data-tone='pdf'] {
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}
.documents-detail__preview[data-tone='doc'] {
  color: var(--dp-info);
  background: var(--dp-info-soft);
}
.documents-detail__preview[data-tone='sheet'] {
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.documents-detail__preview[data-tone='slides'] {
  color: var(--dp-warn);
  background: var(--dp-warn-soft);
}
.documents-detail__name {
  max-width: 100%;
  font-size: 13px;
  word-break: break-word;
}
.documents-detail__info {
  display: grid;
  width: 100%;
  grid-template-columns: auto minmax(0, 1fr);
  gap: 5px 10px;
  margin: 4px 0 0;
  padding-top: 10px;
  border-top: 1px solid var(--dp-line);
  font-size: 11px;
  text-align: left;
}
.documents-detail__info dt {
  color: var(--dp-text-dim);
}
.documents-detail__info dd {
  margin: 0;
  overflow-wrap: anywhere;
}
.documents-detail__actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: center;
  gap: 6px;
  margin-top: 4px;
}

/* Menu contextuel */
.documents-menu {
  position: fixed;
  z-index: 1000;
  display: grid;
  min-width: 200px;
  max-width: 280px;
  padding: 5px;
  border: 1px solid var(--dp-line-strong);
  border-radius: 10px;
  color: var(--dp-text);
  background: var(--dp-panel);
  box-shadow: 0 14px 40px rgba(0, 0, 0, 0.5);
}
.documents-menu__title {
  overflow: hidden;
  margin: 2px 8px 5px;
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.documents-menu button {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 7px 8px;
  border: 0;
  border-radius: 6px;
  color: inherit;
  background: transparent;
  font: inherit;
  font-size: 12px;
  text-align: left;
  cursor: pointer;
}
.documents-menu button:hover,
.documents-menu button:focus-visible {
  color: var(--dp-on-accent);
  background: var(--dp-accent);
  outline: none;
}
.documents-menu button.is-danger {
  color: var(--dp-danger);
}
.documents-menu button.is-danger:hover,
.documents-menu button.is-danger:focus-visible {
  color: #fff;
  background: var(--dp-danger);
}
.documents-menu hr {
  margin: 4px 2px;
  border: 0;
  border-top: 1px solid var(--dp-line);
}
/* Visionneuse */
.documents-viewer {
  width: min(1100px, calc(100vw - 32px));
  height: min(820px, calc(100dvh - 32px));
  max-width: none;
  max-height: none;
  margin: auto;
  padding: 0;
  overflow: hidden;
  border: 1px solid var(--dp-line-strong);
  border-radius: 16px;
  color: var(--dp-text);
  background: var(--dp-panel);
  box-shadow: 0 24px 80px rgba(0, 0, 0, 0.6);
}
.documents-viewer::backdrop {
  background: rgba(0, 0, 0, 0.7);
}
/* Plein écran de secours : toute la fenêtre. */
.documents-viewer.is-expanded {
  width: 100vw;
  height: 100dvh;
  border: 0;
  border-radius: 0;
}
.documents-viewer__stage {
  display: flex;
  width: 100%;
  height: 100%;
  flex-direction: column;
  background: var(--dp-panel);
}
.documents-viewer__stage.is-fullscreen {
  background: #000;
}
.documents-viewer__bar {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 12px;
  border-bottom: 1px solid var(--dp-line);
  background: var(--dp-panel);
}
.documents-viewer__bar .documents-icon {
  width: 30px;
  height: 30px;
}
.documents-viewer__title {
  display: grid;
  flex: 1;
  min-width: 0;
}
.documents-viewer__title h2 {
  overflow: hidden;
  margin: 0;
  font-size: 13px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.documents-viewer__title small {
  color: var(--dp-text-dim);
  font-size: 11px;
}
.documents-viewer__tools {
  display: flex;
  gap: 2px;
}
.documents-viewer__tools button {
  display: grid;
  width: 32px;
  height: 32px;
  place-items: center;
  border: 0;
  border-radius: 8px;
  color: var(--dp-text-2);
  background: transparent;
  cursor: pointer;
}
.documents-viewer__tools button:hover,
.documents-viewer__tools button[aria-pressed='true'] {
  color: var(--dp-text);
  background: var(--dp-bg);
}
.documents-viewer__content {
  position: relative;
  display: flex;
  flex: 1;
  min-height: 0;
  align-items: center;
  justify-content: center;
  overflow: hidden;
  background: var(--dp-bg);
}
.documents-viewer__stage.is-fullscreen .documents-viewer__content {
  background: #000;
}
.documents-viewer__content > img,
.documents-viewer__content > video {
  max-width: 100%;
  max-height: 100%;
  object-fit: contain;
}
.documents-viewer__content > iframe {
  width: 100%;
  height: 100%;
  border: 0;
  background: #fff;
}
.documents-viewer__audio,
.documents-viewer__none {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 12px;
  padding: 24px;
  color: var(--dp-text-2);
  text-align: center;
}
.documents-viewer__none p {
  margin: 0;
  color: var(--dp-text-dim);
  font-size: 12px;
}
.documents-viewer__text {
  width: 100%;
  height: 100%;
  overflow: auto;
  padding: 18px 22px;
}
.documents-viewer__text pre {
  margin: 0;
  color: var(--dp-text);
  font-family: ui-monospace, 'Cascadia Code', Consolas, monospace;
  font-size: 12px;
  line-height: 1.55;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}
.documents-viewer__state {
  display: grid;
  height: 100%;
  margin: 0;
  place-items: center;
  color: var(--dp-text-dim);
}
.documents-viewer__nav {
  position: absolute;
  top: 50%;
  z-index: 1;
  display: grid;
  width: 40px;
  height: 40px;
  place-items: center;
  border: 1px solid var(--dp-line-strong);
  border-radius: 999px;
  color: var(--dp-text);
  background: color-mix(in srgb, var(--dp-panel) 88%, transparent);
  transform: translateY(-50%);
  opacity: 0.75;
  cursor: pointer;
}
.documents-viewer__nav:hover {
  opacity: 1;
}
.documents-viewer__nav--prev {
  left: 12px;
}
.documents-viewer__nav--next {
  right: 12px;
}
/* PDF : flèches en bas, pour ne pas cacher la barre du lecteur. */
.documents-viewer__content[data-kind='pdf'] .documents-viewer__nav {
  top: auto;
  bottom: 14px;
  transform: none;
}
.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip: rect(0 0 0 0);
  white-space: nowrap;
}
/* Popup des accès (ConfirmDialog) : libellés et champs comme les formulaires de
   l'Hôpital, interrupteur pour « peuvent modifier », résumé en bandeau. */
.documents-access-form {
  display: grid;
  gap: 14px;
  padding: 20px 24px 22px;
  background: var(--dp-panel);
}
.documents-access__intro {
  margin: 0;
  color: var(--dp-text-dim);
  font-size: 11.5px;
  line-height: 1.5;
}
.documents-access-form .documents-multiselect {
  gap: 7px;
}
.documents-access-form .documents-field__label {
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.documents-access-form .documents-multiselect__control {
  border-color: var(--dp-line);
  border-radius: 10px;
  background: var(--dp-panel-2);
  transition:
    border-color 0.15s ease,
    box-shadow 0.15s ease;
}
.documents-access-form .documents-multiselect__control:hover {
  border-color: var(--dp-line-strong);
}
.documents-access-form .documents-multiselect__control:focus-visible,
.documents-access-form .documents-multiselect.is-open .documents-multiselect__control {
  border-color: var(--dp-accent-line);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--dp-accent) 16%, transparent);
}
.documents-access-form .documents-access__editors {
  align-items: center;
  justify-content: space-between;
  gap: 14px;
  margin: 0;
  padding: 11px 13px;
  border-radius: 12px;
  background: var(--dp-panel-2);
}
.documents-access-form .documents-access__editors:has(input:checked) {
  border-color: var(--dp-line);
  background: var(--dp-panel-2);
}
.documents-access-form .documents-access__editors strong {
  color: var(--dp-text);
  font-size: 12px;
  font-weight: 650;
}
.documents-access-form .documents-access__editors small {
  font-size: 10.5px;
  line-height: 1.45;
}
/* Interrupteur dessiné : piste grise, vert une fois coché. */
.documents-access-form .documents-access__editors input {
  position: relative;
  flex-shrink: 0;
  width: 34px;
  height: 20px;
  margin: 0;
  border-radius: 999px;
  background: var(--dp-line-strong);
  cursor: pointer;
  appearance: none;
  -webkit-appearance: none;
  transition: background 0.18s ease;
}
.documents-access-form .documents-access__editors input::after {
  content: '';
  position: absolute;
  top: 3px;
  left: 3px;
  width: 14px;
  height: 14px;
  border-radius: 50%;
  background: var(--dp-text);
  transition: transform 0.18s ease;
}
.documents-access-form .documents-access__editors input:checked {
  background: var(--dp-accent);
}
.documents-access-form .documents-access__editors input:checked::after {
  transform: translateX(14px);
  background: var(--dp-on-accent);
}
.documents-access-form .documents-access__editors input:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}
.documents-access-form .documents-access__summary {
  align-items: center;
  padding: 9px 12px;
  border-radius: 10px;
  font-size: 11.5px;
  font-weight: 550;
}
.documents-access-form .documents-access__summary.is-open {
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.documents-access-form .documents-access__summary.is-restricted {
  color: var(--dp-warn);
  background: var(--dp-warn-soft);
}
.documents-access-form .documents-access__summary > .iconify {
  margin-top: 0;
}
.documents-access-form .documents-access__inherited {
  border-color: transparent;
  border-radius: 10px;
  font-size: 11.5px;
}
/* « Ouvrir à tous », au pied de la popup commune : même allure que « Annuler ». */
.documents-access__clear {
  display: inline-flex;
  min-height: 40px;
  align-items: center;
  justify-content: center;
  gap: 6px;
  margin-right: 0;
  padding: 0 16px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  color: var(--dp-text-2);
  background: transparent;
  font: inherit;
  font-size: 13px;
  font-weight: 650;
  cursor: pointer;
  transition: all 0.16s ease;
}
/* Retirer toutes les restrictions : rouge au survol. */
.documents-access__clear:hover:not(:disabled) {
  border-color: var(--dp-danger-line);
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}
.documents-access__clear:disabled {
  cursor: not-allowed;
  opacity: 0.6;
}
/* Popups Renommer / Nouveau dossier / Déplacer (ConfirmDialog). */
.documents-popup-form {
  display: grid;
  gap: 12px;
  padding: 20px 24px 22px;
  background: var(--dp-panel);
}
.documents-popup-field {
  display: grid;
  gap: 7px;
}
.documents-popup-field > span {
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.documents-popup-field input {
  height: 40px;
  padding: 0 12px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  color: var(--dp-text);
  background: var(--dp-panel-2);
  font: inherit;
  font-size: 13px;
  transition:
    border-color 0.15s ease,
    box-shadow 0.15s ease;
}
.documents-popup-field input:hover {
  border-color: var(--dp-line-strong);
}
.documents-popup-field input:focus {
  border-color: var(--dp-accent-line);
  outline: none;
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--dp-accent) 16%, transparent);
}
.documents-popup-form .documents-move {
  gap: 2px;
  max-height: 340px;
  padding: 6px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
}
.documents-popup-form .documents-move__option {
  min-height: 34px;
  padding: 0 10px 0 calc(10px + var(--depth) * 16px);
  border-radius: 8px;
  font-size: 12.5px;
  transition: background 0.12s ease;
}
.documents-popup-form .documents-move__option:hover:not(.is-disabled) {
  color: var(--dp-text);
  background: color-mix(in srgb, var(--dp-lift) 5%, transparent);
}
.documents-popup-form .documents-move__option.is-selected {
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
  box-shadow: inset 3px 0 0 var(--dp-accent);
}

/* Visionneuse : même cadre que la popup commune, outils ronds, pager dans la barre. */
.documents-viewer {
  border-radius: 18px;
  background: var(--dp-panel);
  box-shadow: 0 30px 90px rgba(0, 0, 0, 0.6);
}
.documents-viewer::backdrop {
  background: rgba(5, 8, 11, 0.72);
  backdrop-filter: blur(8px);
}
.documents-viewer__bar {
  gap: 14px;
  padding: 14px 16px 14px 18px;
  background: var(--dp-panel-2);
}
.documents-viewer__bar .documents-icon {
  width: 38px;
  height: 38px;
  border-radius: 10px;
}
.documents-viewer__title {
  gap: 3px;
}
.documents-viewer__title h2 {
  font-size: 14px;
  font-weight: 700;
}
.documents-viewer__title small {
  display: flex;
  align-items: center;
  gap: 7px;
  font-variant-numeric: tabular-nums;
}
.documents-viewer__ext {
  padding: 1px 7px;
  border-radius: 999px;
  color: var(--dp-text-2);
  background: var(--dp-panel);
  font-size: 9.5px;
  font-weight: 700;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.documents-viewer__pager {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  padding: 3px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  background: var(--dp-panel);
}
.documents-viewer__pager span {
  min-width: 44px;
  color: var(--dp-text-2);
  font-size: 11px;
  font-weight: 650;
  text-align: center;
  font-variant-numeric: tabular-nums;
}
.documents-viewer__pager button {
  display: grid;
  width: 28px;
  height: 28px;
  place-items: center;
  border: 0;
  border-radius: 999px;
  color: var(--dp-text-2);
  background: transparent;
  cursor: pointer;
}
.documents-viewer__pager button:hover {
  color: var(--dp-text);
  background: var(--dp-panel-2);
}
.documents-viewer__tools {
  align-items: center;
  gap: 4px;
}
.documents-viewer__tools button {
  width: 34px;
  height: 34px;
  border-radius: 999px;
  transition:
    background 0.15s ease,
    color 0.15s ease;
}
.documents-viewer__tools button:hover,
.documents-viewer__tools button[aria-pressed='true'] {
  background: var(--dp-panel);
}
.documents-viewer__sep {
  width: 1px;
  height: 20px;
  margin: 0 4px;
  background: var(--dp-line);
}
.documents-viewer__tools .documents-viewer__close {
  border: 1px solid var(--dp-line);
}
.documents-viewer__tools .documents-viewer__close:hover {
  border-color: var(--dp-danger-line);
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}
.documents-viewer__content {
  background: var(--dp-bg);
}
.documents-viewer__none {
  gap: 10px;
}
.documents-viewer__none strong {
  color: var(--dp-text);
  font-size: 14px;
}
/* ---- Refonte : recherche et actions dans le header, page à plat, arborescence
   et panneau en cartes arrondies, liste plus aérée. ---- */
.documents-header__chip {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  padding: 5px 11px;
  border: 1px solid var(--dp-accent-line);
  border-radius: 999px;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
  font-size: 11px;
  font-weight: 650;
  white-space: nowrap;
}
.documents-header__chip.is-readonly {
  border-color: var(--dp-line);
  color: var(--dp-text-2);
  background: var(--dp-panel);
}
.documents-header__actions {
  display: flex;
  gap: 6px;
}
.documents-header__button {
  display: inline-flex;
  height: 30px;
  align-items: center;
  gap: 6px;
  padding: 0 13px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  color: var(--dp-text);
  background: var(--dp-panel);
  font: inherit;
  font-size: 11.5px;
  font-weight: 650;
  white-space: nowrap;
  cursor: pointer;
  transition:
    border-color 0.15s ease,
    background 0.15s ease;
}
.documents-header__button:hover:not(:disabled) {
  border-color: var(--dp-line-strong);
  background: var(--dp-panel-2);
}
.documents-header__button.is-primary {
  border-color: transparent;
  color: color-mix(in srgb, var(--dp-accent) 15%, var(--dp-on-accent));
  background: var(--dp-accent);
}
.documents-header__button.is-primary:hover:not(:disabled) {
  border-color: transparent;
  background: var(--dp-accent);
  filter: brightness(1.08);
}
.documents-header__button:disabled {
  opacity: 0.6;
  cursor: progress;
}
.header-search :deep(code),
.documents-header__chip code {
  padding: 1px 5px;
  border-radius: 4px;
  background: var(--dp-panel-2);
  font-size: 10.5px;
}

.documents-page {
  gap: 14px;
  padding: 18px 20px 20px;
  background: var(--dp-bg);
}
.documents-body {
  grid-template-columns: minmax(200px, 250px) minmax(0, 1fr);
  gap: 14px;
}

/* Arborescence */
.documents-tree {
  gap: 2px;
  padding: 8px;
  border-radius: 14px;
}
.documents-tree__row {
  min-height: 32px;
  padding: 0 10px;
  border-radius: 9px;
  transition:
    background 0.12s ease,
    color 0.12s ease;
}
.documents-tree__row:hover {
  background: var(--dp-panel-2);
}
.documents-tree__row.is-current {
  box-shadow: inset 3px 0 0 var(--dp-accent);
}
.documents-tree__row small {
  min-width: 18px;
  padding: 0 6px;
  border-radius: 999px;
  background: var(--dp-panel-2);
  font-weight: 650;
  text-align: center;
}
.documents-tree__row.is-current small {
  color: var(--dp-accent);
  background: color-mix(in srgb, var(--dp-accent) 14%, transparent);
}

/* Panneau du dossier */
.documents-panel {
  border-radius: 14px;
}
.documents-panel__head {
  align-items: center;
  min-height: 54px;
  padding: 10px 16px;
}
.documents-panel__head h2 {
  font-size: 14px;
  font-weight: 700;
}
.documents-views {
  gap: 2px;
  padding: 3px;
  border-radius: 999px;
  background: var(--dp-panel-2);
}
.documents-views button {
  width: 30px;
  height: 26px;
  border-radius: 999px;
}
.documents-views button:hover {
  background: var(--dp-panel);
}

/* Liste */
.documents-table__head {
  padding-top: 10px;
  padding-bottom: 8px;
  font-size: 9.5px;
  font-weight: 700;
  letter-spacing: 0.06em;
}
.documents-table__head,
.documents-row {
  padding: 0 16px;
}
.documents-row {
  border-top-color: color-mix(in srgb, var(--dp-line) 70%, transparent);
  transition: background 0.12s ease;
}
.documents-row:hover {
  background: var(--dp-panel-2);
}
.documents-row__name {
  padding: 10px 0;
}

.documents-table {
  padding-bottom: 20px;
}
.documents-table__head {
  position: sticky;
  top: 0;
  z-index: 2;
  grid-template-columns: minmax(0, 1fr) 90px 150px 72px;
  border-bottom: 1px solid var(--dp-line);
  background: var(--dp-panel);
}
.documents-row {
  position: relative;
  grid-template-columns: minmax(0, 1fr) 90px 150px 72px;
  margin: 0 8px;
  padding: 0 8px 0 10px;
  border-top: 0;
  border-radius: 10px;
}
.documents-row + .documents-row {
  margin-top: 2px;
}
.documents-table__head + .documents-row {
  margin-top: 6px;
}
.documents-row__name {
  gap: 12px;
  padding: 8px 0;
}
.documents-row .documents-icon {
  width: 36px;
  height: 36px;
  border-radius: 10px;
}
.documents-row__label strong {
  font-size: 13px;
  font-weight: 650;
}
.documents-row__name:hover strong {
  color: var(--dp-text);
}
.documents-row__meta {
  font-size: 11.5px;
}
.documents-row .documents-actions {
  opacity: 0;
  transition: opacity 0.12s ease;
}
.documents-row:hover .documents-actions,
.documents-row:focus-within .documents-actions,
.documents-row.is-checked .documents-actions {
  opacity: 1;
}
.documents-actions button {
  border-radius: 999px;
}
.documents-actions button:hover {
  background: var(--dp-panel);
}
.documents-row.is-checked {
  background: var(--dp-accent-soft);
  box-shadow: inset 3px 0 0 var(--dp-accent);
}
.documents-row.is-drop-target {
  background: var(--dp-accent-soft);
  box-shadow: inset 0 0 0 1px var(--dp-accent-line);
}
.documents-tag {
  padding: 1px 6px;
  border-color: var(--dp-line);
  background: var(--dp-panel-2);
  font-weight: 650;
}

/* Icônes */
.documents-grid {
  grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
  gap: 10px;
  padding: 16px;
}
.documents-tile__open {
  gap: 3px;
  height: 100%;
  padding: 16px 10px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background: var(--dp-panel-2);
  transition:
    border-color 0.12s ease,
    background 0.12s ease,
    transform 0.12s ease,
    box-shadow 0.12s ease;
}
.documents-tile__open:hover,
.documents-tile__open:focus-visible {
  border-color: var(--dp-line-strong);
  background: var(--dp-panel-2);
  box-shadow: 0 8px 22px -14px rgb(0 0 0 / 0.7);
  transform: translateY(-1px);
}
.documents-tile__preview {
  width: 76px;
  height: 76px;
  margin-bottom: 8px;
  border-radius: 16px;
  background: var(--dp-panel);
}
.documents-tile__ext {
  right: 6px;
  bottom: 6px;
  padding: 1px 6px;
  border-radius: 999px;
  background: color-mix(in srgb, var(--dp-bg) 80%, transparent);
  font-size: 8.5px;
  letter-spacing: 0.04em;
}
.documents-tile__open strong {
  font-size: 12.5px;
}
.documents-tile__open small {
  font-size: 10.5px;
}
.documents-tile__check {
  top: 10px;
  left: 10px;
}
.documents-tile__more {
  top: 8px;
  right: 8px;
  width: 26px;
  height: 26px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  background: var(--dp-panel);
}
.documents-tile.is-checked .documents-tile__open {
  border-color: var(--dp-accent-line);
  background: var(--dp-accent-soft);
}
.documents-tile.is-drop-target .documents-tile__open {
  border-color: var(--dp-accent);
  border-style: dashed;
  background: var(--dp-accent-soft);
}

/* Grandes icônes : vignette pleine largeur, nom et taille dessous. */
.documents-grid.is-large {
  grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
  gap: 14px;
}
.documents-grid.is-large .documents-tile__open {
  align-items: stretch;
  gap: 2px;
  overflow: hidden;
  padding: 0 0 12px;
  text-align: left;
}
.documents-grid.is-large .documents-tile__preview {
  width: 100%;
  margin: 0 0 10px;
  border: 0;
  border-bottom: 1px solid var(--dp-line);
  border-radius: 0;
}
.documents-grid.is-large .documents-tile__preview[data-tone='folder'] {
  background: color-mix(in srgb, var(--dp-warn) 9%, var(--dp-panel));
}
.documents-grid.is-large .documents-tile__open strong,
.documents-grid.is-large .documents-tile__open small {
  padding: 0 14px;
}
.documents-grid.is-large .documents-tile__open strong {
  display: block;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.documents-grid.is-large .documents-tile__ext {
  right: 10px;
  bottom: 10px;
}
.documents-grid.is-large .documents-tile__check {
  top: 12px;
  left: 12px;
}
.documents-grid.is-large .documents-tile__more {
  top: 10px;
  right: 10px;
}

/* Colonnes */
.documents-column {
  flex-basis: 250px;
  gap: 2px;
  padding: 8px 8px 28px;
}
.documents-column__empty {
  margin: 12px 10px;
}
.documents-column__item {
  gap: 9px;
  min-height: 34px;
  padding: 0 10px;
  border-radius: 9px;
  font-size: 12.5px;
  transition:
    background 0.12s ease,
    color 0.12s ease;
}
.documents-column__item:hover {
  background: var(--dp-panel-2);
}
.documents-column__item.is-open {
  color: var(--dp-text);
  background: var(--dp-panel-2);
  font-weight: 600;
}
.documents-column__item.is-selected,
.documents-column:last-of-type .documents-column__item.is-open {
  color: var(--dp-text);
  background: var(--dp-accent-soft);
  box-shadow: inset 3px 0 0 var(--dp-accent);
}
.documents-column__item.is-selected .documents-column__chevron,
.documents-column__item.is-open .documents-column__chevron {
  color: var(--dp-text-2);
}
.documents-column.is-drop-target,
.documents-column__item.is-drop-target {
  background: var(--dp-accent-soft);
}

/* Aperçu du fichier (Colonnes) */
.documents-detail {
  gap: 12px;
  padding: 20px 18px;
}
.documents-detail__preview {
  width: 100%;
  max-width: 260px;
  height: auto;
  aspect-ratio: 4 / 3;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
}
.documents-detail__name {
  font-size: 14px;
  font-weight: 700;
}
.documents-detail__info {
  gap: 8px 12px;
  padding: 12px 14px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
}
.documents-detail__info dt {
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.documents-detail__actions {
  gap: 8px;
}

/* Icônes : grande icône du type, sans cadre ; la carte n'apparaît qu'au survol. */
.documents-grid:not(.is-large) {
  grid-template-columns: repeat(auto-fill, minmax(132px, 1fr));
  gap: 6px;
}
.documents-grid:not(.is-large) .documents-tile__open {
  gap: 2px;
  padding: 14px 8px 12px;
  border-color: transparent;
  background: transparent;
}
.documents-grid:not(.is-large) .documents-tile__open:hover,
.documents-grid:not(.is-large) .documents-tile__open:focus-visible {
  border-color: var(--dp-line);
  background: var(--dp-panel-2);
  box-shadow: none;
  transform: none;
}
.documents-grid:not(.is-large) .documents-tile.is-checked .documents-tile__open {
  border-color: var(--dp-accent-line);
  background: var(--dp-accent-soft);
}
.documents-grid:not(.is-large) .documents-tile.is-drop-target .documents-tile__open {
  border-color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
/* Même pastille que la Liste, en plus grand ; le type en bas à droite. */
.documents-grid:not(.is-large) .documents-tile__preview {
  width: 68px;
  height: 68px;
  overflow: visible;
  margin-bottom: 10px;
  border-radius: 18px;
  color: var(--dp-text-2);
  background: var(--dp-panel-2);
}
.documents-grid:not(.is-large) .documents-tile__preview[data-tone='folder'],
.documents-grid:not(.is-large) .documents-tile__preview[data-tone='slides'] {
  color: var(--dp-warn);
  background: var(--dp-warn-soft);
}
.documents-grid:not(.is-large) .documents-tile__preview[data-tone='pdf'] {
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}
.documents-grid:not(.is-large) .documents-tile__preview[data-tone='doc'] {
  color: var(--dp-info);
  background: var(--dp-info-soft);
}
.documents-grid:not(.is-large) .documents-tile__preview[data-tone='sheet'],
.documents-grid:not(.is-large) .documents-tile__preview[data-tone='image'] {
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.documents-grid:not(.is-large) .documents-tile__ext {
  right: -6px;
  bottom: -4px;
  padding: 1px 6px;
  border: 2px solid var(--dp-panel);
  border-radius: 999px;
  color: var(--dp-text);
  background: var(--dp-line-strong);
  font-size: 8.5px;
  letter-spacing: 0.05em;
}
.documents-grid:not(.is-large) .documents-tile__open:hover .documents-tile__ext {
  border-color: var(--dp-panel-2);
}
.documents-grid:not(.is-large) .documents-tile__open strong {
  padding: 0 2px;
  font-size: 12px;
}
.documents-grid.is-large .documents-tile__preview[data-tone='pdf'] {
  background: color-mix(in srgb, var(--dp-danger) 8%, var(--dp-panel));
}
.documents-grid.is-large .documents-tile__preview[data-tone='doc'] {
  background: color-mix(in srgb, var(--dp-info) 8%, var(--dp-panel));
}
.documents-grid.is-large .documents-tile__ext {
  border: 1px solid var(--dp-line);
}

/* Aperçu (Colonnes) : la vraie page du PDF */
.documents-detail__preview {
  max-width: 300px;
  aspect-ratio: 3 / 4;
  background: var(--dp-panel-2);
}
.documents-detail__preview:has(img) {
  aspect-ratio: 4 / 3;
}
.documents-detail__preview[data-tone]:not(:has(iframe, img)) {
  max-width: 240px;
  aspect-ratio: 4 / 3;
}

/* Liste : titres de colonnes un peu plus lisibles */
.documents-table__head {
  padding-top: 12px;
  padding-bottom: 10px;
  font-size: 11px;
}
.documents-table__head .documents-sort :deep(.iconify) {
  font-size: 13px !important;
}
</style>

<style>
/* Popup des accès : les listes déroulantes peuvent dépasser du cadre. */
.confirm-panel:has(.documents-access-form) {
  overflow: visible;
}
.confirm-panel:has(.documents-access-form) > .confirm-header {
  border-radius: 16px 16px 0 0;
}
.confirm-panel:has(.documents-access-form) > .confirm-footer {
  border-radius: 0 0 16px 16px;
}
</style>
