<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted } from "vue";
import type { Ref } from "vue";
import ConfirmDialog from "~/components/ConfirmDialog.vue";
import { demoRegistration, useTutorialDemo } from "~/utils/tutorials/demo";
import { useTouchSort } from "~/composables/useTouchSort";
import { CARD_CATEGORIES, STATUS_KINDS } from "~/utils/statuses";
import type { CardCategory } from "~/utils/statuses";
import type { InterventionStatusKind } from "~/utils/statuses";
import type { AffiliationGroup } from "~/utils/groups";
import type { Branding } from "~/composables/useBranding";

definePageMeta({ layout: "dispatch" });
useHead({ title: "Administration" });

interface AppRole {
  id: number;
  name: string;
  pages: string[];
  permissions: string[];
  /** Spectateur : Dispatch et Hôpital en lecture seule, sans page ni permission. */
  read_only: boolean;
  users_count: number;
}

interface AppPermission {
  key: string;
  label: string;
  /** Se coche aussi sur un rôle Spectateur (« Prendre en charge les blessés »). */
  spectator?: boolean;
}

/** Ce que le compte ne peut pas changer (`GET /api/admin/role-locks`). */
interface RoleLocks {
  user_id: number;
  /** Permissions et pages qu'il ne peut ni ajouter ni retirer à un rôle. */
  permissions: string[];
  pages: string[];
  /** Il ne peut pas changer ses propres rôles. */
  own_roles: boolean;
}

interface AppUser {
  id: number;
  discord_username: string;
  first_name: string | null;
  last_name: string | null;
  status: string;
  role_ids: number[];
  role_names: string[];
  is_super_admin: boolean;
  super_admin_enabled: boolean;
  /** Direction (grade « Fait partie de la Direction ») : super-admin par son grade. */
  is_service_chief: boolean;
  /** Rôles Discord spéciaux : super-admin automatique via le .env. */
  is_dev: boolean;
  is_staff_21: boolean;
  created_at: string;
}

interface Registration {
  id: number;
  discord_username: string;
  discord_avatar: string | null;
  prenom_rp: string | null;
  nom_rp: string | null;
  phone: string | null;
  created_at: string;
}

interface AppSettings {
  registration_open: boolean;
  astreinte_alert_delay_minutes: number;
  astreinte_fin_alert_delay_minutes: number;
  astreinte_to_fin_alert_delay_minutes: number;
  astreinte_fin_alert_enabled: boolean;
  astreinte_to_fin_alert_enabled: boolean;
  astreinte_alert_enabled: boolean;
}

/** Tempête automatique du Dispatch : `time` (HH:MM) dans le fuseau `timezone`. */
interface StormSettings {
  enabled: boolean;
  time: string;
  timezone: string;
  next_storm_at: string | null;
}

interface GoogleSheetsConfig {
  configured: boolean;
  enabled: boolean;
  spreadsheet_id: string;
  sheet_name: string;
  timeout_seconds: number;
  service_account_configured: boolean;
  connection_status: string;
  connection_error: string | null;

  // Configuration de lecture (disponibilités LSES/BCES/SAFD), stockée séparément.
  read_enabled: boolean;
  read_spreadsheet_id: string;
  read_sheet_name: string;
  read_lses_cell: string;
  read_safd_cell: string;
  /** Centrale du LSES, affichée dans l'en-tête quand le LSES est ouvert ou de nuit ; vide : non lue. */
  read_lses_central_cell: string;

  // Configuration d'écriture (statut Dispatch), stockée séparément.
  write_name_cell: string;
  write_phone_cell: string;
  write_hospital_cell: string;
  write_info_cell: string;
  write_info_text: string;
  write_info_auto_text: string;
}

interface FleetVehicle {
  id: number;
  name: string;
  plate: string | null;
  model: string | null;
}

interface VehicleImportResult {
  created: number;
  updated: number;
  deleted: number;
  vehicles: FleetVehicle[];
}

interface ParkingSpot {
  id: number;
  name: string;
}

interface AdminInterventionStatus {
  id: number;
  key: string;
  label: string;
  emoji: string;
  color: string | null;
  is_primo: boolean;
  kind: InterventionStatusKind;
}

const pageOptions = [
  { key: "direction", label: "Direction" },
  { key: "administration", label: "Administration" },
];

const requestHeaders = import.meta.server
  ? useRequestHeaders(["cookie"])
  : undefined;
const [
  { data: initialUsers },
  { data: initialRoles },
  { data: permissionOptions },
  { data: roleLocks, refresh: refreshRoleLocks },
  { data: initialRequests },
  { data: initialSettings },
  { data: initialVehicles },
  { data: initialParkingSpots },
  { data: initialGroups },
  { data: initialStatuses },
  { data: initialStorm },
] = await Promise.all([
  useAsyncData("admin-users", () =>
    $fetch<AppUser[]>("/api/admin/users", {
      credentials: "include",
      headers: requestHeaders,
    }),
  ),
  useAsyncData("admin-roles", () =>
    $fetch<AppRole[]>("/api/admin/roles", {
      credentials: "include",
      headers: requestHeaders,
    }),
  ),
  useAsyncData("admin-permissions", () =>
    $fetch<AppPermission[]>("/api/admin/permissions", {
      credentials: "include",
      headers: requestHeaders,
    }),
  ),
  useAsyncData("admin-role-locks", () =>
    $fetch<RoleLocks>("/api/admin/role-locks", {
      credentials: "include",
      headers: requestHeaders,
    }),
  ),
  useAsyncData("admin-registrations", () =>
    $fetch<{ users: Registration[]; count: number }>("/api/auth/pending", {
      credentials: "include",
      headers: requestHeaders,
    }),
  ),
  useAsyncData("admin-settings", () =>
    $fetch<AppSettings>("/api/admin/settings", {
      credentials: "include",
      headers: requestHeaders,
    }),
  ),
  useAsyncData("admin-vehicles", () =>
    $fetch<FleetVehicle[]>("/api/admin/vehicles", {
      credentials: "include",
      headers: requestHeaders,
    }),
  ),
  useAsyncData("admin-parking-spots", () =>
    $fetch<ParkingSpot[]>("/api/admin/parking-spots", {
      credentials: "include",
      headers: requestHeaders,
    }),
  ),
  useAsyncData("admin-groups", () =>
    $fetch<AffiliationGroup[]>("/api/admin/groups", {
      credentials: "include",
      headers: requestHeaders,
    }),
  ),
  useAsyncData("admin-intervention-statuses", () =>
    $fetch<AdminInterventionStatus[]>("/api/admin/intervention-statuses", {
      credentials: "include",
      headers: requestHeaders,
    }),
  ),
  useAsyncData("admin-storm", () =>
    $fetch<StormSettings>("/api/admin/settings/storm", {
      credentials: "include",
      headers: requestHeaders,
    }),
  ),
]);

const users = ref<AppUser[]>(initialUsers.value ?? []);
const roles = ref<AppRole[]>(initialRoles.value ?? []);
const lockedPermissionKeys = computed(
  () => new Set(roleLocks.value?.permissions ?? []),
);
const lockedPageKeys = computed(() => new Set(roleLocks.value?.pages ?? []));
const editablePermissions = computed(() =>
  (permissionOptions.value ?? []).filter(
    (permission) => !lockedPermissionKeys.value.has(permission.key),
  ),
);
/**
 * Permissions à cocher : celles qui passent le mode Spectateur (Prendre en
 * charge les blessés) ne se proposent que sur un rôle Spectateur, et lui
 * n'a qu'elles.
 */
function permissionsFor(readOnly: boolean) {
  return editablePermissions.value.filter(
    (permission) => Boolean(permission.spectator) === readOnly,
  );
}
const editablePages = computed(() =>
  pageOptions.filter((page) => !lockedPageKeys.value.has(page.key)),
);
/** Pages et permissions du rôle que le compte ne peut pas changer : affichées sans case, et le rôle ne se supprime pas. */
function lockedPagesOf(role: AppRole) {
  return pageOptions.filter(
    (page) =>
      lockedPageKeys.value.has(page.key) && role.pages.includes(page.key),
  );
}
function lockedPermissionsOf(role: AppRole) {
  return (permissionOptions.value ?? []).filter(
    (permission) =>
      lockedPermissionKeys.value.has(permission.key) &&
      role.permissions.includes(permission.key),
  );
}
/** Aperçu d'un rôle dans sa ligne repliée : ses pages et ses permissions. */
function roleTags(role: AppRole) {
  return [
    ...(role.read_only
      ? [{ key: "spectator", label: "Spectateur", icon: "lucide:eye" }]
      : []),
    ...pageOptions
      .filter((page) => !role.read_only && role.pages.includes(page.key))
      .map((page) => ({
        key: page.key,
        label: page.label,
        icon: "lucide:layout-panel-left",
      })),
    ...(permissionOptions.value ?? [])
      .filter((permission) => role.permissions.includes(permission.key))
      .map((permission) => ({
        key: permission.key,
        label: permission.label,
        icon: "lucide:key-round",
      })),
  ];
}
function roleHasLocks(role: AppRole) {
  return lockedPagesOf(role).length > 0 || lockedPermissionsOf(role).length > 0;
}
/** Un rôle qui donne une page verrouillée ne se donne ni ne se retire. */
function roleAssignmentLocked(role: AppRole) {
  return role.pages.some((page) => lockedPageKeys.value.has(page));
}
function ownRolesLocked(user: AppUser) {
  return Boolean(
    roleLocks.value?.own_roles && roleLocks.value.user_id === user.id,
  );
}
const registrations = ref<Registration[]>(initialRequests.value?.users ?? []);
async function refreshRegistrations() {
  try {
    const result = await $fetch<{ users: Registration[]; count: number }>(
      "/api/auth/pending",
      {
        credentials: "include",
      },
    );
    registrations.value = result.users;
  } catch {
    // Une erreur temporaire ne doit pas effacer les demandes déjà affichées.
  }
}
const settings = reactive<AppSettings>(
  initialSettings.value ?? {
    registration_open: true,
    astreinte_alert_delay_minutes: 15,
    astreinte_fin_alert_delay_minutes: 45,
    astreinte_to_fin_alert_delay_minutes: 15,
    astreinte_fin_alert_enabled: true,
    astreinte_to_fin_alert_enabled: true,
    astreinte_alert_enabled: true,
  },
);
const persistedSettings = ref({ ...settings });
const settingsDirty = computed(
  () =>
    settings.registration_open !== persistedSettings.value.registration_open ||
    settings.astreinte_alert_delay_minutes !==
      persistedSettings.value.astreinte_alert_delay_minutes ||
    settings.astreinte_fin_alert_delay_minutes !==
      persistedSettings.value.astreinte_fin_alert_delay_minutes ||
    settings.astreinte_to_fin_alert_delay_minutes !==
      persistedSettings.value.astreinte_to_fin_alert_delay_minutes ||
    settings.astreinte_fin_alert_enabled !==
      persistedSettings.value.astreinte_fin_alert_enabled ||
    settings.astreinte_to_fin_alert_enabled !==
      persistedSettings.value.astreinte_to_fin_alert_enabled ||
    settings.astreinte_alert_enabled !==
      persistedSettings.value.astreinte_alert_enabled,
);

// --- Tempête automatique ---
const storm = reactive<StormSettings>(
  initialStorm.value ?? {
    enabled: true,
    time: "03:00",
    timezone: "Europe/Paris",
    next_storm_at: null,
  },
);
const savedStorm = ref({ enabled: storm.enabled, time: storm.time });
const stormSaving = ref(false);
const stormDirty = computed(
  () =>
    storm.enabled !== savedStorm.value.enabled ||
    storm.time !== savedStorm.value.time,
);
const nextStormLabel = computed(() => {
  if (!storm.next_storm_at) return "";
  return new Intl.DateTimeFormat("fr-FR", {
    timeZone: storm.timezone,
    weekday: "long",
    day: "numeric",
    month: "long",
    hour: "2-digit",
    minute: "2-digit",
  }).format(new Date(storm.next_storm_at));
});

async function saveStorm() {
  if (stormSaving.value || !stormDirty.value || !storm.time) return;
  stormSaving.value = true;
  adminError.value = "";
  try {
    const saved = await $fetch<StormSettings>("/api/admin/settings/storm", {
      method: "PUT",
      body: { enabled: storm.enabled, time: storm.time },
      credentials: "include",
    });
    Object.assign(storm, saved);
    savedStorm.value = { enabled: saved.enabled, time: saved.time };
  } catch (cause) {
    adminError.value = messageFromError(
      cause,
      "Enregistrement de la Tempête automatique impossible.",
    );
  } finally {
    stormSaving.value = false;
  }
}

// Load Google Sheets config after component is mounted to ensure proper initialization
onMounted(() => {
  loadGoogleSheetsConfig();
});

// --- Google Sheets configuration ---
const googleSheetsConfig = reactive<GoogleSheetsConfig>({
  configured: false,
  enabled: false,
  spreadsheet_id: "",
  sheet_name: "",
  timeout_seconds: 15,
  service_account_configured: false,
  connection_status: "non_configuré",
  connection_error: null,

  // Configuration de lecture (disponibilités LSES/BCES/SAFD)
  read_enabled: false,
  read_spreadsheet_id: "",
  read_sheet_name: "",
  read_lses_cell: "B3",
  read_safd_cell: "D3",
  read_lses_central_cell: "C6",

  // Configuration d'écriture (statut Dispatch)
  write_name_cell: "A1",
  write_phone_cell: "B1",
  write_hospital_cell: "C1",
  write_info_cell: "D1",
  write_info_text: "",
  write_info_auto_text: "En service : {grade}.",
});
const googleSheetsLoading = ref(false);
const googleSheetsError = ref("");
const adminError = ref("");

const googleSheetsSaving = ref(false);
const googleSheetsUploading = ref(false);
const serviceAccountDragging = ref(false);
const serviceAccountFile = ref<File | null>(null);
const serviceAccountInput = ref<HTMLInputElement | null>(null);
function chooseServiceAccountFile() {
  if (!serviceAccountInput.value) return;
  serviceAccountInput.value.value = "";
  serviceAccountInput.value.click();
}
type GoogleSheetsConfigValues = Pick<
  GoogleSheetsConfig,
  | "enabled"
  | "spreadsheet_id"
  | "sheet_name"
  | "timeout_seconds"
  | "read_enabled"
  | "read_spreadsheet_id"
  | "read_sheet_name"
  | "read_lses_cell"
  | "read_safd_cell"
  | "read_lses_central_cell"
  | "write_name_cell"
  | "write_phone_cell"
  | "write_hospital_cell"
  | "write_info_cell"
  | "write_info_text"
  | "write_info_auto_text"
>;

const writeConfigKeys = [
  "spreadsheet_id",
  "sheet_name",
  "write_name_cell",
  "write_phone_cell",
  "write_hospital_cell",
  "write_info_cell",
  "write_info_text",
  "write_info_auto_text",
  "enabled",
  "timeout_seconds",
] as const satisfies readonly (keyof GoogleSheetsConfigValues)[];
const readConfigKeys = [
  "read_spreadsheet_id",
  "read_sheet_name",
  "read_lses_cell",
  "read_safd_cell",
  "read_lses_central_cell",
  "read_enabled",
] as const satisfies readonly (keyof GoogleSheetsConfigValues)[];

const googleSheetsConfigSnapshot = (): GoogleSheetsConfigValues => ({
  enabled: googleSheetsConfig.enabled,
  spreadsheet_id: googleSheetsConfig.spreadsheet_id,
  sheet_name: googleSheetsConfig.sheet_name,
  timeout_seconds: googleSheetsConfig.timeout_seconds,
  read_enabled: googleSheetsConfig.read_enabled,
  read_spreadsheet_id: googleSheetsConfig.read_spreadsheet_id,
  read_sheet_name: googleSheetsConfig.read_sheet_name,
  read_lses_cell: googleSheetsConfig.read_lses_cell,
  read_safd_cell: googleSheetsConfig.read_safd_cell,
  read_lses_central_cell: googleSheetsConfig.read_lses_central_cell,
  write_name_cell: googleSheetsConfig.write_name_cell,
  write_phone_cell: googleSheetsConfig.write_phone_cell,
  write_hospital_cell: googleSheetsConfig.write_hospital_cell,
  write_info_cell: googleSheetsConfig.write_info_cell,
  write_info_text: googleSheetsConfig.write_info_text,
  write_info_auto_text: googleSheetsConfig.write_info_auto_text,
});
function googleSheetsConfigValuesFrom(
  config: GoogleSheetsConfig,
): GoogleSheetsConfigValues {
  return {
    enabled: config.enabled,
    spreadsheet_id: config.spreadsheet_id,
    sheet_name: config.sheet_name,
    timeout_seconds: config.timeout_seconds,
    read_enabled: config.read_enabled,
    read_spreadsheet_id: config.read_spreadsheet_id,
    read_sheet_name: config.read_sheet_name,
    read_lses_cell: config.read_lses_cell,
    read_safd_cell: config.read_safd_cell,
    read_lses_central_cell: config.read_lses_central_cell,
    write_name_cell: config.write_name_cell,
    write_phone_cell: config.write_phone_cell,
    write_hospital_cell: config.write_hospital_cell,
    write_info_cell: config.write_info_cell,
    write_info_text: config.write_info_text,
    write_info_auto_text: config.write_info_auto_text,
  };
}
const savedGoogleSheetsConfig = ref<GoogleSheetsConfigValues | null>(null);
const googleSheetsWriteDirty = computed(() => {
  const saved = savedGoogleSheetsConfig.value;
  return Boolean(
    saved &&
    writeConfigKeys.some((key) => googleSheetsConfig[key] !== saved[key]),
  );
});
const googleSheetsReadDirty = computed(() => {
  const saved = savedGoogleSheetsConfig.value;
  return Boolean(
    saved &&
    readConfigKeys.some((key) => googleSheetsConfig[key] !== saved[key]),
  );
});
const roleForm = reactive({
  name: "",
  pages: [] as string[],
  permissions: [] as string[],
  read_only: false,
});
const savingSettings = ref(false);
const userSearch = ref("");
const registrationSearch = ref("");
const processingRegistrationIds = ref<number[]>([]);
const workingUserIds = ref<number[]>([]);
const savingRole = ref(false);
const deletingRoleIds = ref<number[]>([]);
const adminSections = [
  "registrations",
  "users",
  "roles",
  "vehicles",
  "parking",
  "statuses",
  "groups",
  "settings",
] as const;
const { active: activeAdminSection, select: selectAdminSection } = useHashTab(
  adminSections,
  registrations.value.length ? "registrations" : "users",
);

// --- Flotte : véhicules et emplacements de stationnement ---
/** Par modèle (Z → A) puis par plaque (A → Z) ; sans modèle ou sans plaque en dernier (même ordre que l'API). */
const byModelAndPlate = (a: FleetVehicle, b: FleetVehicle) =>
  Number(a.model === null) - Number(b.model === null) ||
  (a.model ?? "").localeCompare(b.model ?? "", "fr", { sensitivity: "base" }) ||
  Number(a.plate === null) - Number(b.plate === null) ||
  (a.plate ?? "").localeCompare(b.plate ?? "", "fr", { sensitivity: "base" }) ||
  a.name.localeCompare(b.name, "fr") ||
  a.id - b.id;
const bySpotName = (a: ParkingSpot, b: ParkingSpot) =>
  a.name.localeCompare(b.name, "fr");

const vehicles = ref<FleetVehicle[]>(
  [...(initialVehicles.value ?? [])].sort(byModelAndPlate),
);
const parkingSpots = ref<ParkingSpot[]>(initialParkingSpots.value ?? []);
/*
 * Véhicules et emplacements se modifient sur place : la ligne garde sa dernière
 * version enregistrée pour n'afficher « Enregistrer » et « Annuler » qu'après
 * une modification. Reprise à chaque nouvelle liste (chargement, ajout,
 * enregistrement, mise à jour en direct).
 */
const catalogBaseline = ref<Record<string, string>>({});
const vehicleKey = (vehicle: FleetVehicle) =>
  JSON.stringify([
    vehicle.name.trim(),
    vehicle.plate ?? "",
    vehicle.model ?? "",
  ]);
const spotKey = (spot: ParkingSpot) => JSON.stringify([spot.name.trim()]);
watch(
  vehicles,
  (list) => {
    const next = { ...catalogBaseline.value };
    for (const vehicle of list) next[`v${vehicle.id}`] = vehicleKey(vehicle);
    catalogBaseline.value = next;
  },
  { immediate: true },
);
watch(
  parkingSpots,
  (list) => {
    const next = { ...catalogBaseline.value };
    for (const spot of list) next[`s${spot.id}`] = spotKey(spot);
    catalogBaseline.value = next;
  },
  { immediate: true },
);
const vehicleDirty = (vehicle: FleetVehicle) =>
  catalogBaseline.value[`v${vehicle.id}`] !== vehicleKey(vehicle);
const spotDirty = (spot: ParkingSpot) =>
  catalogBaseline.value[`s${spot.id}`] !== spotKey(spot);
function resetVehicle(vehicle: FleetVehicle) {
  const saved = catalogBaseline.value[`v${vehicle.id}`];
  if (!saved) return;
  const [name, plate, model] = JSON.parse(saved) as [string, string, string];
  vehicle.name = name;
  vehicle.plate = plate || null;
  vehicle.model = model || null;
}
function resetSpot(spot: ParkingSpot) {
  const saved = catalogBaseline.value[`s${spot.id}`];
  if (saved) spot.name = (JSON.parse(saved) as [string])[0];
}
const vehicleSearch = ref("");
type VehicleSortKey = "name" | "plate" | "model";
const vehicleSort = ref<{ key: VehicleSortKey; dir: 1 | -1 }>({
  key: "model",
  dir: 1,
});
const VEHICLE_COLUMNS: { key: VehicleSortKey; label: string }[] = [
  { key: "name", label: "Véhicule" },
  { key: "plate", label: "Plaque" },
  { key: "model", label: "Modèle" },
];
/** Un clic sur une colonne trie par elle (A → Z), un second inverse (Z → A). */
function sortVehiclesBy(key: VehicleSortKey) {
  vehicleSort.value =
    vehicleSort.value.key === key
      ? { key, dir: vehicleSort.value.dir === 1 ? -1 : 1 }
      : { key, dir: 1 };
}
/** Texte de tri : sans les tirets, puces et emojis du début (« - 🚑 BCES… »). */
const sortText = (value: string | null) =>
  (value ?? "").replace(/^[^\p{L}\p{N}]+/u, "");
const sortedVehicles = computed(() => {
  const { key, dir } = vehicleSort.value;
  const others = (["model", "plate", "name"] as const).filter((k) => k !== key);
  return [...vehicles.value].sort((a, b) => {
    // Les champs vides restent en fin de liste, dans les deux sens.
    const empty = Number(!a[key]) - Number(!b[key]);
    if (empty) return empty;
    const main =
      dir *
      sortText(a[key]).localeCompare(sortText(b[key]), "fr", {
        sensitivity: "base",
        numeric: true,
      });
    if (main) return main;
    for (const other of others) {
      const next = sortText(a[other]).localeCompare(sortText(b[other]), "fr", {
        sensitivity: "base",
        numeric: true,
      });
      if (next) return next;
    }
    return a.id - b.id;
  });
});
const filteredVehicles = computed(() => {
  const query = vehicleSearch.value.trim().toLocaleLowerCase("fr");
  if (!query) return sortedVehicles.value;
  return sortedVehicles.value.filter((vehicle) =>
    [vehicle.name, vehicle.plate ?? "", vehicle.model ?? ""]
      .join(" ")
      .toLocaleLowerCase("fr")
      .includes(query),
  );
});
const vehicleForm = reactive({ name: "", plate: "", model: "" });
const spotForm = reactive({ name: "" });
const savingVehicle = ref(false);
const savingSpot = ref(false);
const workingVehicleIds = ref<number[]>([]);
const workingSpotIds = ref<number[]>([]);

/** Ordre de la liste : Staff 21, Dev, Direction, puis les autres (par nom). */
function userRank(user: AppUser) {
  if (user.is_staff_21) return 0;
  if (user.is_dev) return 1;
  if (user.is_service_chief) return 2;
  return 3;
}
function userName(user: AppUser) {
  return (
    [user.first_name, user.last_name].filter(Boolean).join(" ") ||
    user.discord_username
  );
}
const sortedUsers = computed(() =>
  [...users.value].sort(
    (a, b) =>
      userRank(a) - userRank(b) || userName(a).localeCompare(userName(b), "fr"),
  ),
);

const filteredUsers = computed(() => {
  const query = userSearch.value.trim().toLocaleLowerCase("fr");
  if (!query) return sortedUsers.value;
  return sortedUsers.value.filter((user) =>
    [
      user.first_name,
      user.last_name,
      user.discord_username,
      ...user.role_names,
      statusLabel(user.status),
    ]
      .filter(Boolean)
      .join(" ")
      .toLocaleLowerCase("fr")
      .includes(query),
  );
});

/** Visite guidée : une demande d'exemple s'il n'y en a aucune (ce navigateur seulement). */
const tutorialDemo = useTutorialDemo();
const shownRegistrations = computed<Registration[]>(() =>
  tutorialDemo.value && !registrations.value.length
    ? [demoRegistration()]
    : registrations.value,
);

const filteredRegistrations = computed(() => {
  const query = registrationSearch.value.trim().toLocaleLowerCase("fr");
  if (!query) return shownRegistrations.value;
  return shownRegistrations.value.filter((registration) =>
    [
      registration.prenom_rp,
      registration.nom_rp,
      registration.discord_username,
      registration.phone,
    ]
      .filter(Boolean)
      .join(" ")
      .toLocaleLowerCase("fr")
      .includes(query),
  );
});

const activeUserCount = computed(
  () => users.value.filter((user) => user.status === "active").length,
);

function moveAdminTab(direction: -1 | 1) {
  const currentIndex = adminSections.indexOf(activeAdminSection.value);
  const nextIndex =
    (currentIndex + direction + adminSections.length) % adminSections.length;
  const nextSection = adminSections[nextIndex];
  if (!nextSection) return;
  selectAdminSection(nextSection);
  nextTick(() =>
    document
      .querySelector<HTMLElement>(`#admin-tab-${activeAdminSection.value}`)
      ?.focus(),
  );
}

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

const roleDialogVisible = ref(false);
const roleDialogError = ref("");
const editingRoleId = ref<number | null>(null);
const editingRole = computed(
  () => roles.value.find((role) => role.id === editingRoleId.value) ?? null,
);
/** Ouvre la popup du rôle : vide pour en créer un, remplie pour le modifier. */
function openRoleDialog(role?: AppRole) {
  editingRoleId.value = role?.id ?? null;
  Object.assign(roleForm, {
    name: role?.name ?? "",
    pages: [...(role?.pages ?? [])],
    permissions: [...(role?.permissions ?? [])],
    read_only: role?.read_only ?? false,
  });
  roleDialogError.value = "";
  roleDialogVisible.value = true;
}
function submitRoleDialog() {
  return editingRole.value
    ? updateRoleFromDialog(editingRole.value)
    : createRole();
}
async function updateRoleFromDialog(role: AppRole) {
  if (savingRole.value) return;
  if (!roleForm.name.trim()) {
    roleDialogError.value = "Donnez un nom au rôle.";
    return;
  }
  roleDialogError.value = "";
  savingRole.value = true;
  try {
    const updated = await $fetch<AppRole>(`/api/admin/roles/${role.id}`, {
      method: "PATCH",
      body: {
        name: roleForm.name,
        pages: roleForm.pages,
        permissions: roleForm.permissions,
        read_only: roleForm.read_only,
      },
      credentials: "include",
    });
    Object.assign(role, updated);
    savingRole.value = false;
    roleDialogVisible.value = false;
    await refreshRoles();
  } catch (cause) {
    roleDialogError.value = messageFromError(
      cause,
      "Modification du rôle impossible.",
    );
  } finally {
    savingRole.value = false;
  }
}
/** Icône et phrase des pages et permissions d'un rôle (popup et liste). */
const ROLE_DETAILS: Record<string, { icon: string; text: string }> = {
  direction: {
    icon: "lucide:landmark",
    text: "Grades, radios, fréquences et super-admins.",
  },
  administration: {
    icon: "lucide:settings",
    text: "Comptes, rôles, véhicules, statuts et paramètres.",
  },
  "hospital.manage": {
    icon: "lucide:hospital",
    text: "Chambres et lits de l’Hôpital, formations de Pôles & Spé.",
  },
  "patients.admit": {
    icon: "lucide:heart-pulse",
    text: "Remplir les blessés en Crise et affecter les lits, même en Spectateur.",
  },
};
function roleDetail(key: string) {
  return ROLE_DETAILS[key] ?? { icon: "lucide:key-round", text: "" };
}
function closeRoleDialog() {
  if (savingRole.value) return;
  roleDialogVisible.value = false;
}

async function createRole() {
  if (savingRole.value) return;
  if (!roleForm.name.trim()) {
    roleDialogError.value = "Donnez un nom au rôle.";
    return;
  }
  roleDialogError.value = "";
  savingRole.value = true;
  try {
    const role = await $fetch<AppRole>("/api/admin/roles", {
      method: "POST",
      body: roleForm,
      credentials: "include",
    });
    roles.value.push(role);
    savingRole.value = false;
    roleDialogVisible.value = false;
  } catch (cause) {
    roleDialogError.value = messageFromError(
      cause,
      "Création du rôle impossible.",
    );
  } finally {
    savingRole.value = false;
  }
}

async function refreshRoles() {
  const [nextRoles] = await Promise.all([
    $fetch<AppRole[]>("/api/admin/roles", { credentials: "include" }),
    refreshRoleLocks(),
  ]);
  rolesLive.apply(nextRoles);
}

/*
 * Popup de confirmation globale (ConfirmDialog) à la place de la boîte du
 * navigateur : `await askConfirm(...)` renvoie true si l'utilisateur confirme.
 */
