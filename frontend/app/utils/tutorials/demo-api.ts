/**
 * Exemples des visites guidées, ajoutés aux réponses de l'API dans ce navigateur
 * seulement (plugin tutorial-demo.client) : rien n'est enregistré ni envoyé.
 * Les éléments d'exemple ont des identifiants négatifs et « Exemple » dans leur nom.
 */
import type { Agent } from '~/utils/agent'

// Réponses JSON de l'API, complétées telles quelles : leur forme varie d'une
// adresse à l'autre et n'est pas vérifiée ici.
// eslint-disable-next-line @typescript-eslint/no-explicit-any
type Json = Record<string, any>

const GRADE = { name: 'Grade d’exemple', color: '#3b82f6', level: 99 }

const iso = (offsetDays = 0, hour?: number) => {
  const date = new Date()
  date.setDate(date.getDate() + offsetDays)
  if (hour !== undefined) date.setHours(hour, 0, 0, 0)
  return date.toISOString()
}
const day = (offsetDays = 0) => iso(offsetDays).slice(0, 10)
// eslint-disable-next-line @typescript-eslint/no-explicit-any
const list = (value: unknown): any[] => (Array.isArray(value) ? value : [])

/* ---------- Employés (Dispatch, RH, Pôles & Spé, Formation) ---------- */

const PEOPLE = [
  { id: -1, first: 'Alex', last: 'Exemple', phone: '555-0101', emojis: ['💉', '🚑'] },
  { id: -2, first: 'Sam', last: 'Exemple', phone: '555-0102', emojis: ['🩺'] },
  { id: -3, first: 'Charlie', last: 'Exemple', phone: '555-0103', emojis: [] },
]

function demoAgent(person: (typeof PEOPLE)[number]): Agent {
  return {
    id: person.id,
    first_name: person.first,
    last_name: person.last,
    display_name: null,
    phone: person.phone,
    email: null,
    arrival_date: day(-30),
    gender: null,
    birth_date: '1995-06-15',
    diploma: true,
    boat_license: false,
    boat_license_date: null,
    helicopter_license: false,
    helicopter_license_date: null,
    competencies: person.emojis,
    is_active: true,
    is_temporary: false,
    account_user_id: null,
    account_username: null,
    grade_id: -1,
    grade_name: GRADE.name,
    grade_level: GRADE.level,
    grade_color: GRADE.color,
    grade_permissions: [],
    astreinte_validated: false,
  }
}

function employees(data: unknown) {
  return [...list(data), ...PEOPLE.map(demoAgent)]
}

/** Détail d'une tuile d'exemple (double-clic sur le Dispatch). */
function employeeProfile(id: number): Json | null {
  const person = PEOPLE.find((item) => item.id === id)
  if (!person) return null
  return {
    id,
    first_name: person.first,
    last_name: person.last,
    display_name: null,
    phone: person.phone,
    birth_date: '1995-06-15',
    age: 31,
    grade_name: GRADE.name,
    grade_color: GRADE.color,
    competencies: person.emojis,
    avatar_url: null,
    profile_message: 'Tuile d’exemple de la visite guidée.',
    trainings: [
      { id: -1, name: 'Pôle d’exemple', emoji: '🧪', category: 'pole', status: 'lead' },
      {
        id: -2,
        name: 'Spécialité d’exemple',
        emoji: '🚁',
        category: 'specialty',
        status: 'in_progress',
      },
    ],
    astreinte_validated: false,
    can_validate_astreinte: false,
  }
}

/* ---------- Hôpital : morgue ---------- */

function morgue(data: Json) {
  const entry = {
    affiliation: 'Civil',
    info_shareable: false,
    examiner_id: -1,
    examiner_name: 'Alex Exemple',
    emergency_contacts: 'Famille Exemple · 555-0199',
    recoverable: false,
    incinerated_at: null,
    coffined_at: null,
    report_document_id: null,
    report_generated_at: null,
  }
  return {
    ...data,
    is_forensic: true,
    can_manage_autopsy: true,
    examiners: [...list(data.examiners), { id: -1, name: 'Alex Exemple' }],
    entries: [
      ...list(data.entries),
      {
        ...entry,
        id: -1,
        death_date: day(-1),
        identity: 'Défunt Exemple',
        cid: '829-10462',
        autopsy_done: true,
      },
      {
        ...entry,
        id: -2,
        death_date: day(-3),
        identity: 'Cercueil Exemple',
        cid: '',
        autopsy_done: true,
        coffined_at: iso(-2),
        recoverable: true,
      },
      {
        ...entry,
        id: -3,
        death_date: day(-5),
        identity: 'Urne Exemple',
        cid: '',
        autopsy_done: true,
        incinerated_at: iso(-4),
      },
    ],
  }
}