interface ConfirmRequest {
  title: string;
  message: string;
  confirmLabel: string;
  danger?: boolean;
  icon?: string;
  /** Aperçu détaillé sous le message (ex. import de véhicules). */
  details?: ConfirmDetails;
}
type ConfirmTone = "add" | "edit" | "same" | "remove";
interface ConfirmDetails {
  file?: string;
  stats: { label: string; count: number; tone: ConfirmTone; icon: string }[];
  sections: {
    title: string;
    tone: ConfirmTone;
    icon: string;
    rows: { name: string; plate?: string | null; detail?: string }[];
  }[];
}
const confirmRequest = ref<ConfirmRequest | null>(null);
const confirmVisible = ref(false);
let confirmResolve: ((value: boolean) => void) | null = null;

function askConfirm(request: ConfirmRequest): Promise<boolean> {
  confirmResolve?.(false);
  confirmRequest.value = request;
  confirmVisible.value = true;
  return new Promise((resolve) => {
    confirmResolve = resolve;
  });
}
function settleConfirm(value: boolean) {
  const resolve = confirmResolve;
  confirmResolve = null;
  confirmVisible.value = false;
  resolve?.(value);
}

async function deleteRole(role: AppRole) {
  if (deletingRoleIds.value.includes(role.id)) return;
  const usersCount = role.users_count || 0;
  if (
    !(await askConfirm({
      title: "Supprimer le rôle",
      message: `Supprimer le rôle « ${role.name} » ? Il sera retiré de ${usersCount} compte${usersCount > 1 ? "s" : ""} qui le possèdent.`,
      confirmLabel: "Supprimer",
      danger: true,
      icon: "lucide:trash-2",
    }))
  )
    return;
  adminError.value = "";
  deletingRoleIds.value.push(role.id);
  try {
    await $fetch(`/api/admin/roles/${role.id}`, {
      method: "DELETE",
      credentials: "include",
    });
    roles.value = roles.value.filter((item) => item.id !== role.id);
    await Promise.all([refreshUsers(), refreshRoleLocks()]);
  } catch (cause) {
    adminError.value = messageFromError(
      cause,
      "Suppression du rôle impossible.",
    );
  } finally {
    deletingRoleIds.value = deletingRoleIds.value.filter(
      (id) => id !== role.id,
    );
  }
}

function closeRoleMenus(event: MouseEvent) {
  for (const menu of document.querySelectorAll<HTMLDetailsElement>(
    "details.admin-role[open]",
  )) {
    if (!menu.contains(event.target as Node)) menu.open = false;
  }
}

onMounted(() => document.addEventListener("click", closeRoleMenus));
onBeforeUnmount(() => document.removeEventListener("click", closeRoleMenus));

async function toggleUserRole(user: AppUser, roleId: number, event: Event) {
  if (workingUserIds.value.includes(user.id)) return;
  const checked = (event.target as HTMLInputElement).checked;
  const roleIds = checked
    ? [...user.role_ids, roleId]
    : user.role_ids.filter((id) => id !== roleId);
  adminError.value = "";
  workingUserIds.value.push(user.id);
  try {
    const updated = await $fetch<AppUser>(`/api/admin/users/${user.id}/roles`, {
      method: "PUT",
      body: { role_ids: roleIds },
      credentials: "include",
    });
    const role = roles.value.find((item) => item.id === roleId);
    if (role) role.users_count += updated.role_ids.includes(roleId) ? 1 : -1;
    user.role_ids = updated.role_ids;
    user.role_names = updated.role_names;
    await refreshRoleLocks();
  } catch (cause) {
    adminError.value = messageFromError(
      cause,
      "Attribution du rôle impossible.",
    );
    await refreshUsers();
  } finally {
    workingUserIds.value = workingUserIds.value.filter((id) => id !== user.id);
  }
}

async function refreshUsers() {
  usersLive.apply(
    await $fetch<AppUser[]>("/api/admin/users", { credentials: "include" }),
  );
}

async function setActivation(user: AppUser) {
  if (workingUserIds.value.includes(user.id)) return;
  const isActive = user.status !== "active";
  adminError.value = "";
  workingUserIds.value.push(user.id);
  try {
    await $fetch(`/api/admin/users/${user.id}/activation`, {
      method: "PATCH",
      body: { is_active: isActive },
      credentials: "include",
    });
    user.status = isActive ? "active" : "disabled";
  } catch (cause) {
    adminError.value = messageFromError(
      cause,
      "Modification du compte impossible.",
    );
  } finally {
    workingUserIds.value = workingUserIds.value.filter((id) => id !== user.id);
  }
}

async function deleteUser(user: AppUser) {
  if (workingUserIds.value.includes(user.id)) return;
  const displayName =
    [user.first_name, user.last_name].filter(Boolean).join(" ") ||
    user.discord_username;
  if (
    !(await askConfirm({
      title: "Supprimer le compte",
      message: `Supprimer définitivement le compte de ${displayName} ? Sa tuile employé sera conservée sans compte lié.`,
      confirmLabel: "Supprimer",
      danger: true,
      icon: "lucide:user-x",
    }))
  )
    return;
  adminError.value = "";
  workingUserIds.value.push(user.id);
  try {
    await $fetch(`/api/admin/users/${user.id}`, {
      method: "DELETE",
      credentials: "include",
    });
    users.value = users.value.filter((item) => item.id !== user.id);
    registrations.value = registrations.value.filter(
      (item) => item.id !== user.id,
    );
  } catch (cause) {
    adminError.value = messageFromError(
      cause,
      "Suppression du compte impossible.",
    );
  } finally {
    workingUserIds.value = workingUserIds.value.filter((id) => id !== user.id);
  }
}

async function resolveRegistration(
  registration: Registration,
  action: "approve" | "reject",
) {
  if (processingRegistrationIds.value.includes(registration.id)) return;
  adminError.value = "";
  processingRegistrationIds.value.push(registration.id);
  try {
    await $fetch(`/api/admin/registrations/${registration.id}/${action}`, {
      method: "POST",
      credentials: "include",
    });
    registrations.value = registrations.value.filter(
      (item) => item.id !== registration.id,
    );
    await refreshNuxtData("sidebar-pending-registrations");
    const user = users.value.find((item) => item.id === registration.id);
    if (user) user.status = action === "approve" ? "active" : "rejected";
    else await refreshUsers();
  } catch (cause) {
    adminError.value = messageFromError(
      cause,
      "Traitement de la demande impossible.",
    );
  } finally {
    processingRegistrationIds.value = processingRegistrationIds.value.filter(
      (id) => id !== registration.id,
    );
  }
}

async function saveSettings() {
  if (savingSettings.value || !settingsDirty.value) return;
  savingSettings.value = true;
  adminError.value = "";
  try {
    const saved = await $fetch<AppSettings>("/api/admin/settings", {
      method: "PUT",
      body: {
        registration_open: settings.registration_open,
        astreinte_alert_delay_minutes: settings.astreinte_alert_delay_minutes,
        astreinte_fin_alert_delay_minutes:
          settings.astreinte_fin_alert_delay_minutes,
        astreinte_to_fin_alert_delay_minutes:
          settings.astreinte_to_fin_alert_delay_minutes,
        astreinte_fin_alert_enabled: settings.astreinte_fin_alert_enabled,
        astreinte_to_fin_alert_enabled: settings.astreinte_to_fin_alert_enabled,
        astreinte_alert_enabled: settings.astreinte_alert_enabled,
      },
      credentials: "include",
    });
    Object.assign(settings, saved);
    persistedSettings.value = { ...saved };
  } catch (cause) {
    Object.assign(settings, persistedSettings.value);
    adminError.value = messageFromError(
      cause,
      "Enregistrement des paramètres impossible.",
    );
  } finally {
    savingSettings.value = false;
  }
}

async function withWorking(
  ids: Ref<number[]>,
  id: number,
  task: () => Promise<void>,
) {
  if (ids.value.includes(id)) return;
  adminError.value = "";
  ids.value.push(id);
  try {
    await task();
  } finally {
    ids.value = ids.value.filter((item) => item !== id);
  }
}

async function createVehicle() {
  if (savingVehicle.value || !vehicleForm.name.trim()) return;
  adminError.value = "";
  savingVehicle.value = true;
  try {
    const vehicle = await $fetch<FleetVehicle>("/api/admin/vehicles", {
      method: "POST",
      body: {
        name: vehicleForm.name,
        plate: vehicleForm.plate || null,
        model: vehicleForm.model || null,
      },
      credentials: "include",
    });
    vehicles.value = [...vehicles.value, vehicle].sort(byModelAndPlate);
    vehicleForm.name = "";
    vehicleForm.plate = "";
    vehicleForm.model = "";
  } catch (cause) {
    adminError.value = messageFromError(
      cause,
      "Création du véhicule impossible.",
    );
  } finally {
    savingVehicle.value = false;
  }
}

async function saveVehicle(vehicle: FleetVehicle) {
  await withWorking(workingVehicleIds, vehicle.id, async () => {
    try {
      const saved = await $fetch<FleetVehicle>(
        `/api/admin/vehicles/${vehicle.id}`,
        {
          method: "PATCH",
          body: {
            name: vehicle.name,
            plate: vehicle.plate || null,
            model: vehicle.model || null,
          },
          credentials: "include",
        },
      );
      Object.assign(vehicle, saved);
      vehicles.value = [...vehicles.value].sort(byModelAndPlate);
    } catch (cause) {
      adminError.value = messageFromError(
        cause,
        "Modification du véhicule impossible.",
      );
    }
  });
}

async function deleteVehicle(vehicle: FleetVehicle) {
  if (
    !(await askConfirm({
      title: "Supprimer le véhicule",
      message: `Supprimer le véhicule « ${vehicle.name} » ? Il sera retiré des lignes de la flotte.`,
      confirmLabel: "Supprimer",
      danger: true,
      icon: "lucide:trash-2",
    }))
  )
    return;
  await withWorking(workingVehicleIds, vehicle.id, async () => {
    try {
      await $fetch(`/api/admin/vehicles/${vehicle.id}`, {
        method: "DELETE",
        credentials: "include",
      });
      vehicles.value = vehicles.value.filter((item) => item.id !== vehicle.id);
    } catch (cause) {
      adminError.value = messageFromError(
        cause,
        "Suppression du véhicule impossible.",
      );
    }
  });
}

// --- Import du garage (JSON exporté du jeu) : seuls nom, plaque et modèle sont repris ---

type ImportedVehicle = {
  name: string;
  plate: string | null;
  model: string | null;
};

const toast = useAppToast();
const vehicleFileInput = ref<HTMLInputElement | null>(null);
const importingVehicles = ref(false);

const optionalText = (value: unknown) =>
  typeof value === "string" && value.trim() ? value.trim() : null;

function parseGarageJson(text: string): ImportedVehicle[] {
  let data: unknown;
  try {
    data = JSON.parse(text);
  } catch {
    throw new Error("Le fichier n’est pas un JSON valide.");
  }
  if (!Array.isArray(data))
    throw new Error("Le JSON doit contenir une liste de véhicules.");
  return data.map((item, index) => {
    const entry = (item ?? {}) as Record<string, unknown>;
    const name = optionalText(entry.name);
    if (!name) throw new Error(`Le véhicule n°${index + 1} n’a pas de nom.`);
    if (name.length > 64)
      throw new Error(`Le nom « ${name} » dépasse 64 caractères.`);
    const plate = optionalText(entry.plateText)?.toUpperCase() ?? null;
    if (plate && plate.length > 16)
      throw new Error(`La plaque « ${plate} » dépasse 16 caractères.`);
    const model = optionalText(entry.model);
    if (model && model.length > 64)
      throw new Error(`Le modèle « ${model} » dépasse 64 caractères.`);
    return { name, plate, model };
  });
}

/**
 * Aperçu de l'import, avec la même correspondance que le serveur : par plaque,
 * sinon par nom pour les véhicules sans plaque.
 */
function previewVehicleImport(imported: ImportedVehicle[]) {
  const byPlate = new Map(
    vehicles.value.flatMap((vehicle) =>
      vehicle.plate ? [[vehicle.plate.toUpperCase(), vehicle] as const] : [],
    ),
  );
  const withoutPlate = new Map<string, FleetVehicle[]>();
  for (const vehicle of vehicles.value) {
    if (vehicle.plate) continue;
    withoutPlate.set(vehicle.name, [
      ...(withoutPlate.get(vehicle.name) ?? []),
      vehicle,
    ]);
  }
  const kept = new Set<number>();
  const added: ImportedVehicle[] = [];
  const changed: { before: FleetVehicle; after: ImportedVehicle }[] = [];
  let unchanged = 0;
  for (const item of imported) {
    const vehicle = item.plate
      ? byPlate.get(item.plate)
      : withoutPlate.get(item.name)?.shift();
    if (!vehicle) {
      added.push(item);
      continue;
    }
    kept.add(vehicle.id);
    if (
      vehicle.name !== item.name ||
      (vehicle.plate ?? null) !== item.plate ||
      (vehicle.model ?? null) !== item.model
    )
      changed.push({ before: vehicle, after: item });
    else unchanged += 1;
  }
  const removed = vehicles.value.filter((vehicle) => !kept.has(vehicle.id));
  return { added, changed, unchanged, removed };
}

/** Ce qui change sur un véhicule : « Ancien nom → Nouveau nom · modèle ». */
function vehicleChange(before: FleetVehicle, after: ImportedVehicle): string {
  const parts: string[] = [];
  if (before.name !== after.name) parts.push(`ancien nom : ${before.name}`);
  if ((before.plate ?? null) !== after.plate)
    parts.push(
      `plaque : ${before.plate || "aucune"} → ${after.plate || "aucune"}`,
    );
  if ((before.model ?? null) !== after.model)
    parts.push(
      `modèle : ${before.model || "aucun"} → ${after.model || "aucun"}`,
    );
  return parts.join(" · ");
}

async function importVehicles(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file || importingVehicles.value) return;
  adminError.value = "";

  let imported: ImportedVehicle[];
  try {
    imported = parseGarageJson(await file.text());
  } catch (cause) {
    adminError.value =
      cause instanceof Error ? cause.message : "Lecture du fichier impossible.";
    return;
  }

  const preview = previewVehicleImport(imported);
  const sections: ConfirmDetails["sections"] = [];
  if (preview.removed.length)
    sections.push({
      title: "Supprimés et retirés des lignes de la flotte",
      tone: "remove",
      icon: "lucide:minus",
      rows: preview.removed.map((vehicle) => ({
        name: vehicle.name,
        plate: vehicle.plate,
        detail: vehicle.model ?? undefined,
      })),
    });
  if (preview.added.length)
    sections.push({
      title: "Ajoutés",
      tone: "add",
      icon: "lucide:plus",
      rows: preview.added.map((vehicle) => ({
        name: vehicle.name,
        plate: vehicle.plate,
        detail: vehicle.model ?? undefined,
      })),
    });
  if (preview.changed.length)
    sections.push({
      title: "Modifiés",
      tone: "edit",
      icon: "lucide:pencil",
      rows: preview.changed.map(({ before, after }) => ({
        name: after.name,
        plate: after.plate,
        detail: vehicleChange(before, after),
      })),
    });
  const nothingChanges = !sections.length;
  if (
    !(await askConfirm({
      title: "Importer les véhicules",
      message: nothingChanges
        ? "Le fichier correspond déjà à la liste actuelle : rien ne changera."
        : `La liste des véhicules sera remplacée par les ${imported.length} véhicules du fichier.`,
      confirmLabel: preview.removed.length
        ? `Importer et supprimer ${preview.removed.length}`
        : "Importer",
      danger: preview.removed.length > 0,
      icon: "lucide:file-up",
      details: {
        file: file.name,
        stats: [
          {
            label: "Ajoutés",
            count: preview.added.length,
            tone: "add",
            icon: "lucide:plus",
          },
          {
            label: "Modifiés",
            count: preview.changed.length,
            tone: "edit",
            icon: "lucide:pencil",
          },
          {
            label: "Inchangés",
            count: preview.unchanged,
            tone: "same",
            icon: "lucide:check",
          },
          {
            label: "Supprimés",
            count: preview.removed.length,
            tone: "remove",
            icon: "lucide:minus",
          },
        ],
        sections,
      },
    }))
  )
    return;

  importingVehicles.value = true;
  try {
    const result = await $fetch<VehicleImportResult>(
      "/api/admin/vehicles/import",
      {
        method: "PUT",
        body: { vehicles: imported },
        credentials: "include",
      },
    );
    vehicles.value = result.vehicles;
    toast.success(
      `Import terminé : ${result.created} ajouté(s), ${result.updated} modifié(s), ${result.deleted} supprimé(s).`,
    );
  } catch (cause) {
    adminError.value = messageFromError(
      cause,
      "Import des véhicules impossible.",
    );
  } finally {
    importingVehicles.value = false;
  }
}

async function createSpot() {
  if (savingSpot.value || !spotForm.name.trim()) return;
  adminError.value = "";
  savingSpot.value = true;
  try {
    const spot = await $fetch<ParkingSpot>("/api/admin/parking-spots", {
      method: "POST",
      body: { name: spotForm.name },
      credentials: "include",
    });
    parkingSpots.value = [...parkingSpots.value, spot].sort(bySpotName);
    spotForm.name = "";
  } catch (cause) {
    adminError.value = messageFromError(
      cause,
      "Création de l’emplacement impossible.",
    );
  } finally {
    savingSpot.value = false;
  }
}

async function saveSpot(spot: ParkingSpot) {
  await withWorking(workingSpotIds, spot.id, async () => {
    try {
      const saved = await $fetch<ParkingSpot>(
        `/api/admin/parking-spots/${spot.id}`,
        {
          method: "PATCH",
          body: { name: spot.name },
          credentials: "include",
        },
      );
      Object.assign(spot, saved);
      parkingSpots.value = [...parkingSpots.value].sort(bySpotName);
    } catch (cause) {
      adminError.value = messageFromError(
        cause,
        "Modification de l’emplacement impossible.",
      );
    }
  });
}

async function deleteSpot(spot: ParkingSpot) {
  if (
    !(await askConfirm({
      title: "Supprimer l’emplacement",
      message: `Supprimer l’emplacement « ${spot.name} » ?`,
      confirmLabel: "Supprimer",
      danger: true,
      icon: "lucide:trash-2",
    }))
  )
    return;
  await withWorking(workingSpotIds, spot.id, async () => {
    try {
      await $fetch(`/api/admin/parking-spots/${spot.id}`, {
        method: "DELETE",
        credentials: "include",
      });
      parkingSpots.value = parkingSpots.value.filter(
        (item) => item.id !== spot.id,
      );
    } catch (cause) {
      adminError.value = messageFromError(
        cause,
        "Suppression de l’emplacement impossible.",
      );
    }
  });
}

/** Couleur proposée quand on active la couleur d'un statut ou d'un groupe. */
const DEFAULT_COLOR = "#46996d";

function toggleColor(item: { color: string | null }, event: Event) {
  item.color = (event.target as HTMLInputElement).checked
    ? DEFAULT_COLOR
    : null;
}

// --- Statuts d'intervention du Dispatch ---
const interventionStatuses = ref<AdminInterventionStatus[]>(
  initialStatuses.value ?? [],
);
const statusForm = reactive({
  label: "",
  emoji: "",
  color: null as string | null,
  is_primo: false,
  kind: "status" as InterventionStatusKind,
});
/** Statuts puis lieux, chacun dans sa liste, dans l'ordre du menu du Dispatch. */
const statusGroups = computed(() =>
  STATUS_KINDS.map((kind) => ({
    ...kind,
    items: interventionStatuses.value.filter(
      (status) => status.kind === kind.value,
    ),
  })),
);
const savingStatus = ref(false);
const workingStatusIds = ref<number[]>([]);

function statusBody(status: {
  label: string;
  emoji: string;
  color: string | null;
  is_primo: boolean;
  kind: InterventionStatusKind;
}) {
  return {
    label: status.label,
    emoji: status.emoji,
    color: status.color,
    is_primo: status.is_primo,
    kind: status.kind,
  };
}

async function createStatus() {
  if (savingStatus.value || !statusForm.label.trim()) return;
  adminError.value = "";
  savingStatus.value = true;
  try {
    const created = await $fetch<AdminInterventionStatus>(
      "/api/admin/intervention-statuses",
      {
        method: "POST",
        body: statusBody(statusForm),
        credentials: "include",
      },
    );
    // En fin de tableau : il arrive en dernier dans la liste de son type.
    interventionStatuses.value = [...interventionStatuses.value, created];
    Object.assign(statusForm, {
      label: "",
      emoji: "",
      color: null,
      is_primo: false,
      kind: statusForm.kind,
    });
  } catch (cause) {
    adminError.value = messageFromError(
      cause,
      "Création du statut impossible.",
    );
  } finally {
    savingStatus.value = false;
  }
}

const statusKey = (status: AdminInterventionStatus) =>
  JSON.stringify([
    status.emoji ?? "",
    status.label.trim(),
    status.color ?? "",
    status.is_primo,
  ]);
const statusBaseline = ref<Record<number, string>>({});
watch(
  interventionStatuses,
  (list) => {
    const next = { ...statusBaseline.value };
    for (const status of list) next[status.id] = statusKey(status);
    statusBaseline.value = next;
  },
  { immediate: true },
);
const statusDirty = (status: AdminInterventionStatus) =>
  statusBaseline.value[status.id] !== statusKey(status);
function resetStatus(status: AdminInterventionStatus) {
  const saved = statusBaseline.value[status.id];
  if (!saved) return;
  const [emoji, label, color, isPrimo] = JSON.parse(saved) as [
    string,
    string,
    string,
    boolean,
  ];
  Object.assign(status, {
    emoji,
    label,
    color: color || null,
    is_primo: isPrimo,
  });
}

async function saveStatus(status: AdminInterventionStatus) {
  await withWorking(workingStatusIds, status.id, async () => {
    try {
      const saved = await $fetch<AdminInterventionStatus>(
        `/api/admin/intervention-statuses/${status.id}`,
        {
          method: "PATCH",
          body: statusBody(status),
          credentials: "include",
        },
      );
      Object.assign(status, saved);
      statusBaseline.value = {
        ...statusBaseline.value,
        [status.id]: statusKey(status),
      };
    } catch (cause) {
      adminError.value = messageFromError(
        cause,
        "Modification du statut impossible.",
      );
    }
  });
}

/** Change le type d'un statut (statut, lieu, consultation) : enregistré tout de suite, il arrive en fin de liste. */
async function changeStatusKind(status: AdminInterventionStatus, event: Event) {
  const previous = status.kind;
  status.kind = (event.target as HTMLSelectElement)
    .value as InterventionStatusKind;
  adminError.value = "";
  await saveStatus(status);
  if (adminError.value) {
    status.kind = previous;
    return;
  }
  interventionStatuses.value = [
    ...interventionStatuses.value.filter((item) => item.id !== status.id),
    status,
  ];
}

// --- Ordre des cartes d'intervention sur le Dispatch ---
const cardOrder = ref<CardCategory[]>(
  CARD_CATEGORIES.map((category) => category.value),
);
const savingCardOrder = ref(false);
const cardOrderItems = computed(() =>
  cardOrder.value.map(
    (value) =>
      CARD_CATEGORIES.find((category) => category.value === value) ?? {
        value,
        label: value,
        short: value,
        hint: "",
      },
  ),
);

async function loadCardOrder() {
  try {
    const result = await $fetch<{ order: CardCategory[] }>(
      "/api/admin/intervention-statuses/card-order",
      { credentials: "include" },
    );
    cardOrder.value = result.order;
  } catch {
    // Garde l'ordre par défaut : il reste modifiable.
  }
}

/** Monte (-1) ou descend (1) une catégorie, puis enregistre le nouvel ordre. */
async function moveCardCategory(index: number, direction: -1 | 1) {
  const target = index + direction;
  if (target < 0 || target >= cardOrder.value.length) return;
  const previous = [...cardOrder.value];
  const next = [...previous];
  next.splice(target, 0, ...next.splice(index, 1));
  cardOrder.value = next;
  savingCardOrder.value = true;
  try {
    const result = await $fetch<{ order: CardCategory[] }>(
      "/api/admin/intervention-statuses/card-order",
      { method: "PUT", body: { order: next }, credentials: "include" },
    );
    cardOrder.value = result.order;
  } catch (cause) {
    cardOrder.value = previous;
    adminError.value = messageFromError(
      cause,
      "Enregistrement de l'ordre des cartes impossible.",
    );
  } finally {
    savingCardOrder.value = false;
  }
}

onMounted(loadCardOrder);

/** Place le statut au rang voulu (1 = en tête) dans la liste de son type. */
async function moveStatusToPosition(
  status: AdminInterventionStatus,
  position: number,
): Promise<boolean> {
  let moved = false;
  await withWorking(workingStatusIds, status.id, async () => {
    try {
      const ordered = await $fetch<AdminInterventionStatus[]>(
        `/api/admin/intervention-statuses/${status.id}/move`,
        { method: "POST", query: { position }, credentials: "include" },
      );
      // Garde les saisies en cours : seul l'ordre vient du serveur.
      const byId = new Map(
        interventionStatuses.value.map((item) => [item.id, item]),
      );
      interventionStatuses.value = ordered.map(
        (item) => byId.get(item.id) ?? item,
      );
      moved = true;
    } catch (cause) {
      adminError.value = messageFromError(
        cause,
        "Déplacement du statut impossible.",
      );
    }
  });
  return moved;
}

/** Champ « position » : le statut va directement au rang tapé. */
async function moveStatusTo(
  status: AdminInterventionStatus,
  index: number,
  event: Event,
) {
  const input = event.target as HTMLInputElement;
  const position = Math.round(Number(input.value));
  if (!Number.isFinite(position) || position < 1 || position === index + 1) {
    input.value = String(index + 1);
    return;
  }
  if (!(await moveStatusToPosition(status, position)))
    input.value = String(index + 1);
}

/*
 * Glisser-déposer, comme la liste de souhaits Steam : on attrape la poignée,
 * un trait montre où le statut va tomber, et on lâche. Seulement à
 * l'intérieur de son type (statuts, lieux, consultations).
 */
const statusArmedId = ref<number | null>(null);
const statusDragId = ref<number | null>(null);
const statusDrop = ref<{ id: number; after: boolean } | null>(null);

function draggedStatus() {
  return interventionStatuses.value.find(
    (item) => item.id === statusDragId.value,
  );
}

function onStatusDragStart(status: AdminInterventionStatus, event: DragEvent) {
  if (statusArmedId.value !== status.id) {
    event.preventDefault();
    return;
  }
  statusDragId.value = status.id;
  if (event.dataTransfer) {
    event.dataTransfer.effectAllowed = "move";
    event.dataTransfer.setData("text/plain", String(status.id));
  }
}

function onStatusDragOver(status: AdminInterventionStatus, event: DragEvent) {
  const dragged = draggedStatus();
  if (!dragged || dragged.kind !== status.kind) return;
  event.preventDefault();
  if (event.dataTransfer) event.dataTransfer.dropEffect = "move";
  const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
  statusDrop.value = {
    id: status.id,
    after: event.clientY > box.top + box.height / 2,
  };
}

function onStatusDragEnd() {
  statusArmedId.value = null;
  statusDragId.value = null;
  statusDrop.value = null;
}

async function onStatusDrop(items: AdminInterventionStatus[]) {
  const dragged = draggedStatus();
  const drop = statusDrop.value;
  onStatusDragEnd();
  if (!dragged || !drop) return;
  const from = items.findIndex((item) => item.id === dragged.id);
  let to =
    items.findIndex((item) => item.id === drop.id) + (drop.after ? 1 : 0);
  if (from < 0 || to < 0) return;
  if (from < to) to -= 1;
  if (to === from) return;
  await moveStatusToPosition(dragged, to + 1);
}

/** Trait de dépose au-dessus ou en dessous de la ligne survolée. */
function statusDropClass(status: AdminInterventionStatus) {
  if (statusDragId.value === null) return {};
  return {
    "is-dragging": statusDragId.value === status.id,
    "is-drop-before":
      statusDrop.value?.id === status.id &&
      !statusDrop.value.after &&
      statusDragId.value !== status.id,
    "is-drop-after":
      statusDrop.value?.id === status.id &&
      statusDrop.value.after &&
      statusDragId.value !== status.id,
  };
}

/** Même tri au doigt : appui long sur la poignée, puis glisser. */
const statusSection = ref<HTMLElement | null>(null);
useTouchSort(statusSection, {
  canStart: (id) => !workingStatusIds.value.includes(id),
  onStart: (id) => {
    statusDragId.value = id;
  },
  onOver: (id, after) => {
    const dragged = draggedStatus();
    const target = interventionStatuses.value.find((item) => item.id === id);
    statusDrop.value =
      dragged && target && target.kind === dragged.kind
        ? { id: target.id, after }
        : null;
  },
  onDrop: () => {
    const dragged = draggedStatus();
    const group = statusGroups.value.find(
      (item) => item.value === dragged?.kind,
    );
    if (group) void onStatusDrop(group.items);
    else onStatusDragEnd();
  },
  onCancel: onStatusDragEnd,
});

async function deleteStatus(status: AdminInterventionStatus) {
  if (
    !(await askConfirm({
      title: "Supprimer le statut",
      message: `Supprimer le statut « ${status.emoji} ${status.label} » ?`,
      confirmLabel: "Supprimer",
      danger: true,
      icon: "lucide:trash-2",
    }))
  )
    return;
  await withWorking(workingStatusIds, status.id, async () => {
    try {
      await $fetch(`/api/admin/intervention-statuses/${status.id}`, {
        method: "DELETE",
        credentials: "include",
      });
      interventionStatuses.value = interventionStatuses.value.filter(
        (item) => item.id !== status.id,
      );
    } catch (cause) {
      adminError.value = messageFromError(
        cause,
        "Suppression du statut impossible.",
      );
    }
  });
}

// --- Groupes : appartenance proposée dans la Crise et la Morgue ---
const byGroupName = (a: AffiliationGroup, b: AffiliationGroup) =>
  a.name.localeCompare(b.name, "fr", { sensitivity: "base" });
const groups = ref<AffiliationGroup[]>(initialGroups.value ?? []);
const groupForm = reactive({ name: "", color: null as string | null });
const savingGroup = ref(false);
const workingGroupIds = ref<number[]>([]);

const groupKey = (group: AffiliationGroup) =>
  JSON.stringify([group.name.trim(), group.color ?? ""]);
watch(
  groups,
  (list) => {
    const next = { ...catalogBaseline.value };
    for (const group of list) next[`g${group.id}`] = groupKey(group);
    catalogBaseline.value = next;
  },
  { immediate: true },
);
const groupDirty = (group: AffiliationGroup) =>
  catalogBaseline.value[`g${group.id}`] !== groupKey(group);
function resetGroup(group: AffiliationGroup) {
  const saved = catalogBaseline.value[`g${group.id}`];
  if (!saved) return;
  const [name, color] = JSON.parse(saved) as [string, string];
  group.name = name;
  group.color = color || null;
}

function groupBody(group: { name: string; color: string | null }) {
  return { name: group.name, color: group.color };
}

async function createGroup() {
  if (savingGroup.value || !groupForm.name.trim()) return;
  adminError.value = "";
  savingGroup.value = true;
  try {
    const group = await $fetch<AffiliationGroup>("/api/admin/groups", {
      method: "POST",
      body: groupBody(groupForm),
      credentials: "include",
    });
    groups.value = [...groups.value, group].sort(byGroupName);
    Object.assign(groupForm, { name: "", color: null });
  } catch (cause) {
    adminError.value = messageFromError(
      cause,
      "Création du groupe impossible.",
    );
  } finally {
    savingGroup.value = false;
  }
}

async function saveGroup(group: AffiliationGroup) {
  await withWorking(workingGroupIds, group.id, async () => {
    try {
      const saved = await $fetch<AffiliationGroup>(
        `/api/admin/groups/${group.id}`,
        {
          method: "PATCH",
          body: groupBody(group),
          credentials: "include",
        },
      );
      Object.assign(group, saved);
      groups.value = [...groups.value].sort(byGroupName);
    } catch (cause) {
      adminError.value = messageFromError(
        cause,
        "Modification du groupe impossible.",
      );
    }
  });
}

async function deleteGroup(group: AffiliationGroup) {
  if (
    !(await askConfirm({
      title: "Supprimer le groupe",
      message: `Supprimer le groupe « ${group.name} » ? Les blessés et défunts gardent leur appartenance.`,
      confirmLabel: "Supprimer",
      danger: true,
      icon: "lucide:trash-2",
    }))
  )
    return;
  await withWorking(workingGroupIds, group.id, async () => {
    try {
      await $fetch(`/api/admin/groups/${group.id}`, {
        method: "DELETE",
        credentials: "include",
      });
      groups.value = groups.value.filter((item) => item.id !== group.id);
    } catch (cause) {
      adminError.value = messageFromError(
        cause,
        "Suppression du groupe impossible.",
      );
    }
  });
}

/** `quiet` : mise à jour en direct, sans indicateur de chargement ni message d'erreur. */
async function loadGoogleSheetsConfig(preserveUnsaved = false, quiet = false) {
  const valuesBeforeLoad = googleSheetsConfigSnapshot();
  const preserveWrite = preserveUnsaved && googleSheetsWriteDirty.value;
  const preserveRead = preserveUnsaved && googleSheetsReadDirty.value;
  if (!quiet) {
    googleSheetsLoading.value = true;
    googleSheetsError.value = "";
  }
  try {
    const config = await $fetch<GoogleSheetsConfig>(
      "/api/admin/settings/google-sheets",
      {
        credentials: "include",
      },
    );
    Object.assign(googleSheetsConfig, {
      configured: config.configured,
      enabled: config.enabled ?? false,
      spreadsheet_id: config.spreadsheet_id,
      sheet_name: config.sheet_name,
      timeout_seconds: config.timeout_seconds ?? 15,
      service_account_configured: config.service_account_configured,
      connection_status: config.connection_status,
      connection_error: config.connection_error,
      read_enabled: config.read_enabled ?? false,
      read_spreadsheet_id: config.read_spreadsheet_id ?? "",
      read_sheet_name: config.read_sheet_name ?? "",
      read_lses_cell: config.read_lses_cell ?? "B3",
      read_safd_cell: config.read_safd_cell ?? "D3",
      read_lses_central_cell: config.read_lses_central_cell ?? "C6",
      write_name_cell: config.write_name_cell ?? "A1",
      write_phone_cell: config.write_phone_cell ?? "B1",
      write_hospital_cell: config.write_hospital_cell ?? "C1",
      write_info_cell: config.write_info_cell ?? "D1",
      write_info_text: config.write_info_text ?? "",
      write_info_auto_text:
        config.write_info_auto_text ?? "En service : {grade}.",
    });
    if (preserveWrite) {
      Object.assign(
        googleSheetsConfig,
        Object.fromEntries(
          writeConfigKeys.map((key) => [key, valuesBeforeLoad[key]]),
        ),
      );
    }
    if (preserveRead) {
      Object.assign(
        googleSheetsConfig,
        Object.fromEntries(
          readConfigKeys.map((key) => [key, valuesBeforeLoad[key]]),
        ),
      );
    }
    savedGoogleSheetsConfig.value = googleSheetsConfigValuesFrom(config);
  } catch (cause) {
    if (!quiet)
      googleSheetsError.value = messageFromError(
        cause,
        "Impossible de charger la configuration Google Sheets.",
      );
  } finally {
    if (!quiet) googleSheetsLoading.value = false;
  }
}

async function saveGoogleSheetsSection(section: "write" | "read") {
  if (
    googleSheetsSaving.value ||
    (section === "write"
      ? !googleSheetsWriteDirty.value
      : !googleSheetsReadDirty.value)
  )
    return;

  const saved = savedGoogleSheetsConfig.value;
  if (!saved) return;

  googleSheetsSaving.value = true;
  googleSheetsError.value = "";
  try {
    const current = googleSheetsConfigSnapshot();
    const keys = section === "write" ? writeConfigKeys : readConfigKeys;
    const sectionValues = Object.fromEntries(
      keys.map((key) => [key, current[key]]),
    ) as Partial<GoogleSheetsConfigValues>;
    const response = await $fetch<GoogleSheetsConfig>(
      "/api/admin/settings/google-sheets",
      {
        method: "PUT",
        body: {
          ...saved,
          ...sectionValues,
        },
        credentials: "include",
      },
    );
    savedGoogleSheetsConfig.value = googleSheetsConfigValuesFrom(response);
  } catch (cause) {
    googleSheetsError.value = messageFromError(
      cause,
      "Impossible de sauvegarder la configuration Google Sheets.",
    );
  } finally {
    googleSheetsSaving.value = false;
  }
}

async function handleServiceAccountInput(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0] ?? null;
  input.value = "";
  if (file) await uploadGoogleServiceAccount(file);
}

async function handleServiceAccountDrop(event: DragEvent) {
  serviceAccountDragging.value = false;
  const file = event.dataTransfer?.files[0];
  if (file) await uploadGoogleServiceAccount(file);
}

async function uploadGoogleServiceAccount(file = serviceAccountFile.value) {
  if (googleSheetsUploading.value) return;
  if (!file) {
    googleSheetsError.value = "Sélectionnez ou déposez un fichier JSON.";
    return;
  }
  if (!file.name.toLowerCase().endsWith(".json")) {
    googleSheetsError.value = "Le fichier doit être au format JSON (.json).";
    return;
  }
  serviceAccountFile.value = file;
  googleSheetsUploading.value = true;
  googleSheetsError.value = "";
  try {
    const formData = new FormData();
    formData.append("file", file);
    await $fetch("/api/admin/settings/google-sheets/service-account", {
      method: "POST",
      body: formData,
      credentials: "include",
    });
    await loadGoogleSheetsConfig(true);
    serviceAccountFile.value = null;
  } catch (cause) {
    googleSheetsError.value = messageFromError(
      cause,
      "Échec du upload du compte de service.",
    );
  } finally {
    googleSheetsUploading.value = false;
  }
}

function cancelServiceAccountUpload() {
  if (!googleSheetsUploading.value) serviceAccountFile.value = null;
}

async function deleteGoogleServiceAccount() {
  if (
    !(await askConfirm({
      title: "Supprimer le compte de service",
      message:
        "Voulez-vous vraiment supprimer le compte de service Google de S3 ?",
      confirmLabel: "Supprimer",
      danger: true,
      icon: "lucide:trash-2",
    }))
  )
    return;
  googleSheetsError.value = "";
  try {
    await $fetch("/api/admin/settings/google-sheets/service-account", {
      method: "DELETE",
      credentials: "include",
    });
    await loadGoogleSheetsConfig(true);
  } catch (cause) {
    googleSheetsError.value = messageFromError(
      cause,
      "Échec de la suppression du compte de service.",
    );
  }
}

// --- Logo et image de fond du site (S3 : images/logos/, images/backgrounds/) ---
type BrandingKind = "logo" | "background";
const BRANDING_LABELS: Record<BrandingKind, string> = {
  logo: "le logo",
  background: "l'image de fond",
};
const { branding, set: setBranding } = useBranding();
const brandingInputs: Record<BrandingKind, HTMLInputElement | null> = {
  logo: null,
  background: null,
};
const brandingBusy = ref<BrandingKind | null>(null);

const appVersion = useRuntimeConfig().public.appVersion;
const siteNameDraft = ref(branding.value.name);
const siteNameSaving = ref(false);
watch(
  () => branding.value.name,
  (name) => {
    siteNameDraft.value = name;
  },
);
const siteNameDirty = computed(
  () => (siteNameDraft.value.trim() || "BCES") !== branding.value.name,
);

async function saveSiteName() {
  if (siteNameSaving.value || !siteNameDirty.value) return;
  siteNameSaving.value = true;
  try {
    const saved = await $fetch<Branding>("/api/admin/settings/branding/name", {
      method: "PUT",
      body: { name: siteNameDraft.value },
      credentials: "include",
    });
    setBranding(saved);
    siteNameDraft.value = saved.name;
    toast.success("Nom du site enregistré.");
  } catch (cause) {
    toast.error(messageFromError(cause, "Échec de l'enregistrement du nom."));
  } finally {
    siteNameSaving.value = false;
  }
}

function setBrandingInput(kind: BrandingKind, el: unknown) {
  brandingInputs[kind] = el instanceof HTMLInputElement ? el : null;
}

function pickBrandingFile(kind: BrandingKind) {
  const input = brandingInputs[kind];
  if (!input || brandingBusy.value) return;
  input.value = "";
  input.click();
}

async function handleBrandingInput(kind: BrandingKind, event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file || brandingBusy.value) return;
  if (!["image/png", "image/jpeg", "image/webp"].includes(file.type)) {
    toast.error("Format non pris en charge : PNG, JPEG ou WebP.");
    return;
  }
  brandingBusy.value = kind;
  try {
    const formData = new FormData();
    formData.append("file", file);
    const saved = await $fetch<Branding>(
      `/api/admin/settings/branding/${kind}`,
      { method: "POST", body: formData, credentials: "include" },
    );
    setBranding(saved);
    toast.success(
      kind === "logo" ? "Logo mis à jour." : "Image de fond mise à jour.",
    );
  } catch (cause) {
    toast.error(
      messageFromError(cause, `Échec de l'envoi de ${BRANDING_LABELS[kind]}.`),
    );
  } finally {
    brandingBusy.value = null;
  }
}

async function resetBranding(kind: BrandingKind) {
  if (brandingBusy.value) return;
  if (
    !(await askConfirm({
      title:
        kind === "logo"
          ? "Rétablir le logo par défaut"
          : "Rétablir l'image de fond par défaut",
      message: `L'image envoyée sera supprimée du S3 et ${BRANDING_LABELS[kind]} d'origine reviendra sur toutes les pages.`,
      confirmLabel: "Rétablir",
      icon: "lucide:rotate-ccw",
    }))
  )
    return;
  brandingBusy.value = kind;
  try {
    const saved = await $fetch<Branding>(
      `/api/admin/settings/branding/${kind}`,
      { method: "DELETE", credentials: "include" },
    );
    setBranding(saved);
    toast.success(
      kind === "logo"
        ? "Logo par défaut rétabli."
        : "Image de fond par défaut rétablie.",
    );
  } catch (cause) {
    toast.error(
      messageFromError(
        cause,
        `Échec du retour à ${BRANDING_LABELS[kind]} par défaut.`,
      ),
    );
  } finally {
    brandingBusy.value = null;
  }
}

function statusLabel(status: string) {
  if (status === "pending") return "En attente";
  if (status === "disabled") return "Désactivé";
  if (status === "rejected") return "Refusé";
  return "Actif";
}
/*
 * Tout se met à jour en direct (cf. useLiveRefresh) : chaque liste garde les
 * lignes modifiées et pas encore enregistrées, et les réglages en cours de
 * modification ne sont pas écrasés.
 */
const usersLive = useLiveList(users);
const rolesLive = useLiveList(roles);
const vehiclesLive = useLiveList(vehicles);
const parkingSpotsLive = useLiveList(parkingSpots);
const statusesLive = useLiveList(interventionStatuses);
const groupsLive = useLiveList(groups);

function fetchAdmin<T>(path: string) {
  return $fetch<T>(path, { credentials: "include" });
}

async function refreshSettings() {
  const fresh = await fetchAdmin<AppSettings>("/api/admin/settings");
  if (settingsDirty.value) return;
  Object.assign(settings, fresh);
  persistedSettings.value = { ...fresh };
}

async function refreshStorm() {
  const fresh = await fetchAdmin<StormSettings>("/api/admin/settings/storm");
  storm.next_storm_at = fresh.next_storm_at;
  storm.timezone = fresh.timezone;
  if (stormDirty.value) return;
  storm.enabled = fresh.enabled;
  storm.time = fresh.time;
  savedStorm.value = { enabled: fresh.enabled, time: fresh.time };
}

async function refreshAdministration() {
  await Promise.allSettled([
    refreshUsers(),
    refreshRoles(),
    refreshRegistrations(),
    refreshSettings(),
    refreshStorm(),
    fetchAdmin<FleetVehicle[]>("/api/admin/vehicles").then(vehiclesLive.apply),
    fetchAdmin<ParkingSpot[]>("/api/admin/parking-spots").then(
      parkingSpotsLive.apply,
    ),
    fetchAdmin<AdminInterventionStatus[]>(
      "/api/admin/intervention-statuses",
    ).then(statusesLive.apply),
    fetchAdmin<AffiliationGroup[]>("/api/admin/groups").then(groupsLive.apply),
    loadCardOrder(),
    loadGoogleSheetsConfig(true, true),
    loadBloodSheet(true),
  ]);
}

// --- Poches de sang → Google Sheets ---
interface BloodSheetValues {
  enabled: boolean;
  spreadsheet_id: string;
  sheet_name: string;
  updated_cell: string;
  usable_cell: string;
  list_range: string;
  updated_label_cell: string;
  usable_label_cell: string;
  title_cell: string;
  header_range: string;
}
interface BloodSheetConfig extends BloodSheetValues {
  last_synced_at: string | null;
  last_error: string | null;
  truncated: number;
}
const bloodSheet = reactive<BloodSheetValues>({
  enabled: false,
  spreadsheet_id: "",
  sheet_name: "",
  updated_cell: "D2",
  usable_cell: "D4",
  list_range: "D7:E45",
  updated_label_cell: "D1",
  usable_label_cell: "D3",
  title_cell: "D5",
  header_range: "D6:E6",
});
const bloodSheetSaved = ref<BloodSheetValues | null>(null);
const bloodSheetStatus = ref<Pick<
  BloodSheetConfig,
  "last_synced_at" | "last_error" | "truncated"
> | null>(null);
const bloodSheetSaving = ref(false);
const bloodSheetSyncing = ref(false);
const bloodSheetError = ref("");
const bloodSheetKeys = Object.keys(bloodSheet) as (keyof BloodSheetValues)[];
const bloodSheetDirty = computed(
  () =>
    !!bloodSheetSaved.value &&
    bloodSheetKeys.some(
      (key) => bloodSheet[key] !== bloodSheetSaved.value![key],
    ),
);

function applyBloodSheet(config: BloodSheetConfig, keepUnsaved = false) {
  bloodSheetStatus.value = {
    last_synced_at: config.last_synced_at,
    last_error: config.last_error,
    truncated: config.truncated,
  };
  const values = Object.fromEntries(
    bloodSheetKeys.map((key) => [key, config[key]]),
  ) as unknown as BloodSheetValues;
  if (!(keepUnsaved && bloodSheetDirty.value))
    Object.assign(bloodSheet, values);
  bloodSheetSaved.value = values;
}

async function loadBloodSheet(keepUnsaved = false) {
  applyBloodSheet(
    await fetchAdmin<BloodSheetConfig>("/api/admin/settings/blood-sheet"),
    keepUnsaved,
  );
}

async function saveBloodSheet() {
  if (bloodSheetSaving.value || !bloodSheetDirty.value) return;
  bloodSheetSaving.value = true;
  bloodSheetError.value = "";
  try {
    applyBloodSheet(
      await $fetch<BloodSheetConfig>("/api/admin/settings/blood-sheet", {
        method: "PUT",
        credentials: "include",
        body: { ...bloodSheet },
      }),
    );
    if (bloodSheetStatus.value?.last_error)
      toast.error(
        "Réglages enregistrés, mais l'envoi vers Google Sheets a échoué.",
      );
    else toast.success("Réglages des poches de sang enregistrés.");
  } catch (cause) {
    bloodSheetError.value = messageFromError(
      cause,
      "Impossible d'enregistrer les réglages des poches de sang.",
    );
  } finally {
    bloodSheetSaving.value = false;
  }
}

async function syncBloodSheet() {
  if (bloodSheetSyncing.value) return;
  bloodSheetSyncing.value = true;
  bloodSheetError.value = "";
  try {
    applyBloodSheet(
      await $fetch<BloodSheetConfig>("/api/admin/settings/blood-sheet/sync", {
        method: "POST",
        credentials: "include",
      }),
      true,
    );
    if (bloodSheetStatus.value?.last_error)
      toast.error("L'envoi vers Google Sheets a échoué.");
    else toast.success("Poches de sang envoyées sur Google Sheets.");
  } catch (cause) {
    bloodSheetError.value = messageFromError(cause, "Envoi impossible.");
  } finally {
    bloodSheetSyncing.value = false;
  }
}