/** Rapport d'autopsie d'un défunt d'exemple : brouillon pré-rempli, jamais enregistré. */
function autopsyReport(id: number): Json {
  return {
    entry_id: id,
    data: {
      report_date: day(),
      examiner_name: 'Dr. Alex Exemple',
      patient_name: 'Défunt Exemple',
      patient_cid: id === -1 ? '829-10462' : '',
      autopsy_at: '',
      staff: [{ name: 'Dr. Alex Exemple', role: 'Autopsie' }],
      beacon: '',
      beacon_at: '',
      intervention_report: '',
      body: 'male',
      wounds: [{ points: [{ x: 0.25, y: 0.3 }], description: 'Blessure d’exemple' }],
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
      post_autopsy: 'sutures (trachée, poumons, cœur et crâne + musculaires et cutanées)',
      death_cause: '',
      manner: '',
      medical_error: '',
      events_history: '',
      death_at: '',
      signature: 'Dr. Alex Exemple',
    },
    saved: false,
    has_map: false,
    document_id: null,
    document_name: null,
    generated_at: null,
    generated_by: null,
    updated_at: null,
    updated_by: null,
  }
}

/* ---------- Agenda ---------- */

function agendaEvents(data: unknown) {
  return [
    ...list(data),
    {
      id: -1,
      title: 'Réunion d’exemple',
      starts_at: iso(0, 14),
      ends_at: iso(0, 15),
      all_day: false,
      location: 'Salle de réunion',
      description: 'Événement d’exemple de la visite guidée.',
      color: '#46996D',
    },
    {
      id: -2,
      title: 'Formation d’exemple',
      starts_at: iso(2, 0),
      ends_at: null,
      all_day: true,
      location: null,
      description: null,
      color: '#3b82f6',
    },
  ]
}

/* ---------- Documents ---------- */

function documentsPage(data: Json) {
  const file = (id: number, name: string, extension: string, folder: number | null) => ({
    id,
    folder_id: folder,
    name,
    extension,
    content_type: extension === 'pdf' ? 'application/pdf' : 'text/plain',
    size: 125_000,
    content_indexed: true,
    ocr_pending: false,
    previewable: false,
    created_by: 'Visite guidée',
    updated_by: null,
    created_at: iso(-7),
    updated_at: iso(-7),
  })
  return {
    ...data,
    folders: [
      ...list(data.folders),
      {
        id: -1,
        name: 'Dossier d’exemple',
        parent_id: null,
        grade_ids: [],
        role_ids: [],
        pole_ids: [],
        members_can_edit: false,
        created_by: 'Visite guidée',
        created_at: iso(-7),
        updated_at: iso(-7),
      },
    ],
    documents: [
      ...list(data.documents),
      file(-1, 'Procédure d’exemple', 'pdf', null),
      file(-2, 'Note d’exemple', 'txt', null),
      file(-3, 'Fiche d’exemple', 'pdf', -1),
    ],
  }
}

/* ---------- Stock ---------- */

function stockPage(data: Json) {
  const company = {
    id: -1,
    name: 'Entreprise d’exemple',
    logo_url: '',
    orderable: true,
    fleet_repair: false,
  }
  const item = (
    id: number,
    location: string,
    name: string,
    emoji: string,
    current: number,
    base: number,
  ) => ({
    id,
    location,
    position: 9999,
    name,
    emoji,
    image_url: '',
    unit_price: 25,
    unit_weight: 0.5,
    base_stock: base,
    current_stock: current,
    out_of_stock: false,
    company_ids: [-1],
    updated_at: iso(),
    is_blood: false,
    price_group_id: null,
    bulk_price: 0,
    day_price: 0,
    day_price_days: [],
  })
  return {
    ...data,
    can_manage: true,
    companies: [...list(data.companies), company],
    items: [
      ...list(data.items),
      item(-1, 'frigo', 'Article d’exemple', '💊', 4, 20),
      item(-2, 'placard', 'Bandage d’exemple', '🩹', 12, 30),
      item(-3, 'placard', 'Article épuisé d’exemple', '🧴', 0, 0),
    ],
    blood_batches: [
      ...list(data.blood_batches),
      { id: -1, expires_on: day(5), quantity: 6 },
    ],
  }
}