function formatSyncDate(iso: string) {
  return new Date(iso).toLocaleString("fr-FR", {
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

onMounted(() => {
  loadBloodSheet().catch((cause) => {
    bloodSheetError.value = messageFromError(
      cause,
      "Impossible de charger les réglages des poches de sang.",
    );
  });
});

useLiveRefresh(refreshAdministration, {
  paths: ["/api/admin", "/api/auth", "/api/me"],
  // Pas pendant un glisser-déposer de statut.
  isBusy: () => statusDragId.value !== null,
});
</script>

<template>
  <main class="admin-page">
    <header class="admin-header">
      <div>
        <p class="admin-eyebrow">BCES · CONFIGURATION</p>
        <h1>Administration</h1>
        <p>
          Gérez les comptes, les rôles applicatifs et les paramètres de
          l’application.
        </p>
      </div>
      <div class="admin-overview" aria-label="Résumé des comptes">
        <div class="admin-count">
          <Icon name="lucide:users" size="17" /><strong>{{
            users.length
          }}</strong
          ><span>comptes</span>
        </div>
        <div class="admin-count admin-count--muted">
          <Icon name="lucide:user-round-check" size="17" /><strong>{{
            activeUserCount
          }}</strong
          ><span>actifs</span>
        </div>
        <div class="admin-count admin-count--warning">
          <Icon name="lucide:inbox" size="17" /><strong>{{
            registrations.length
          }}</strong
          ><span>à valider</span>
        </div>
      </div>
    </header>

    <div v-if="adminError" class="admin-error" role="alert">
      <Icon name="lucide:circle-alert" size="17" /><span>{{ adminError }}</span>
      <button type="button" aria-label="Fermer" @click="adminError = ''">
        <Icon name="lucide:x" size="15" />
      </button>
    </div>

    <nav
      class="admin-nav"
      data-tour="admin-tabs"
      role="tablist"
      aria-label="Sections d’administration"
      @keydown.left.prevent="moveAdminTab(-1)"
      @keydown.right.prevent="moveAdminTab(1)"
    >
      <button
        id="admin-tab-registrations"
        data-tour="admin-tab-registrations"
        type="button"
        role="tab"
        :aria-selected="activeAdminSection === 'registrations'"
        aria-controls="admin-registrations"
        :class="{ 'is-active': activeAdminSection === 'registrations' }"
        @click="selectAdminSection('registrations')"
      >
        <Icon name="lucide:user-round-plus" size="16" /> Inscriptions
        <span>{{ registrations.length }}</span>
      </button>
      <button
        id="admin-tab-users"
        type="button"
        role="tab"
        :aria-selected="activeAdminSection === 'users'"
        aria-controls="admin-users"
        :class="{ 'is-active': activeAdminSection === 'users' }"
        @click="selectAdminSection('users')"
      >
        <Icon name="lucide:users-round" size="16" /> Comptes
        <span>{{ users.length }}</span>
      </button>
      <button
        id="admin-tab-roles"
        type="button"
        role="tab"
        :aria-selected="activeAdminSection === 'roles'"
        aria-controls="admin-roles"
        :class="{ 'is-active': activeAdminSection === 'roles' }"
        @click="selectAdminSection('roles')"
      >
        <Icon name="lucide:user-round-shield" size="16" /> Rôles
        <span>{{ roles.length }}</span>
      </button>
      <button
        id="admin-tab-vehicles"
        type="button"
        role="tab"
        :aria-selected="activeAdminSection === 'vehicles'"
        aria-controls="admin-vehicles"
        :class="{ 'is-active': activeAdminSection === 'vehicles' }"
        @click="selectAdminSection('vehicles')"
      >
        <Icon name="lucide:ambulance" size="16" /> Véhicules
        <span>{{ vehicles.length }}</span>
      </button>
      <button
        id="admin-tab-parking"
        type="button"
        role="tab"
        :aria-selected="activeAdminSection === 'parking'"
        aria-controls="admin-parking"
        :class="{ 'is-active': activeAdminSection === 'parking' }"
        @click="selectAdminSection('parking')"
      >
        <Icon name="lucide:map-pin" size="16" /> Stationnement
        <span>{{ parkingSpots.length }}</span>
      </button>
      <button
        id="admin-tab-statuses"
        type="button"
        role="tab"
        :aria-selected="activeAdminSection === 'statuses'"
        aria-controls="admin-statuses"
        :class="{ 'is-active': activeAdminSection === 'statuses' }"
        @click="selectAdminSection('statuses')"
      >
        <Icon name="lucide:list-checks" size="16" /> Statuts d’inter
        <span>{{ interventionStatuses.length }}</span>
      </button>
      <button
        id="admin-tab-groups"
        type="button"
        role="tab"
        :aria-selected="activeAdminSection === 'groups'"
        aria-controls="admin-groups"
        :class="{ 'is-active': activeAdminSection === 'groups' }"
        @click="selectAdminSection('groups')"
      >
        <Icon name="lucide:flag" size="16" /> Groupes
        <span>{{ groups.length }}</span>
      </button>
      <button
        id="admin-tab-settings"
        type="button"
        role="tab"
        :aria-selected="activeAdminSection === 'settings'"
        aria-controls="admin-settings"
        :class="{ 'is-active': activeAdminSection === 'settings' }"
        @click="selectAdminSection('settings')"
      >
        <Icon name="lucide:settings-2" size="16" /> Paramètres
      </button>
    </nav>

    <section
      id="admin-registrations"
      v-show="activeAdminSection === 'registrations'"
      class="admin-section"
      role="tabpanel"
      aria-labelledby="admin-tab-registrations"
      tabindex="0"
    >
      <div class="admin-section__heading">
        <div class="admin-section__intro">
          <span class="admin-section__icon admin-section__icon--warning"
            ><Icon name="lucide:user-round-plus" size="18"
          /></span>
          <div>
            <h2>Demandes d’inscription</h2>
            <p>
              {{ registrations.length }} demande{{
                registrations.length > 1 ? "s" : ""
              }}
              en attente de validation.
            </p>
          </div>
        </div>
        <label class="admin-search">
          <Icon name="lucide:search" size="15" />
          <input
            v-model="registrationSearch"
            type="search"
            aria-label="Rechercher une demande"
            placeholder="Nom ou compte Discord"
          />
        </label>
      </div>
      <article
        v-for="registration in filteredRegistrations"
        :key="registration.id"
        class="admin-row"
        data-tour="admin-registration"
      >
        <div class="admin-row__identity">
          <strong>{{
            [registration.prenom_rp, registration.nom_rp]
              .filter(Boolean)
              .join(" ") || registration.discord_username
          }}</strong>
          <small
            >{{ registration.discord_username
            }}<span v-if="registration.phone">
              · {{ registration.phone }}</span
            ></small
          >
        </div>
        <div class="admin-row__actions">
          <button
            type="button"
            class="admin-button admin-button--allow"
            data-tour="admin-registration-approve"
            :disabled="processingRegistrationIds.includes(registration.id)"
            @click="resolveRegistration(registration, 'approve')"
          >
            <Icon name="lucide:check" size="14" />
            {{
              processingRegistrationIds.includes(registration.id)
                ? "Traitement…"
                : "Valider"
            }}
          </button>
          <button
            type="button"
            class="admin-button admin-button--danger"
            data-tour="admin-registration-reject"
            :disabled="processingRegistrationIds.includes(registration.id)"
            @click="resolveRegistration(registration, 'reject')"
          >
            <Icon name="lucide:x" size="14" /> Refuser
          </button>
        </div>
      </article>
      <div v-if="!filteredRegistrations.length" class="admin-empty">
        <Icon
          :name="registrationSearch ? 'lucide:search-x' : 'lucide:inbox'"
          size="21"
        />
        <p>
          {{
            registrationSearch
              ? "Aucune demande ne correspond à cette recherche."
              : "Aucune demande en attente."
          }}
        </p>
        <button
          v-if="registrationSearch"
          type="button"
          class="admin-button"
          @click="registrationSearch = ''"
        >
          Effacer la recherche
        </button>
      </div>
    </section>

    <section
      id="admin-users"
      v-show="activeAdminSection === 'users'"
      class="admin-section"
      role="tabpanel"
      aria-labelledby="admin-tab-users"
      tabindex="0"
    >
      <div class="admin-section__heading">
        <div class="admin-section__intro">
          <span class="admin-section__icon"
            ><Icon name="lucide:users-round" size="18"
          /></span>
          <div>
            <h2>Comptes utilisateurs</h2>
            <p>
              {{ activeUserCount }} actif{{
                activeUserCount > 1 ? "s" : ""
              }}
              sur {{ users.length }} compte{{ users.length > 1 ? "s" : "" }}.
              Attribuez les rôles et gérez les accès.
            </p>
          </div>
        </div>
        <label class="admin-search">
          <Icon name="lucide:search" size="15" />
          <input
            v-model="userSearch"
            type="search"
            aria-label="Rechercher un utilisateur"
            placeholder="Nom, Discord, rôle…"
          />
        </label>
      </div>
      <article
        v-for="user in filteredUsers"
        :key="user.id"
        class="admin-row"
        data-tour="admin-user"
      >
        <div class="admin-row__identity">
          <strong
            >{{ user.first_name || user.discord_username }}
            {{ user.last_name || "" }}</strong
          >
          <small>{{ user.discord_username }}</small>
        </div>
        <div class="admin-row__badges" data-tour="admin-user-badges">
          <span
            v-if="user.is_service_chief"
            class="admin-chip admin-chip--chief"
            title="Direction : super-admin par son grade, même sans le statut du compte."
            ><Icon name="lucide:crown" size="10" /> Direction</span
          >
          <span
            v-if="user.is_dev"
            class="admin-chip admin-chip--dev"
            title="Dev : super-admin automatique via le .env."
            ><Icon name="lucide:code-2" size="10" /> Dev</span
          >
          <span
            v-if="user.is_staff_21"
            class="admin-chip admin-chip--staff-21"
            title="Staff 21 : super-admin automatique via le .env."
            ><Icon name="lucide:users" size="10" /> Staff 21</span
          >
          <span
            v-if="user.is_super_admin"
            class="admin-chip admin-chip--super-admin"
            :class="{ 'admin-chip--off': !user.super_admin_enabled }"
            :title="
              user.super_admin_enabled
                ? undefined
                : 'Droits super-admin désactivés par l’utilisateur'
            "
            ><Icon
              :name="
                user.super_admin_enabled
                  ? 'lucide:shield-check'
                  : 'lucide:shield-off'
              "
              size="10"
            />
            Super-admin</span
          >
          <span
            class="admin-status"
            :class="`admin-status--${user.status}`"
            :title="`Statut du compte : ${statusLabel(user.status)}`"
          >
            <Icon
              :name="
                user.status === 'active'
                  ? 'lucide:circle-check'
                  : 'lucide:circle-x'
              "
              size="10"
            />
            {{ statusLabel(user.status) }}
          </span>
        </div>
        <div
          v-if="ownRolesLocked(user)"
          class="admin-role admin-role--fixed"
          data-tour="admin-user-roles"
          :aria-label="`Rôles applicatifs de ${user.discord_username}`"
          title="Vous avez « Gérer l’hôpital » : vous ne pouvez pas changer vos propres rôles."
        >
          <span>{{
            user.role_names.length ? user.role_names.join(", ") : "Aucun rôle"
          }}</span>
        </div>
        <details v-else class="admin-role" data-tour="admin-user-roles">
          <summary
            :aria-label="`Rôles applicatifs de ${user.discord_username}`"
            :title="user.role_names.join(', ') || undefined"
          >
            <span class="admin-role__label">{{
              user.role_names[0] ?? "Aucun rôle"
            }}</span>
            <span v-if="user.role_names.length > 1" class="admin-role__more"
              >+{{ user.role_names.length - 1 }}</span
            >
            <Icon
              class="admin-role__chevron"
              name="lucide:chevron-down"
              size="14"
            />
          </summary>
          <div class="admin-role__menu">
            <template v-for="role in roles" :key="role.id">
              <label v-if="!roleAssignmentLocked(role)">
                <input
                  type="checkbox"
                  :checked="user.role_ids.includes(role.id)"
                  :disabled="workingUserIds.includes(user.id)"
                  @change="toggleUserRole(user, role.id, $event)"
                />
                {{ role.name }}
              </label>
              <span
                v-else-if="user.role_ids.includes(role.id)"
                class="admin-role__locked"
                title="Vous avez « Gérer l’hôpital » : vous ne pouvez ni donner ni retirer un rôle qui donne la page Direction."
                ><Icon name="lucide:check" size="12" />{{ role.name }}</span
              >
            </template>
            <p v-if="!roles.length" class="admin-muted">Aucun rôle créé.</p>
          </div>
        </details>
        <button
          v-if="user.status !== 'pending'"
          type="button"
          class="admin-button"
          :class="
            user.status === 'active'
              ? 'admin-button--danger'
              : 'admin-button--allow'
          "
          data-tour="admin-user-activation"
          :disabled="workingUserIds.includes(user.id)"
          @click="setActivation(user)"
        >
          <Icon
            :name="
              user.status === 'active'
                ? 'lucide:user-round-x'
                : 'lucide:user-round-check'
            "
            size="14"
          />
          {{ user.status === "active" ? "Désactiver" : "Activer" }}
        </button>
        <button
          type="button"
          class="admin-button admin-button--danger"
          :aria-label="`Supprimer le compte de ${user.discord_username}`"
          data-tour="admin-user-delete"
          :disabled="workingUserIds.includes(user.id)"
          @click="deleteUser(user)"
        >
          <Icon name="lucide:trash-2" size="14" /> Supprimer
        </button>
      </article>
      <div v-if="!filteredUsers.length" class="admin-empty">
        <Icon
          :name="userSearch ? 'lucide:search-x' : 'lucide:users-round'"
          size="21"
        />
        <p>
          {{
            userSearch
              ? "Aucun utilisateur ne correspond à cette recherche."
              : "Aucun utilisateur à afficher."
          }}
        </p>
        <button
          v-if="userSearch"
          type="button"
          class="admin-button"
          @click="userSearch = ''"
        >
          Effacer la recherche
        </button>
      </div>
    </section>

    <section
      id="admin-roles"
      v-show="activeAdminSection === 'roles'"
      class="admin-section"
      role="tabpanel"
      aria-labelledby="admin-tab-roles"
      tabindex="0"
    >
      <div class="admin-section__heading">
        <div class="admin-section__intro">
          <span class="admin-section__icon"
            ><Icon name="lucide:user-round-shield" size="18"
          /></span>
          <div>
            <h2>Rôles applicatifs</h2>
            <p>
              Définissez les pages accessibles et les actions autorisées pour
              chaque rôle.
            </p>
          </div>
        </div>
        <button
          type="button"
          class="admin-button admin-button--primary"
          data-tour="admin-role-create"
          @click="openRoleDialog()"
        >
          <Icon name="lucide:plus" size="14" /> Ajouter un rôle
        </button>
      </div>
      <ShareDialog
        :visible="roleDialogVisible"
        :icon="editingRole ? 'lucide:shield-ellipsis' : 'lucide:shield-plus'"
        :title="editingRole ? 'Modifier un rôle' : 'Ajouter un rôle'"
        :error="roleDialogError"
        :busy="savingRole"
        :confirm-label="editingRole ? 'Enregistrer le rôle' : 'Créer le rôle'"
        @confirm="submitRoleDialog"
        @cancel="closeRoleDialog"
      >
        <template #content>
          <form class="admin-role-create" @submit.prevent="submitRoleDialog">
            <p class="admin-role-create__intro">
              Les pages qu’il ouvre et ce qu’il permet. Un compte cumule ce que
              donnent tous ses rôles.
            </p>
            <label class="admin-role-create__name"
              ><span>Nom du rôle</span
              ><input
                v-model="roleForm.name"
                required
                maxlength="64"
                autocomplete="off"
                placeholder="Ex. RH"
            /></label>
            <fieldset
              v-if="!editingRole || !roleHasLocks(editingRole)"
              class="admin-rights"
            >
              <legend>Type de rôle</legend>
              <div class="admin-rights__grid admin-rights__grid--wide">
                <label
                  class="admin-right admin-right--warn"
                  :class="{ 'is-on': roleForm.read_only }"
                >
                  <input v-model="roleForm.read_only" type="checkbox" />
                  <span class="admin-right__icon"
                    ><Icon name="lucide:eye" size="16"
                  /></span>
                  <span class="admin-right__body">
                    <strong>Spectateur</strong>
                    <small
                      >Voit le Dispatch, l’Hôpital et la Crise sans pouvoir rien
                      modifier. L’emporte sur les autres rôles du compte.</small
                    >
                  </span>
                  <Icon
                    class="admin-right__check"
                    :name="roleForm.read_only ? 'lucide:check' : 'lucide:plus'"
                    size="14"
                  />
                </label>
              </div>
            </fieldset>
            <fieldset
              v-if="
                !roleForm.read_only &&
                (editablePages.length ||
                  (editingRole && lockedPagesOf(editingRole).length))
              "
              class="admin-rights"
            >
              <legend>Pages accessibles</legend>
              <p class="admin-rights__hint">
                Les autres pages sont ouvertes à tout compte validé.
              </p>
              <div class="admin-rights__grid">
                <label
                  v-for="page in editablePages"
                  :key="page.key"
                  class="admin-right"
                  :class="{ 'is-on': roleForm.pages.includes(page.key) }"
                >
                  <input
                    v-model="roleForm.pages"
                    type="checkbox"
                    :value="page.key"
                  />
                  <span class="admin-right__icon"
                    ><Icon :name="roleDetail(page.key).icon" size="16"
                  /></span>
                  <span class="admin-right__body">
                    <strong>{{ page.label }}</strong>
                    <small>{{ roleDetail(page.key).text }}</small>
                  </span>
                  <Icon
                    class="admin-right__check"
                    :name="
                      roleForm.pages.includes(page.key)
                        ? 'lucide:check'
                        : 'lucide:plus'
                    "
                    size="14"
                  />
                </label>
                <span
                  v-for="page in editingRole ? lockedPagesOf(editingRole) : []"
                  :key="page.key"
                  class="admin-right is-on is-locked"
                  title="Vous avez « Gérer l’hôpital » : vous ne pouvez pas retirer cette page de ce rôle."
                >
                  <span class="admin-right__icon"
                    ><Icon :name="roleDetail(page.key).icon" size="16"
                  /></span>
                  <span class="admin-right__body">
                    <strong>{{ page.label }}</strong>
                    <small>Verrouillée pour votre compte.</small>
                  </span>
                  <Icon
                    class="admin-right__check"
                    name="lucide:lock"
                    size="14"
                  />
                </span>
              </div>
            </fieldset>
            <fieldset
              v-if="
                permissionsFor(roleForm.read_only).length ||
                (editingRole &&
                  !roleForm.read_only &&
                  lockedPermissionsOf(editingRole).length)
              "
              class="admin-rights"
            >
              <legend>Permissions applicatives</legend>
              <p v-if="roleForm.read_only" class="admin-rights__hint">
                Seule cette permission passe le mode Spectateur.
              </p>
              <div class="admin-rights__grid">
                <label
                  v-for="permission in permissionsFor(roleForm.read_only)"
                  :key="permission.key"
                  class="admin-right"
                  :class="{
                    'is-on': roleForm.permissions.includes(permission.key),
                  }"
                >
                  <input
                    v-model="roleForm.permissions"
                    type="checkbox"
                    :value="permission.key"
                  />
                  <span class="admin-right__icon"
                    ><Icon :name="roleDetail(permission.key).icon" size="16"
                  /></span>
                  <span class="admin-right__body">
                    <strong>{{ permission.label }}</strong>
                    <small>{{ roleDetail(permission.key).text }}</small>
                  </span>
                  <Icon
                    class="admin-right__check"
                    :name="
                      roleForm.permissions.includes(permission.key)
                        ? 'lucide:check'
                        : 'lucide:plus'
                    "
                    size="14"
                  />
                </label>
                <template v-if="editingRole && !roleForm.read_only">
                  <span
                    v-for="permission in lockedPermissionsOf(editingRole)"
                    :key="permission.key"
                    class="admin-right is-on is-locked"
                    title="Vous avez « Gérer l’hôpital » : vous ne pouvez pas retirer cette permission de ce rôle."
                  >
                    <span class="admin-right__icon"
                      ><Icon :name="roleDetail(permission.key).icon" size="16"
                    /></span>
                    <span class="admin-right__body">
                      <strong>{{ permission.label }}</strong>
                      <small>Verrouillée pour votre compte.</small>
                    </span>
                    <Icon
                      class="admin-right__check"
                      name="lucide:lock"
                      size="14"
                    />
                  </span>
                </template>
              </div>
            </fieldset>
            <button type="submit" hidden aria-hidden="true" tabindex="-1" />
          </form>
        </template>
      </ShareDialog>
      <article
        v-for="role in roles"
        :key="role.id"
        class="admin-role-item"
        :class="{ 'is-spectator': role.read_only }"
        data-tour="admin-role-card"
      >
        <span class="admin-role-item__badge" aria-hidden="true"
          ><Icon
            :name="role.read_only ? 'lucide:eye' : 'lucide:shield'"
            size="20"
        /></span>
        <div class="admin-role-item__main">
          <div class="admin-role-item__title">
            <h3>{{ role.name }}</h3>
            <span v-if="role.read_only" class="admin-role-item__type"
              ><Icon name="lucide:eye" size="11" /> Spectateur</span
            >
            <span class="admin-role-item__count"
              >{{ role.users_count }} compte{{
                role.users_count > 1 ? "s" : ""
              }}</span
            >
          </div>
          <div class="admin-role-item__chips">
            <span
              v-for="tag in roleTags(role).filter((t) => t.key !== 'spectator')"
              :key="tag.key"
            >
              <Icon :name="roleDetail(tag.key).icon" size="12" />
              {{ tag.label }}
            </span>
            <small
              v-if="!roleTags(role).filter((t) => t.key !== 'spectator').length"
              >{{
                role.read_only
                  ? "Lecture seule, sans permission en plus"
                  : "Aucune page ni permission"
              }}</small
            >
          </div>
        </div>
        <div class="admin-role-item__actions">
          <button
            type="button"
            class="admin-button"
            @click="openRoleDialog(role)"
          >
            <Icon name="lucide:pencil" size="14" /> Modifier
          </button>
          <button
            v-if="!roleHasLocks(role)"
            type="button"
            class="admin-button admin-button--danger"
            :disabled="deletingRoleIds.includes(role.id)"
            @click="deleteRole(role)"
          >
            <Icon name="lucide:trash-2" size="14" />
            {{
              deletingRoleIds.includes(role.id) ? "Suppression…" : "Supprimer"
            }}
          </button>
        </div>
      </article>
      <div v-if="!roles.length" class="admin-empty">
        Aucun rôle applicatif créé.
      </div>
    </section>

    <section
      id="admin-vehicles"
      v-show="activeAdminSection === 'vehicles'"
      class="admin-section"
      role="tabpanel"
      aria-labelledby="admin-tab-vehicles"
      tabindex="0"
    >
      <div class="admin-section__heading">
        <div class="admin-section__intro">
          <span class="admin-section__icon"
            ><Icon name="lucide:ambulance" size="18"
          /></span>
          <div>
            <h2>Véhicules de la flotte</h2>
            <p>
              Véhicules proposés dans l’encart « Flotte de véhicules » du
              Dispatch. L’import d’un JSON du garage remplace la liste (nom,
              plaque et modèle).
            </p>
          </div>
        </div>
        <input
          ref="vehicleFileInput"
          type="file"
          accept="application/json,.json"
          class="sr-only"
          tabindex="-1"
          aria-hidden="true"
          @change="importVehicles"
        />
        <button
          type="button"
          class="admin-button"
          :disabled="importingVehicles"
          @click="vehicleFileInput?.click()"
        >
          <Icon
            :name="
              importingVehicles ? 'lucide:loader-circle' : 'lucide:file-up'
            "
            size="14"
            :class="{ 'admin-spin': importingVehicles }"
          />
          {{ importingVehicles ? "Import…" : "Importer un JSON" }}
        </button>
      </div>
      <form class="admin-catalog-create" @submit.prevent="createVehicle">
        <p class="admin-new__title">
          <Icon name="lucide:plus" size="13" /> Nouveau véhicule
        </p>
        <label
          ><span>Nom du véhicule</span
          ><input
            v-model="vehicleForm.name"
            required
            maxlength="64"
            placeholder="Ex. Ambulance"
        /></label>
        <label
          ><span>Plaque d’immatriculation</span
          ><input
            v-model="vehicleForm.plate"
            maxlength="16"
            placeholder="Facultative"
        /></label>
        <label
          ><span>Modèle</span
          ><input
            v-model="vehicleForm.model"
            maxlength="64"
            placeholder="Facultatif"
        /></label>
        <button
          class="admin-button admin-button--primary"
          type="submit"
          :disabled="savingVehicle || !vehicleForm.name.trim()"
        >
          <Icon
            :name="savingVehicle ? 'lucide:loader-circle' : 'lucide:plus'"
            size="14"
            :class="{ 'admin-spin': savingVehicle }"
          />
          {{ savingVehicle ? "Création…" : "Ajouter ce véhicule" }}
        </button>
      </form>
      <div v-if="vehicles.length" class="admin-list-toolbar">
        <label class="admin-search admin-search--inline">
          <Icon name="lucide:search" size="14" />
          <input
            v-model="vehicleSearch"
            type="search"
            aria-label="Rechercher un véhicule"
            placeholder="Nom, plaque, modèle…"
          />
        </label>
        <span class="admin-list-toolbar__count"
          >{{ filteredVehicles.length }} véhicule{{
            filteredVehicles.length > 1 ? "s" : ""
          }}</span
        >
        <span class="admin-list-toolbar__hint">
          <Icon name="lucide:pencil" size="12" /> Cliquez sur un champ pour le
          modifier.
        </span>
      </div>
      <div v-if="filteredVehicles.length" class="admin-vehicle-cols">
        <span />
        <button
          v-for="column in VEHICLE_COLUMNS"
          :key="column.key"
          type="button"
          class="admin-sort"
          :class="{ 'is-active': vehicleSort.key === column.key }"
          :aria-label="`Trier par ${column.label.toLocaleLowerCase('fr')}`"
          :title="
            vehicleSort.key === column.key
              ? vehicleSort.dir === 1
                ? 'Trié de A à Z : cliquez pour Z → A'
                : 'Trié de Z à A : cliquez pour A → Z'
              : `Trier par ${column.label.toLocaleLowerCase('fr')}`
          "
          @click="sortVehiclesBy(column.key)"
        >
          {{ column.label }}
          <Icon
            :name="
              vehicleSort.key !== column.key
                ? 'lucide:chevrons-up-down'
                : vehicleSort.dir === 1
                  ? 'lucide:arrow-down-a-z'
                  : 'lucide:arrow-up-z-a'
            "
            size="12"
          />
        </button>
        <span />
      </div>
      <form
        v-for="vehicle in filteredVehicles"
        :key="vehicle.id"
        class="admin-vehicle"
        :class="{ 'is-dirty': vehicleDirty(vehicle) }"
        @submit.prevent="saveVehicle(vehicle)"
      >
        <span class="admin-vehicle__icon" aria-hidden="true"
          ><Icon name="lucide:ambulance" size="15"
        /></span>
        <label
          ><span class="sr-only">Nom du véhicule</span
          ><input
            v-model="vehicle.name"
            class="admin-ghost"
            required
            maxlength="64"
        /></label>
        <label
          ><span class="sr-only">Plaque de {{ vehicle.name }}</span
          ><input
            v-model="vehicle.plate"
            class="admin-ghost admin-plate"
            maxlength="16"
            placeholder="Sans plaque"
        /></label>
        <label
          ><span class="sr-only">Modèle de {{ vehicle.name }}</span
          ><input
            v-model="vehicle.model"
            class="admin-ghost"
            maxlength="64"
            placeholder="Modèle inconnu"
        /></label>
        <div class="admin-inline-actions">
          <template v-if="vehicleDirty(vehicle)">
            <button
              type="button"
              class="admin-icon-button"
              title="Annuler la modification"
              aria-label="Annuler la modification"
              :disabled="workingVehicleIds.includes(vehicle.id)"
              @click="resetVehicle(vehicle)"
            >
              <Icon name="lucide:undo-2" size="14" />
            </button>
            <button
              type="submit"
              class="admin-icon-button admin-icon-button--save"
              title="Enregistrer"
              aria-label="Enregistrer"
              :disabled="
                workingVehicleIds.includes(vehicle.id) || !vehicle.name.trim()
              "
            >
              <Icon
                :name="
                  workingVehicleIds.includes(vehicle.id)
                    ? 'lucide:loader-circle'
                    : 'lucide:check'
                "
                size="14"
                :class="{
                  'admin-spin': workingVehicleIds.includes(vehicle.id),
                }"
              />
            </button>
          </template>
          <button
            type="button"
            class="admin-icon-button admin-icon-button--danger"
            title="Supprimer"
            :aria-label="`Supprimer ${vehicle.name}`"
            :disabled="workingVehicleIds.includes(vehicle.id)"
            @click="deleteVehicle(vehicle)"
          >
            <Icon name="lucide:trash-2" size="14" />
          </button>
        </div>
      </form>
      <div
        v-if="vehicles.length && !filteredVehicles.length"
        class="admin-empty"
      >
        <Icon name="lucide:search-x" size="21" />
        <p>Aucun véhicule ne correspond à cette recherche.</p>
      </div>
      <div v-if="!vehicles.length" class="admin-empty">
        <Icon name="lucide:car-front" size="21" />
        <p>Aucun véhicule enregistré.</p>
      </div>
    </section>

    <section
      id="admin-parking"
      v-show="activeAdminSection === 'parking'"
      class="admin-section"
      role="tabpanel"
      aria-labelledby="admin-tab-parking"
      tabindex="0"
    >
      <div class="admin-section__heading">
        <div class="admin-section__intro">
          <span class="admin-section__icon"
            ><Icon name="lucide:map-pin" size="18"
          /></span>
          <div>
            <h2>Emplacements de stationnement</h2>
            <p>
              Lieux proposés pour la flotte. La liste n’est pas exhaustive : le
              Dispatch peut aussi saisir un lieu librement.
            </p>
          </div>
        </div>
      </div>
      <form
        class="admin-catalog-create admin-catalog-create--single"
        @submit.prevent="createSpot"
      >
        <p class="admin-new__title">
          <Icon name="lucide:plus" size="13" /> Nouvel emplacement
        </p>
        <label
          ><span>Nom de l’emplacement</span
          ><input
            v-model="spotForm.name"
            required
            maxlength="64"
            placeholder="Ex. Parking Hôpital"
        /></label>
        <button
          class="admin-button admin-button--primary"
          type="submit"
          :disabled="savingSpot || !spotForm.name.trim()"
        >
          <Icon
            :name="savingSpot ? 'lucide:loader-circle' : 'lucide:plus'"
            size="14"
            :class="{ 'admin-spin': savingSpot }"
          />
          {{ savingSpot ? "Création…" : "Ajouter cet emplacement" }}
        </button>
      </form>
      <div v-if="parkingSpots.length" class="admin-list-toolbar">
        <span class="admin-list-toolbar__count"
          >{{ parkingSpots.length }} emplacement{{
            parkingSpots.length > 1 ? "s" : ""
          }}</span
        >
        <span class="admin-list-toolbar__hint">
          <Icon name="lucide:pencil" size="12" /> Cliquez sur un nom pour le
          modifier.
        </span>
      </div>
      <div v-if="parkingSpots.length" class="admin-spots">
        <form
          v-for="spot in parkingSpots"
          :key="spot.id"
          class="admin-spot"
          :class="{ 'is-dirty': spotDirty(spot) }"
          @submit.prevent="saveSpot(spot)"
        >
          <span class="admin-vehicle__icon" aria-hidden="true"
            ><Icon name="lucide:map-pin" size="14"
          /></span>
          <label
            ><span class="sr-only">Nom de l’emplacement</span
            ><input
              v-model="spot.name"
              class="admin-ghost"
              required
              maxlength="64"
          /></label>
          <div class="admin-inline-actions">
            <template v-if="spotDirty(spot)">
              <button
                type="button"
                class="admin-icon-button"
                title="Annuler la modification"
                aria-label="Annuler la modification"
                :disabled="workingSpotIds.includes(spot.id)"
                @click="resetSpot(spot)"
              >
                <Icon name="lucide:undo-2" size="14" />
              </button>
              <button
                type="submit"
                class="admin-icon-button admin-icon-button--save"
                title="Enregistrer"
                aria-label="Enregistrer"
                :disabled="
                  workingSpotIds.includes(spot.id) || !spot.name.trim()
                "
              >
                <Icon
                  :name="
                    workingSpotIds.includes(spot.id)
                      ? 'lucide:loader-circle'
                      : 'lucide:check'
                  "
                  size="14"
                  :class="{ 'admin-spin': workingSpotIds.includes(spot.id) }"
                />
              </button>
            </template>
            <button
              type="button"
              class="admin-icon-button admin-icon-button--danger"
              title="Supprimer"
              :aria-label="`Supprimer ${spot.name}`"
              :disabled="workingSpotIds.includes(spot.id)"
              @click="deleteSpot(spot)"
            >
              <Icon name="lucide:trash-2" size="14" />
            </button>
          </div>
        </form>
      </div>
      <div v-if="!parkingSpots.length" class="admin-empty">
        <Icon name="lucide:square-parking" size="21" />
        <p>Aucun emplacement enregistré.</p>
      </div>
    </section>

    <section
      id="admin-statuses"
      ref="statusSection"
      v-show="activeAdminSection === 'statuses'"
      class="admin-section"
      :class="{ 'is-touring': tutorialDemo }"
      role="tabpanel"
      aria-labelledby="admin-tab-statuses"
      tabindex="0"
    >
      <div class="admin-section__heading">
        <div class="admin-section__intro">
          <span class="admin-section__icon"
            ><Icon name="lucide:list-checks" size="18"
          /></span>
          <div>
            <h2>Statuts d’intervention</h2>
            <p>
              Statuts, rendez-vous, formations, consultations et lieux proposés
              sur les interventions du Dispatch, dans cet ordre. Une couleur
              teinte l’intervention ; « Primo Inter » lie l’intervention à la
              page Crise. Une consultation remplace le ZIP de l’intervention par
              une salle (chambres et lits cochés « Lieu de consultation »).
            </p>
          </div>
        </div>
      </div>
      <details class="admin-card-order" data-tour="admin-card-order">
        <summary class="admin-card-order__summary">
          <span class="admin-card-order__badge"
            ><Icon name="lucide:layers" size="16"
          /></span>
          <span class="admin-card-order__heading">
            <strong>Ordre des cartes sur le Dispatch</strong>
            <span class="admin-card-order__preview">
              <template
                v-for="(category, index) in cardOrderItems"
                :key="category.value"
              >
                <Icon
                  v-if="index"
                  name="lucide:chevron-right"
                  size="11"
                  aria-hidden="true"
                />
                <span class="admin-card-order__chip">{{ category.short }}</span>
              </template>
            </span>
          </span>
          <Icon
            v-if="savingCardOrder"
            name="lucide:loader-circle"
            size="15"
            class="admin-spin admin-card-order__saving"
          />
          <Icon
            class="admin-card-order__chevron"
            name="lucide:chevron-down"
            size="16"
          />
        </summary>
        <div class="admin-card-order__content">
          <p class="admin-muted">
            Les cartes d’intervention sont rangées par catégorie, dans cet
            ordre, et numérotées dans chacune. Le changement s’applique tout de
            suite sur le Dispatch.
          </p>
          <ol class="admin-card-order__list">
            <li
              v-for="(category, index) in cardOrderItems"
              :key="category.value"
              class="admin-card-order__item"
            >
              <span class="admin-card-order__rank">{{ index + 1 }}</span>
              <span class="admin-card-order__name">
                <strong>{{ category.label }}</strong>
                <small>{{ category.hint }}</small>
              </span>
              <span class="admin-card-order__sample"
                >{{ category.short }} 1</span
              >
              <span class="admin-card-order__moves">
                <button
                  type="button"
                  class="admin-card-order__move"
                  :disabled="savingCardOrder || index === 0"
                  :aria-label="`Monter ${category.label}`"
                  title="Monter"
                  @click="moveCardCategory(index, -1)"
                >
                  <Icon name="lucide:chevron-up" size="15" />
                </button>
                <button
                  type="button"
                  class="admin-card-order__move"
                  :disabled="
                    savingCardOrder || index === cardOrderItems.length - 1
                  "
                  :aria-label="`Descendre ${category.label}`"
                  title="Descendre"
                  @click="moveCardCategory(index, 1)"
                >
                  <Icon name="lucide:chevron-down" size="15" />
                </button>
              </span>
            </li>
          </ol>
        </div>
      </details>
      <form
        class="admin-status-row admin-status-row--create"
        data-tour="admin-status-create"
        @submit.prevent="createStatus"
      >
        <p class="admin-new__title">
          <Icon name="lucide:plus" size="13" /> Nouvelle entrée
        </p>
        <label
          ><span>Type</span>
          <select v-model="statusForm.kind">
            <option
              v-for="kind in STATUS_KINDS"
              :key="kind.value"
              :value="kind.value"
            >
              {{ kind.singular }}
            </option>
          </select>
        </label>
        <label class="admin-status-row__emoji"
          ><span>Emoji</span
          ><input v-model="statusForm.emoji" maxlength="16" placeholder="🚑"
        /></label>
        <label
          ><span>Libellé</span
          ><input
            v-model="statusForm.label"
            required
            maxlength="64"
            :placeholder="
              statusForm.kind === 'status'
                ? 'Ex. Patrouille'
                : statusForm.kind === 'appointment'
                  ? 'Ex. Rendez-vous médical'
                  : statusForm.kind === 'training'
                    ? 'Ex. Formation PSC1'
                    : statusForm.kind === 'place'
                      ? 'Ex. BCES'
                      : 'Ex. Consultation'
            "
        /></label>
        <AdminColorSwatch
          v-model="statusForm.color"
          label="Couleur du statut"
        />
        <label
          class="admin-pill-toggle"
          title="Lie l’intervention à la page Crise"
          ><input v-model="statusForm.is_primo" type="checkbox" />
          <Icon name="lucide:siren" size="12" /> Primo Inter</label
        >
        <button
          class="admin-button admin-button--primary"
          type="submit"
          :disabled="savingStatus || !statusForm.label.trim()"
        >
          <Icon
            :name="savingStatus ? 'lucide:loader-circle' : 'lucide:plus'"
            size="14"
            :class="{ 'admin-spin': savingStatus }"
          />
          {{
            savingStatus
              ? "Création…"
              : statusForm.kind === "status"
                ? "Ajouter ce statut"
                : statusForm.kind === "appointment"
                  ? "Ajouter ce rendez-vous"
                  : statusForm.kind === "training"
                    ? "Ajouter cette formation"
                    : statusForm.kind === "place"
                      ? "Ajouter ce lieu"
                      : "Ajouter cette consultation"
          }}
        </button>
      </form>
      <template v-for="group in statusGroups" :key="group.value">
        <h3 class="admin-status-group">
          {{ group.label }} <span>{{ group.items.length }}</span>
        </h3>
        <form
          v-for="(status, index) in group.items"
          :key="status.id"
          class="admin-status-item"
          data-tour="admin-status-row"
          :style="status.color ? { '--row-color': status.color } : undefined"
          :class="[
            { 'is-dirty': statusDirty(status) },
            statusDropClass(status),
          ]"
          :data-sort-id="status.id"
          :draggable="statusArmedId === status.id"
          @submit.prevent="saveStatus(status)"
          @dragstart="onStatusDragStart(status, $event)"
          @dragover="onStatusDragOver(status, $event)"
          @drop.prevent="onStatusDrop(group.items)"
          @dragend="onStatusDragEnd"
        >
          <span
            class="admin-grip"
            :class="{ 'is-disabled': workingStatusIds.includes(status.id) }"
            title="Glisser pour déplacer"
            aria-hidden="true"
            data-sort-handle
            @mousedown="
              statusArmedId = workingStatusIds.includes(status.id)
                ? null
                : status.id
            "
            @mouseup="statusArmedId = null"
          >
            <Icon name="lucide:grip-vertical" size="16" />
          </span>
          <label
            class="admin-position"
            title="Position dans la liste"
            data-tour="admin-status-position"
          >
            <span class="sr-only">Position</span>
            <input
              :key="`${status.id}-${index}`"
              type="number"
              min="1"
              :max="group.items.length"
              :value="index + 1"
              :disabled="workingStatusIds.includes(status.id)"
              @keydown.enter.prevent="
                ($event.target as HTMLInputElement).blur()
              "
              @change="moveStatusTo(status, index, $event)"
            />
          </label>
          <label class="admin-status-item__emoji"
            ><span class="sr-only">Emoji</span
            ><input
              v-model="status.emoji"
              class="admin-ghost"
              maxlength="16"
              placeholder="—"
          /></label>
          <label
            ><span class="sr-only">Libellé</span
            ><input
              v-model="status.label"
              class="admin-ghost"
              required
              maxlength="64"
          /></label>
          <label
            class="admin-status-item__kind"
            title="Changer le type l’enregistre tout de suite"
            ><span class="sr-only">Type</span>
            <select
              :value="status.kind"
              :disabled="workingStatusIds.includes(status.id)"
              @change="changeStatusKind(status, $event)"
            >
              <option
                v-for="kind in STATUS_KINDS"
                :key="kind.value"
                :value="kind.value"
              >
                {{ kind.singular }}
              </option>
            </select>
          </label>
          <AdminColorSwatch
            v-model="status.color"
            :label="`Couleur de ${status.label}`"
            :disabled="workingStatusIds.includes(status.id)"
          />
          <label
            class="admin-pill-toggle"
            title="Lie l’intervention à la page Crise"
            ><input v-model="status.is_primo" type="checkbox" />
            <Icon name="lucide:siren" size="12" /> Primo</label
          >
          <div class="admin-inline-actions">
            <template v-if="statusDirty(status)">
              <button
                type="button"
                class="admin-icon-button"
                title="Annuler la modification"
                aria-label="Annuler la modification"
                :disabled="workingStatusIds.includes(status.id)"
                @click="resetStatus(status)"
              >
                <Icon name="lucide:undo-2" size="14" />
              </button>
              <button
                type="submit"
                class="admin-icon-button admin-icon-button--save"
                title="Enregistrer"
                aria-label="Enregistrer"
                :disabled="
                  workingStatusIds.includes(status.id) || !status.label.trim()
                "
              >
                <Icon
                  :name="
                    workingStatusIds.includes(status.id)
                      ? 'lucide:loader-circle'
                      : 'lucide:check'
                  "
                  size="14"
                  :class="{
                    'admin-spin': workingStatusIds.includes(status.id),
                  }"
                />
              </button>
            </template>
            <button
              type="button"
              class="admin-icon-button admin-icon-button--danger"
              data-tour="admin-status-delete"
              title="Supprimer"
              :aria-label="`Supprimer ${status.label}`"
              :disabled="workingStatusIds.includes(status.id)"
              @click="deleteStatus(status)"
            >
              <Icon name="lucide:trash-2" size="14" />
            </button>
          </div>
        </form>
        <p
          v-if="!group.items.length"
          class="admin-muted admin-status-group__empty"
        >
          {{
            group.value === "status"
              ? "Aucun statut."
              : group.value === "place"
                ? "Aucun lieu."
                : "Aucune consultation."
          }}
        </p>
      </template>
    </section>

    <section
      id="admin-groups"
      v-show="activeAdminSection === 'groups'"
      class="admin-section"
      role="tabpanel"
      aria-labelledby="admin-tab-groups"
      tabindex="0"
    >
      <div class="admin-section__heading">
        <div class="admin-section__intro">
          <span class="admin-section__icon"
            ><Icon name="lucide:flag" size="18"
          /></span>
          <div>
            <h2>Groupes</h2>
            <p>
              Groupes proposés pour l’appartenance d’un blessé (Crise) et d’un
              défunt (Morgue). La liste n’est pas exhaustive : un autre groupe
              peut être saisi librement. Une couleur teinte l’appartenance dans
              la Crise et la Morgue.
            </p>
          </div>
        </div>
      </div>
      <form
        class="admin-catalog-create admin-catalog-create--group"
        @submit.prevent="createGroup"
      >
        <p class="admin-new__title">
          <Icon name="lucide:plus" size="13" /> Nouveau groupe
        </p>
        <label
          ><span>Nom du groupe</span
          ><input
            v-model="groupForm.name"
            required
            maxlength="64"
            placeholder="Ex. Ballas"
        /></label>
        <AdminColorSwatch v-model="groupForm.color" label="Couleur du groupe" />
        <button
          class="admin-button admin-button--primary"
          type="submit"
          :disabled="savingGroup || !groupForm.name.trim()"
        >
          <Icon
            :name="savingGroup ? 'lucide:loader-circle' : 'lucide:plus'"
            size="14"
            :class="{ 'admin-spin': savingGroup }"
          />
          {{ savingGroup ? "Création…" : "Ajouter ce groupe" }}
        </button>
      </form>
      <div v-if="groups.length" class="admin-list-toolbar">
        <span class="admin-list-toolbar__count"
          >{{ groups.length }} groupe{{ groups.length > 1 ? "s" : "" }}</span
        >
        <span class="admin-list-toolbar__hint">
          <Icon name="lucide:pencil" size="12" /> Cliquez sur un nom ou une
          couleur pour le modifier.
        </span>
      </div>
      <div v-if="groups.length" class="admin-spots">
        <form
          v-for="group in groups"
          :key="group.id"
          class="admin-spot admin-group"
          :class="{ 'is-dirty': groupDirty(group) }"
          :style="group.color ? { '--row-color': group.color } : undefined"
          @submit.prevent="saveGroup(group)"
        >
          <AdminColorSwatch
            v-model="group.color"
            :label="`Couleur du groupe ${group.name}`"
          />
          <label
            ><span class="sr-only">Nom du groupe</span
            ><input
              v-model="group.name"
              class="admin-ghost"
              required
              maxlength="64"
          /></label>
          <div class="admin-inline-actions">
            <template v-if="groupDirty(group)">
              <button
                type="button"
                class="admin-icon-button"
                title="Annuler la modification"
                aria-label="Annuler la modification"
                :disabled="workingGroupIds.includes(group.id)"
                @click="resetGroup(group)"
              >
                <Icon name="lucide:undo-2" size="14" />
              </button>
              <button
                type="submit"
                class="admin-icon-button admin-icon-button--save"
                title="Enregistrer"
                aria-label="Enregistrer"
                :disabled="
                  workingGroupIds.includes(group.id) || !group.name.trim()
                "
              >
                <Icon
                  :name="
                    workingGroupIds.includes(group.id)
                      ? 'lucide:loader-circle'
                      : 'lucide:check'
                  "
                  size="14"
                  :class="{ 'admin-spin': workingGroupIds.includes(group.id) }"
                />
              </button>
            </template>
            <button
              type="button"
              class="admin-icon-button admin-icon-button--danger"
              title="Supprimer"
              :aria-label="`Supprimer ${group.name}`"
              :disabled="workingGroupIds.includes(group.id)"
              @click="deleteGroup(group)"
            >
              <Icon name="lucide:trash-2" size="14" />
            </button>
          </div>
        </form>
      </div>
      <div v-if="!groups.length" class="admin-empty">
        <Icon name="lucide:flag" size="21" />
        <p>Aucun groupe enregistré.</p>
      </div>
    </section>

    <section
      id="admin-settings"
      v-show="activeAdminSection === 'settings'"
      class="admin-section admin-setting"
      role="tabpanel"
      aria-labelledby="admin-tab-settings"
      tabindex="0"
    >
      <div class="admin-section__heading">
        <div class="admin-section__intro">
          <span class="admin-section__icon"
            ><Icon name="lucide:settings-2" size="18"
          /></span>
          <div>
            <h2>Paramètres généraux</h2>
            <p class="admin-setting__lead">
              Identité du site, alertes d’astreinte, Tempête automatique et
              liaison avec Google Sheets.
            </p>
          </div>
        </div>
      </div>

      <section
        class="admin-storm admin-storm--auto admin-branding"
        data-tour="admin-branding"
      >
        <div class="admin-storm__head">
          <Icon name="lucide:image" size="16" />
          <h3>Nom, logo et image de fond</h3>
        </div>
        <div class="admin-storm__body">
          <p class="admin-storm__hint">
            L’identité visuelle du site. Chaque modification s’applique
            immédiatement sur toutes les pages, sans redéploiement.
          </p>
          <form
            class="admin-branding__card admin-branding__name"
            @submit.prevent="saveSiteName"
          >
            <!-- Aperçu : un extrait de la barre latérale, avec ses styles. -->
            <div class="admin-branding__sidebar" aria-hidden="true">
              <div class="admin-branding__sidebar-brand">
                <img :src="branding.logo_url" alt="" width="28" height="28" />
                <span class="admin-branding__sidebar-name">{{
                  siteNameDraft.trim() || "BCES"
                }}</span>
                <span class="admin-branding__sidebar-version">
                  v{{ appVersion }}
                </span>
              </div>
              <div class="admin-branding__sidebar-nav">
                <p class="admin-branding__sidebar-group">Opérations</p>
                <span class="is-active">
                  <i><Icon name="lucide:radio-tower" size="16" /></i>Dispatch
                </span>
                <span>
                  <i><Icon name="lucide:hospital" size="16" /></i>Hôpital
                </span>
              </div>
            </div>
            <div class="admin-branding__info">
              <div class="admin-branding__meta">
                <label
                  for="admin-branding-name"
                  class="admin-storm__time-label"
                >
                  Nom du site
                </label>
                <span class="admin-storm__time-help">
                  Barre latérale, pages de connexion et titre des onglets («
                  Dispatch • {{ siteNameDraft.trim() || "BCES" }} »).
                </span>
                <span class="admin-storm__time-help">
                  Laisser vide pour revenir à « BCES ».
                </span>
              </div>
              <div class="admin-branding__name-row">
                <div class="admin-branding__field">
                  <Icon name="lucide:type" size="15" aria-hidden="true" />
                  <input
                    id="admin-branding-name"
                    v-model="siteNameDraft"
                    type="text"
                    maxlength="32"
                    placeholder="BCES"
                    autocomplete="off"
                    spellcheck="false"
                    @keydown.esc="siteNameDraft = branding.name"
                  />
                  <span class="admin-branding__count">
                    {{ siteNameDraft.length }}/32
                  </span>
                </div>
                <button
                  type="submit"
                  class="admin-button admin-button--primary"
                  :disabled="siteNameSaving || !siteNameDirty"
                >
                  <Icon
                    :name="
                      siteNameSaving ? 'lucide:loader-circle' : 'lucide:save'
                    "
                    size="14"
                    :class="{ 'admin-spin': siteNameSaving }"
                  />
                  {{ siteNameSaving ? "Enregistrement…" : "Enregistrer" }}
                </button>
                <button
                  v-if="siteNameDirty && !siteNameSaving"
                  type="button"
                  class="admin-button"
                  @click="siteNameDraft = branding.name"
                >
                  <Icon name="lucide:undo-2" size="14" />
                  Annuler
                </button>
              </div>
            </div>
          </form>
          <div class="admin-branding__grid">
            <div
              v-for="kind in ['logo', 'background'] as const"
              :key="kind"
              class="admin-branding__card"
            >
              <div
                class="admin-branding__preview"
                :class="`admin-branding__preview--${kind}`"
              >
                <img
                  :src="
                    kind === 'logo'
                      ? branding.logo_url
                      : branding.background_url
                  "
                  :alt="
                    kind === 'logo' ? 'Logo actuel' : 'Image de fond actuelle'
                  "
                />
              </div>
              <div class="admin-branding__info">
                <div class="admin-branding__meta">
                  <span class="admin-branding__title">
                    <span class="admin-storm__time-label">
                      {{ kind === "logo" ? "Logo" : "Image de fond" }}
                    </span>
                    <span
                      class="admin-branding__badge"
                      :class="{
                        'admin-branding__badge--custom':
                          kind === 'logo'
                            ? branding.logo_custom
                            : branding.background_custom,
                      }"
                    >
                      {{
                        (
                          kind === "logo"
                            ? branding.logo_custom
                            : branding.background_custom
                        )
                          ? "Personnalisé"
                          : "Par défaut"
                      }}
                    </span>
                  </span>
                  <span class="admin-storm__time-help">
                    {{
                      kind === "logo"
                        ? "Barre latérale, pages de connexion et favicon."
                        : "Fond de la page de connexion et aperçu des liens partagés."
                    }}
                  </span>
                  <span class="admin-storm__time-help">
                    {{
                      kind === "logo"
                        ? "PNG, JPEG ou WebP · carré, fond transparent · réduit au-delà de 1 Mo."
                        : "PNG, JPEG ou WebP · paysage 16:9 · réduit au-delà de 8 Mo."
                    }}
                  </span>
                </div>
                <div class="admin-branding__actions">
                  <input
                    :ref="(el) => setBrandingInput(kind, el)"
                    type="file"
                    accept="image/png,image/jpeg,image/webp"
                    hidden
                    @change="handleBrandingInput(kind, $event)"
                  />
                  <button
                    type="button"
                    class="admin-button admin-button--primary"
                    :disabled="brandingBusy !== null"
                    @click="pickBrandingFile(kind)"
                  >
                    <Icon
                      :name="
                        brandingBusy === kind
                          ? 'lucide:loader-circle'
                          : 'lucide:upload'
                      "
                      size="14"
                      :class="{ 'admin-spin': brandingBusy === kind }"
                    />
                    {{ brandingBusy === kind ? "Envoi…" : "Envoyer une image" }}
                  </button>
                  <button
                    v-if="
                      kind === 'logo'
                        ? branding.logo_custom
                        : branding.background_custom
                    "
                    type="button"
                    class="admin-button"
                    :disabled="brandingBusy !== null"
                    @click="resetBranding(kind)"
                  >
                    <Icon name="lucide:rotate-ccw" size="14" />
                    Par défaut
                  </button>
                </div>
              </div>
            </div>
          </div>
        </div>
      </section>

      <form
        class="admin-storm admin-storm--astreinte"
        data-tour="admin-astreinte"
        @submit.prevent="saveSettings"
      >
        <div class="admin-storm__head">
          <Icon name="lucide:shield-alert" size="16" />
          <h3>Délais d’alerte des astreintes</h3>
        </div>
        <div class="admin-storm__body">
          <p class="admin-storm__hint">
            Le badge d’un agent passe au rouge quand il reste trop longtemps en
            astreinte. Chaque cas ci-dessous a son propre délai et peut être
            désactivé.
          </p>
          <div class="admin-storm__fields">
            <div class="admin-storm__time-card">
              <div class="admin-storm__time-card-head">
                <span class="admin-storm__time-label">
                  Hors service BCES <span aria-hidden="true">→</span> Astreinte
                </span>
                <label class="admin-storm__feature-toggle">
                  <input
                    v-model="settings.astreinte_alert_enabled"
                    type="checkbox"
                    class="admin-checkbox"
                  />
                  <span>Activer</span>
                </label>
              </div>
              <span class="admin-storm__time-help">
                Depuis le pool « Hors service BCES ».
              </span>
              <label class="admin-storm__time-control">
                <input
                  v-model.number="settings.astreinte_alert_delay_minutes"
                  type="number"
                  min="0"
                  step="1"
                  required
                />
                <span>minutes</span>
              </label>
            </div>
            <div class="admin-storm__time-card">
              <div class="admin-storm__time-card-head">
                <span class="admin-storm__time-label">
                  Astreinte fin de service
                </span>
                <label class="admin-storm__feature-toggle">
                  <input
                    v-model="settings.astreinte_fin_alert_enabled"
                    type="checkbox"
                    class="admin-checkbox"
                  />
                  <span>Activer</span>
                </label>
              </div>
              <span class="admin-storm__time-help">
                Pour les autres arrivées dans cette case.
              </span>
              <label class="admin-storm__time-control">
                <input
                  v-model.number="settings.astreinte_fin_alert_delay_minutes"
                  type="number"
                  min="0"
                  step="1"
                  required
                />
                <span>minutes</span>
              </label>
            </div>
            <div class="admin-storm__time-card">
              <div class="admin-storm__time-card-head">
                <span class="admin-storm__time-label">
                  Astreinte <span aria-hidden="true">→</span> Fin de service
                </span>
                <label class="admin-storm__feature-toggle">
                  <input
                    v-model="settings.astreinte_to_fin_alert_enabled"
                    type="checkbox"
                    class="admin-checkbox"
                  />
                  <span>Activer</span>
                </label>
              </div>
              <span class="admin-storm__time-help">
                Délai appliqué uniquement lors de ce déplacement.
              </span>
              <label class="admin-storm__time-control">
                <input
                  v-model.number="settings.astreinte_to_fin_alert_delay_minutes"
                  type="number"
                  min="0"
                  step="1"
                  required
                />
                <span>minutes</span>
              </label>
            </div>
          </div>
          <div class="admin-storm__footer">
            <p class="admin-storm__next">
              {{
                settingsDirty
                  ? "Modifications non enregistrées."
                  : "Paramètres enregistrés."
              }}
            </p>
            <button
              type="submit"
              class="admin-button admin-button--primary"
              :disabled="savingSettings || !settingsDirty"
            >
              <Icon
                :name="savingSettings ? 'lucide:loader-circle' : 'lucide:save'"
                size="14"
                :class="{ 'admin-spin': savingSettings }"
              />
              {{ savingSettings ? "Enregistrement…" : "Enregistrer" }}
            </button>
          </div>
        </div>
      </form>

      <form
        class="admin-storm admin-storm--auto"
        data-tour="admin-storm"
        @submit.prevent="saveStorm"
      >
        <div class="admin-storm__head">
          <Icon name="lucide:tornado" size="16" />
          <h3>Tempête automatique</h3>
          <span
            class="admin-storm__state"
            :class="
              storm.enabled
                ? 'admin-storm__state--on'
                : 'admin-storm__state--off'
            "
          >
            {{ storm.enabled ? "Activée" : "Désactivée" }}
          </span>
        </div>
        <div class="admin-storm__body">
          <p class="admin-storm__hint">
            Remet le Dispatch à zéro chaque jour à l’heure choisie :
            affectations retirées, radios éteintes, hôpital fermé. Les
            interventions sont conservées.
          </p>
          <div class="admin-storm__schedule-card">
            <label class="admin-storm__toggle-card">
              <input
                v-model="storm.enabled"
                type="checkbox"
                class="admin-checkbox"
              />
              <span class="admin-storm__toggle-copy">
                <span class="admin-storm__time-label">
                  Activer la Tempête automatique
                </span>
                <span class="admin-storm__time-help">
                  Répéter cette réinitialisation chaque jour.
                </span>
              </span>
            </label>
            <span
              class="admin-storm__schedule-divider"
              aria-hidden="true"
            ></span>
            <label class="admin-storm__schedule-time">
              <span class="admin-storm__time-label">Heure d’exécution</span>
              <span class="admin-storm__time-control">
                <input v-model="storm.time" type="time" required />
                <span>{{ storm.timezone }}</span>
              </span>
            </label>
          </div>
          <div class="admin-storm__footer">
            <p class="admin-storm__next">
              <template v-if="stormDirty"
                >Modifications non enregistrées.</template
              >
              <template v-else-if="storm.next_storm_at"
                >Prochaine Tempête : {{ nextStormLabel }}.</template
              >
              <template v-else>Tempête automatique désactivée.</template>
            </p>
            <button
              type="submit"
              class="admin-button admin-button--primary"
              :disabled="stormSaving || !stormDirty || !storm.time"
            >
              <Icon
                :name="stormSaving ? 'lucide:loader-circle' : 'lucide:save'"
                size="14"
                :class="{ 'admin-spin': stormSaving }"
              />
              {{ stormSaving ? "Enregistrement…" : "Enregistrer" }}
            </button>
          </div>
        </div>
      </form>

      <div v-if="googleSheetsError" class="admin-error" role="alert">
        <Icon name="lucide:circle-alert" size="17" /><span>{{
          googleSheetsError
        }}</span>
        <button
          type="button"
          aria-label="Fermer"
          @click="googleSheetsError = ''"
        >
          <Icon name="lucide:x" size="15" />
        </button>
      </div>

      <!-- Formulaire de configuration Google Sheets (toujours affiché) -->
      <div class="admin-settings-google-sheets">
        <!-- Champ partagé par l'import initial et le remplacement du JSON -->
        <input
          ref="serviceAccountInput"
          type="file"
          accept="application/json,.json"
          style="display: none"
          @change="handleServiceAccountInput"
          aria-hidden="true"
          tabindex="-1"
        />

        <!-- État de connexion global -->
        <div
          v-if="googleSheetsConfig.connection_status !== 'connecté'"
          class="admin-alert admin-alert--warning"
          style="margin-bottom: 20px"
        >
          <div style="display: flex; align-items: center; gap: 8px">
            <Icon
              :name="
                googleSheetsConfig.connection_status === 'erreur'
                  ? 'lucide:alert-triangle'
                  : 'lucide:settings'
              "
              size="16"
            />
            <strong style="font-size: 13px">{{
              googleSheetsConfig.connection_status
            }}</strong>
          </div>
          <p
            v-if="googleSheetsConfig.connection_error"
            style="
              margin: 4px 0 0 0;
              font-size: 12px;
              color: var(--dp-text-dim);
            "
          >
            {{ googleSheetsConfig.connection_error }}
          </p>
          <p
            v-else
            style="
              margin: 4px 0 0 0;
              font-size: 12px;
              color: var(--dp-text-dim);
            "
          >
            Configuration incomplète : ajoutez les credentials et l'ID du
            Spreadsheet.
          </p>
          <div
            v-if="googleSheetsConfig.connection_status === 'non_configuré'"
            style="margin-top: 8px; font-size: 11px; color: var(--dp-text-dim)"
          >
            Non configuré : Spreadsheet ID ou nom d'onglet manquant.
          </div>
          <div
            v-if="!googleSheetsConfig.service_account_configured"
            style="margin-top: 8px; font-size: 11px; color: var(--dp-text-dim)"
          >
            Credentials du compte de service introuvables sur S3.
          </div>
        </div>

        <!-- === SECTION 1 : COMPTE DE SERVICE === -->
        <div
          class="admin-settings-section admin-settings-section--service"
          data-tour="admin-google-account"
        >
          <div class="admin-settings-section__header">
            <div style="display: flex; align-items: center; gap: 10px">
              <Icon
                name="lucide:key"
                size="16"
                style="color: var(--dp-accent)"
              />
              <h3>Compte de service Google</h3>
            </div>
          </div>
          <div class="admin-settings-section__body">
            <p
              style="
                margin: 0 0 20px 0;
                font-size: 12px;
                color: var(--dp-text-dim);
              "
            >
              Le fichier JSON du compte de service est chiffré et stocké sur le
              S3. Il n’est jamais enregistré en base ni envoyé au navigateur.
            </p>

            <!-- État du compte de service -->
            <div class="service-account-status">
              <div class="service-account-status__main">
                <span
                  :class="[
                    'status-indicator',
                    googleSheetsConfig.service_account_configured
                      ? 'status-ok'
                      : 'status-warning',
                  ]"
                ></span>
                <span class="service-account-status__copy">
                  <strong>
                    {{
                      googleSheetsConfig.service_account_configured
                        ? "Compte de service configuré"
                        : "Aucun compte de service"
                    }}
                  </strong>
                  <span>
                    {{
                      googleSheetsConfig.service_account_configured
                        ? "Fichier JSON chiffré et stocké sur S3"
                        : "Ajoutez le fichier JSON pour activer la connexion"
                    }}
                  </span>
                </span>
              </div>
              <button
                v-if="googleSheetsConfig.service_account_configured"
                type="button"
                class="admin-button admin-button--danger"
                :disabled="googleSheetsUploading"
                @click="deleteGoogleServiceAccount"
              >
                <Icon name="lucide:trash-2" size="14" /> Retirer le JSON
              </button>
            </div>

            <!-- Dépôt ou remplacement du JSON -->
            <div
              class="import-zone"
              :class="{
                'import-zone--dragging': serviceAccountDragging,
                'import-zone--uploading': googleSheetsUploading,
              }"
              @dragenter.prevent="serviceAccountDragging = true"
              @dragover.prevent="serviceAccountDragging = true"
              @dragleave.prevent="serviceAccountDragging = false"
              @drop.prevent="handleServiceAccountDrop"
            >
              <div v-if="!serviceAccountFile" class="import-zone__empty">
                <span class="import-zone__icon">
                  <Icon name="lucide:file-json-2" size="24" />
                </span>
                <div class="import-zone__title">
                  {{
                    googleSheetsConfig.service_account_configured
                      ? "Déposez un nouveau JSON pour remplacer le fichier actuel"
                      : "Déposez le JSON du compte de service ici"
                  }}
                </div>
                <p class="import-zone__description">
                  L’import commence dès que vous déposez un fichier .json. Le
                  contenu est chiffré avant son stockage sur S3.
                </p>
                <span class="import-zone__or">ou</span>
                <button
                  type="button"
                  class="admin-button"
                  :disabled="googleSheetsUploading"
                  @click="chooseServiceAccountFile"
                >
                  <Icon name="lucide:folder-open" size="14" />
                  Parcourir les fichiers
                </button>
              </div>
              <div v-else class="import-zone__selected">
                <div class="import-zone__file">
                  <Icon name="lucide:file-json-2" size="18" />
                  <span class="service-account-file-name">{{
                    serviceAccountFile.name
                  }}</span>
                </div>
                <span
                  v-if="googleSheetsUploading"
                  class="import-zone__progress"
                >
                  <Icon
                    name="lucide:loader-circle"
                    size="14"
                    class="admin-spin"
                  />
                  Configuration du compte de service…
                </span>
                <div v-else class="import-zone__retry-actions">
                  <button
                    type="button"
                    class="admin-button admin-button--primary"
                    @click="uploadGoogleServiceAccount()"
                  >
                    Réessayer l’import
                  </button>
                  <button
                    type="button"
                    class="admin-button"
                    @click="cancelServiceAccountUpload"
                  >
                    Annuler
                  </button>
                </div>
              </div>
            </div>

            <!-- Statut de connexion -->
            <div
              v-if="googleSheetsConfig.connection_status"
              class="service-account-connection"
              :class="
                googleSheetsConfig.connection_status === 'connecté'
                  ? 'status-ok-bg'
                  : googleSheetsConfig.connection_status === 'erreur'
                    ? 'status-error-bg'
                    : 'status-warning-bg'
              "
            >
              <Icon
                :name="
                  googleSheetsConfig.connection_status === 'connecté'
                    ? 'lucide:check-circle'
                    : googleSheetsConfig.connection_status === 'erreur'
                      ? 'lucide:alert-circle'
                      : 'lucide:alert-triangle'
                "
                size="16"
                :style="{
                  color:
                    googleSheetsConfig.connection_status === 'connecté'
                      ? 'var(--dp-accent)'
                      : googleSheetsConfig.connection_status === 'erreur'
                        ? 'var(--dp-danger)'
                        : 'var(--dp-warn)',
                }"
              />
              <div style="flex: 1; min-width: 200px">
                <div
                  style="font-weight: 600; font-size: 13px"
                  :style="{
                    color:
                      googleSheetsConfig.connection_status === 'connecté'
                        ? 'var(--dp-accent)'
                        : googleSheetsConfig.connection_status === 'erreur'
                          ? 'var(--dp-danger)'
                          : 'var(--dp-warn)',
                  }"
                >
                  {{
                    googleSheetsConfig.connection_status === "connecté"
                      ? "Connecté avec succès"
                      : googleSheetsConfig.connection_status === "erreur"
                        ? "Erreur de connexion"
                        : googleSheetsConfig.connection_status
                  }}
                </div>
                <div
                  v-if="googleSheetsConfig.connection_error"
                  style="
                    font-size: 11px;
                    color: var(--dp-text-dim);
                    margin-top: 2px;
                  "
                >
                  {{ googleSheetsConfig.connection_error }}
                </div>
              </div>
              <div
                v-if="googleSheetsConfig.connection_status === 'connecté'"
                style="
                  font-size: 11px;
                  color: var(--dp-text-dim);
                  white-space: nowrap;
                "
              >
                Spreadsheet : {{ googleSheetsConfig.spreadsheet_id }} · Onglet :
                {{ googleSheetsConfig.sheet_name }}
              </div>
            </div>
          </div>
        </div>

        <!-- === SECTION 2 : CONFIGURATION DISPATCH (ÉCRITURE) === -->
        <div
          class="admin-settings-section admin-settings-section--write"
          data-tour="admin-google-write"
        >
          <div class="admin-settings-section__header">
            <div style="display: flex; align-items: center; gap: 10px">
              <Icon
                name="lucide:edit-3"
                size="16"
                style="color: var(--dp-accent)"
              />
              <h3>Configuration Dispatch (écriture)</h3>
            </div>
          </div>
          <div class="admin-settings-section__body">
            <p class="google-sheets-section-intro">
              Choisissez la feuille et les cellules où le Dispatch écrit les
              informations du service.
            </p>
            <div class="admin-settings-grid">
              <div>
                <label
                  style="
                    display: block;
                    font-size: 12px;
                    color: var(--dp-text-2);
                    margin-bottom: 4px;
                  "
                  >Spreadsheet ID</label
                >
                <input
                  v-model="googleSheetsConfig.spreadsheet_id"
                  type="text"
                  placeholder="ID du Google Sheets"
                  style="
                    width: 100%;
                    min-height: 40px;
                    border: 1px solid var(--dp-line);
                    border-radius: 9px;
                    padding: 0 10px;
                    color: var(--dp-text);
                    background: var(--dp-bg);
                    font: inherit;
                    font-size: 11px;
                  "
                />
              </div>
              <div>
                <label
                  style="
                    display: block;
                    font-size: 12px;
                    color: var(--dp-text-2);
                    margin-bottom: 4px;
                  "
                  >Nom de l'onglet</label
                >
                <input
                  v-model="googleSheetsConfig.sheet_name"
                  type="text"
                  placeholder="Ex. Dispatch"
                  style="
                    width: 100%;
                    min-height: 40px;
                    border: 1px solid var(--dp-line);
                    border-radius: 9px;
                    padding: 0 10px;
                    color: var(--dp-text);
                    background: var(--dp-bg);
                    font: inherit;
                    font-size: 11px;
                  "
                />
              </div>
            </div>
            <div class="google-sheets-cell-group">
              <div class="google-sheets-cell-group__heading">
                <h4>Correspondance des cellules</h4>
                <p>Choisissez la cellule de destination de chaque donnée.</p>
              </div>
              <div class="google-sheets-cell-grid">
                <div class="google-sheets-field">
                  <label
                    style="
                      display: block;
                      font-size: 12px;
                      color: var(--dp-text-2);
                      margin-bottom: 4px;
                    "
                    >Cellule Nom/Prénom (central)</label
                  >
                  <input
                    v-model="googleSheetsConfig.write_name_cell"
                    type="text"
                    placeholder="Ex. A1"
                    style="
                      width: 100%;
                      min-height: 40px;
                      border: 1px solid var(--dp-line);
                      border-radius: 9px;
                      padding: 0 10px;
                      color: var(--dp-text);
                      background: var(--dp-bg);
                      font: inherit;
                      font-size: 11px;
                    "
                  />
                </div>
                <div class="google-sheets-field">
                  <label
                    style="
                      display: block;
                      font-size: 12px;
                      color: var(--dp-text-2);
                      margin-bottom: 4px;
                    "
                    >Cellule Téléphone (central)</label
                  >
                  <input
                    v-model="googleSheetsConfig.write_phone_cell"
                    type="text"
                    placeholder="Ex. B1"
                    style="
                      width: 100%;
                      min-height: 40px;
                      border: 1px solid var(--dp-line);
                      border-radius: 9px;
                      padding: 0 10px;
                      color: var(--dp-text);
                      background: var(--dp-bg);
                      font: inherit;
                      font-size: 11px;
                    "
                  />
                </div>
                <div class="google-sheets-field">
                  <label
                    style="
                      display: block;
                      font-size: 12px;
                      color: var(--dp-text-2);
                      margin-bottom: 4px;
                    "
                    >Cellule Statut Hôpital</label
                  >
                  <input
                    v-model="googleSheetsConfig.write_hospital_cell"
                    type="text"
                    placeholder="Ex. C1"
                    style="
                      width: 100%;
                      min-height: 40px;
                      border: 1px solid var(--dp-line);
                      border-radius: 9px;
                      padding: 0 10px;
                      color: var(--dp-text);
                      background: var(--dp-bg);
                      font: inherit;
                      font-size: 11px;
                    "
                  />
                </div>
                <div class="google-sheets-field">
                  <label
                    style="
                      display: block;
                      font-size: 12px;
                      color: var(--dp-text-2);
                      margin-bottom: 4px;
                    "
                    >Cellule Information supplémentaire</label
                  >
                  <input
                    v-model="googleSheetsConfig.write_info_cell"
                    type="text"
                    placeholder="Ex. D1"
                    style="
                      width: 100%;
                      min-height: 40px;
                      border: 1px solid var(--dp-line);
                      border-radius: 9px;
                      padding: 0 10px;
                      color: var(--dp-text);
                      background: var(--dp-bg);
                      font: inherit;
                      font-size: 11px;
                    "
                  />
                </div>
              </div>
            </div>
            <div class="google-sheets-info-panel">
              <div class="google-sheets-info-panel__heading">
                <h4>Message personnalisé et message automatique</h4>
                <p>
                  Le message personnalisé reste écrit dans la cellule
                  {{ googleSheetsConfig.write_info_cell }} tant qu’il n’est pas
                  effacé. Il est prioritaire sur le modèle automatique. Si le
                  champ est vide, le modèle s’affiche quand tous les grades des
                  employés affectés au Dispatch sont activés.
                </p>
              </div>
              <div class="google-sheets-info-grid">
                <label class="google-sheets-field">
                  <span
                    >Message personnalisé (cellule
                    {{ googleSheetsConfig.write_info_cell }})</span
                  >
                  <textarea
                    v-model="googleSheetsConfig.write_info_text"
                    rows="3"
                    maxlength="500"
                    placeholder="Laisser vide pour utiliser le modèle automatique"
                  />
                </label>
              </div>
              <label class="google-sheets-field google-sheets-field--wide">
                <span>Modèle automatique par grade</span>
                <textarea
                  v-model="googleSheetsConfig.write_info_auto_text"
                  rows="2"
                  maxlength="500"
                  placeholder="Ex. En service : {grade}."
                />
                <small>
                  <code>{grade}</code> est remplacé par la liste des grades
                  présents et activés (ex. Grade 1, Grade 2 et Grade 3). Si un
                  grade présent n’est pas activé dans Direction → Grades, le
                  texte automatique ne s’affiche pas.
                </small>
              </label>
            </div>
            <div class="google-sheets-switch">
              <input
                id="google-sheets-enabled"
                type="checkbox"
                v-model="googleSheetsConfig.enabled"
                class="admin-checkbox"
              />
              <span class="google-sheets-switch__copy">
                <label for="google-sheets-enabled">
                  Activer la synchronisation Dispatch vers Google Sheets
                </label>
                <span>
                  Désactiver pour suspendre sans supprimer la configuration.
                </span>
              </span>
            </div>
            <div class="google-sheets-field google-sheets-field--compact">
              <label
                style="
                  display: block;
                  font-size: 12px;
                  color: var(--dp-text-2);
                  margin-bottom: 4px;
                "
                >Délai d'attente API (secondes)</label
              >
              <input
                v-model.number="googleSheetsConfig.timeout_seconds"
                type="number"
                min="1"
                max="300"
                placeholder="15"
                style="
                  width: 120px;
                  min-height: 40px;
                  border: 1px solid var(--dp-line);
                  border-radius: 9px;
                  padding: 0 10px;
                  color: var(--dp-text);
                  background: var(--dp-bg);
                  font: inherit;
                  font-size: 11px;
                "
              />
            </div>
          </div>
          <div class="google-sheets-section__footer">
            <span
              :class="
                googleSheetsWriteDirty
                  ? 'google-sheets-section__pending'
                  : 'google-sheets-section__saved'
              "
            >
              {{
                googleSheetsWriteDirty
                  ? "Modifications d’écriture non enregistrées"
                  : "Configuration d’écriture enregistrée"
              }}
            </span>
            <button
              type="button"
              class="admin-button admin-button--primary"
              :disabled="googleSheetsSaving || !googleSheetsWriteDirty"
              @click="saveGoogleSheetsSection('write')"
            >
              <Icon
                :name="
                  googleSheetsSaving
                    ? 'lucide:loader-circle'
                    : googleSheetsWriteDirty
                      ? 'lucide:save'
                      : 'lucide:check'
                "
                size="14"
                :class="{ 'admin-spin': googleSheetsSaving }"
              />
              {{
                googleSheetsSaving
                  ? "Enregistrement…"
                  : googleSheetsWriteDirty
                    ? "Enregistrer l’écriture"
                    : "Enregistré"
              }}
            </button>
          </div>
        </div>

        <!-- === SECTION 3 : CONFIGURATION DISPONIBILITÉ (LECTURE) === -->
        <div
          class="admin-settings-section admin-settings-section--read"
          data-tour="admin-google-read"
        >
          <div class="admin-settings-section__header">
            <div style="display: flex; align-items: center; gap: 10px">
              <Icon
                name="lucide:eye"
                size="16"
                style="color: var(--dp-accent)"
              />
              <h3>Configuration Disponibilité (lecture)</h3>
            </div>
          </div>
          <div class="admin-settings-section__body">
            <p class="google-sheets-section-intro">
              La feuille d’où le Dispatch lit les statuts LSES, BCES et SAFD.
              Elle utilise le même compte de service que l’écriture.
            </p>
            <div class="admin-settings-grid">
              <div>
                <label
                  style="
                    display: block;
                    font-size: 12px;
                    color: var(--dp-text-2);
                    margin-bottom: 4px;
                  "
                  >Spreadsheet ID (lecture)</label
                >
                <input
                  v-model="googleSheetsConfig.read_spreadsheet_id"
                  type="text"
                  placeholder="ID du Google Sheets de lecture"
                  style="
                    width: 100%;
                    min-height: 40px;
                    border: 1px solid var(--dp-line);
                    border-radius: 9px;
                    padding: 0 10px;
                    color: var(--dp-text);
                    background: var(--dp-bg);
                    font: inherit;
                    font-size: 11px;
                  "
                />
              </div>
              <div>
                <label
                  style="
                    display: block;
                    font-size: 12px;
                    color: var(--dp-text-2);
                    margin-bottom: 4px;
                  "
                  >Nom de l'onglet (lecture)</label
                >
                <input
                  v-model="googleSheetsConfig.read_sheet_name"
                  type="text"
                  placeholder="Ex. Disponibilités"
                  style="
                    width: 100%;
                    min-height: 40px;
                    border: 1px solid var(--dp-line);
                    border-radius: 9px;
                    padding: 0 10px;
                    color: var(--dp-text);
                    background: var(--dp-bg);
                    font: inherit;
                    font-size: 11px;
                  "
                />
              </div>
            </div>
            <div class="google-sheets-cell-group">
              <div class="google-sheets-cell-group__heading">
                <h4>Cellules des disponibilités</h4>
                <p>Indiquez où lire les statuts dans la feuille.</p>
              </div>
              <div
                class="google-sheets-cell-grid google-sheets-cell-grid--read"
              >
                <div class="google-sheets-field">
                  <label
                    style="
                      display: block;
                      font-size: 12px;
                      color: var(--dp-text-2);
                      margin-bottom: 4px;
                    "
                    >Cellule LSES</label
                  >
                  <input
                    v-model="googleSheetsConfig.read_lses_cell"
                    type="text"
                    placeholder="Ex. B3"
                    style="
                      width: 100%;
                      min-height: 40px;
                      border: 1px solid var(--dp-line);
                      border-radius: 9px;
                      padding: 0 10px;
                      color: var(--dp-text);
                      background: var(--dp-bg);
                      font: inherit;
                      font-size: 11px;
                    "
                  />
                </div>
                <div class="google-sheets-field">
                  <label
                    style="
                      display: block;
                      font-size: 12px;
                      color: var(--dp-text-2);
                      margin-bottom: 4px;
                    "
                    >Cellule SAFD</label
                  >
                  <input
                    v-model="googleSheetsConfig.read_safd_cell"
                    type="text"
                    placeholder="Ex. D3"
                    style="
                      width: 100%;
                      min-height: 40px;
                      border: 1px solid var(--dp-line);
                      border-radius: 9px;
                      padding: 0 10px;
                      color: var(--dp-text);
                      background: var(--dp-bg);
                      font: inherit;
                      font-size: 11px;
                    "
                  />
                </div>
                <div class="google-sheets-field">
                  <label
                    for="google-sheets-read-lses-central"
                    style="
                      display: block;
                      font-size: 12px;
                      color: var(--dp-text-2);
                      margin-bottom: 4px;
                    "
                    >Cellule centrale LSES</label
                  >
                  <input
                    id="google-sheets-read-lses-central"
                    v-model="googleSheetsConfig.read_lses_central_cell"
                    type="text"
                    placeholder="Ex. C6 (vide : non affichée)"
                    maxlength="32"
                    style="
                      width: 100%;
                      min-height: 40px;
                      border: 1px solid var(--dp-line);
                      border-radius: 9px;
                      padding: 0 10px;
                      color: var(--dp-text);
                      background: var(--dp-bg);
                      font: inherit;
                      font-size: 11px;
                    "
                  />
                </div>
              </div>
            </div>
            <div class="google-sheets-switch">
              <input
                id="google-sheets-read-enabled"
                type="checkbox"
                v-model="googleSheetsConfig.read_enabled"
                class="admin-checkbox"
              />
              <span class="google-sheets-switch__copy">
                <label for="google-sheets-read-enabled">
                  Activer la lecture des disponibilités
                </label>
                <span>
                  Lorsque activé, les statuts LSES/SAFD et la centrale du LSES
                  sont lus depuis ce Sheet.
                </span>
              </span>
            </div>
          </div>
          <div class="google-sheets-section__footer">
            <span
              :class="
                googleSheetsReadDirty
                  ? 'google-sheets-section__pending'
                  : 'google-sheets-section__saved'
              "
            >
              {{
                googleSheetsReadDirty
                  ? "Modifications de lecture non enregistrées"
                  : "Configuration de lecture enregistrée"
              }}
            </span>
            <button
              type="button"
              class="admin-button admin-button--primary"
              :disabled="googleSheetsSaving || !googleSheetsReadDirty"
              @click="saveGoogleSheetsSection('read')"
            >
              <Icon
                :name="
                  googleSheetsSaving
                    ? 'lucide:loader-circle'
                    : googleSheetsReadDirty
                      ? 'lucide:save'
                      : 'lucide:check'
                "
                size="14"
                :class="{ 'admin-spin': googleSheetsSaving }"
              />
              {{
                googleSheetsSaving
                  ? "Enregistrement…"
                  : googleSheetsReadDirty
                    ? "Enregistrer la lecture"
                    : "Enregistré"
              }}
            </button>
          </div>
        </div>

        <!-- === SECTION 4 : POCHES DE SANG (ÉCRITURE) === -->
        <div
          id="admin-blood-sheet"
          data-tour="admin-blood-sheet"
          class="admin-settings-section admin-settings-section--read"
        >
          <div class="admin-settings-section__header">
            <div style="display: flex; align-items: center; gap: 10px">
              <Icon
                name="lucide:droplet"
                size="16"
                style="color: var(--dp-danger)"
              />
              <h3>Poches de sang (écriture)</h3>
            </div>
          </div>
          <div class="admin-settings-section__body">
            <p class="google-sheets-section-intro">
              Recopie le stock de poches de sang dans une feuille : dernière
              mise à jour, poches utilisables et liste des poches non périmées
              (date de péremption, quantité). La feuille est mise à jour après
              chaque modification du stock et à minuit. Même compte de service
              que l’écriture.
            </p>
            <div class="admin-settings-grid">
              <div>
                <label class="blood-sheet-label" for="blood-sheet-spreadsheet"
                  >Spreadsheet ID ou lien</label
                >
                <input
                  id="blood-sheet-spreadsheet"
                  v-model.trim="bloodSheet.spreadsheet_id"
                  type="text"
                  class="blood-sheet-input"
                  placeholder="ID ou lien du Google Sheets"
                />
              </div>
              <div>
                <label class="blood-sheet-label" for="blood-sheet-tab"
                  >Nom de l'onglet</label
                >
                <input
                  id="blood-sheet-tab"
                  v-model="bloodSheet.sheet_name"
                  type="text"
                  class="blood-sheet-input"
                  placeholder="Ex. LE SANG 🔴"
                />
              </div>
            </div>
            <div class="google-sheets-cell-group">
              <div class="google-sheets-cell-group__heading">
                <h4>Où écrire</h4>
                <p>
                  La liste remplit la plage ligne par ligne : date dans la 1re
                  colonne, quantité dans la 2e. Avec 4 colonnes (ex. D7:G45),
                  elle continue sur la 2e paire quand la 1re est pleine. Les
                  lignes restantes sont vidées.
                </p>
              </div>
              <div
                class="google-sheets-cell-grid google-sheets-cell-grid--blood"
              >
                <div class="google-sheets-field">
                  <label class="blood-sheet-label" for="blood-sheet-updated"
                    >Cellule « Dernière mise à jour »</label
                  >
                  <input
                    id="blood-sheet-updated"
                    v-model.trim="bloodSheet.updated_cell"
                    type="text"
                    class="blood-sheet-input"
                    placeholder="Ex. D2"
                  />
                </div>
                <div class="google-sheets-field">
                  <label class="blood-sheet-label" for="blood-sheet-usable"
                    >Cellule « Poches utilisables »</label
                  >
                  <input
                    id="blood-sheet-usable"
                    v-model.trim="bloodSheet.usable_cell"
                    type="text"
                    class="blood-sheet-input"
                    placeholder="Ex. D4"
                  />
                </div>
                <div class="google-sheets-field">
                  <label class="blood-sheet-label" for="blood-sheet-list"
                    >Plage de la liste (date, quantité)</label
                  >
                  <input
                    id="blood-sheet-list"
                    v-model.trim="bloodSheet.list_range"
                    type="text"
                    class="blood-sheet-input"
                    placeholder="Ex. D7:E45"
                  />
                </div>
              </div>
            </div>
            <div class="google-sheets-cell-group">
              <div class="google-sheets-cell-group__heading">
                <h4>Titres écrits automatiquement</h4>
                <p>
                  Ces textes sont réécrits à chaque envoi. « Date | Quantité »
                  prend deux cellules côte à côte (ex. D6:E6). Laissez une case
                  vide pour ne pas écrire ce titre.
                </p>
              </div>
              <div class="google-sheets-cell-grid">
                <div class="google-sheets-field">
                  <label
                    class="blood-sheet-label"
                    for="blood-sheet-updated_label_cell"
                    >« Mise a jour : »</label
                  >
                  <input
                    id="blood-sheet-updated_label_cell"
                    v-model.trim="bloodSheet.updated_label_cell"
                    type="text"
                    class="blood-sheet-input"
                    placeholder="Ex. D1"
                  />
                </div>
                <div class="google-sheets-field">
                  <label
                    class="blood-sheet-label"
                    for="blood-sheet-usable_label_cell"
                    >« 🩸 Poches utilisables »</label
                  >
                  <input
                    id="blood-sheet-usable_label_cell"
                    v-model.trim="bloodSheet.usable_label_cell"
                    type="text"
                    class="blood-sheet-input"
                    placeholder="Ex. D3"
                  />
                </div>
                <div class="google-sheets-field">
                  <label class="blood-sheet-label" for="blood-sheet-title_cell"
                    >« Poches de Sangs BCES »</label
                  >
                  <input
                    id="blood-sheet-title_cell"
                    v-model.trim="bloodSheet.title_cell"
                    type="text"
                    class="blood-sheet-input"
                    placeholder="Ex. D5"
                  />
                </div>
                <div class="google-sheets-field">
                  <label
                    class="blood-sheet-label"
                    for="blood-sheet-header_range"
                    >« Date | Quantité »</label
                  >
                  <input
                    id="blood-sheet-header_range"
                    v-model.trim="bloodSheet.header_range"
                    type="text"
                    class="blood-sheet-input"
                    placeholder="Ex. D6:E6"
                  />
                </div>
              </div>
            </div>
            <div class="google-sheets-switch">
              <input
                id="blood-sheet-enabled"
                v-model="bloodSheet.enabled"
                type="checkbox"
                class="admin-checkbox"
              />
              <span class="google-sheets-switch__copy">
                <label for="blood-sheet-enabled">
                  Activer l'envoi des poches de sang
                </label>
                <span>
                  Les cellules ci-dessus sont réécrites par l'application : n'y
                  laissez pas de formule (IMPORTRANGE…).
                </span>
              </span>
            </div>
            <div v-if="bloodSheetError" class="admin-error" role="alert">
              <Icon name="lucide:circle-alert" size="17" /><span>{{
                bloodSheetError
              }}</span>
            </div>
            <div
              v-else-if="bloodSheetStatus?.last_error"
              class="admin-error"
              role="alert"
            >
              <Icon name="lucide:circle-alert" size="17" /><span
                >Dernier envoi échoué : {{ bloodSheetStatus.last_error }}</span
              >
            </div>
            <div
              v-if="bloodSheetStatus?.truncated"
              class="admin-alert admin-alert--warning"
            >
              <Icon name="lucide:triangle-alert" size="16" /><span
                >{{ bloodSheetStatus.truncated }} date{{
                  bloodSheetStatus.truncated > 1 ? "s" : ""
                }}
                de péremption ne tiennent pas dans la plage de la liste :
                agrandissez-la.</span
              >
            </div>
          </div>
          <div class="google-sheets-section__footer">
            <span
              :class="
                bloodSheetDirty
                  ? 'google-sheets-section__pending'
                  : 'google-sheets-section__saved'
              "
            >
              {{
                bloodSheetDirty
                  ? "Modifications non enregistrées"
                  : bloodSheetStatus?.last_synced_at
                    ? `Dernier envoi : ${formatSyncDate(bloodSheetStatus.last_synced_at)}`
                    : bloodSheetSaved?.enabled
                      ? "Pas encore envoyé depuis le démarrage du serveur"
                      : "Envoi désactivé"
              }}
            </span>
            <div class="blood-sheet-actions">
              <button
                type="button"
                class="admin-button"
                :disabled="
                  bloodSheetSyncing ||
                  bloodSheetDirty ||
                  !bloodSheetSaved?.enabled
                "
                title="Réécrit la feuille maintenant, même sans changement"
                @click="syncBloodSheet"
              >
                <Icon
                  :name="
                    bloodSheetSyncing
                      ? 'lucide:loader-circle'
                      : 'lucide:refresh-cw'
                  "
                  size="14"
                  :class="{ 'admin-spin': bloodSheetSyncing }"
                />
                Envoyer maintenant
              </button>
              <button
                type="button"
                class="admin-button admin-button--primary"
                :disabled="bloodSheetSaving || !bloodSheetDirty"
                @click="saveBloodSheet"
              >
                <Icon
                  :name="
                    bloodSheetSaving
                      ? 'lucide:loader-circle'
                      : bloodSheetDirty
                        ? 'lucide:save'
                        : 'lucide:check'
                  "
                  size="14"
                  :class="{ 'admin-spin': bloodSheetSaving }"
                />
                {{
                  bloodSheetSaving
                    ? "Enregistrement…"
                    : bloodSheetDirty
                      ? "Enregistrer"
                      : "Enregistré"
                }}
              </button>
            </div>
          </div>
        </div>
      </div>
    </section>
    <ConfirmDialog
      :visible="confirmVisible"
      :title="confirmRequest?.title"
      :message="confirmRequest?.message"
      :confirm-label="confirmRequest?.confirmLabel"
      :danger="confirmRequest?.danger"
      :icon="confirmRequest?.icon"
      @confirm="settleConfirm(true)"
      @cancel="settleConfirm(false)"
    >
      <template v-if="confirmRequest?.details" #content>
        <div class="admin-confirm-details">
          <p v-if="confirmRequest.details.file" class="admin-confirm-file">
            <Icon name="lucide:file-json" size="14" />
            <span>{{ confirmRequest.details.file }}</span>
          </p>
          <ul class="admin-confirm-stats">
            <li
              v-for="stat in confirmRequest.details.stats"
              :key="stat.label"
              :class="[`is-${stat.tone}`, { 'is-zero': !stat.count }]"
            >
              <span class="admin-confirm-badge">
                <Icon :name="stat.icon" size="12" />
              </span>
              <strong>{{ stat.count }}</strong>
              <small>{{ stat.label }}</small>
            </li>
          </ul>
          <div
            v-if="confirmRequest.details.sections.length"
            class="admin-confirm-sections"
          >
            <section
              v-for="section in confirmRequest.details.sections"
              :key="section.title"
              :class="`is-${section.tone}`"
            >
              <h3>
                {{ section.title }}
                <span class="admin-confirm-count">{{
                  section.rows.length
                }}</span>
              </h3>
              <ul>
                <li v-for="(row, index) in section.rows" :key="index">
                  <span class="admin-confirm-badge">
                    <Icon :name="section.icon" size="12" />
                  </span>
                  <span class="admin-confirm-row">
                    <span class="admin-confirm-row__name">{{ row.name }}</span>
                    <small v-if="row.detail">{{ row.detail }}</small>
                  </span>
                  <code v-if="row.plate">{{ row.plate }}</code>
                </li>
              </ul>
            </section>
          </div>
        </div>
      </template>
    </ConfirmDialog>
  </main>