/* ---------- Pôles & Spé ---------- */

function trainingsPage(data: Json) {
  const options = list(data.permission_options).map((option) => option.key as string)
  const employee = (person: (typeof PEOPLE)[number]) => ({
    id: person.id,
    name: `${person.first} ${person.last}`,
    phone: person.phone,
    grade_id: -1,
    grade_name: GRADE.name,
    grade_level: GRADE.level,
    grade_color: GRADE.color,
    arrival_date: day(-30),
    in_formation: false,
    competencies: person.emojis,
  })
  return {
    ...data,
    can_manage: true,
    can_assign_lead: true,
    trainings: [
      ...list(data.trainings),
      {
        id: -1,
        name: 'Pôle d’exemple',
        emoji: '🧪',
        kind: 'general',
        category: 'pole',
        permissions: options.slice(0, 2),
      },
      {
        id: -2,
        name: 'Spécialité d’exemple',
        emoji: '🚁',
        kind: 'general',
        category: 'specialty',
        permissions: [],
      },
    ],
    employees: [...list(data.employees), ...PEOPLE.map(employee)],
    members: [
      ...list(data.members),
      { training_id: -1, employee_id: -1, status: 'lead' },
      { training_id: -1, employee_id: -2, status: 'validated' },
      { training_id: -2, employee_id: -1, status: 'in_progress' },
    ],
  }
}

/* ---------- Formation ---------- */

const CATEGORIES = [
  'basics',
  'tools',
  'interventions',
  'injuries',
  'mandatory',
  'optional',
]

function formationPage(data: Json) {
  const modules = CATEGORIES.map((category, index) => ({
    id: -1 - index,
    category,
    name: `Module d’exemple ${index + 1}`,
    emoji: '📘',
    is_required: category === 'mandatory',
  }))
  const criterion = { id: -1, key: 'demo', label: 'Critère d’exemple' }
  const progress = Object.fromEntries(
    [...CATEGORIES, 'overall'].map((key, i) => [key, (40 + i * 8) / 100]),
  )
  const fiche = (
    id: number,
    stage: 'trial' | 'training',
    name: string,
    extra: Json = {},
  ) => ({
    employee_id: id,
    name,
    stage,
    grade_name: GRADE.name,
    grade_color: GRADE.color,
    arrival_date: day(-20),
    days: 20,
    mentors: [{ id: -1, name: 'Alex Exemple' }],
    levels: Object.fromEntries(modules.map((module, i) => [String(module.id), i % 4])),
    answers: [-1],
    simulation: { demo: 3 },
    resident_simulation: { demo: 2 },
    notes: 'Notes d’exemple de la visite guidée.',
    progress,
    questionnaire_score: 12,
    simulation_score: 14,
    average: 13,
    resident_simulation_score: 11,
    status: { label: 'En cours', tone: 'normal' },
    blockers: [],
    missing_required: [],
    can_pass_resident: false,
    resident_at: stage === 'training' ? iso(-10) : null,
    can_complete: false,
    next_grade_name: 'Grade suivant',
    completed_at: null,
    ...extra,
  })
  const thresholds = { ...(data.thresholds ?? {}) }
  // Barres en pourcentage, moyenne et simulation sur 20.
  for (const key of [...CATEGORIES, 'overall']) if (!thresholds[key]) thresholds[key] = 70
  for (const key of ['average', 'resident_simulation'])
    if (!thresholds[key]) thresholds[key] = 12
  if (!thresholds.warning_days) thresholds.warning_days = 14
  return {
    ...data,
    can_manage: true,
    can_force: true,
    thresholds,
    modules: [...list(data.modules), ...modules],
    questions: [
      ...list(data.questions),
      { id: -1, question: 'Question d’exemple ?', answer: 'Réponse d’exemple.' },
    ],
    criteria: [...list(data.criteria), criterion],
    resident_criteria: [...list(data.resident_criteria), criterion],
    trainers: [...list(data.trainers), { id: -1, name: 'Alex Exemple' }],
    interns: [...list(data.interns), fiche(-2, 'trial', 'Sam Exemple')],
    residents: [...list(data.residents), fiche(-3, 'training', 'Charlie Exemple')],
    completed: [
      ...list(data.completed),
      fiche(-1, 'training', 'Alex Exemple', {
        completed_at: iso(-3),
        status: { label: 'Terminée', tone: 'done' },
      }),
    ],
  }
}

/* ---------- Direction ---------- */

function grades(data: unknown) {
  return [
    ...list(data),
    {
      id: -1,
      name: GRADE.name,
      level: GRADE.level,
      color: GRADE.color,
      permissions: [],
      is_direction: false,
      google_sheets_info_enabled: false,
      is_trial: false,
      is_training: false,
      employees_count: 3,
      is_service_chief: false,
    },
  ]
}

function radios(data: unknown) {
  return [
    ...list(data),
    {
      id: -1,
      serial: 'EXXXXXX',
      employee_id: -1,
      employee_name: 'Alex Exemple',
      is_on: true,
      is_loading: false,
      is_direction: true,
    },
    {
      id: -2,
      serial: 'EXXXXXX',
      employee_id: null,
      employee_name: null,
      is_on: false,
      is_loading: false,
      is_direction: false,
    },
  ]
}

function frequencies(data: unknown) {
  const current = list(data)
  if (current.length) return current
  return [
    { kind: 'radio', current: '147', min: 100, max: 199 },
    { kind: 'shared', current: '570', min: 500, max: 599 },
  ]
}

function superAdmins(data: Json) {
  return {
    ...data,
    accounts: [
      ...list(data.accounts),
      {
        id: -1,
        name: 'Alex Exemple',
        discord_username: 'exemple.discord',
        discord_avatar: null,
        employee_name: 'Alex Exemple',
        grade_name: GRADE.name,
        grade_color: GRADE.color,
        is_super_admin: false,
        is_service_chief: false,
        is_self: false,
        is_dev: false,
        is_staff_21: false,
      },
    ],
  }
}

/* ---------- Administration ---------- */

function roles(data: unknown) {
  return [
    ...list(data),
    {
      id: -1,
      name: 'Rôle d’exemple',
      pages: ['direction'],
      permissions: [],
      read_only: false,
      users_count: 0,
    },
  ]
}

/** Ajouts par adresse (GET seulement). */
const AUGMENT: Record<string, (data: Json) => unknown> = {
  '/api/employees': employees,
  '/api/hospital/morgue': morgue,
  '/api/agenda/events': agendaEvents,
  '/api/documents': documentsPage,
  '/api/stock': stockPage,
  '/api/trainings': trainingsPage,
  '/api/formation': formationPage,
  '/api/direction/grades': grades,
  '/api/direction/radios': radios,
  '/api/direction/frequencies': frequencies,
  '/api/direction/super-admins': superAdmins,
  '/api/admin/roles': roles,
}

export function augmentDemoResponse(path: string, data: unknown) {
  const augment = AUGMENT[path]
  if (!augment || data === null || typeof data !== 'object') return data
  try {
    return augment(data)
  } catch {
    return data
  }
}

/** Réponse locale d'un GET sur un élément d'exemple (identifiant négatif), sinon null. */
export function demoResponseFor(path: string): unknown {
  const profile = path.match(/^\/api\/employees\/(-\d+)\/profile$/)
  if (profile) return employeeProfile(Number(profile[1]))
  const autopsy = path.match(/^\/api\/hospital\/morgue\/(-\d+)\/autopsy-report$/)
  if (autopsy) return autopsyReport(Number(autopsy[1]))
  return null
}

/** L'adresse vise-t-elle un élément d'exemple (identifiant négatif) ? */
export function isDemoPath(path: string) {
  return /\/-\d+(\/|$)/.test(path)
}