</template>

<style scoped>
.admin-page {
  flex: 1;
  min-height: 0;
  overflow: auto;
  overscroll-behavior: contain;
  padding: clamp(22px, 4vw, 48px);
  background:
    radial-gradient(
      ellipse at 86% 0,
      color-mix(in srgb, var(--dp-accent) 11%, transparent),
      transparent 40%
    ),
    var(--dp-bg);
}
.admin-header,
.admin-section,
.admin-error {
  width: 100%;
  margin-right: 0;
  margin-left: 0;
}
.admin-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 24px;
  margin-bottom: 22px;
  padding: clamp(22px, 3vw, 34px);
  border: 1px solid var(--dp-line);
  border-radius: 22px;
  background:
    linear-gradient(
      110deg,
      color-mix(in srgb, var(--dp-accent) 12%, transparent),
      transparent 72%
    ),
    var(--dp-panel);
  box-shadow: 0 18px 48px rgba(0, 0, 0, 0.16);
}
.admin-eyebrow {
  margin-bottom: 9px;
  color: var(--dp-accent);
  font-size: 10px;
  font-weight: 800;
  letter-spacing: 0.15em;
}
.admin-header h1 {
  margin: 0;
  font-size: clamp(28px, 3.2vw, 38px);
  letter-spacing: -0.04em;
}
.admin-header p,
.admin-section__heading p {
  margin: 9px 0 0;
  color: var(--dp-text-2);
  font-size: 13px;
  line-height: 1.6;
}
.admin-count {
  display: grid;
  min-width: 112px;
  grid-template-columns: auto auto;
  align-items: center;
  gap: 3px 9px;
  padding: 13px 15px;
  border: 1px solid var(--dp-line);
  border-radius: 13px;
  background: color-mix(in srgb, var(--dp-bg) 45%, transparent);
  color: var(--dp-accent);
}
.admin-count strong {
  color: var(--dp-text);
  font-size: 20px;
  font-variant-numeric: tabular-nums;
}
.admin-count span {
  grid-column: 2;
  color: var(--dp-text-2);
  font-size: 10px;
}
.admin-overview {
  display: flex;
  gap: 9px;
}
.admin-count--muted {
  color: var(--dp-text-dim);
}
.admin-count--warning {
  color: var(--dp-warn);
}
.admin-nav {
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
.admin-nav button {
  position: relative;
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
.admin-nav button:hover {
  color: var(--dp-text);
  background: var(--dp-panel-2);
}
.admin-nav button.is-active {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.admin-nav button:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: -2px;
}
/* Compteurs des onglets. Pas les icônes : elles se dessinent avec leur fond. */
.admin-nav button span:not(.iconify) {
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
.admin-nav button.is-active span:not(.iconify) {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: color-mix(in srgb, var(--dp-accent) 13%, transparent);
}
.admin-section {
  min-height: 300px;
  margin: 0 0 16px;
  padding: clamp(18px, 3vw, 28px);
  border: 1px solid var(--dp-line);
  border-radius: 18px;
  background:
    linear-gradient(
      140deg,
      color-mix(in srgb, var(--dp-lift) 2.5%, transparent),
      transparent 55%
    ),
    var(--dp-panel);
  box-shadow: 0 16px 40px rgba(0, 0, 0, 0.14);
}
.admin-section__heading {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 18px;
  margin-bottom: 22px;
}
.admin-section h2 {
  margin: 0;
  font-size: 20px;
  letter-spacing: -0.02em;
}
.admin-section__intro {
  display: flex;
  align-items: center;
  gap: 12px;
}
.admin-section__icon {
  display: grid;
  width: 44px;
  height: 44px;
  flex: 0 0 44px;
  place-items: center;
  border: 1px solid var(--dp-accent-line);
  border-radius: 13px;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.admin-section__icon--warning {
  border-color: var(--dp-warn-line);
  color: var(--dp-warn);
  background: var(--dp-warn-soft);
}
.admin-search {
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
.admin-search:focus-within {
  border-color: var(--dp-accent-line);
}
.admin-search input {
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
.admin-row {
  display: flex;
  align-items: center;
  gap: 14px;
  min-height: 64px;
  padding: 12px 14px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
}
.admin-row:hover {
  border-color: var(--dp-line-strong);
}
.admin-row + .admin-row,
.admin-role-card + .admin-role-card {
  margin-top: 9px;
}
.admin-row__identity {
  display: grid;
  flex: 1;
  min-width: 150px;
  gap: 4px;
}
.admin-row__identity strong {
  font-size: 12px;
}
.admin-row__identity small,
.admin-muted {
  color: var(--dp-text-dim);
  font-size: 10px;
}
.admin-status {
  display: inline-flex;
  align-items: center;
  margin-left: 5px;
  padding: 2px 7px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  color: var(--dp-text-2);
  font-size: 9px;
}
.admin-status--active {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.admin-status--pending {
  border-color: var(--dp-warn-line);
  color: var(--dp-warn);
  background: var(--dp-warn-soft);
}
.admin-status--disabled,
.admin-status--rejected {
  color: var(--dp-text-dim);
  background: var(--dp-panel-3);
}
.admin-row__badges {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-left: auto;
  flex-wrap: wrap;
}
.admin-chip {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 1.5px 7px;
  border: 1px solid color-mix(in srgb, var(--dp-line) 50%, transparent);
  border-radius: 999px;
  color: var(--dp-text-2);
  background: var(--dp-panel-3);
  font-size: 9px;
  font-weight: 600;
  white-space: nowrap;
  transition:
    transform 0.1s ease,
    box-shadow 0.15s ease,
    border-color 0.15s ease;
}
.admin-chip:hover {
  transform: translateY(-1px);
  box-shadow: 0 2px 6px rgba(0, 0, 0, 0.12);
}
.admin-chip--chief {
  border-color: var(--dp-warn-line);
  color: var(--dp-warn);
  background: var(--dp-warn-soft);
}
.admin-chip--dev {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.admin-chip--staff-21 {
  border-color: var(--dp-info-line);
  color: var(--dp-info);
  background: var(--dp-info-soft);
}
.admin-chip--super-admin {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.admin-chip--off {
  border-color: var(--dp-line);
  color: var(--dp-text-dim);
  background: var(--dp-panel-3);
}
.admin-role,
.admin-role-card__top > label {
  display: grid;
  min-width: 150px;
  gap: 5px;
  color: var(--dp-text-2);
  font-size: 10px;
}
.admin-role {
  position: relative;
  flex: none;
  width: 220px;
  /* La colonne ne s'élargit pas au texte : plusieurs rôles restent dans la case. */
  grid-template-columns: minmax(0, 1fr);
}
.admin-role > summary {
  display: flex;
  min-height: 40px;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 0 10px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font-size: 11px;
  cursor: pointer;
  list-style: none;
}
.admin-role__label {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.admin-role__more {
  flex: none;
  padding: 1px 7px;
  border-radius: 999px;
  color: var(--dp-accent);
  background: color-mix(in srgb, var(--dp-accent) 14%, transparent);
  font-size: 10px;
  font-weight: 700;
}
.admin-role > summary::-webkit-details-marker {
  display: none;
}
.admin-role > summary > span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.admin-role > summary:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: 1px;
}
.admin-role__chevron {
  flex: 0 0 auto;
  color: var(--dp-text-dim);
  transition: transform 0.15s ease;
}
.admin-role[open] .admin-role__chevron {
  transform: rotate(180deg);
}
.admin-role__menu {
  position: absolute;
  top: calc(100% + 4px);
  left: 0;
  z-index: 20;
  display: grid;
  width: 100%;
  max-height: 260px;
  gap: 2px;
  overflow-y: auto;
  padding: 6px;
  border: 1px solid var(--dp-line-strong);
  border-radius: 10px;
  background: var(--dp-panel-2);
  box-shadow: 0 10px 24px rgba(0, 0, 0, 0.35);
}
.admin-role__menu label {
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 7px 8px;
  border-radius: 7px;
  color: var(--dp-text-2);
  font-size: 11px;
  cursor: pointer;
}
.admin-role__menu label:hover {
  background: var(--dp-panel-3);
}
.admin-role__locked {
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 7px 8px;
  color: var(--dp-text-2);
  font-size: 11px;
}
.admin-role--fixed {
  display: flex;
  min-height: 40px;
  align-items: center;
  padding: 0 10px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font-size: 11px;
}
.admin-role--fixed > span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.admin-role__menu .admin-muted {
  margin: 0;
  padding: 7px 8px;
}
.admin-role-create input:not([type="checkbox"]),
.admin-role-card input:not([type="checkbox"]) {
  width: 100%;
  min-height: 40px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  padding: 0 10px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 11px;
}
.admin-row__actions {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.admin-position {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 36px;
  padding: 0 4px 0 10px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  color: var(--dp-text-dim);
}
.admin-position:focus-within {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
}
.admin-position input {
  width: 42px;
  height: 28px;
  padding: 0 4px;
  border: 0;
  background: transparent;
  color: var(--dp-text);
  font: inherit;
  font-size: 13px;
  font-weight: 700;
  text-align: center;
  font-variant-numeric: tabular-nums;
  appearance: textfield;
  -moz-appearance: textfield;
}
.admin-position input::-webkit-inner-spin-button,
.admin-position input::-webkit-outer-spin-button {
  margin: 0;
  -webkit-appearance: none;
}
.admin-position input:focus {
  outline: none;
}
.admin-confirm-details {
  --tone: var(--dp-text-dim);
  display: grid;
  gap: 18px;
  margin: 20px 24px 14px;
}
.admin-confirm-details .is-add {
  --tone: var(--dp-accent);
}
.admin-confirm-details .is-edit {
  --tone: var(--dp-info);
}
.admin-confirm-details .is-remove {
  --tone: var(--dp-danger);
}
.admin-confirm-file {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  margin: 0;
  color: var(--dp-text-dim);
  font-size: 11px;
}
.admin-confirm-file span {
  overflow: hidden;
  font-family: ui-monospace, SFMono-Regular, Consolas, monospace;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.admin-confirm-badge {
  display: grid;
  flex: none;
  place-items: center;
  width: 28px;
  height: 28px;
  border-radius: 8px;
  background: color-mix(in srgb, var(--tone) 16%, transparent);
  color: var(--tone);
}
.admin-confirm-stats {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  margin: 0;
  padding: 0;
  overflow: hidden;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
  list-style: none;
}
.admin-confirm-stats li {
  display: grid;
  grid-template-columns: auto 1fr;
  align-items: center;
  gap: 8px 10px;
  padding: 14px 16px;
}
.admin-confirm-stats li + li {
  border-left: 1px solid var(--dp-line);
}
.admin-confirm-stats strong {
  color: var(--dp-text);
  font-size: 20px;
  font-variant-numeric: tabular-nums;
  line-height: 1;
}
.admin-confirm-stats small {
  grid-column: 1 / -1;
  color: var(--dp-text-dim);
  font-size: 11px;
}
.admin-confirm-stats li.is-zero {
  opacity: 0.4;
}
.admin-confirm-sections {
  max-height: min(320px, 40vh);
  overflow-y: auto;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
}
.admin-confirm-sections h3 {
  position: sticky;
  z-index: 1;
  top: 0;
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0;
  padding: 12px 16px 10px;
  border-bottom: 1px solid var(--dp-line);
  background: var(--dp-panel-2);
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.admin-confirm-sections h3::before {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--tone);
  content: "";
}
.admin-confirm-sections section + section h3 {
  border-top: 1px solid var(--dp-line);
}
.admin-confirm-count {
  margin-left: auto;
  color: var(--tone);
  font-variant-numeric: tabular-nums;
}
.admin-confirm-sections ul {
  margin: 0;
  padding: 4px 0;
  list-style: none;
}
.admin-confirm-sections li {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 11px 16px;
}
.admin-confirm-sections li + li {
  border-top: 1px solid color-mix(in srgb, var(--dp-line) 55%, transparent);
}
.admin-confirm-row {
  display: grid;
  flex: 1;
  min-width: 0;
  gap: 3px;
}
.admin-confirm-row__name {
  overflow: hidden;
  color: var(--dp-text);
  font-size: 13px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.admin-confirm-row small {
  color: var(--dp-text-dim);
  font-size: 11px;
}
.admin-confirm-sections code {
  flex: none;
  padding: 3px 8px;
  border: 1px solid var(--dp-line);
  border-radius: 6px;
  background: var(--dp-panel);
  color: var(--dp-text-dim);
  font-family: ui-monospace, SFMono-Regular, Consolas, monospace;
  font-size: 10px;
  letter-spacing: 0.05em;
}
@media (max-width: 520px) {
  .admin-confirm-stats {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .admin-confirm-stats li:nth-child(3) {
    border-left: 0;
  }
  .admin-confirm-stats li:nth-child(n + 3) {
    border-top: 1px solid var(--dp-line);
  }
}
.admin-button {
  display: inline-flex;
  min-height: 36px;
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
    background 0.15s ease,
    border-color 0.15s ease,
    transform 0.15s ease;
}
.admin-button--allow {
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.admin-button--danger {
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}
.admin-button--primary {
  color: color-mix(in srgb, var(--dp-accent) 15%, var(--dp-on-accent));
  border-color: transparent;
  background: var(--dp-accent);
}
.admin-button:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}
.admin-role-create,
.admin-role-card {
  display: grid;
  gap: 14px;
  padding: 16px;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background: var(--dp-panel-2);
}
/* Formulaire de la popup « Ajouter un rôle ». */
.admin-role-create {
  grid-template-columns: minmax(0, 1fr);
  padding: 0;
  border: 0;
  background: none;
}
.admin-role-create__intro {
  margin: 0;
  color: var(--dp-text-2);
  font-size: 11px;
  line-height: 1.5;
}
.admin-role-create__type {
  grid-column: 1 / -1;
}
.admin-role-create > label {
  display: grid;
  gap: 5px;
  color: var(--dp-text-2);
  font-size: 10px;
}
.admin-role-spectator input {
  margin-top: 2px;
}
.admin-role-spectator strong {
  color: var(--dp-text);
}
.admin-role-card__locked {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  color: var(--dp-text-2);
  font-size: 10px;
}
.admin-role-card__locked .iconify,
.admin-role__locked .iconify {
  color: var(--dp-accent);
}
.admin-role-card {
  display: block;
  padding: 0;
  overflow: hidden;
  transition:
    border-color 0.15s ease,
    background 0.15s ease;
}
.admin-role-card:hover {
  border-color: var(--dp-line-strong);
  background: var(--dp-panel-3);
}
.admin-role-card__summary {
  display: flex;
  min-height: 68px;
  align-items: center;
  gap: 12px;
  padding: 12px 16px;
  cursor: pointer;
  list-style: none;
}
.admin-role-card__summary::-webkit-details-marker {
  display: none;
}
.admin-role-card__badge {
  display: grid;
  width: 38px;
  height: 38px;
  flex: 0 0 38px;
  place-items: center;
  border: 1px solid var(--dp-accent-line);
  border-radius: 11px;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.admin-role-card__summary-name {
  flex: 0 1 auto;
  min-width: 0;
  max-width: 40%;
  overflow: hidden;
  color: var(--dp-text);
  font-size: 12px;
  font-weight: 700;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.admin-role-card__summary > small {
  color: var(--dp-text-dim);
  font-size: 10px;
  white-space: nowrap;
}
.admin-role-card__chevron {
  color: var(--dp-text-dim);
  transition: transform 0.15s ease;
}
.admin-role-card[open] .admin-role-card__chevron {
  transform: rotate(180deg);
}
.admin-role-card__content {
  display: grid;
  gap: 16px;
  padding: 18px;
  border-top: 1px solid var(--dp-line);
}
.admin-role-card__top {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 14px;
}
.admin-role-card__top small {
  color: var(--dp-text-dim);
  font-size: 10px;
}
.admin-role-card__usage {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  color: var(--dp-text-dim);
  font-size: 10px;
  white-space: nowrap;
}
.admin-role-card__summary:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: -2px;
}
.admin-empty {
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
.admin-empty p {
  margin: 0;
}
.admin-toggle {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
}
.admin-toggle span {
  display: grid;
  gap: 4px;
}
.admin-toggle strong {
  font-size: 12px;
}
.admin-toggle small {
  color: var(--dp-text-dim);
  font-size: 10px;
}
.admin-saved {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  margin-top: 10px;
  color: var(--dp-accent);
  font-size: 10px;
}
.admin-error {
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
.admin-error span {
  flex: 1;
}
.admin-error button {
  color: inherit;
}
.admin-catalog-create {
  display: grid;
  grid-template-columns:
    minmax(160px, 1fr) minmax(110px, 0.5fr) minmax(140px, 0.8fr)
    auto;
  align-items: end;
  gap: 14px;
  margin-bottom: 8px;
  padding: 16px;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background: var(--dp-panel-2);
}
.admin-catalog-create--single {
  grid-template-columns: minmax(160px, 1fr) auto;
}
.admin-catalog-create > label {
  display: grid;
  gap: 5px;
  color: var(--dp-text-2);
  font-size: 10px;
}
.admin-catalog-row {
  display: grid;
  grid-template-columns:
    minmax(160px, 1fr) minmax(110px, 0.5fr) minmax(140px, 0.8fr)
    auto;
}
.admin-catalog-row--single {
  grid-template-columns: minmax(160px, 1fr) auto;
}
.admin-catalog-create--group,
.admin-catalog-row--group {
  grid-template-columns: minmax(160px, 1fr) auto auto;
}
.admin-status-row {
  display: grid;
  grid-template-columns: 90px 70px minmax(150px, 1fr) auto auto auto;
  align-items: center;
  gap: 12px;
}
.admin-status-row select {
  width: 100%;
  min-height: 36px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  padding: 0 8px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 11px;
}
.admin-status-group {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 20px 0 10px;
  color: var(--dp-text);
  font-size: 13px;
}
.admin-status-group span {
  padding: 1px 8px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 600;
}
.admin-card-order {
  margin-bottom: 22px;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background: var(--dp-panel-2);
  overflow: hidden;
}
.admin-card-order__summary {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 12px 16px;
  cursor: pointer;
  list-style: none;
}
.admin-card-order__summary::-webkit-details-marker {
  display: none;
}
.admin-card-order__summary:focus-visible {
  outline: 2px solid var(--dp-accent);
  outline-offset: -2px;
}
.admin-card-order__badge {
  display: grid;
  width: 36px;
  height: 36px;
  flex: 0 0 36px;
  place-items: center;
  border: 1px solid var(--dp-accent-line);
  border-radius: 10px;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.admin-card-order__heading {
  display: grid;
  flex: 1;
  min-width: 0;
  gap: 6px;
}
.admin-card-order__heading strong {
  color: var(--dp-text);
  font-size: 13px;
}
.admin-card-order__preview {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px;
  color: var(--dp-text-dim);
}
.admin-card-order__chip {
  padding: 1px 7px;
  border: 1px solid var(--dp-line);
  border-radius: 6px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.04em;
  text-transform: uppercase;
}
.admin-card-order__saving {
  color: var(--dp-accent);
}
.admin-card-order__chevron {
  color: var(--dp-text-dim);
  transition: transform 0.15s ease;
}
.admin-card-order[open] .admin-card-order__chevron {
  transform: rotate(180deg);
}
.admin-card-order__content {
  display: grid;
  gap: 12px;
  padding: 14px 16px 16px;
  border-top: 1px solid var(--dp-line);
}
.admin-card-order__content .admin-muted {
  margin: 0;
}
.admin-card-order__list {
  display: grid;
  gap: 6px;
  max-width: 560px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.admin-card-order__item {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 8px 8px 8px 10px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  background: var(--dp-bg);
  transition: border-color 0.15s ease;
}
.admin-card-order__item:hover {
  border-color: var(--dp-line-strong);
}
.admin-card-order__rank {
  display: grid;
  width: 24px;
  height: 24px;
  flex: 0 0 24px;
  place-items: center;
  border-radius: 7px;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
  font-size: 11px;
  font-weight: 700;
}
.admin-card-order__name {
  display: grid;
  flex: 1;
  min-width: 0;
  gap: 2px;
}
.admin-card-order__name strong {
  color: var(--dp-text);
  font-size: 12px;
}
.admin-card-order__name small {
  overflow: hidden;
  color: var(--dp-text-dim);
  font-size: 10px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.admin-card-order__sample {
  padding: 2px 8px;
  border-left: 2px solid var(--dp-danger);
  color: var(--dp-danger);
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.04em;
  text-transform: uppercase;
  white-space: nowrap;
}
.admin-card-order__moves {
  display: flex;
  gap: 4px;
}
.admin-card-order__move {
  display: grid;
  width: 28px;
  height: 28px;
  place-items: center;
  border: 1px solid var(--dp-line);
  border-radius: 8px;
  color: var(--dp-text);
  background: transparent;
  cursor: pointer;
  transition:
    background 0.15s ease,
    border-color 0.15s ease;
}
.admin-card-order__move:hover:not(:disabled) {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.admin-card-order__move:disabled {
  opacity: 0.35;
  cursor: default;
}
.admin-status-group__empty {
  margin: 0 0 8px;
}
.admin-status-row--sortable {
  position: relative;
  grid-template-columns: 22px 90px 70px minmax(150px, 1fr) auto auto auto;
  transition: opacity 0.15s ease;
}
.admin-grip {
  display: grid;
  place-items: center;
  width: 22px;
  height: 36px;
  margin-left: -4px;
  border-radius: 7px;
  color: var(--dp-text-dim);
  cursor: grab;
}
.admin-grip:hover {
  background: color-mix(in srgb, var(--dp-text) 8%, transparent);
  color: var(--dp-text);
}
.admin-grip {
  /* Au doigt, la poignée attrape la ligne au lieu de faire défiler. */
  touch-action: none;
  -webkit-user-select: none;
  user-select: none;
  -webkit-touch-callout: none;
}
.admin-grip:active {
  cursor: grabbing;
}
.admin-grip.is-disabled {
  opacity: 0.35;
  cursor: not-allowed;
}
.admin-status-row--sortable.is-dragging {
  opacity: 0.4;
}
.admin-status-row--sortable.is-drop-before::before,
.admin-status-row--sortable.is-drop-after::after {
  position: absolute;
  right: 8px;
  left: 8px;
  height: 3px;
  border-radius: 3px;
  background: var(--dp-accent);
  box-shadow: 0 0 10px var(--dp-accent);
  content: "";
  pointer-events: none;
}
.admin-status-row--sortable.is-drop-before::before {
  top: -6px;
}
.admin-status-row--sortable.is-drop-after::after {
  bottom: -6px;
}
.admin-status-row--create {
  align-items: end;
  margin-bottom: 8px;
  padding: 16px;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background: var(--dp-panel-2);
}
.admin-status-row > label:not(.admin-status-row__check) {
  display: grid;
  gap: 5px;
  color: var(--dp-text-2);
  font-size: 10px;
}
.admin-status-row input:not([type="checkbox"]):not([type="color"]) {
  width: 100%;
  min-height: 36px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  padding: 0 10px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 11px;
}
.admin-status-row__emoji input {
  text-align: center;
}
.admin-status-row__color {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 4px 8px;
  border: 1px solid
    color-mix(in srgb, var(--row-color, var(--dp-accent)) 28%, var(--dp-line));
  border-radius: 12px;
  background: color-mix(
    in srgb,
    var(--row-color, var(--dp-accent)) 7%,
    transparent
  );
  min-height: 36px;
}
.admin-status-row__color input[type="color"] {
  width: 32px !important;
  height: 32px !important;
  min-width: 32px !important;
  max-width: 32px !important;
  min-height: 32px !important;
  max-height: 32px !important;
  inline-size: 32px !important;
  block-size: 32px !important;
  aspect-ratio: 1 / 1;
  padding: 0 !important;
  border: 2px solid
    color-mix(in srgb, var(--row-color, var(--dp-accent)) 55%, var(--dp-line));
  border-radius: 10px;
  background: transparent;
  box-sizing: border-box;
  appearance: none;
  cursor: pointer;
  transition:
    transform 0.16s ease,
    box-shadow 0.16s ease;
}
.admin-status-row__color input[type="color"]:hover {
  transform: scale(1.08);
  box-shadow: 0 0 0 4px
    color-mix(in srgb, var(--row-color, var(--dp-accent)) 16%, transparent);
}
.admin-status-row__color input[type="color"]::-webkit-color-swatch-wrapper {
  padding: 0;
}
.admin-status-row__color input[type="color"]::-webkit-color-swatch {
  border: 0;
  border-radius: 8px;
}
.admin-status-row__check {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-height: 36px;
  color: var(--dp-text-2);
  font-size: 11px;
  white-space: nowrap;
  cursor: pointer;
}
.admin-row--colored {
  border-left: 4px solid var(--row-color);
  background:
    linear-gradient(
      90deg,
      color-mix(in srgb, var(--row-color) 8%, transparent),
      transparent 32%
    ),
    var(--dp-panel-2);
}
@media (max-width: 900px) {
  .admin-status-row {
    grid-template-columns: 90px 64px minmax(0, 1fr);
  }
  .admin-status-row--sortable {
    grid-template-columns: 22px 90px 64px minmax(0, 1fr);
  }
  .admin-status-row .admin-row__actions,
  .admin-status-row--create > button {
    grid-column: 1 / -1;
  }
}
.admin-catalog-row + .admin-catalog-row {
  margin-top: 9px;
}
.admin-catalog-create input,
.admin-catalog-row input {
  width: 100%;
  min-height: 40px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  padding: 0 10px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 11px;
}
.admin-catalog-create input:focus,
.admin-catalog-row input:focus {
  border-color: var(--dp-accent-line);
  outline: 0;
}
/* --- Formulaires « Nouveau … » (Rôles, Véhicules, Stationnement) --- */
.admin-new__title {
  display: inline-flex;
  grid-column: 1 / -1;
  align-items: center;
  gap: 6px;
  margin: 0 0 -4px;
  color: var(--dp-accent);
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}
.admin-section .admin-catalog-create,
.admin-status-row--create {
  border-style: dashed;
  border-color: color-mix(in srgb, var(--dp-accent) 35%, var(--dp-line));
  background: color-mix(in srgb, var(--dp-accent) 4%, var(--dp-panel-2));
  margin-bottom: 18px;
}

/* --- Barre au-dessus des listes --- */
.admin-list-toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 12px;
  margin-bottom: 10px;
}
.admin-search--inline {
  width: min(300px, 100%);
}
.admin-list-toolbar__count {
  color: var(--dp-text-2);
  font-size: 11px;
  font-weight: 650;
}
.admin-list-toolbar__hint {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  margin-left: auto;
  color: var(--dp-text-dim);
  font-size: 10px;
}

/* --- Champs modifiables sur place --- */
.admin-ghost {
  width: 100%;
  min-height: 34px;
  padding: 0 9px;
  border: 1px solid transparent;
  border-radius: 8px;
  color: var(--dp-text);
  background: transparent;
  font: inherit;
  font-size: 12px;
  transition:
    border-color 0.15s,
    background 0.15s;
}
.admin-ghost::placeholder {
  color: var(--dp-text-dim);
  font-style: italic;
}
.admin-ghost:hover {
  border-color: var(--dp-line);
  background: var(--dp-bg);
}
.admin-ghost:focus {
  border-color: var(--dp-accent-line, var(--dp-accent));
  background: var(--dp-bg);
  outline: 0;
}
.admin-plate {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 11px;
  font-weight: 700;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}
.admin-inline-actions {
  display: flex;
  justify-content: flex-end;
  gap: 5px;
}
.admin-icon-button {
  display: grid;
  width: 30px;
  height: 30px;
  place-items: center;
  border: 1px solid var(--dp-line);
  border-radius: 8px;
  color: var(--dp-text-2);
  background: var(--dp-bg);
  cursor: pointer;
  transition:
    border-color 0.15s,
    color 0.15s,
    background 0.15s,
    opacity 0.15s;
}
.admin-icon-button:hover:not(:disabled) {
  border-color: var(--dp-line-strong);
  color: var(--dp-text);
}
.admin-icon-button:disabled {
  cursor: not-allowed;
  opacity: 0.5;
}
.admin-icon-button--save {
  border-color: color-mix(in srgb, var(--dp-accent) 60%, transparent);
  color: var(--dp-accent);
  background: color-mix(in srgb, var(--dp-accent) 14%, var(--dp-bg));
}
.admin-icon-button--danger {
  opacity: 0;
}
.admin-icon-button--danger:hover:not(:disabled) {
  border-color: color-mix(in srgb, var(--dp-danger) 60%, transparent);
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}
.admin-vehicle:hover .admin-icon-button--danger,
.admin-vehicle:focus-within .admin-icon-button--danger,
.admin-spot:hover .admin-icon-button--danger,
.admin-spot:focus-within .admin-icon-button--danger {
  opacity: 1;
}
@media (hover: none) {
  .admin-icon-button--danger {
    opacity: 1;
  }
}

/* --- Véhicules --- */
.admin-vehicle-cols,
.admin-vehicle {
  display: grid;
  grid-template-columns: 32px minmax(180px, 1.3fr) minmax(110px, 0.55fr) minmax(
      140px,
      0.9fr
    ) 104px;
  align-items: center;
  gap: 8px;
}
.admin-vehicle-cols {
  padding: 0 12px 6px;
  color: var(--dp-text-dim);
  font-size: 9px;
  font-weight: 700;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}
.admin-sort {
  display: inline-flex;
  justify-self: start;
  align-items: center;
  gap: 5px;
  padding: 3px 6px 3px 10px;
  border: 0;
  border-radius: 6px;
  color: inherit;
  background: none;
  font: inherit;
  letter-spacing: inherit;
  text-transform: inherit;
  cursor: pointer;
}
.admin-sort .iconify {
  opacity: 0.5;
}
.admin-sort:hover {
  color: var(--dp-text);
  background: color-mix(in srgb, var(--dp-text) 6%, transparent);
}
.admin-sort.is-active {
  color: var(--dp-accent);
}
.admin-sort.is-active .iconify {
  opacity: 1;
}
.admin-vehicle,
.admin-spot {
  position: relative;
  padding: 6px 10px;
  border: 1px solid var(--dp-line);
  border-radius: 11px;
  background: var(--dp-panel-2);
  transition:
    border-color 0.15s,
    background 0.15s;
}
.admin-vehicle + .admin-vehicle {
  margin-top: 5px;
}
.admin-vehicle:hover,
.admin-spot:hover {
  border-color: var(--dp-line-strong);
}
.admin-vehicle.is-dirty,
.admin-spot.is-dirty {
  border-color: color-mix(in srgb, var(--dp-accent) 55%, var(--dp-line));
  background: color-mix(in srgb, var(--dp-accent) 6%, var(--dp-panel-2));
}
.admin-vehicle__icon {
  display: grid;
  width: 30px;
  height: 30px;
  place-items: center;
  border-radius: 8px;
  color: var(--dp-accent);
  background: color-mix(in srgb, var(--dp-accent) 12%, transparent);
}
.admin-vehicle label,
.admin-spot label {
  min-width: 0;
}

/* --- Emplacements : grille de cartes --- */
.admin-spots {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
  gap: 8px;
}
.admin-spot {
  display: grid;
  grid-template-columns: 30px minmax(0, 1fr) auto;
  align-items: center;
  gap: 6px;
}
@media (max-width: 760px) {
  .admin-vehicle-cols {
    display: none;
  }
  .admin-vehicle {
    grid-template-columns: 32px minmax(0, 1fr) auto;
  }
  .admin-vehicle > label:nth-of-type(2),
  .admin-vehicle > label:nth-of-type(3) {
    grid-column: 2 / -1;
  }
  .admin-vehicle .admin-inline-actions {
    grid-column: 3;
    grid-row: 1;
  }
  .admin-list-toolbar__hint {
    margin-left: 0;
  }
}
/* --- Statuts d'intervention : lignes modifiables sur place --- */
.admin-status-item {
  position: relative;
  display: grid;
  grid-template-columns: 22px 40px 46px minmax(
      160px,
      1fr
    ) 128px 30px auto 104px;
  align-items: center;
  gap: 8px;
  padding: 6px 10px 6px 8px;
  border: 1px solid var(--dp-line);
  border-left: 3px solid var(--row-color, var(--dp-line));
  border-radius: 11px;
  background: linear-gradient(
    90deg,
    color-mix(in srgb, var(--row-color, transparent) 9%, var(--dp-panel-2)),
    var(--dp-panel-2) 45%
  );
  transition:
    border-color 0.15s,
    opacity 0.15s;
}
.admin-status-item + .admin-status-item {
  margin-top: 5px;
}
.admin-status-item:hover {
  border-top-color: var(--dp-line-strong);
  border-right-color: var(--dp-line-strong);
  border-bottom-color: var(--dp-line-strong);
}
.admin-status-item.is-dirty {
  border-top-color: color-mix(in srgb, var(--dp-accent) 55%, var(--dp-line));
  border-right-color: color-mix(in srgb, var(--dp-accent) 55%, var(--dp-line));
  border-bottom-color: color-mix(in srgb, var(--dp-accent) 55%, var(--dp-line));
}
.admin-status-item label {
  min-width: 0;
}
.admin-status-item .admin-position {
  min-height: 30px;
  padding: 0;
}
.admin-status-item .admin-position input {
  width: 100%;
  min-height: 30px;
  text-align: center;
}
.admin-status-item__emoji .admin-ghost {
  font-size: 16px;
  text-align: center;
}
.admin-status-item__kind select {
  width: 100%;
  min-height: 30px;
  padding: 0 8px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  color: var(--dp-text-2);
  background: var(--dp-bg);
  font: inherit;
  font-size: 10px;
  cursor: pointer;
}
.admin-status-item.is-dragging {
  opacity: 0.4;
}
.admin-status-item.is-drop-before::before,
.admin-status-item.is-drop-after::after {
  position: absolute;
  right: 8px;
  left: 8px;
  height: 3px;
  border-radius: 3px;
  background: var(--dp-accent);
  box-shadow: 0 0 10px var(--dp-accent);
  content: "";
  pointer-events: none;
}
.admin-status-item.is-drop-before::before {
  top: -5px;
}
.admin-status-item.is-drop-after::after {
  bottom: -5px;
}
.admin-status-item:hover .admin-icon-button--danger,
.admin-status-item:focus-within .admin-icon-button--danger {
  opacity: 1;
}

/* Visite guidée : la corbeille, d'habitude visible au survol, reste affichée en rouge. */
.is-touring .admin-icon-button--danger {
  border-color: color-mix(in srgb, var(--dp-danger) 60%, transparent);
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
  opacity: 1;
}

/* Interrupteur en pastille (Primo Inter). */
.admin-pill-toggle {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  min-height: 30px;
  padding: 0 11px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  color: var(--dp-text-dim);
  background: var(--dp-bg);
  font-size: 10px;
  font-weight: 650;
  white-space: nowrap;
  cursor: pointer;
  transition:
    border-color 0.15s,
    color 0.15s,
    background 0.15s;
}
.admin-pill-toggle input {
  position: absolute;
  width: 1px;
  height: 1px;
  opacity: 0;
}
.admin-pill-toggle:hover {
  border-color: var(--dp-line-strong);
}
.admin-pill-toggle:focus-within {
  outline: 2px solid var(--dp-accent);
  outline-offset: 1px;
}
.admin-pill-toggle:has(input:checked) {
  border-color: color-mix(in srgb, var(--dp-danger) 55%, transparent);
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}

/* Groupes : la couleur borde la carte. */
.admin-group {
  border-left: 3px solid var(--row-color, var(--dp-line));
  background: linear-gradient(
    90deg,
    color-mix(in srgb, var(--row-color, transparent) 10%, var(--dp-panel-2)),
    var(--dp-panel-2) 60%
  );
}
.admin-status-row--create {
  grid-template-columns: 130px 70px minmax(150px, 1fr) auto auto auto;
}
.admin-catalog-create--group {
  grid-template-columns: minmax(160px, 1fr) auto auto;
}
.admin-catalog-create .color-swatch,
.admin-status-row--create .color-swatch {
  align-self: center;
  margin-top: 16px;
}
.admin-status-row--create > label.admin-pill-toggle {
  display: inline-flex;
  align-self: center;
  margin-top: 16px;
  color: var(--dp-text-dim);
  font-size: 10px;
}
.admin-status-row--create > label.admin-pill-toggle:has(input:checked) {
  color: var(--dp-danger);
}
@media (max-width: 900px) {
  .admin-status-item {
    grid-template-columns: 22px 40px 46px minmax(0, 1fr) auto;
  }
  .admin-status-item__kind {
    grid-column: 2 / 5;
  }
  .admin-status-item .admin-inline-actions {
    grid-column: 5;
    grid-row: 1;
  }
}
/* --- Rôles : liste au style des grades de Direction --- */
.admin-role-item {
  display: grid;
  grid-template-columns: 52px minmax(0, 1fr) auto;
  align-items: center;
  gap: 16px;
  padding: 16px;
  border: 1px solid var(--dp-line);
  border-radius: 14px;
  background: var(--dp-panel-2);
  transition:
    border-color 0.16s ease,
    transform 0.16s ease;
}
.admin-role-item + .admin-role-item {
  margin-top: 10px;
}
.admin-role-item:hover {
  transform: translateY(-1px);
  border-color: var(--dp-line-strong);
}
.admin-role-item__badge {
  display: grid;
  width: 52px;
  height: 52px;
  place-items: center;
  border: 1px solid color-mix(in srgb, var(--dp-accent) 55%, transparent);
  border-radius: 14px;
  color: var(--dp-accent);
  background: color-mix(in srgb, var(--dp-accent) 14%, transparent);
}
.admin-role-item.is-spectator .admin-role-item__badge {
  border-color: var(--dp-warn-line);
  color: var(--dp-warn);
  background: var(--dp-warn-soft);
}
.admin-role-item__main {
  min-width: 0;
}
.admin-role-item__title {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px;
}
.admin-role-item__title h3 {
  margin: 0;
  color: var(--dp-text);
  font-size: 15px;
}
.admin-role-item__type,
.admin-role-item__count {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 4px 8px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  color: var(--dp-text-2);
  font-size: 10px;
}
.admin-role-item__type {
  border-color: var(--dp-warn-line);
  color: var(--dp-warn);
  background: var(--dp-warn-soft);
  font-weight: 650;
}
.admin-role-item__chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 10px;
}
.admin-role-item__chips > span {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 4px 9px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  color: var(--dp-text-2);
  background: color-mix(in srgb, var(--dp-lift, #fff) 2.5%, transparent);
  font-size: 10px;
}
.admin-role-item__chips > span .iconify {
  color: var(--dp-accent);
}
.admin-role-item__chips small {
  color: var(--dp-text-dim);
  font-size: 11px;
}
.admin-role-item__actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: 7px;
}

/* --- Popup du rôle : cartes cochables comme les droits des grades --- */
.admin-role-create .admin-role-create__name {
  display: grid;
  gap: 5px;
  color: var(--dp-text-2);
  font-size: 10px;
}
.admin-role-create fieldset.admin-rights {
  display: grid;
  grid-template-columns: 1fr;
  gap: 10px;
  padding: 14px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: color-mix(in srgb, var(--dp-bg) 55%, transparent);
}
.admin-rights legend {
  padding: 0 6px;
  color: var(--dp-text);
  font-size: 12px;
  font-weight: 700;
}
.admin-rights__hint {
  margin: -2px 0 0;
  color: var(--dp-text-dim);
  font-size: 11px;
}
.admin-rights__grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 230px), 1fr));
  gap: 8px;
}
.admin-rights__grid--wide {
  grid-template-columns: 1fr;
}
.admin-role-create fieldset .admin-right,
.admin-right {
  position: relative;
  display: flex;
  align-items: center;
  gap: 11px;
  min-height: 0;
  padding: 11px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 11px;
  color: var(--dp-text-2);
  background: var(--dp-panel);
  line-height: normal;
  cursor: pointer;
  transition:
    border-color 0.15s,
    background 0.15s;
}
.admin-right:hover {
  border-color: var(--dp-line-strong);
}
.admin-right input {
  position: absolute;
  opacity: 0;
  pointer-events: none;
}
.admin-right:has(input:focus-visible) {
  outline: 2px solid var(--dp-accent);
  outline-offset: 2px;
}
.admin-right__icon {
  display: grid;
  flex: none;
  width: 32px;
  height: 32px;
  place-items: center;
  border-radius: 9px;
  color: var(--dp-text-dim);
  background: color-mix(in srgb, var(--dp-text) 6%, transparent);
}
.admin-right__body {
  display: grid;
  flex: 1;
  min-width: 0;
  gap: 2px;
}
.admin-right__body strong {
  color: var(--dp-text);
  font-size: 12px;
  font-weight: 650;
}
.admin-right__body small {
  color: var(--dp-text-dim);
  font-size: 10.5px;
  line-height: 1.4;
}
.admin-right__check {
  flex: none;
  color: var(--dp-text-dim);
}
.admin-role-create fieldset .admin-right.is-on,
.admin-right.is-on {
  border-color: color-mix(in srgb, var(--dp-accent) 55%, transparent);
  background: color-mix(in srgb, var(--dp-accent) 9%, var(--dp-panel));
}
.admin-right.is-on .admin-right__icon,
.admin-right.is-on .admin-right__check {
  color: var(--dp-accent);
}
.admin-right.is-on .admin-right__icon {
  background: color-mix(in srgb, var(--dp-accent) 16%, transparent);
}
.admin-role-create fieldset .admin-right--warn.is-on {
  border-color: var(--dp-warn-line);
  background: color-mix(in srgb, var(--dp-warn) 9%, var(--dp-panel));
}
.admin-right--warn.is-on .admin-right__icon,
.admin-right--warn.is-on .admin-right__check {
  color: var(--dp-warn);
}
.admin-right--warn.is-on .admin-right__icon {
  background: var(--dp-warn-soft);
}
.admin-right.is-locked {
  cursor: not-allowed;
  opacity: 0.75;
}
@media (max-width: 760px) {
  .admin-role-item {
    grid-template-columns: 44px minmax(0, 1fr);
  }
  .admin-role-item__badge {
    width: 44px;
    height: 44px;
  }
  .admin-role-item__actions {
    grid-column: 1 / -1;
    justify-content: flex-start;
  }
}
.admin-spin {
  animation: admin-spin 1s linear infinite;
}
@keyframes admin-spin {
  to {
    transform: rotate(360deg);
  }
}
@media (max-width: 800px) {
  .admin-header {
    align-items: flex-start;
    flex-direction: column;
  }
  .admin-overview {
    width: 100%;
  }
  .admin-count {
    flex: 1;
  }
  .admin-row {
    align-items: flex-start;
    flex-wrap: wrap;
  }
  .admin-catalog-create,
  .admin-catalog-row {
    grid-template-columns: 1fr;
  }
  .admin-catalog-create .admin-button {
    justify-self: start;
  }
  .admin-section__heading {
    align-items: flex-start;
    flex-direction: column;
  }
  .admin-search {
    width: 100%;
  }
}
@media (max-width: 520px) {
  .admin-page {
    padding: 18px 14px;
  }
  .admin-header {
    padding: 20px 17px;
  }
  .admin-overview {
    gap: 6px;
  }
  .admin-count {
    min-width: 0;
    padding: 10px;
  }
  .admin-count span {
    font-size: 9px;
  }
  .admin-nav {
    gap: 3px;
  }
  .admin-nav button {
    gap: 6px;
    padding: 0 10px;
  }
  .admin-section {
    min-height: 250px;
    padding: 15px;
  }
  .admin-section__heading {
    gap: 12px;
  }
  .admin-row__identity {
    min-width: 100%;
  }
  .admin-role {
    flex: 1;
  }
  .admin-toggle {
    align-items: flex-start;
  }
  .admin-role-card__summary {
    gap: 8px;
    padding: 10px;
  }
  .admin-role-card__summary > small {
    max-width: 105px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .admin-role-card__content {
    padding: 13px;
  }
  .admin-role-card__top {
    align-items: flex-start;
    flex-direction: column;
  }
}

.admin-settings-google-sheets .admin-alert {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 12px 14px;
  border: 1px solid var(--dp-warn-line);
  border-radius: 8px;
  background: var(--dp-warn-soft);
  color: var(--dp-text);
  font-size: 12px;
}

.admin-settings-google-sheets .admin-alert--warning {
  border-color: var(--dp-warn-line);
  background: var(--dp-warn-soft);
}

.admin-settings-google-sheets input[type="file"] {
  display: none;
}

.admin-settings-section {
  margin-bottom: 20px;
  overflow: hidden;
  border: 1px solid var(--dp-line);
  border-radius: 16px;
  background: var(--dp-panel-2);
  box-shadow: 0 12px 32px color-mix(in srgb, var(--dp-bg) 30%, transparent);
}
.admin-settings-section__header {
  padding: 16px 22px;
  border-bottom: 1px solid var(--dp-line);
  background: var(--dp-panel-3);
}
.admin-settings-section__header > div {
  min-height: 34px;
}
.admin-settings-section__header :deep(svg) {
  box-sizing: content-box;
  padding: 8px;
  border: 1px solid color-mix(in srgb, var(--dp-accent) 28%, transparent);
  border-radius: 10px;
  background: color-mix(in srgb, var(--dp-accent) 12%, var(--dp-panel-3));
}
.admin-settings-section__header h3 {
  margin: 0;
  color: var(--dp-text);
  font-size: 15px;
  font-weight: 700;
  letter-spacing: 0.01em;
}
.admin-settings-section__body {
  padding: 22px;
}
.admin-settings-section__body > p {
  max-width: 860px;
  margin-top: 0;
  color: var(--dp-text-dim);
  font-size: 12px;
  line-height: 1.55;
}
.admin-settings-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 16px;
}
.admin-settings-section--write .admin-settings-grid,
.admin-settings-section--read .admin-settings-grid {
  margin-bottom: 16px;
}
.admin-settings-section--write input[type="text"],
.admin-settings-section--write input[type="number"],
.admin-settings-section--write textarea,
.admin-settings-section--read input[type="text"] {
  box-sizing: border-box;
  border-radius: 10px !important;
  font-size: 12px !important;
  transition:
    border-color 0.16s ease,
    box-shadow 0.16s ease;
}
.admin-settings-section--write input:focus,
.admin-settings-section--write textarea:focus,
.admin-settings-section--read input:focus {
  border-color: var(--dp-accent) !important;
  outline: none;
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--dp-accent) 18%, transparent);
}
.admin-settings-section--write label,
.admin-settings-section--read label {
  color: var(--dp-text-2) !important;
  font-size: 11px !important;
  font-weight: 650;
  letter-spacing: 0.01em;
}
.service-account-status {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  flex-wrap: wrap;
  min-height: 78px;
  margin-bottom: 18px;
  padding: 16px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-bg);
}
.service-account-status__main {
  display: flex;
  align-items: center;
  gap: 12px;
}
.service-account-status__main .status-indicator {
  flex: 0 0 10px;
  width: 10px;
  height: 10px;
  border-radius: 50%;
}
.service-account-status__copy {
  display: grid;
  gap: 3px;
}
.service-account-status__copy strong {
  color: var(--dp-text) !important;
  font-size: 13px !important;
  font-weight: 700 !important;
}
.service-account-status__copy > span {
  color: var(--dp-text-dim);
  font-size: 11px;
}
.service-account-connection {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
  margin-top: 16px;
  padding: 13px 16px;
  border-radius: 11px;
}
.google-sheets-switch {
  display: flex;
  align-items: center;
  gap: 12px;
  margin: 4px 0 18px;
  padding: 14px 16px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel);
}
.google-sheets-switch .admin-checkbox {
  flex: 0 0 18px;
  margin: 0;
}
.google-sheets-switch__copy {
  display: grid;
  gap: 4px;
  min-width: 0;
}
.google-sheets-switch__copy label {
  margin: 0 !important;
  color: var(--dp-text) !important;
  cursor: pointer;
  font-size: 12px !important;
  font-weight: 700 !important;
}
.google-sheets-switch__copy > span {
  color: var(--dp-text-dim);
  font-size: 11px;
  line-height: 1.45;
}
.import-zone {
  margin-bottom: 18px;
  padding: 26px 20px;
  border: 1px dashed color-mix(in srgb, var(--dp-accent) 42%, var(--dp-line));
  border-radius: 14px;
  background: color-mix(in srgb, var(--dp-accent) 4%, var(--dp-bg));
  text-align: center;
  transition:
    border-color 0.16s ease,
    background 0.16s ease,
    box-shadow 0.16s ease;
}
.import-zone--dragging {
  border-color: var(--dp-accent);
  background: color-mix(in srgb, var(--dp-accent) 12%, var(--dp-bg));
  box-shadow: inset 0 0 0 2px
    color-mix(in srgb, var(--dp-accent) 20%, transparent);
}
.import-zone--uploading {
  border-style: solid;
  cursor: progress;
}
.import-zone__empty {
  display: grid;
  justify-items: center;
  gap: 10px;
}
.import-zone__icon {
  display: grid;
  width: 48px;
  height: 48px;
  place-items: center;
  border: 1px solid color-mix(in srgb, var(--dp-accent) 24%, var(--dp-line));
  border-radius: 14px;
  color: var(--dp-accent);
  background: color-mix(in srgb, var(--dp-accent) 10%, var(--dp-panel));
}
.import-zone__title {
  color: var(--dp-text);
  font-size: 13px;
  font-weight: 700;
}
.import-zone__description {
  max-width: 420px;
  margin: 0;
  color: var(--dp-text-dim);
  font-size: 11px;
  line-height: 1.5;
}
.import-zone__or {
  color: var(--dp-text-dim);
  font-size: 10px;
  text-transform: uppercase;
  letter-spacing: 0.08em;
}
.import-zone__selected {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
  text-align: left;
}
.import-zone__file {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
  padding: 10px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  color: var(--dp-accent);
  background: var(--dp-panel-2);
}
.service-account-file-name {
  overflow: hidden;
  color: var(--dp-text);
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.import-zone__progress,
.import-zone__retry-actions {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  color: var(--dp-text-dim);
  font-size: 11px;
}
.google-sheets-section__footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
  margin: 0 22px 20px;
  padding: 14px 16px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
}
.google-sheets-section__saved,
.google-sheets-section__pending {
  color: var(--dp-text-dim);
  font-size: 11px;
}
.google-sheets-section__saved {
  color: var(--dp-success);
}
.google-sheets-section__pending {
  color: var(--dp-warn);
}
.google-sheets-section__footer button:disabled {
  opacity: 0.72;
  cursor: default;
}
.admin-settings-section--write
  .admin-settings-section__body
  > div:not(.admin-settings-grid):not(.google-sheets-switch),
.admin-settings-section--read
  .admin-settings-section__body
  > div:not(.admin-settings-grid):not(.google-sheets-switch) {
  margin-top: 14px;
}
.google-sheets-section-intro {
  margin: 0 0 18px;
}
.admin-settings-section--write .admin-settings-grid > div,
.admin-settings-section--read .admin-settings-grid > div,
.google-sheets-field {
  display: grid;
  align-content: start;
  gap: 7px;
  min-width: 0;
}
.google-sheets-cell-group {
  padding: 16px;
  border: 1px solid var(--dp-line);
  border-radius: 13px;
  background: var(--dp-panel);
}
.google-sheets-cell-group__heading {
  margin-bottom: 14px;
}
.google-sheets-cell-group__heading h4 {
  margin: 0;
  color: var(--dp-text);
  font-size: 12px;
  font-weight: 750;
}
.google-sheets-cell-group__heading p {
  margin: 4px 0 0;
  color: var(--dp-text-dim);
  font-size: 11px;
  line-height: 1.45;
}
.google-sheets-cell-grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 12px;
}
.google-sheets-cell-grid--read {
  grid-template-columns: repeat(3, minmax(0, 1fr));
}
.google-sheets-cell-grid--blood {
  grid-template-columns: repeat(3, minmax(0, 1fr));
}
.blood-sheet-label {
  display: block;
  font-size: 12px;
  color: var(--dp-text-2);
  margin-bottom: 4px;
}
.blood-sheet-input {
  width: 100%;
  min-height: 40px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  padding: 0 10px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 11px;
}
.blood-sheet-actions {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
}
.google-sheets-info-panel {
  display: grid;
  gap: 16px;
  margin-top: 16px;
  padding: 16px;
  border: 1px solid var(--dp-line);
  border-radius: 13px;
  background: var(--dp-panel);
}
.google-sheets-info-panel__heading h4 {
  margin: 0;
  color: var(--dp-text);
  font-size: 12px;
  font-weight: 750;
}
.google-sheets-info-panel__heading p {
  margin: 5px 0 0;
  color: var(--dp-text-dim);
  font-size: 11px;
  line-height: 1.5;
}
.google-sheets-info-grid {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  align-items: start;
  gap: 12px;
}
.google-sheets-field > span {
  color: var(--dp-text-2);
  font-size: 11px;
  font-weight: 650;
}
.google-sheets-field small {
  color: var(--dp-text-dim);
  font-size: 10px;
  line-height: 1.45;
}
.google-sheets-field code {
  color: var(--dp-accent);
  font-size: 10px;
}
.google-sheets-field--wide {
  margin-top: 16px;
}
.google-sheets-field--compact {
  width: min(100%, 220px);
}
.google-sheets-field input,
.google-sheets-field textarea,
.admin-settings-grid input {
  box-sizing: border-box;
  width: 100% !important;
  min-height: 42px !important;
  padding: 0 12px !important;
  border: 1px solid var(--dp-line) !important;
  border-radius: 10px !important;
  color: var(--dp-text) !important;
  background: var(--dp-bg) !important;
  font: inherit !important;
  font-size: 12px !important;
  transition:
    border-color 0.16s ease,
    box-shadow 0.16s ease;
}
.google-sheets-field textarea {
  min-height: 88px !important;
  padding: 10px 12px !important;
  resize: vertical;
}
.admin-settings-section--write .admin-settings-grid input:focus,
.google-sheets-field input:focus,
.google-sheets-field textarea:focus {
  border-color: var(--dp-accent) !important;
  outline: none;
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--dp-accent) 18%, transparent);
}
.service-account-status > div:first-child {
  width: auto;
  flex: 1;
}
.import-zone__empty {
  display: grid;
  justify-items: center;
  gap: 9px;
}
.import-zone__empty > div:first-of-type {
  margin: 0 !important;
  color: var(--dp-text) !important;
  font-size: 13px !important;
}
.import-zone__selected {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
}
.import-zone__file {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
  padding: 10px 12px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  background: var(--dp-panel-2);
}
.service-account-file-name {
  overflow: hidden;
  color: var(--dp-text);
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
@media (max-width: 720px) {
  .admin-settings-section__header,
  .admin-settings-section__body {
    padding: 16px;
  }
  .admin-settings-grid {
    grid-template-columns: minmax(0, 1fr);
  }
  .google-sheets-cell-grid,
  .google-sheets-cell-grid--read {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .google-sheets-section__footer {
    align-items: flex-start;
    flex-direction: column;
    margin: 0 16px 16px;
  }
}
@media (max-width: 480px) {
  .google-sheets-cell-grid,
  .google-sheets-cell-grid--read {
    grid-template-columns: minmax(0, 1fr);
  }
}

.admin-checkbox {
  width: 18px;
  height: 18px;
  accent-color: var(--dp-accent);
  cursor: pointer;
}

.admin-storm {
  margin-bottom: 24px;
  overflow: hidden;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel-2);
}
.admin-storm__head {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 16px 20px;
  border-bottom: 1px solid var(--dp-line);
  color: var(--dp-accent);
  background: var(--dp-panel-3);
}
.admin-storm__head h3 {
  margin: 0;
  color: var(--dp-text);
  font-size: 15px;
}
.admin-storm__body {
  display: grid;
  gap: 16px;
  padding: 20px;
}
.admin-storm__hint,
.admin-storm__next {
  margin: 0;
  color: var(--dp-text-dim);
  font-size: 12px;
}
.admin-storm__fields {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 12px 28px;
}
.admin-storm__toggle {
  display: flex;
  align-items: center;
  gap: 10px;
  color: var(--dp-text-2);
  font-size: 12px;
  cursor: pointer;
}
.admin-storm__time {
  display: flex;
  align-items: center;
  gap: 10px;
  color: var(--dp-text-2);
  font-size: 12px;
}
.admin-storm__time input {
  min-height: 40px;
  padding: 0 10px;
  border: 1px solid var(--dp-line);
  border-radius: 9px;
  color: var(--dp-text);
  background: var(--dp-bg);
  font: inherit;
  font-size: 13px;
  font-variant-numeric: tabular-nums;
}
.admin-storm--astreinte,
.admin-storm--auto {
  border-radius: 16px;
  box-shadow: 0 12px 32px color-mix(in srgb, var(--dp-bg) 35%, transparent);
}
.admin-storm--astreinte .admin-storm__head,
.admin-storm--auto .admin-storm__head {
  min-height: 58px;
  padding: 16px 22px;
}
.admin-storm--astreinte .admin-storm__head :deep(svg),
.admin-storm--auto .admin-storm__head :deep(svg) {
  box-sizing: content-box;
  padding: 8px;
  border: 1px solid color-mix(in srgb, var(--dp-accent) 28%, transparent);
  border-radius: 10px;
  background: color-mix(in srgb, var(--dp-accent) 12%, var(--dp-panel-3));
}
.admin-storm--astreinte .admin-storm__head h3,
.admin-storm--auto .admin-storm__head h3 {
  font-size: 15px;
  font-weight: 700;
  letter-spacing: 0.01em;
}
.admin-storm--astreinte .admin-storm__body,
.admin-storm--auto .admin-storm__body {
  gap: 18px;
  padding: 20px 22px 18px;
}
.admin-storm--astreinte .admin-storm__hint,
.admin-storm--auto .admin-storm__hint {
  max-width: 760px;
  line-height: 1.55;
}
.admin-storm--astreinte .admin-storm__fields {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  align-items: stretch;
  gap: 12px;
}
.admin-storm__time-card {
  display: grid;
  align-content: start;
  gap: 7px;
  min-width: 0;
  padding: 15px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  color: var(--dp-text-2);
  background: var(--dp-panel);
}
.admin-storm__time-card-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 10px;
}
.admin-storm__feature-toggle {
  display: inline-flex;
  flex: 0 0 auto;
  align-items: center;
  gap: 5px;
  color: var(--dp-text-dim);
  cursor: pointer;
  font-size: 10px;
  line-height: 1;
}
.admin-storm__feature-toggle .admin-checkbox {
  width: 14px;
  height: 14px;
  margin: 0;
}
.admin-storm__time-label {
  color: var(--dp-text);
  font-size: 12px;
  font-weight: 700;
  line-height: 1.4;
}
.admin-storm__time-help {
  min-height: 30px;
  color: var(--dp-text-dim);
  font-size: 11px;
  line-height: 1.4;
}
.admin-storm__time-control {
  display: flex;
  align-items: center;
  gap: 9px;
  margin-top: 3px;
  color: var(--dp-text-dim);
  font-size: 11px;
}
.admin-storm__time-control input {
  width: 92px;
  min-height: 42px;
  border-radius: 10px;
  font-size: 16px;
  font-weight: 700;
}
.admin-storm__schedule-card {
  display: grid;
  grid-template-columns: minmax(0, 1.4fr) 1px minmax(190px, 0.8fr);
  align-items: center;
  gap: 20px;
  padding: 16px 18px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: var(--dp-panel);
}
.admin-storm__toggle-card {
  display: flex;
  align-items: flex-start;
  gap: 12px;
  min-width: 0;
  color: var(--dp-text-2);
  cursor: pointer;
}
.admin-storm__toggle-copy {
  display: grid;
  align-content: start;
  gap: 7px;
}
.admin-storm__toggle-card .admin-checkbox {
  flex: 0 0 18px;
  align-self: flex-start;
  width: 18px;
  height: 18px;
  margin: 0;
  accent-color: var(--dp-accent);
}
.admin-storm__schedule-divider {
  width: 1px;
  height: 48px;
  background: var(--dp-line);
}
.admin-storm__schedule-time {
  display: grid;
  gap: 8px;
  min-width: 0;
}
.admin-storm__state {
  margin-left: auto;
  padding: 5px 9px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  color: var(--dp-text-dim);
  background: var(--dp-panel-2);
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.04em;
  text-transform: uppercase;
}
.admin-storm__state--on {
  border-color: var(--dp-success-line);
  color: var(--dp-success);
  background: var(--dp-success-soft);
}
.admin-storm__schedule-time .admin-storm__time-control input {
  width: 130px;
}
.admin-storm--auto .admin-storm__footer {
  padding-top: 2px;
}
.admin-storm--astreinte .admin-storm__footer {
  padding-top: 2px;
}
/* Aperçu du nom : reprend les styles de Sidebar.vue (.sidebar__brand…). */
/* Mêmes couleurs et proportions que components/Sidebar.vue. */
.admin-branding__sidebar {
  flex: none;
  width: 230px;
  max-width: 42%;
  overflow: hidden;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  background:
    radial-gradient(
      120% 40% at 0% 0%,
      color-mix(in srgb, var(--dp-accent) 7%, transparent),
      transparent 70%
    ),
    var(--dp-panel-2);
}
.admin-branding__sidebar-brand {
  display: flex;
  align-items: center;
  gap: 10px;
  height: 56px;
  padding: 0 15px;
  border-bottom: 1px solid var(--dp-line);
}
.admin-branding__sidebar-brand img {
  flex: none;
  width: 30px;
  height: auto;
  filter: drop-shadow(0 2px 6px rgba(0, 0, 0, 0.35));
}
.admin-branding__sidebar-name {
  min-width: 0;
  overflow: hidden;
  color: var(--dp-text);
  font-size: 14px;
  font-weight: 800;
  letter-spacing: 0.04em;
  text-overflow: ellipsis;
  text-transform: uppercase;
  white-space: nowrap;
}
.admin-branding__sidebar-version {
  flex: none;
  margin-left: auto;
  padding: 2px 6px;
  border: 1px solid var(--dp-accent-line);
  border-radius: 999px;
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
  font-size: 9.5px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}
.admin-branding__sidebar-nav {
  display: grid;
  gap: 2px;
  padding: 12px 8px 10px;
  -webkit-mask-image: linear-gradient(180deg, #000 55%, transparent);
  mask-image: linear-gradient(180deg, #000 55%, transparent);
}
.admin-branding__sidebar-group {
  margin: 0 0 5px;
  padding: 0 10px;
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.1em;
  text-transform: uppercase;
}
.admin-branding__sidebar-nav span {
  position: relative;
  display: flex;
  align-items: center;
  gap: 10px;
  min-height: 38px;
  padding: 4px 8px 4px 5px;
  border-radius: 9px;
  color: var(--dp-text-2);
  font-size: 13px;
  font-weight: 600;
}
.admin-branding__sidebar-nav i {
  display: grid;
  width: 30px;
  height: 30px;
  place-items: center;
  border-radius: 8px;
  font-style: normal;
}
.admin-branding__sidebar-nav .is-active {
  color: var(--dp-text);
  background: var(--dp-accent-soft);
}
.admin-branding__sidebar-nav .is-active i {
  color: var(--dp-accent);
}
.admin-branding__title {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  margin-bottom: 2px;
}
.admin-branding__badge {
  padding: 2px 8px;
  border: 1px solid var(--dp-line);
  border-radius: 999px;
  color: var(--dp-text-dim);
  font-size: 10px;
  font-weight: 650;
}
.admin-branding__badge--custom {
  border-color: color-mix(in srgb, var(--dp-accent) 40%, transparent);
  color: var(--dp-accent);
  background: color-mix(in srgb, var(--dp-accent) 12%, transparent);
}
.admin-branding__name-row {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}
.admin-branding__field {
  display: flex;
  flex: 1 1 260px;
  max-width: 420px;
  min-height: 38px;
  align-items: center;
  gap: 8px;
  padding: 0 12px;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  color: var(--dp-text-dim);
  background: var(--dp-bg);
  transition:
    border-color 0.15s ease,
    box-shadow 0.15s ease;
}
.admin-branding__field:focus-within {
  border-color: var(--dp-accent);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--dp-accent) 22%, transparent);
  color: var(--dp-accent);
}
.admin-branding__field input {
  flex: 1;
  min-width: 0;
  height: 36px;
  padding: 0;
  border: 0;
  outline: none;
  color: var(--dp-text);
  background: transparent;
  font: inherit;
  font-size: 13px;
  font-weight: 600;
}
.admin-branding__field input::placeholder {
  color: var(--dp-text-dim);
  font-weight: 400;
}
.admin-branding__count {
  flex: none;
  color: var(--dp-text-dim);
  font-size: 10px;
  font-variant-numeric: tabular-nums;
}
.admin-branding__grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(380px, 1fr));
  gap: 16px;
}
.admin-branding__card {
  display: flex;
  align-items: center;
  gap: 18px;
  padding: 14px;
  border: 1px solid var(--dp-line);
  border-radius: 12px;
  background: color-mix(in srgb, var(--dp-bg) 40%, transparent);
}
.admin-branding__preview {
  flex: none;
  display: grid;
  place-items: center;
  height: 132px;
  overflow: hidden;
  border: 1px solid var(--dp-line);
  border-radius: 10px;
  background: color-mix(in srgb, var(--dp-bg) 70%, transparent);
}
/* Logo : carré, image entière, damier discret pour voir la transparence. */
.admin-branding__preview--logo {
  aspect-ratio: 1;
  padding: 14px;
  background-color: color-mix(in srgb, var(--dp-bg) 70%, transparent);
  background-image: repeating-conic-gradient(
    color-mix(in srgb, var(--dp-line) 55%, transparent) 0% 25%,
    transparent 0% 50%
  );
  background-position: 50%;
  background-size: 16px 16px;
}
.admin-branding__preview--logo img {
  width: 100%;
  height: 100%;
  object-fit: contain;
}
/* Fond : au format d'un écran, comme sur le site. */
.admin-branding__preview--background {
  aspect-ratio: 16 / 9;
}
.admin-branding__preview--background img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}
.admin-branding__info {
  display: grid;
  flex: 1;
  min-width: 0;
  gap: 12px;
}
.admin-branding__meta {
  display: grid;
  gap: 4px;
}
.admin-branding__actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}
@media (max-width: 520px) {
  .admin-branding__card {
    flex-direction: column;
    align-items: stretch;
  }
  .admin-branding__preview {
    align-self: center;
  }
  .admin-branding__sidebar {
    width: auto;
    max-width: none;
  }
}
.admin-storm__footer {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}
@media (max-width: 900px) {
  .admin-storm--astreinte .admin-storm__fields {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}
@media (max-width: 560px) {
  .admin-storm--astreinte .admin-storm__body {
    padding: 16px;
  }
  .admin-storm--astreinte .admin-storm__fields {
    grid-template-columns: minmax(0, 1fr);
  }
  .admin-storm--auto .admin-storm__body {
    padding: 16px;
  }
  .admin-storm__schedule-card {
    grid-template-columns: minmax(0, 1fr);
    gap: 14px;
    padding: 15px;
  }
  .admin-storm__schedule-divider {
    width: 100%;
    height: 1px;
  }
  .admin-storm__time-help {
    min-height: 0;
  }
}
</style>
