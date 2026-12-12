<script setup lang="ts">
definePageMeta({ layout: "dispatch" });
useHead({ title: "Agenda" });

type View = "day" | "week" | "month" | "year" | "agenda";
type EventItem = {
  id: number;
  calendar_id?: number | null;
  /** Employé visé (congé, anniversaire). */
  employee_id?: number | null;
  title: string;
  starts_at: string;
  ends_at: string | null;
  all_day: boolean;
  location: string | null;
  description: string | null;
  color: string;
  is_automatic?: boolean;
};

const requestHeaders = import.meta.server
  ? useRequestHeaders(["cookie"])
  : undefined;
const { data: currentUser, refresh: refreshCurrentUser } = await useAsyncData(
  "agenda-current-user",
  async () => {
    try {
      return await $fetch<{
        is_super_admin: boolean;
        grade_permissions: string[];
      }>("/api/me", { credentials: "include", headers: requestHeaders });
    } catch {
      return null;
    }
  },
);

const views: { value: View; label: string; icon: string }[] = [
  { value: "day", label: "Jour", icon: "lucide:calendar" },
  { value: "week", label: "Semaine", icon: "lucide:columns-3" },
  { value: "month", label: "Mois", icon: "lucide:calendar-days" },
  { value: "year", label: "Année", icon: "lucide:calendar-range" },
  { value: "agenda", label: "À venir", icon: "lucide:list" },
];

const dayNames = ["Lun", "Mar", "Mer", "Jeu", "Ven", "Sam", "Dim"];
const cursor = ref(new Date());
const view = ref<View>("month");
const events = ref<EventItem[]>([]);
const loading = ref(true);
const loadError = ref("");
const actionError = ref("");
const authRequired = ref(false);
const canManageEvents = computed(() =>
  Boolean(
    currentUser.value?.is_super_admin ||
    currentUser.value?.grade_permissions.includes("agenda.manage_events"),
  ),
);
const editorOpen = ref(false);
const saving = ref(false);
const deleting = ref(false);
const birthdaysEnabled = ref(true);
const editingEvent = ref<EventItem | null>(null);
const viewingEvent = ref<EventItem | null>(null);
const deleteTarget = ref<EventItem | null>(null);

const form = reactive({
  title: "",
  starts_at: "",
  ends_at: "",
  all_day: false,
  location: "",
  description: "",
  color: "#58ad7b",
  calendar_id: null as number | null,
  /** Congé : employé visé (le titre se remplit tout seul, modifiable). */
  employee_id: null as number | null,
});

type AgendaEmployee = { id: number; name: string };
/** Employés actifs proposés pour un congé (chargés à la première ouverture). */
const leaveEmployees = ref<AgendaEmployee[]>([]);
let leaveEmployeesLoaded = false;
async function loadLeaveEmployees() {
  if (leaveEmployeesLoaded) return;
  try {
    leaveEmployees.value = await $fetch<AgendaEmployee[]>("/api/agenda/employees", {
      credentials: "include",
    });
    leaveEmployeesLoaded = true;
  } catch {
    /* Liste indisponible : le titre reste saisissable à la main. */
  }
}

/** L'agenda choisi dans la fenêtre est celui des congés. */
const isLeaveForm = computed(
  () => calendars.value.find((item) => item.id === form.calendar_id)?.is_leave === true,
);

function leaveTitle(employeeId: number | null) {
  const employee = leaveEmployees.value.find((item) => item.id === employeeId);
  return employee ? `Congé de ${employee.name}` : "";
}

/** Choix de l'employé : le titre suit tant qu'il n'a pas été modifié à la main. */
function pickLeaveEmployee(employeeId: number | null) {
  const previous = leaveTitle(form.employee_id);
  form.employee_id = employeeId;
  if (!form.title.trim() || form.title === previous) form.title = leaveTitle(employeeId);
}

const monthFormatter = new Intl.DateTimeFormat("fr-FR", {
  month: "long",
  year: "numeric",
});
const yearMonthFormatter = new Intl.DateTimeFormat("fr-FR", { month: "long" });
const dateFormatter = new Intl.DateTimeFormat("fr-FR", {
  weekday: "long",
  day: "numeric",
  month: "long",
  year: "numeric",
});
const shortDateFormatter = new Intl.DateTimeFormat("fr-FR", {
  day: "numeric",
  month: "short",
});
const monthLabel = computed(() => monthFormatter.format(cursor.value));
/** Change à minuit (useToday) : « aujourd'hui » se déplace sans F5. */
const today = useToday();
const todayKey = computed(() => {
  void today.value;
  return dateKey(new Date());
});
// La vue affichait aujourd'hui : elle suit le nouveau jour.
watch(today, (_value, previous) => {
  if (previous && dateKey(cursor.value) === previous)
    cursor.value = new Date();
});
const periodLabel = computed(() => {
  if (view.value === "year") return String(cursor.value.getFullYear());
  if (view.value === "day") return dateFormatter.format(cursor.value);
  if (view.value === "week") {
    const first = weekDays.value[0];
    const last = weekDays.value[6];
    if (!first || !last) return monthLabel.value;
    return first.getMonth() === last.getMonth()
      ? `${first.getDate()} – ${new Intl.DateTimeFormat("fr-FR", { day: "numeric", month: "long", year: "numeric" }).format(last)}`
      : `${shortDateFormatter.format(first)} – ${new Intl.DateTimeFormat("fr-FR", { day: "numeric", month: "long", year: "numeric" }).format(last)}`;
  }
  return monthLabel.value;
});

function pad(value: number) {
  return String(value).padStart(2, "0");
}

function dateKey(date: Date) {
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

function startOfWeek(date: Date) {
  const result = new Date(date);
  result.setHours(0, 0, 0, 0);
  result.setDate(result.getDate() - ((result.getDay() + 6) % 7));
  return result;
}

const weekDays = computed(() => {
  const first = startOfWeek(cursor.value);
  return Array.from({ length: 7 }, (_, index) => {
    const date = new Date(first);
    date.setDate(first.getDate() + index);
    return date;
  });
});

const monthDays = computed(() => {
  const first = new Date(
    cursor.value.getFullYear(),
    cursor.value.getMonth(),
    1,
  );
  const start = startOfWeek(first);
  const dayCount = new Date(
    cursor.value.getFullYear(),
    cursor.value.getMonth() + 1,
    0,
  ).getDate();
  const cellCount = Math.ceil((((first.getDay() + 6) % 7) + dayCount) / 7) * 7;

  return Array.from({ length: cellCount }, (_, index) => {
    const date = new Date(start);
    date.setDate(start.getDate() + index);
    return date;
  });
});

const visibleEvents = computed(() =>
  events.value.filter((event) => {
    if (event.is_automatic) return birthdaysEnabled.value;
    const item = calendarOf(event);
    return item ? isCalendarShown(item.id) : true;
  }),
);
const upcomingEvents = computed(() =>
  visibleEvents.value
    .filter((event) => {
      const todayStart = new Date();
      todayStart.setHours(0, 0, 0, 0);
      const startsAt = new Date(event.starts_at);
      return event.ends_at
        ? new Date(event.ends_at) > todayStart
        : startsAt >= todayStart;
    })
    .sort((a, b) => Date.parse(a.starts_at) - Date.parse(b.starts_at)),
);
const agendaDays = computed(() => {
  const groups = new Map<string, { date: Date; events: EventItem[] }>();
  for (const event of upcomingEvents.value) {
    const startsAt = new Date(event.starts_at);
    const date = dateKey(startsAt) < todayKey.value ? new Date() : startsAt;
    const key = dateKey(date);
    const group = groups.get(key) ?? { date, events: [] };
    group.events.push(event);
    groups.set(key, group);
  }
  return [...groups.values()];
});

function eventsFor(date: Date) {
  return visibleEvents.value
    .filter((event) => eventOccursOnDate(event, date))
    .sort((a, b) => Date.parse(a.starts_at) - Date.parse(b.starts_at));
}

function miniDayLabel(date: Date) {
  const dayEvents = eventsFor(date);
  if (!dayEvents.length) return formatDay(date);

  const eventCount = dayEvents.length;
  const titles = dayEvents
    .slice(0, 3)
    .map((event) => event.title)
    .join(", ");
  const remaining = eventCount > 3 ? ` et ${eventCount - 3} autre(s)` : "";
  return `${formatDay(date)} · ${eventCount} événement${eventCount > 1 ? "s" : ""} : ${titles}${remaining}`;
}

function eventOccursOnDate(event: EventItem, date: Date) {
  const dayStart = new Date(date);
  dayStart.setHours(0, 0, 0, 0);
  const dayEnd = new Date(dayStart);
  dayEnd.setDate(dayEnd.getDate() + 1);

  const startsAt = new Date(event.starts_at);
  if (!event.ends_at) return dateKey(startsAt) === dateKey(date);

  const endsAt = new Date(event.ends_at);
  return startsAt < dayEnd && endsAt > dayStart;
}

function eventTime(event: EventItem, date = new Date(event.starts_at)) {
  if (event.all_day) return "";

  const timeFormatter = new Intl.DateTimeFormat("fr-FR", {
    hour: "2-digit",
    minute: "2-digit",
  });
  const startsAt = new Date(event.starts_at);
  if (!event.ends_at) return timeFormatter.format(startsAt);

  const endsAt = new Date(event.ends_at);
  const startDay = dateKey(startsAt);
  const endDay = dateKey(endsAt);
  const currentDay = dateKey(date);

  if (startDay === endDay)
    return `${timeFormatter.format(startsAt)} à ${timeFormatter.format(endsAt)}`;
  if (currentDay === startDay) {
    return `${timeFormatter.format(startsAt)} → jusqu’au ${shortDateFormatter.format(endsAt)} à ${timeFormatter.format(endsAt)}`;
  }
  if (currentDay === endDay) return `Fin ${timeFormatter.format(endsAt)}`;
  return "Suite";
}

function formatEventDateRange(event: EventItem) {
  const dateFormatter = new Intl.DateTimeFormat("fr-FR", {
    weekday: "long",
    day: "numeric",
    month: "long",
    year: "numeric",
  });
  const timeFormatter = new Intl.DateTimeFormat("fr-FR", {
    hour: "2-digit",
    minute: "2-digit",
  });

  const startsAt = new Date(event.starts_at);
  const startDate = dateFormatter.format(startsAt);
  const startTime = timeFormatter.format(startsAt);

  if (event.all_day) {
    if (!event.ends_at || dateKey(startsAt) === dateKey(new Date(event.ends_at))) {
      return `Toute la journée - ${startDate}`;
    }

    const endsAt = new Date(event.ends_at);
    return `Toute la journée - du ${startDate} au ${dateFormatter.format(endsAt)}`;
  }

  if (!event.ends_at) return `${startDate} à ${startTime}`;

  const endsAt = new Date(event.ends_at);
  const endDate = dateFormatter.format(endsAt);
  const endTime = timeFormatter.format(endsAt);

  if (dateKey(startsAt) === dateKey(endsAt)) {
    return `${startDate} de ${startTime} à ${endTime}`;
  }

  return `Du ${startDate} à ${startTime} au ${endDate} à ${endTime}`;
}

function formatDay(date: Date) {
  return dateFormatter.format(date);
}

function movePeriod(amount: number) {
  const next = new Date(cursor.value);
  if (view.value === "year") next.setFullYear(next.getFullYear() + amount);
  else if (view.value === "month" || view.value === "agenda")
    next.setMonth(next.getMonth() + amount);
  else if (view.value === "week") next.setDate(next.getDate() + amount * 7);
  else next.setDate(next.getDate() + amount);
  cursor.value = next;
}

function goToToday() {
  cursor.value = new Date();
}

function toLocalDateTime(value: string) {
  const date = new Date(value);
  date.setMinutes(date.getMinutes() - date.getTimezoneOffset());
  return date.toISOString().slice(0, 16);
}

function openEditor(date = cursor.value, event?: EventItem) {
  if (!canManageEvents.value) return;
  viewingEvent.value = null;
  editingEvent.value = event ?? null;
  form.title = event?.title ?? "";
  form.employee_id = event?.employee_id ?? null;
  void loadLeaveEmployees();
  form.location = event?.location ?? "";
  form.description = event?.description ?? "";
  const defaultCalendar =
    calendars.value.find((item) => isCalendarShown(item.id)) ?? calendars.value[0];
  form.calendar_id = event ? (calendarOf(event)?.id ?? null) : (defaultCalendar?.id ?? null);
  form.color = event?.color ?? defaultCalendar?.color ?? "#58ad7b";
  form.all_day = event?.all_day ?? false;
  if (form.all_day) {
    form.starts_at = event ? dateKey(new Date(event.starts_at)) : dateKey(date);
    form.ends_at =
      event?.ends_at ? dateKey(new Date(event.ends_at)) : dateKey(date);
  } else {
    form.starts_at = event
      ? toLocalDateTime(event.starts_at)
      : `${dateKey(date)}T09:00`;
    form.ends_at = event?.ends_at ? toLocalDateTime(event.ends_at) : "";
    if (!event && defaultCalendar?.is_leave) applyDefaultHours(undefined, defaultCalendar);
  }
  actionError.value = "";
  editorOpen.value = true;
}

function openEventDetails(event: EventItem) {
  viewingEvent.value = event;
  actionError.value = "";
}

function closeEventDetails() {
  viewingEvent.value = null;
}

function closeEditor() {
  if (saving.value || deleting.value) return;
  editorOpen.value = false;
  editingEvent.value = null;
}

function isUnauthorized(cause: unknown) {
  if (typeof cause !== "object" || cause === null) return false;
  return (
    ("status" in cause && cause.status === 401) ||
    ("statusCode" in cause && cause.statusCode === 401)
  );
}

async function loadEvents() {
  loading.value = true;
  loadError.value = "";
  authRequired.value = false;
  try {
    const year = cursor.value.getFullYear();
    const start = new Date(year - 1, 0, 1).toISOString();
    const end = new Date(year + 3, 0, 1).toISOString();
    events.value = await $fetch<EventItem[]>("/api/agenda/events", {
      credentials: "include",
      query: { start, end },
    });
  } catch (cause) {
    events.value = [];
    authRequired.value = isUnauthorized(cause);
    loadError.value = authRequired.value
      ? "Connectez-vous pour consulter l’agenda."
      : "Les événements ne sont pas disponibles pour le moment.";
  } finally {
    loading.value = false;
  }
}

watch(
  () => cursor.value.getFullYear(),
  () => void loadEvents(),
);
useLiveRefresh(() => loadEvents(), { paths: ["/api/agenda", "/api/employee"] });
useLiveRefresh(() => loadCalendars(), { paths: ["/api/agenda", "/api/me", "/api/admin", "/api/auth", "/api/direction", "/api/employee"] });
// Droits du compte en direct : un grade qui gagne ou perd un droit (Direction),
// ou un employé qui change de grade, s'applique sans recharger la page.
const LIVE_RIGHTS_PATHS = ["/api/me", "/api/direction", "/api/employee", "/api/admin", "/api/auth"];
useLiveRefresh(() => refreshCurrentUser(), { paths: LIVE_RIGHTS_PATHS });

function toggleAllDay() {
  if (form.all_day) {
    const startDate = form.starts_at ? form.starts_at.slice(0, 10) : dateKey(cursor.value);
    const endDate = form.ends_at ? form.ends_at.slice(0, 10) : startDate;
    form.starts_at = startDate;
    form.ends_at = endDate;
  } else {
    const startDate = form.starts_at || `${dateKey(cursor.value)}T09:00`;
    const endDate = form.ends_at || startDate;
    form.starts_at = startDate.includes("T") ? startDate : `${startDate}T09:00`;
    form.ends_at = endDate.includes("T") ? endDate : `${endDate}T10:00`;
  }
}

async function saveEvent() {
  if (!canManageEvents.value) return;
  actionError.value = "";
  const leaveEmployee = isLeaveForm.value ? form.employee_id : null;
  if (isLeaveForm.value && leaveEmployee === null && !form.title.trim()) {
    actionError.value = "Choisissez l’employé en congé.";
    return;
  }
  if ((!form.title.trim() && leaveEmployee === null) || !form.starts_at) {
    actionError.value = "Renseignez un titre et une date de début.";
    return;
  }
  if (form.ends_at && new Date(form.ends_at) < new Date(form.starts_at)) {
    actionError.value = "La fin doit être après le début.";
    return;
  }

  saving.value = true;
  const startsAt = form.all_day
    ? new Date(`${form.starts_at}T00:00:00`)
    : new Date(form.starts_at);
  const endsAt = form.ends_at
    ? form.all_day
      ? new Date(`${form.ends_at}T23:59:59`)
      : new Date(form.ends_at)
    : null;
  const body = {
    title: form.title.trim(),
    location: form.location.trim() || null,
    description: form.description.trim() || null,
    color: form.color,
    calendar_id: form.calendar_id,
    employee_id: leaveEmployee,
    all_day: form.all_day,
    starts_at: startsAt.toISOString(),
    ends_at: endsAt?.toISOString() ?? null,
  };

  try {
    if (editingEvent.value) {
      await $fetch(`/api/agenda/events/${editingEvent.value.id}`, {
        method: "PATCH",
        credentials: "include",
        body,
      });
    } else {
      await $fetch("/api/agenda/events", {
        method: "POST",
        credentials: "include",
        body,
      });
    }
    editorOpen.value = false;
    editingEvent.value = null;
    await loadEvents();
  } catch {
    actionError.value =
      "Enregistrement impossible. Vérifiez votre connexion puis réessayez.";
  } finally {
    saving.value = false;
  }
}

function requestDeleteEvent(event: EventItem) {
  if (!canManageEvents.value) return;
  viewingEvent.value = null;
  deleteTarget.value = event;
  actionError.value = "";
}

async function removeEvent() {
  const event = deleteTarget.value;
  if (!event || !canManageEvents.value || deleting.value) return;
  deleting.value = true;
  try {
    await $fetch(`/api/agenda/events/${event.id}`, {
      method: "DELETE",
      credentials: "include",
    });
    if (editingEvent.value?.id === event.id) {
      editorOpen.value = false;
      editingEvent.value = null;
    }
    deleteTarget.value = null;
    await loadEvents();
  } catch {
    actionError.value = "Suppression impossible. Veuillez réessayer.";
  } finally {
    deleting.value = false;
  }
}

function eventsInMonth(year: number, month: number) {
  const firstDay = new Date(year, month, 1);
  const firstDayOfNextMonth = new Date(year, month + 1, 1);
  return visibleEvents.value.filter((event) => {
    const startsAt = new Date(event.starts_at);
    if (!event.ends_at)
      return startsAt >= firstDay && startsAt < firstDayOfNextMonth;
    const endsAt = new Date(event.ends_at);
    return startsAt < firstDayOfNextMonth && endsAt > firstDay;
  });
}

const yearMonths = computed(() => {
  const year = cursor.value.getFullYear();

  return Array.from({ length: 12 }, (_, month) => {
    const firstDay = new Date(year, month, 1);
    const leadingDays = (firstDay.getDay() + 6) % 7;
    const dayCount = new Date(year, month + 1, 0).getDate();
    const days = Array.from({ length: 42 }, (_, index) => {
      const day = index - leadingDays + 1;
      if (day < 1 || day > dayCount) return null;

      const date = new Date(year, month, day);
      const dayEvents = eventsFor(date);
      const titles = dayEvents
        .slice(0, 3)
        .map((event) => event.title)
        .join(", ");
      const remaining =
        dayEvents.length > 3 ? ` et ${dayEvents.length - 3} autre(s)` : "";

      return {
        day,
        date,
        eventCount: dayEvents.length,
        label: dayEvents.length
          ? `${formatDay(date)} · ${dayEvents.length} événement${dayEvents.length > 1 ? "s" : ""} : ${titles}${remaining}`
          : formatDay(date),
      };
    });

    return {
      name: yearMonthFormatter.format(firstDay),
      days,
      eventCount: eventsInMonth(year, month).length,
    };
  });
});

function openMonth(month: number) {
  cursor.value = new Date(cursor.value.getFullYear(), month, 1);
  view.value = "month";
}

function onKeyDown(event: KeyboardEvent) {
  if (event.key !== "Escape") return;
  if (dayPopover.value) {
    closeDayPopover();
    return;
  }
  if (deleteTarget.value) {
    if (!deleting.value) deleteTarget.value = null;
    return;
  }
  if (viewingEvent.value) {
    closeEventDetails();
    return;
  }
  if (editorOpen.value) closeEditor();
}

// --- Vue Mois : autant d'événements que la case en contient, puis « + x autres » ---

const monthDaysEl = ref<HTMLElement | null>(null);
/** Place des événements dans une case : hauteur dispo, d'un événement, écart, ligne « + x ». */
const monthFit = ref({ available: 0, event: 22, gap: 3, more: 13 });

function measureMonth() {
  const day = monthDaysEl.value?.querySelector<HTMLElement>(".month-day");
  if (!day) return;
  const style = getComputedStyle(day);
  const number = day.querySelector<HTMLElement>(".month-day__number");
  const events = day.querySelector<HTMLElement>(".month-day__events");
  const sample = monthDaysEl.value?.querySelector<HTMLElement>(".month-event");
  const more = monthDaysEl.value?.querySelector<HTMLElement>(".month-day__more");
  const eventsStyle = events ? getComputedStyle(events) : null;
  monthFit.value = {
    available:
      day.clientHeight -
      parseFloat(style.paddingTop) -
      parseFloat(style.paddingBottom) -
      (number?.offsetHeight ?? 25) -
      (eventsStyle ? parseFloat(eventsStyle.marginTop) : 3),
    event: sample?.offsetHeight || monthFit.value.event,
    gap: eventsStyle ? parseFloat(eventsStyle.rowGap) || 0 : 3,
    more: more?.offsetHeight || monthFit.value.more,
  };
}

/** Nombre d'événements affichés dans une case de `total` événements. */
function monthVisibleCount(total: number) {
  const { available, event, gap, more } = monthFit.value;
  if (available <= 0) return Math.min(total, 3);
  const all = Math.floor((available + gap) / (event + gap));
  if (total <= all) return total;
  // Il faut aussi la ligne « + x autres ».
  return Math.max(0, Math.floor((available - more) / (event + gap)));
}

/** « + x autres » : tous les événements du jour dans une fenêtre posée sur la case. */
const dayPopover = ref<{ date: Date; top: number; left: number; width: number } | null>(null);
const dayPopoverEl = ref<HTMLElement | null>(null);

function openDayPopover(date: Date, event: MouseEvent) {
  const cell = (event.currentTarget as HTMLElement).closest(".month-day") as HTMLElement | null;
  const rect = (cell ?? (event.currentTarget as HTMLElement)).getBoundingClientRect();
  const width = Math.max(rect.width + 24, 260);
  dayPopover.value = {
    date,
    width,
    left: Math.min(Math.max(8, rect.left - 12), window.innerWidth - width - 8),
    top: Math.max(8, rect.top - 8),
  };
  nextTick(() => {
    // Ne dépasse pas en bas de l'écran : remonte si besoin.
    const element = dayPopoverEl.value;
    if (!element || !dayPopover.value) return;
    const overflow = element.getBoundingClientRect().bottom - (window.innerHeight - 8);
    if (overflow > 0) dayPopover.value.top = Math.max(8, dayPopover.value.top - overflow);
    element.focus();
  });
}

function closeDayPopover() {
  dayPopover.value = null;
}

function addFromPopover() {
  const date = dayPopover.value?.date;
  closeDayPopover();
  if (date) openEditor(date);
}

function openFromPopover(event: EventItem) {
  closeDayPopover();
  openEventDetails(event);
}

function onPopoverOutside(event: PointerEvent) {
  if (dayPopover.value && !dayPopoverEl.value?.contains(event.target as Node)) closeDayPopover();
}

// --- Vues Semaine et Jour : grille horaire ---
const HOUR_HEIGHT = 52;
const HOURS = Array.from({ length: 24 }, (_, hour) => hour);
const DAY_MS = 24 * 60 * 60 * 1000;
const hourLabel = (hour: number) => `${pad(hour)}:00`;
const timeGridDays = computed(() =>
  view.value === "week" ? weekDays.value : [new Date(cursor.value)],
);

function startOfDay(date: Date) {
  const result = new Date(date);
  result.setHours(0, 0, 0, 0);
  return result;
}

/** En haut de la grille : la journée entière, ou 24 h et plus. */
function isBannerEvent(event: EventItem) {
  if (event.all_day) return true;
  if (!event.ends_at) return false;
  return Date.parse(event.ends_at) - Date.parse(event.starts_at) >= DAY_MS;
}
function bannerEventsFor(date: Date) {
  return eventsFor(date).filter(isBannerEvent);
}

type PlacedEvent = {
  event: EventItem;
  start: number;
  end: number;
  col: number;
  cols: number;
};
/**
 * Événements à l'heure du jour, placés dans la grille : minutes depuis minuit
 * (coupées au jour), et colonnes côte à côte quand ils se chevauchent.
 */
function timedFor(date: Date): PlacedEvent[] {
  const dayStart = startOfDay(date).getTime();
  const dayEnd = dayStart + DAY_MS;
  const items = eventsFor(date)
    .filter((event) => !isBannerEvent(event))
    .map((event) => {
      const rawStart = Date.parse(event.starts_at);
      const start = Math.max(rawStart, dayStart);
      const rawEnd = event.ends_at ? Date.parse(event.ends_at) : rawStart + 3600_000;
      const end = Math.min(Math.max(rawEnd, start + 30 * 60_000), dayEnd);
      return {
        event,
        start: (start - dayStart) / 60_000,
        end: (end - dayStart) / 60_000,
      };
    })
    .sort((a, b) => a.start - b.start || b.end - a.end);
  const placed: PlacedEvent[] = [];
  let cluster: PlacedEvent[] = [];
  let columnEnds: number[] = [];
  let clusterEnd = -1;
  const flush = () => {
    for (const item of cluster) item.cols = columnEnds.length;
    cluster = [];
    columnEnds = [];
  };
  for (const item of items) {
    if (item.start >= clusterEnd) {
      flush();
      clusterEnd = -1;
    }
    let col = columnEnds.findIndex((end) => end <= item.start);
    if (col === -1) {
      col = columnEnds.length;
      columnEnds.push(item.end);
    } else {
      columnEnds[col] = item.end;
    }
    clusterEnd = Math.max(clusterEnd, item.end);
    const entry = { ...item, col, cols: 1 };
    placed.push(entry);
    cluster.push(entry);
  }
  flush();
  return placed;
}
const timedByDay = computed(
  () => new Map(timeGridDays.value.map((date) => [dateKey(date), timedFor(date)])),
);
const hasBanners = computed(() =>
  timeGridDays.value.some((date) => bannerEventsFor(date).length > 0),
);

function placedStyle(item: PlacedEvent) {
  const height = Math.max(((item.end - item.start) / 60) * HOUR_HEIGHT - 3, 22);
  return {
    "--event-color": item.event.color || "#58ad7b",
    top: `${(item.start / 60) * HOUR_HEIGHT + 1}px`,
    height: `${height}px`,
    left: `calc(${(item.col / item.cols) * 100}% + 2px)`,
    width: `calc(${100 / item.cols}% - 4px)`,
  };
}
const placedIsShort = (item: PlacedEvent) => item.end - item.start < 50;

/** Ligne rouge de l'heure actuelle (mise à jour chaque minute). */
const nowMinutes = ref(0);
function updateNow() {
  const now = new Date();
  nowMinutes.value = now.getHours() * 60 + now.getMinutes();
}
let nowTimer: ReturnType<typeof setInterval> | null = null;

const timeGridEl = ref<HTMLElement | null>(null);
/** En arrivant sur la grille : une heure avant maintenant, sinon 8 h. */
function scrollTimeGrid() {
  const element = timeGridEl.value;
  if (!element) return;
  const showsToday = timeGridDays.value.some((date) => dateKey(date) === todayKey.value);
  const hour = showsToday ? Math.max(Math.floor(nowMinutes.value / 60) - 1, 0) : 8;
  element.scrollTop = hour * HOUR_HEIGHT;
}
watch(
  [view, timeGridEl],
  () => {
    if (view.value === "week" || view.value === "day") nextTick(scrollTimeGrid);
  },
);

/** Clic sur une case vide : nouvel événement à cette heure-là. */
function onSlotClick(date: Date, mouse: MouseEvent) {
  if (!canManageEvents.value) return;
  const target = mouse.currentTarget as HTMLElement;
  const offset = mouse.clientY - target.getBoundingClientRect().top;
  const half = Math.min(Math.max(Math.floor(offset / (HOUR_HEIGHT / 2)), 0), 47);
  const hour = Math.floor(half / 2);
  const minutes = half % 2 ? "30" : "00";
  openEditor(date);
  form.starts_at = `${dateKey(date)}T${pad(hour)}:${minutes}`;
  const endHalf = Math.min(half + 2, 47);
  form.ends_at = `${dateKey(date)}T${pad(Math.floor(endHalf / 2))}:${endHalf % 2 ? "30" : "00"}`;
}

// --- Vue À venir ---
const upcomingDayFormatter = new Intl.DateTimeFormat("fr-FR", {
  weekday: "long",
  day: "numeric",
  month: "long",
});
/** « Aujourd'hui », « Demain », « Dans 3 jours »… */
function relativeDay(date: Date) {
  void todayKey.value;
  const diff = Math.round(
    (startOfDay(date).getTime() - startOfDay(new Date()).getTime()) / DAY_MS,
  );
  if (diff <= 0) return "Aujourd’hui";
  if (diff === 1) return "Demain";
  if (diff < 7) return `Dans ${diff} jours`;
  if (diff < 14) return "La semaine prochaine";
  return `Dans ${Math.round(diff / 7)} semaines`;
}
function upcomingTime(event: EventItem, date: Date) {
  if (event.all_day) return "Journée";
  return eventTime(event, date);
}

// --- Agendas (Événements, Congés…) ---
type CalendarItem = {
  id: number;
  name: string;
  color: string;
  position: number;
  event_count: number;
  /** Agenda des congés : permanent, ses événements visent un employé. */
  is_leave?: boolean;
};
const calendars = ref<CalendarItem[]>([]);
/** « Gérer l'hôpital » (ou Direction, super-admin) : ajouter, modifier, supprimer. */
const canManageCalendars = ref(false);
const HIDDEN_CALENDARS_KEY = "agenda-hidden-calendars";
/** Agendas masqués : gardés dans ce navigateur. */
const hiddenCalendars = ref<number[]>([]);

async function loadCalendars() {
  try {
    const data = await $fetch<{ calendars: CalendarItem[]; can_manage: boolean }>(
      "/api/agenda/calendars",
      { credentials: "include" },
    );
    calendars.value = data.calendars;
    canManageCalendars.value = data.can_manage;
  } catch {
    calendars.value = [];
    canManageCalendars.value = false;
  }
}

/** Agenda d'un événement (le premier quand il n'en a pas). */
function calendarOf(event: EventItem) {
  return (
    calendars.value.find((item) => item.id === event.calendar_id) ??
    calendars.value[0]
  );
}
function isCalendarShown(id: number) {
  return !hiddenCalendars.value.includes(id);
}
function toggleCalendar(id: number) {
  hiddenCalendars.value = isCalendarShown(id)
    ? [...hiddenCalendars.value, id]
    : hiddenCalendars.value.filter((value) => value !== id);
  try {
    localStorage.setItem(HIDDEN_CALENDARS_KEY, JSON.stringify(hiddenCalendars.value));
  } catch {
    // Stockage indisponible : le choix vaut pour cette visite.
  }
}

const calendarDialog = reactive({
  visible: false,
  editingId: null as number | null,
  name: "",
  color: "#58ad7b" as string | null,
  error: "",
  busy: false,
});
function openCalendarDialog(item?: CalendarItem) {
  if (!canManageCalendars.value) return;
  calendarDialog.editingId = item?.id ?? null;
  calendarDialog.name = item?.name ?? "";
  calendarDialog.color = item?.color ?? "#5b8def";
  calendarDialog.error = "";
  calendarDialog.visible = true;
}
function closeCalendarDialog() {
  if (calendarDialog.busy) return;
  calendarDialog.visible = false;
}
function fetchErrorMessage(cause: unknown, fallback: string) {
  const data = (cause as { data?: { detail?: unknown } })?.data;
  return typeof data?.detail === "string" ? data.detail : fallback;
}
async function saveCalendar() {
  const name = calendarDialog.name.trim();
  if (!name) {
    calendarDialog.error = "Donnez un nom à l’agenda.";
    return;
  }
  calendarDialog.busy = true;
  calendarDialog.error = "";
  const body = { name, color: calendarDialog.color || "#58ad7b" };
  try {
    if (calendarDialog.editingId)
      await $fetch(`/api/agenda/calendars/${calendarDialog.editingId}`, {
        method: "PATCH",
        credentials: "include",
        body,
      });
    else
      await $fetch("/api/agenda/calendars", {
        method: "POST",
        credentials: "include",
        body,
      });
    calendarDialog.visible = false;
    await loadCalendars();
  } catch (cause) {
    calendarDialog.error = fetchErrorMessage(cause, "L’agenda n’a pas pu être enregistré.");
  } finally {
    calendarDialog.busy = false;
  }
}

const calendarDeleteTarget = ref<CalendarItem | null>(null);
const calendarDeleteError = ref("");
const calendarDeleting = ref(false);
function requestDeleteCalendar(item: CalendarItem) {
  calendarDeleteError.value = "";
  calendarDeleteTarget.value = item;
}
async function confirmDeleteCalendar() {
  const item = calendarDeleteTarget.value;
  if (!item) return;
  calendarDeleting.value = true;
  try {
    await $fetch(`/api/agenda/calendars/${item.id}`, {
      method: "DELETE",
      credentials: "include",
    });
    calendarDeleteTarget.value = null;
    await Promise.all([loadCalendars(), loadEvents()]);
  } catch (cause) {
    calendarDeleteError.value = fetchErrorMessage(cause, "L’agenda n’a pas pu être supprimé.");
  } finally {
    calendarDeleting.value = false;
  }
}

/** Dans la fenêtre d'un nouvel événement : changer d'agenda reprend sa couleur. */
function pickEventCalendar(item: CalendarItem) {
  const current = calendars.value.find((entry) => entry.id === form.calendar_id);
  // La couleur suit l'agenda tant qu'on ne l'a pas changée à la main.
  if (!editingEvent.value && (!current || form.color === current.color))
    form.color = item.color;
  form.calendar_id = item.id;
  if (!editingEvent.value && !form.all_day) applyDefaultHours(current, item);
}

/** Horaires par défaut d'un congé : 20 h 30 – 23 h 59, le jour choisi. */
const LEAVE_HOURS = { start: "20:30", end: "23:59" } as const;
const EVENT_START_HOUR = "09:00";

/** Nouvel événement : passer à Congés (ou en revenir) change les heures tant qu'elles n'ont pas été modifiées. */
function applyDefaultHours(previous: CalendarItem | undefined, next: CalendarItem) {
  if (!form.starts_at || Boolean(previous?.is_leave) === Boolean(next.is_leave)) return;
  const day = form.starts_at.slice(0, 10);
  if (next.is_leave) {
    if (form.starts_at !== `${day}T${EVENT_START_HOUR}` || form.ends_at) return;
    form.starts_at = `${day}T${LEAVE_HOURS.start}`;
    form.ends_at = `${day}T${LEAVE_HOURS.end}`;
  } else {
    if (
      form.starts_at !== `${day}T${LEAVE_HOURS.start}` ||
      form.ends_at !== `${day}T${LEAVE_HOURS.end}`
    )
      return;
    form.starts_at = `${day}T${EVENT_START_HOUR}`;
    form.ends_at = "";
  }
}

let monthObserver: ResizeObserver | null = null;
watch(monthDaysEl, (element, previous) => {
  if (previous) monthObserver?.unobserve(previous);
  if (element) {
    monthObserver ??= new ResizeObserver(() => measureMonth());
    monthObserver.observe(element);
    nextTick(measureMonth);
  }
});
// Une case avec des événements donne leur vraie hauteur (police, écran).
watch([monthDays, view], () => nextTick(measureMonth));

onMounted(() => {
  window.addEventListener("keydown", onKeyDown);
  document.addEventListener("pointerdown", onPopoverOutside, true);
  window.addEventListener("resize", closeDayPopover);
  updateNow();
  nowTimer = setInterval(updateNow, 60_000);
  try {
    const saved = JSON.parse(localStorage.getItem(HIDDEN_CALENDARS_KEY) ?? "[]");
    if (Array.isArray(saved)) hiddenCalendars.value = saved.filter(Number.isInteger);
  } catch {
    // Valeur illisible : tous les agendas restent affichés.
  }
  loadCalendars();
  loadEvents();
});
onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKeyDown);
  document.removeEventListener("pointerdown", onPopoverOutside, true);
  window.removeEventListener("resize", closeDayPopover);
  monthObserver?.disconnect();
  if (nowTimer) clearInterval(nowTimer);
});
// Changer de mois ou de vue referme la fenêtre du jour.
watch([cursor, view], closeDayPopover);
</script>

<template>
  <main class="agenda-page">
    <AppHeaderResources>
      <div class="agenda-header-resources">
        <div class="agenda-header__group">
          <span class="agenda-header__chip agenda-header__chip--status">
            <span
              class="agenda-header__chip-dot"
              :class="{
                'agenda-header__chip-dot--loading': loading,
                'agenda-header__chip-dot--error': loadError,
              }"
              aria-hidden="true"
            ></span>
            {{
              loading
                ? "Synchronisation…"
                : loadError
                  ? "Indisponible"
                  : "À jour"
            }}
          </span>
          <span class="agenda-header__chip agenda-header__chip--info">
            <Icon name="lucide:calendar" size="12" />
            <strong>{{ events.length }}</strong> événement{{
              events.length > 1 ? "s" : ""
            }}
          </span>
        </div>
      </div>
    </AppHeaderResources>

    <div class="agenda-workspace">
      <aside class="agenda-sidebar">
        <button
          v-if="canManageEvents"
          class="agenda-create agenda-create--side"
          data-tour="agenda-create"
          type="button"
          @click="openEditor()"
        >
          <Icon name="lucide:plus" size="19" />
          <span>Créer un événement</span>
        </button>

        <section
          class="mini-calendar"
          data-tour="agenda-mini-calendar"
          aria-label="Calendrier mensuel"
        >
          <div class="mini-calendar__header">
            <button
              type="button"
              aria-label="Mois précédent"
              @click="movePeriod(-1)"
            >
              <Icon name="lucide:chevron-left" size="16" />
            </button>
            <strong>{{ monthLabel }}</strong>
            <button
              type="button"
              aria-label="Mois suivant"
              @click="movePeriod(1)"
            >
              <Icon name="lucide:chevron-right" size="16" />
            </button>
          </div>
          <div class="mini-calendar__grid">
            <span
              v-for="name in dayNames"
              :key="name"
              class="mini-calendar__weekday"
            >
              {{ name.slice(0, 1) }}
            </span>
            <button
              v-for="date in monthDays"
              :key="`mini-${dateKey(date)}`"
              type="button"
              :class="{
                'is-muted': date.getMonth() !== cursor.getMonth(),
                'is-today': dateKey(date) === todayKey,
                'is-selected': dateKey(date) === dateKey(cursor),
              }"
              :aria-label="miniDayLabel(date)"
              :title="miniDayLabel(date)"
              @click="
                cursor = date;
                view = 'day';
              "
            >
              {{ date.getDate() }}
              <span
                v-if="eventsFor(date).length"
                class="mini-calendar__event-indicator"
                :class="{ 'has-multiple': eventsFor(date).length > 1 }"
                aria-hidden="true"
              ></span>
            </button>
          </div>
        </section>

        <section class="agenda-calendars" data-tour="agenda-calendars">
          <div class="agenda-calendars__head">
            <p class="agenda-sidebar__label">MES AGENDAS</p>
            <button
              v-if="canManageCalendars"
              type="button"
              class="agenda-calendars__add"
              data-tour="agenda-calendar-add"
              aria-label="Ajouter un agenda"
              title="Ajouter un agenda"
              @click="openCalendarDialog()"
            >
              <Icon name="lucide:plus" size="14" />
            </button>
          </div>
          <div
            v-for="item in calendars"
            :key="item.id"
            class="agenda-calendar-row"
            :style="{ '--cal-color': item.color }"
          >
            <label class="agenda-calendar-toggle">
              <input
                type="checkbox"
                :checked="isCalendarShown(item.id)"
                @change="toggleCalendar(item.id)"
              />
              <span class="agenda-calendar-toggle__swatch"></span>
              <span>{{ item.name }}</span>
              <Icon v-if="isCalendarShown(item.id)" name="lucide:check" size="13" />
            </label>
            <span v-if="canManageCalendars" class="agenda-calendar-row__actions">
              <button
                type="button"
                :aria-label="`Modifier l’agenda ${item.name}`"
                title="Modifier"
                @click="openCalendarDialog(item)"
              >
                <Icon name="lucide:pencil" size="12" />
              </button>
              <span
                v-if="item.is_leave"
                class="agenda-calendar-row__lock"
                title="Agenda permanent : il ne peut pas être supprimé."
              >
                <Icon name="lucide:lock" size="12" />
              </span>
              <button
                v-else-if="calendars.length > 1"
                type="button"
                class="is-danger"
                :aria-label="`Supprimer l’agenda ${item.name}`"
                title="Supprimer"
                @click="requestDeleteCalendar(item)"
              >
                <Icon name="lucide:trash-2" size="12" />
              </button>
            </span>
          </div>
          <label
            class="agenda-calendar-toggle agenda-calendar-toggle--birthdays"
          >
            <input v-model="birthdaysEnabled" type="checkbox" />
            <span class="agenda-calendar-toggle__swatch"></span>
            <span>Anniversaires</span>
            <Icon v-if="birthdaysEnabled" name="lucide:check" size="13" />
          </label>
        </section>

        <section class="agenda-sidebar__summary">
          <span class="agenda-sidebar__summary-icon">
            <Icon name="lucide:calendar-check-2" size="16" />
          </span>
          <p>
            <strong>{{ upcomingEvents.length }}</strong> événement{{
              upcomingEvents.length > 1 ? "s" : ""
            }}
            à venir
          </p>
        </section>
      </aside>

      <section class="agenda-main" aria-label="Calendrier partagé">
        <div class="agenda-toolbar">
          <div class="agenda-toolbar__period">
            <div
              class="agenda-toolbar__navigation"
              data-tour="agenda-navigation"
            >
              <button
                type="button"
                aria-label="Période précédente"
                @click="movePeriod(-1)"
              >
                <Icon name="lucide:chevron-left" size="18" />
              </button>
              <button type="button" class="agenda-today" @click="goToToday">
                Aujourd’hui
              </button>
              <button
                type="button"
                aria-label="Période suivante"
                @click="movePeriod(1)"
              >
                <Icon name="lucide:chevron-right" size="18" />
              </button>
            </div>
            <h2>{{ periodLabel }}</h2>
          </div>
          <div
            class="agenda-view-switch"
            data-tour="agenda-views"
            role="group"
            aria-label="Choisir l’affichage"
          >
            <button
              v-for="option in views"
              :key="option.value"
              type="button"
              :class="{ 'is-active': view === option.value }"
              :aria-pressed="view === option.value"
              @click="view = option.value"
            >
              <Icon :name="option.icon" size="15" />
              <span>{{ option.label }}</span>
            </button>
          </div>
        </div>

        <div
          v-if="loadError"
          class="agenda-notice"
          :class="{ 'agenda-notice--auth': authRequired }"
          role="alert"
        >
          <span class="agenda-notice__icon">
            <Icon
              :name="authRequired ? 'lucide:lock-keyhole' : 'lucide:cloud-off'"
              size="19"
            />
          </span>
          <div>
            <strong>{{
              authRequired
                ? "Connexion requise"
                : "Agenda momentanément indisponible"
            }}</strong>
            <p>{{ loadError }}</p>
          </div>
          <NuxtLink v-if="authRequired" to="/" class="agenda-notice__link"
            >Se connecter</NuxtLink
          >
          <button
            v-else
            type="button"
            class="agenda-notice__link"
            @click="loadEvents"
          >
            Réessayer
          </button>
        </div>

        <div v-if="actionError" class="agenda-action-error" role="alert">
          <Icon name="lucide:circle-alert" size="16" />
          <span>{{ actionError }}</span>
          <button
            type="button"
            aria-label="Fermer le message"
            @click="actionError = ''"
          >
            <Icon name="lucide:x" size="15" />
          </button>
        </div>

        <div v-if="loading && !events.length" class="agenda-loading">
          <span class="agenda-spinner"></span>
          <p>Chargement de l’agenda…</p>
        </div>
        <div v-else-if="view === 'month'" class="month-calendar">
          <div class="month-calendar__weekdays">
            <span v-for="name in dayNames" :key="name">{{ name }}</span>
          </div>
          <div
            ref="monthDaysEl"
            class="month-calendar__days"
            :style="{ '--week-count': monthDays.length / 7 }"
          >
            <section
              v-for="date in monthDays"
              :key="dateKey(date)"
              class="month-day"
              :class="{
                'is-outside': date.getMonth() !== cursor.getMonth(),
                'is-today': dateKey(date) === todayKey,
              }"
            >
              <button
                v-if="canManageEvents"
                class="month-day__number"
                data-tour="agenda-day-add"
                type="button"
                @click="openEditor(date)"
              >
                <span>{{ date.getDate() }}</span>
                <Icon name="lucide:plus" size="14" />
              </button>
              <span v-else class="month-day__number"
                ><span>{{ date.getDate() }}</span></span
              >
              <div class="month-day__events">
                <button
                  v-for="event in eventsFor(date).slice(
                    0,
                    monthVisibleCount(eventsFor(date).length),
                  )"
                  :key="event.id"
                  type="button"
                  class="month-event"
                  data-tour="agenda-event"
                  :style="{ '--event-color': event.color || '#58ad7b' }"
                  :title="event.title"
                  @click="openEventDetails(event)"
                >
                  <span>{{ event.title }}</span>
                  <time v-if="!event.all_day">{{ eventTime(event, date) }}</time>
                </button>
                <button
                  v-if="
                    eventsFor(date).length >
                    monthVisibleCount(eventsFor(date).length)
                  "
                  type="button"
                  class="month-day__more"
                  :aria-label="`Voir les ${eventsFor(date).length} événements du ${formatDay(date)}`"
                  @click.stop="openDayPopover(date, $event)"
                >
                  + {{
                    eventsFor(date).length -
                    monthVisibleCount(eventsFor(date).length)
                  }}
                  autre{{
                    eventsFor(date).length -
                      monthVisibleCount(eventsFor(date).length) >
                    1
                      ? "s"
                      : ""
                  }}
                </button>
              </div>
            </section>
          </div>
        </div>

        <div v-else-if="view === 'year'" class="year-calendar">
          <button
            v-for="(month, monthIndex) in yearMonths"
            :key="month.name"
            type="button"
            class="year-month"
            :aria-label="`Afficher ${month.name} ${cursor.getFullYear()}, ${month.eventCount ? month.eventCount + ' événement' + (month.eventCount > 1 ? 's' : '') : 'aucun événement'}`"
            @click="openMonth(monthIndex)"
          >
            <span class="year-month__heading">
              <strong>{{ month.name }}</strong>
              <span class="year-month__count">
                {{ month.eventCount || "Aucun" }}
                événement{{ month.eventCount > 1 ? "s" : "" }}
              </span>
            </span>
            <span class="year-month__weekdays" aria-hidden="true">
              <span v-for="name in dayNames" :key="name">{{
                name.slice(0, 1)
              }}</span>
            </span>
            <span class="year-month__days" aria-hidden="true">
              <span
                v-for="(day, index) in month.days"
                :key="index"
                class="year-month__day"
                :class="{
                  'has-event': !!day?.eventCount,
                  'is-today': day && dateKey(day.date) === todayKey,
                }"
                :title="day?.label"
              >
                {{ day?.day ?? "" }}
                <i v-if="day?.eventCount"></i>
              </span>
            </span>
            <Icon
              name="lucide:arrow-up-right"
              size="14"
              class="year-month__arrow"
            />
          </button>
        </div>

        <div v-else-if="view === 'agenda'" class="upcoming-list">
          <div v-if="!agendaDays.length && !loading" class="agenda-empty">
            <span><Icon name="lucide:calendar-heart" size="24" /></span>
            <h3>Aucun événement à venir</h3>
            <p>Les prochains rendez-vous apparaîtront ici.</p>
            <button
              v-if="canManageEvents"
              class="agenda-create"
              type="button"
              @click="openEditor()"
            >
              <Icon name="lucide:plus" size="17" /> Créer un événement
            </button>
          </div>
          <section
            v-for="group in agendaDays"
            :key="dateKey(group.date)"
            class="upcoming-day"
            :class="{ 'is-today': dateKey(group.date) <= todayKey }"
          >
            <header class="upcoming-day__head">
              <span class="upcoming-day__num">{{ group.date.getDate() }}</span>
              <span class="upcoming-day__label">
                <strong>{{ upcomingDayFormatter.format(group.date) }}</strong>
                <small>{{ relativeDay(group.date) }}</small>
              </span>
              <span class="upcoming-day__count"
                >{{ group.events.length }} événement{{
                  group.events.length > 1 ? "s" : ""
                }}</span
              >
            </header>
            <div class="upcoming-day__events">
              <article
                v-for="event in group.events"
                :key="event.id"
                class="upcoming-event"
                :style="{ '--event-color': event.color || '#58ad7b' }"
              >
                <button
                  class="upcoming-event__main"
                  data-tour="agenda-event"
                  type="button"
                  @click="openEventDetails(event)"
                >
                  <span class="upcoming-event__time">{{
                    upcomingTime(event, group.date)
                  }}</span>
                  <span class="upcoming-event__bar" aria-hidden="true"></span>
                  <span class="upcoming-event__body">
                    <strong>
                      <Icon
                        v-if="event.is_automatic"
                        name="lucide:cake"
                        size="13"
                      />
                      {{ event.title }}
                    </strong>
                    <small v-if="event.location?.trim()"
                      ><Icon name="lucide:map-pin" size="11" />
                      {{ event.location }}</small
                    >
                    <p v-if="event.description?.trim()">
                      {{ event.description }}
                    </p>
                  </span>
                </button>
                <span
                  v-if="canManageEvents && !event.is_automatic"
                  class="upcoming-event__actions"
                >
                  <button
                    type="button"
                    :aria-label="`Modifier ${event.title}`"
                    title="Modifier"
                    @click.stop="openEditor(group.date, event)"
                  >
                    <Icon name="lucide:pencil" size="14" />
                  </button>
                  <button
                    type="button"
                    class="is-danger"
                    :aria-label="`Supprimer ${event.title}`"
                    title="Supprimer"
                    @click.stop="requestDeleteEvent(event)"
                  >
                    <Icon name="lucide:trash-2" size="14" />
                  </button>
                </span>
              </article>
            </div>
          </section>
        </div>

        <div
          v-else
          ref="timeGridEl"
          class="time-grid"
          :class="{ 'time-grid--day': view === 'day' }"
          :style="{
            '--days': timeGridDays.length,
            '--hour': `${HOUR_HEIGHT}px`,
          }"
        >
          <div class="time-grid__sticky">
          <div class="time-grid__head">
            <span class="time-grid__corner"></span>
            <div
              v-for="date in timeGridDays"
              :key="dateKey(date)"
              class="time-grid__day-head"
              :class="{ 'is-today': dateKey(date) === todayKey }"
            >
              <span>{{
                new Intl.DateTimeFormat("fr-FR", { weekday: "short" }).format(
                  date,
                )
              }}</span>
              <strong>{{ date.getDate() }}</strong>
              <small v-if="view === 'day'">{{
                new Intl.DateTimeFormat("fr-FR", {
                  month: "long",
                  year: "numeric",
                }).format(date)
              }}</small>
            </div>
          </div>
          <div v-if="hasBanners" class="time-grid__banners">
            <span class="time-grid__corner time-grid__corner--label"
              >Journée</span
            >
            <div
              v-for="date in timeGridDays"
              :key="dateKey(date)"
              class="time-grid__banner-cell"
            >
              <button
                v-for="event in bannerEventsFor(date)"
                :key="event.id"
                type="button"
                class="time-grid__banner"
                data-tour="agenda-event"
                :style="{ '--event-color': event.color || '#58ad7b' }"
                :title="event.title"
                @click="openEventDetails(event)"
              >
                <Icon v-if="event.is_automatic" name="lucide:cake" size="11" />
                {{ event.title }}
              </button>
            </div>
          </div>
          </div>
            <div class="time-grid__body">
              <div class="time-grid__hours" aria-hidden="true">
                <span v-for="hour in HOURS" :key="hour">{{
                  hour ? hourLabel(hour) : ""
                }}</span>
              </div>
              <div
                v-for="date in timeGridDays"
                :key="dateKey(date)"
                class="time-grid__col"
                :class="{
                  'is-today': dateKey(date) === todayKey,
                  'can-add': canManageEvents,
                }"
                :title="canManageEvents ? 'Cliquez pour ajouter un événement à cette heure' : undefined"
                @click.self="onSlotClick(date, $event)"
              >
                <span
                  v-if="dateKey(date) === todayKey"
                  class="time-grid__now"
                  :style="{ top: `${(nowMinutes / 60) * HOUR_HEIGHT}px` }"
                  aria-hidden="true"
                ></span>
                <button
                  v-for="item in timedByDay.get(dateKey(date)) ?? []"
                  :key="item.event.id"
                  type="button"
                  class="time-grid__event"
                  :class="{ 'is-short': placedIsShort(item) }"
                  data-tour="agenda-event"
                  :style="placedStyle(item)"
                  @click="openEventDetails(item.event)"
                >
                  <strong>{{ item.event.title }}</strong>
                  <span>{{ eventTime(item.event, date) }}</span>
                  <span
                    v-if="item.event.location?.trim() && !placedIsShort(item)"
                    class="time-grid__event-place"
                    ><Icon name="lucide:map-pin" size="10" />
                    {{ item.event.location }}</span
                  >
                </button>
              </div>
            </div>
        </div>
      </section>
    </div>

    <ShareDialog
      :visible="calendarDialog.visible"
      icon="lucide:calendar-plus"
      :title="calendarDialog.editingId ? 'Modifier l’agenda' : 'Ajouter un agenda'"
      :error="calendarDialog.error"
      :busy="calendarDialog.busy"
      :confirm-label="calendarDialog.editingId ? 'Enregistrer' : 'Ajouter'"
      @confirm="saveCalendar"
      @cancel="closeCalendarDialog"
    >
      <template #content>
        <form class="agenda-cal-form" @submit.prevent="saveCalendar">
          <label class="agenda-field">
            <span>Nom de l’agenda</span>
            <input
              v-model="calendarDialog.name"
              maxlength="60"
              placeholder="Ex. Congés, Formations…"
              autofocus
            />
          </label>
          <div class="agenda-cal-form__color">
            <AdminColorSwatch v-model="calendarDialog.color" label="Couleur de l’agenda" />
            <span>Couleur proposée pour ses nouveaux événements.</span>
          </div>
          <button type="submit" hidden></button>
        </form>
      </template>
    </ShareDialog>
    <ShareDialog
      :visible="Boolean(calendarDeleteTarget)"
      danger
      icon="lucide:trash-2"
      :title="`Supprimer l’agenda « ${calendarDeleteTarget?.name ?? ''} » ?`"
      :error="calendarDeleteError"
      :busy="calendarDeleting"
      confirm-label="Supprimer"
      @confirm="confirmDeleteCalendar"
      @cancel="calendarDeleting || (calendarDeleteTarget = null)"
    >
      <template #content>
        <p class="agenda-cal-delete">
          <template v-if="calendarDeleteTarget?.event_count">
            Ses <strong>{{ calendarDeleteTarget.event_count }}</strong>
            événement{{ calendarDeleteTarget.event_count > 1 ? "s" : "" }}
            seront aussi supprimés. Cette action est définitive.
          </template>
          <template v-else>Cet agenda n’a aucun événement.</template>
        </p>
      </template>
    </ShareDialog>

    <Teleport to="body">
      <section
        v-if="dayPopover"
        ref="dayPopoverEl"
        class="day-popover"
        role="dialog"
        aria-labelledby="day-popover-title"
        tabindex="-1"
        :style="{
          top: `${dayPopover.top}px`,
          left: `${dayPopover.left}px`,
          width: `${dayPopover.width}px`,
        }"
      >
        <header class="day-popover__head">
          <div>
            <h3 id="day-popover-title">{{ formatDay(dayPopover.date) }}</h3>
            <small
              >{{ eventsFor(dayPopover.date).length }} événement{{
                eventsFor(dayPopover.date).length > 1 ? "s" : ""
              }}</small
            >
          </div>
          <button type="button" aria-label="Fermer" @click="closeDayPopover">
            <Icon name="lucide:x" size="15" />
          </button>
        </header>
        <div class="day-popover__list">
          <button
            v-for="event in eventsFor(dayPopover.date)"
            :key="event.id"
            type="button"
            class="month-event"
            :style="{ '--event-color': event.color || '#58ad7b' }"
            :title="event.title"
            @click="openFromPopover(event)"
          >
            <span>{{ event.title }}</span>
            <time v-if="!event.all_day">{{
              eventTime(event, dayPopover.date)
            }}</time>
          </button>
        </div>
        <button
          v-if="canManageEvents"
          type="button"
          class="day-popover__add"
          @click="addFromPopover"
        >
          <Icon name="lucide:plus" size="13" /> Ajouter un événement
        </button>
      </section>
    </Teleport>

    <div
      v-if="viewingEvent"
      class="agenda-modal"
      @click.self="closeEventDetails"
    >
      <section
        class="agenda-dialog agenda-dialog--detail"
        data-tour="agenda-event-detail"
        role="dialog"
        aria-modal="true"
        aria-labelledby="agenda-detail-title"
      >
        <header class="agenda-dialog__header">
          <span class="agenda-dialog__icon"
            ><Icon name="lucide:calendar-days" size="18"
          /></span>
          <div class="agenda-dialog__heading agenda-dialog__heading--detail">
            <h2
              id="agenda-detail-title"
              :title="viewingEvent.title"
              tabindex="0"
            >
              {{ viewingEvent.title }}
            </h2>
            <p>Détails de l’événement</p>
          </div>
          <button type="button" aria-label="Fermer" @click="closeEventDetails">
            <Icon name="lucide:x" size="19" />
          </button>
        </header>
        <div class="agenda-detail__body">
          <section class="agenda-detail__section">
            <span>Date et heure</span>
            <strong>
              {{ formatEventDateRange(viewingEvent) }}
            </strong>
          </section>
          <section
            v-if="viewingEvent.location?.trim()"
            class="agenda-detail__section"
          >
            <span>Lieu</span>
            <p>{{ viewingEvent.location }}</p>
          </section>
          <section class="agenda-detail__section">
            <span>Description</span>
            <p>
              {{ viewingEvent.description?.trim() || "Aucune description." }}
            </p>
          </section>
        </div>
        <footer
          class="agenda-dialog__footer"
          data-tour="agenda-event-actions"
        >
          <button
            v-if="canManageEvents && !viewingEvent.is_automatic"
            type="button"
            class="agenda-button agenda-button--danger"
            @click="requestDeleteEvent(viewingEvent)"
          >
            <Icon name="lucide:trash-2" size="15" /> Supprimer
          </button>
          <span class="agenda-dialog__footer-spacer"></span>
          <button
            type="button"
            class="agenda-button agenda-button--quiet"
            @click="closeEventDetails"
          >
            Fermer
          </button>
          <button
            v-if="canManageEvents && !viewingEvent.is_automatic"
            type="button"
            class="agenda-button agenda-button--primary"
            @click="openEditor(new Date(viewingEvent.starts_at), viewingEvent)"
          >
            <Icon name="lucide:pencil" size="14" /> Modifier
          </button>
        </footer>
      </section>
    </div>

    <div v-if="editorOpen" class="agenda-modal" @click.self="closeEditor">
      <form class="agenda-dialog" @submit.prevent="saveEvent">
        <header class="agenda-dialog__header">
          <span class="agenda-dialog__icon"
            ><Icon
              :name="editingEvent ? 'lucide:pencil' : 'lucide:calendar-plus'"
              size="18"
          /></span>
          <div class="agenda-dialog__heading">
            <h2>
              {{
                editingEvent ? "Modifier le rendez-vous" : "Créer un événement"
              }}
            </h2>
            <p>
              {{
                editingEvent
                  ? "Modifiez les informations de l’événement."
                  : "Ajoutez un événement à l’un des agendas."
              }}
            </p>
          </div>
          <button type="button" aria-label="Fermer" @click="closeEditor">
            <Icon name="lucide:x" size="19" />
          </button>
        </header>
        <div class="agenda-dialog__body">
          <fieldset v-if="calendars.length" class="agenda-field agenda-cal-pick">
            <legend>Agenda</legend>
            <button
              v-for="item in calendars"
              :key="item.id"
              type="button"
              class="agenda-cal-pick__option"
              :class="{ 'is-on': form.calendar_id === item.id }"
              :style="{ '--cal-color': item.color }"
              :aria-pressed="form.calendar_id === item.id"
              @click="pickEventCalendar(item)"
            >
              <span aria-hidden="true"></span>{{ item.name }}
            </button>
          </fieldset>
          <label v-if="isLeaveForm" class="agenda-field">
            <span>Employé en congé <i>*</i></span>
            <select
              :value="form.employee_id ?? ''"
              required
              @change="
                pickLeaveEmployee(
                  ($event.target as HTMLSelectElement).value
                    ? Number(($event.target as HTMLSelectElement).value)
                    : null,
                )
              "
            >
              <option value="" disabled>Choisir un employé…</option>
              <option v-for="employee in leaveEmployees" :key="employee.id" :value="employee.id">
                {{ employee.name }}
              </option>
            </select>
          </label>
          <label class="agenda-field">
            <span>Titre <i v-if="!isLeaveForm">*</i></span>
            <input
              v-model="form.title"
              :required="!isLeaveForm"
              maxlength="120"
              :autofocus="!isLeaveForm"
              :placeholder="isLeaveForm ? 'Rempli d’après l’employé, modifiable' : 'Ex. Réunion d’équipe'"
            />
          </label>
          <article
            class="agenda-all-day"
            :class="{ 'is-checked': form.all_day }"
          >
            <header class="agenda-all-day__header">
              <span class="agenda-all-day__symbol">
                <Icon name="lucide:sun" size="17" />
              </span>
              <div class="agenda-all-day__copy">
                <strong>Toute la journée</strong>
                <small>
                  {{
                    form.all_day
                      ? "Aucune heure de début ou de fin."
                      : "Activer pour un événement sans horaire précis."
                  }}
                </small>
              </div>
              <label class="agenda-all-day__switch">
                <input
                  v-model="form.all_day"
                  type="checkbox"
                  aria-label="Événement toute la journée"
                  @change="toggleAllDay"
                />
                <span class="agenda-all-day__track" aria-hidden="true"></span>
              </label>
            </header>
          </article>
          <div class="agenda-dialog__dates">
            <label class="agenda-field">
              <span>Début <i>*</i></span>
              <input
                v-model="form.starts_at"
                :type="form.all_day ? 'date' : 'datetime-local'"
                required
              />
            </label>
            <label class="agenda-field">
              <span>Fin</span>
              <input
                v-model="form.ends_at"
                :type="form.all_day ? 'date' : 'datetime-local'"
              />
            </label>
          </div>
          <label class="agenda-field">
            <span>Lieu</span>
            <input
              v-model="form.location"
              maxlength="255"
              placeholder="Ex. Salle de réunion, caserne…"
            />
          </label>
          <label class="agenda-field">
            <span>Description</span>
            <textarea
              v-model="form.description"
              rows="3"
              placeholder="Ajoutez des informations utiles…"
            ></textarea>
          </label>
          <label class="agenda-field agenda-field--color">
            <span>Couleur de l’événement</span>
            <input
              v-model="form.color"
              type="color"
              aria-label="Couleur de l’événement"
            />
          </label>
          <p v-if="actionError" class="agenda-dialog__error" role="alert">
            {{ actionError }}
          </p>
        </div>
        <footer class="agenda-dialog__footer">
          <button
            v-if="editingEvent"
            type="button"
            class="agenda-button agenda-button--danger"
            :disabled="saving || deleting"
            @click="requestDeleteEvent(editingEvent)"
          >
            <Icon
              v-if="deleting"
              name="lucide:loader-circle"
              size="15"
              class="is-spinning"
            />
            <Icon v-else name="lucide:trash-2" size="15" />
            {{ deleting ? "Suppression…" : "Supprimer" }}
          </button>
          <span class="agenda-dialog__footer-spacer"></span>
          <button
            type="button"
            class="agenda-button agenda-button--quiet"
            :disabled="saving || deleting"
            @click="closeEditor"
          >
            Annuler
          </button>
          <button
            type="submit"
            class="agenda-button agenda-button--primary"
            :disabled="saving || deleting"
          >
            <Icon
              v-if="saving"
              name="lucide:loader-circle"
              size="16"
              class="is-spinning"
            />
            {{
              saving
                ? "Enregistrement…"
                : editingEvent
                  ? "Enregistrer"
                  : "Créer l’événement"
            }}
          </button>
        </footer>
      </form>
    </div>

    <div
      v-if="deleteTarget"
      class="agenda-modal"
      @click.self="!deleting && (deleteTarget = null)"
    >
      <section
        class="agenda-dialog agenda-dialog--confirm"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="delete-dialog-title"
      >
        <header class="agenda-dialog__header">
          <span class="agenda-dialog__icon agenda-dialog__icon--danger"
            ><Icon name="lucide:trash-2" size="18"
          /></span>
          <div class="agenda-dialog__heading">
            <h2 id="delete-dialog-title">Supprimer l’événement ?</h2>
            <p>Cette action est définitive.</p>
          </div>
          <button
            type="button"
            aria-label="Fermer"
            :disabled="deleting"
            @click="
              deleteTarget = null;
              actionError = '';
            "
          >
            <Icon name="lucide:x" size="19" />
          </button>
        </header>
        <div class="agenda-confirm__body">
          <p>
            Confirmer la suppression de
            <strong>{{ deleteTarget.title }}</strong> ?
          </p>
          <p v-if="actionError" class="agenda-dialog__error" role="alert">
            {{ actionError }}
          </p>
        </div>
        <footer class="agenda-dialog__footer">
          <span class="agenda-dialog__footer-spacer"></span>
          <button
            type="button"
            class="agenda-button agenda-button--quiet"
            :disabled="deleting"
            @click="
              deleteTarget = null;
              actionError = '';
            "
          >
            Annuler
          </button>
          <button
            type="button"
            class="agenda-button agenda-button--danger agenda-button--danger-solid"
            :disabled="deleting"
            @click="removeEvent"
          >
            <Icon
              v-if="deleting"
              name="lucide:loader-circle"
              size="15"
              class="is-spinning"
            />
            <Icon v-else name="lucide:trash-2" size="15" />
            {{ deleting ? "Suppression…" : "Supprimer" }}
          </button>
        </footer>
      </section>
    </div>
  </main>
</template>

<style scoped>
/* Aussi sur les informations de l'Agenda placées dans le header commun, hors de la page. */
.agenda-page,
.agenda-header-resources {
  --agenda-bg: var(--dp-bg);
  --agenda-surface: var(--dp-panel);
  --agenda-surface-raised: var(--dp-panel-2);
  --agenda-border: var(--dp-line);
  --agenda-text: var(--dp-text);
  --agenda-muted: color-mix(in srgb, var(--dp-text-2) 85%, var(--dp-text-dim));
  --agenda-dim: var(--dp-text-dim);
  --agenda-accent: oklch(from var(--dp-accent) 0.729 0.115 h);
}

.agenda-header-resources {
  display: contents;
  color: var(--agenda-text);
}

.agenda-page {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
  height: 100%;
  overflow: hidden;
  color: var(--agenda-text);
  background: var(--agenda-bg);
}

.agenda-header__group {
  display: flex;
  align-items: center;
  gap: 8px;
}

.agenda-header__chip {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  padding: 5px 11px;
  border-radius: 0;
  background: color-mix(in srgb, var(--agenda-accent) 10%, transparent);
  border: 1px solid color-mix(in srgb, var(--agenda-accent) 40%, transparent);
  color: var(--agenda-text);
  font-size: 11px;
  font-weight: 600;
  white-space: nowrap;
}

.agenda-header__chip-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--agenda-accent);
  box-shadow: 0 0 10px color-mix(in srgb, var(--agenda-accent) 40%, transparent);
}

.agenda-header__chip-dot--loading {
  background: color-mix(in srgb, var(--dp-warn) 75%, white);
  box-shadow: 0 0 10px color-mix(in srgb, color-mix(in srgb, var(--dp-warn) 75%, white) 35%, transparent);
}

.agenda-header__chip-dot--error {
  background: color-mix(in srgb, var(--dp-danger) 80%, white);
  box-shadow: 0 0 10px color-mix(in srgb, var(--dp-danger) 30%, transparent);
}


.agenda-create {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 9px;
  min-height: 40px;
  padding: 0 15px;
  border: 1px solid color-mix(in srgb, var(--agenda-accent) 30%, transparent);
  border-radius: 8px;
  color: color-mix(in srgb, var(--dp-accent) 15%, white);
  background: color-mix(in srgb, var(--dp-accent) 45%, black);
  font-size: 12px;
  font-weight: 650;
  transition:
    background 0.15s ease,
    border-color 0.15s ease,
    transform 0.15s ease;
}

.agenda-create:hover {
  transform: translateY(-1px);
  border-color: color-mix(in srgb, var(--agenda-accent) 55%, transparent);
  background: color-mix(in srgb, var(--dp-accent) 60%, black);
}
.agenda-create--side {
  width: 100%;
  justify-content: flex-start;
  margin-bottom: 22px;
  background: var(--agenda-surface-raised);
}

.agenda-workspace {
  display: grid;
  flex: 1;
  grid-template-columns: 248px minmax(0, 1fr);
  gap: 20px;
  min-height: 0;
  padding: 20px 24px 24px;
}

.agenda-sidebar {
  min-width: 0;
  padding: 2px 3px 0 2px;
}
.mini-calendar {
  padding: 13px 10px 11px;
  border: 1px solid var(--agenda-border);
  border-radius: 10px;
  background: var(--agenda-surface);
}
.mini-calendar__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 5px;
  padding: 0 2px 11px;
}
.mini-calendar__header strong {
  color: var(--agenda-text);
  font-size: 12px;
  font-weight: 650;
  text-transform: capitalize;
}
.mini-calendar__header button {
  display: grid;
  width: 25px;
  height: 25px;
  place-items: center;
  border-radius: 6px;
  color: var(--agenda-muted);
}
.mini-calendar__header button:hover {
  color: var(--agenda-text);
  background: var(--agenda-surface-raised);
}
.mini-calendar__grid {
  display: grid;
  grid-template-columns: repeat(7, minmax(0, 1fr));
  justify-items: center;
  gap: 3px 1px;
}
.mini-calendar__weekday {
  display: grid;
  width: 27px;
  height: 23px;
  place-items: center;
  color: var(--agenda-dim);
  font-size: 9px;
  font-weight: 700;
  text-transform: uppercase;
}
.mini-calendar__grid button {
  display: grid;
  width: 27px;
  height: 27px;
  place-items: center;
  border-radius: 50%;
  color: var(--agenda-muted);
  font-size: 10px;
}
.mini-calendar__grid button {
  position: relative;
}
.mini-calendar__event-indicator {
  position: absolute;
  right: 3px;
  bottom: 3px;
  width: 4px;
  height: 4px;
  border-radius: 50%;
  background: var(--agenda-accent);
}
.mini-calendar__event-indicator.has-multiple {
  width: 6px;
  height: 6px;
  box-shadow: 0 0 0 1px var(--agenda-surface);
}
.mini-calendar__grid button:hover {
  color: var(--agenda-accent);
  background: color-mix(in srgb, var(--agenda-accent) 10%, transparent);
}
.mini-calendar__grid button.is-muted {
  color: color-mix(in srgb, var(--dp-text-dim) 50%, var(--dp-line-strong));
}
.mini-calendar__grid button.is-today {
  color: color-mix(in srgb, var(--dp-accent) 15%, var(--dp-on-accent));
  background: var(--agenda-accent);
  font-weight: 750;
}
.mini-calendar__grid button.is-selected:not(.is-today) {
  outline: 1px solid var(--agenda-accent);
  outline-offset: -2px;
  color: var(--agenda-accent);
}

.agenda-calendars {
  margin-top: 28px;
}
.agenda-sidebar__label {
  margin: 0 0 11px 8px;
  color: var(--agenda-dim);
  font-size: 9px;
  font-weight: 750;
  letter-spacing: 0.13em;
}
.agenda-calendar-toggle {
  display: flex;
  align-items: center;
  gap: 10px;
  min-height: 38px;
  padding: 0 9px;
  border-radius: 7px;
  color: var(--agenda-muted);
  font-size: 12px;
  cursor: pointer;
}
.agenda-calendar-toggle:hover {
  background: color-mix(in srgb, var(--dp-lift) 3.5%, transparent);
}
.agenda-calendar-toggle input {
  position: absolute;
  width: 1px;
  height: 1px;
  opacity: 0;
}
.agenda-calendar-toggle input:focus-visible + .agenda-calendar-toggle__swatch {
  outline: 2px solid var(--agenda-text);
  outline-offset: 2px;
}
.agenda-calendar-toggle__swatch {
  width: 11px;
  height: 11px;
  flex: 0 0 11px;
  border: 1px solid var(--cal-color, var(--agenda-accent));
  border-radius: 3px;
  background: var(--cal-color, var(--agenda-accent));
}
.agenda-calendar-toggle input:not(:checked) + .agenda-calendar-toggle__swatch {
  background: transparent;
}
.agenda-calendar-toggle > span:nth-of-type(2) {
  flex: 1;
}
.agenda-calendar-toggle > svg,
.agenda-calendar-toggle > .iconify {
  color: var(--cal-color, var(--agenda-accent));
}
.agenda-calendars__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 11px;
}
.agenda-calendars__head .agenda-sidebar__label {
  margin-bottom: 0;
}
.agenda-calendars__add {
  display: grid;
  width: 24px;
  height: 24px;
  place-items: center;
  border: 1px solid var(--agenda-border);
  border-radius: 7px;
  color: var(--agenda-muted);
}
.agenda-calendars__add:hover {
  border-color: color-mix(in srgb, var(--agenda-accent) 45%, transparent);
  color: var(--agenda-accent);
}
.agenda-calendar-row {
  position: relative;
}
.agenda-calendar-row__actions {
  position: absolute;
  top: 50%;
  right: 6px;
  display: flex;
  gap: 3px;
  opacity: 0;
  transform: translateY(-50%);
  transition: opacity 0.15s;
}
.agenda-calendar-row:hover .agenda-calendar-row__actions,
.agenda-calendar-row:focus-within .agenda-calendar-row__actions {
  opacity: 1;
}
@media (hover: none) {
  .agenda-calendar-row__actions {
    opacity: 1;
  }
}
.agenda-calendar-row__actions button {
  display: grid;
  width: 24px;
  height: 24px;
  place-items: center;
  border: 1px solid var(--agenda-border);
  border-radius: 6px;
  color: var(--agenda-dim);
  background: var(--agenda-surface);
}
.agenda-calendar-row__actions button:hover {
  color: var(--agenda-accent);
}
.agenda-calendar-row__actions button.is-danger:hover {
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}
/* Les actions prennent la place du ✓ (icône en <span class="iconify">). */
.agenda-calendar-row:hover .agenda-calendar-toggle > svg,
.agenda-calendar-row:hover .agenda-calendar-toggle > .iconify,
.agenda-calendar-row:focus-within .agenda-calendar-toggle > svg,
.agenda-calendar-row:focus-within .agenda-calendar-toggle > .iconify {
  visibility: hidden;
}
.agenda-field.agenda-cal-pick {
  display: flex;
  flex-direction: row;
  flex-wrap: wrap;
  gap: 6px;
  min-width: 0;
  margin: 0;
  padding: 0;
  border: 0;
}
.agenda-cal-pick legend {
  margin-bottom: 6px;
  padding: 0;
}
.agenda-cal-pick__option {
  display: inline-flex;
  flex: none;
  width: auto;
  align-items: center;
  gap: 7px;
  min-height: 30px;
  padding: 0 12px;
  border: 1px solid var(--agenda-border);
  border-radius: 999px;
  color: var(--agenda-muted);
  background: var(--agenda-bg);
  font-size: 11.5px;
}
.agenda-cal-pick__option > span {
  width: 9px;
  height: 9px;
  border-radius: 50%;
  background: var(--cal-color);
}
.agenda-cal-pick__option:hover {
  border-color: color-mix(in srgb, var(--cal-color) 50%, var(--agenda-border));
}
.agenda-cal-pick__option.is-on {
  border-color: var(--cal-color);
  color: var(--agenda-text);
  background: color-mix(in srgb, var(--cal-color) 16%, var(--agenda-bg));
  font-weight: 650;
}
.agenda-cal-form {
  display: grid;
  gap: 14px;
}
.agenda-cal-form__color {
  display: flex;
  align-items: center;
  gap: 10px;
  color: var(--agenda-muted);
  font-size: 11px;
}
.agenda-cal-delete {
  color: var(--dp-text-2);
  font-size: 12px;
  line-height: 1.5;
}
.agenda-calendar-toggle--birthdays .agenda-calendar-toggle__swatch {
  border-color: #d69e38;
  background: #d69e38;
}
.agenda-calendar-toggle--birthdays
  input:not(:checked)
  + .agenda-calendar-toggle__swatch {
  background: transparent;
}
.agenda-calendar-toggle--birthdays > svg {
  color: #d69e38;
}
.agenda-sidebar__summary {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-top: 25px;
  padding: 13px 10px;
  border-top: 1px solid var(--agenda-border);
}
.agenda-sidebar__summary-icon {
  display: grid;
  width: 30px;
  height: 30px;
  place-items: center;
  border-radius: 8px;
  color: var(--agenda-accent);
  background: color-mix(in srgb, var(--agenda-accent) 10%, transparent);
}
.agenda-sidebar__summary p {
  color: var(--agenda-muted);
  font-size: 11px;
}
.agenda-sidebar__summary strong {
  color: var(--agenda-text);
  font-weight: 700;
}

.agenda-main {
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
  border: 1px solid var(--agenda-border);
  border-radius: 11px;
  background: var(--agenda-surface);
}
.agenda-toolbar {
  display: flex;
  flex: 0 0 auto;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  min-height: 64px;
  padding: 10px 16px;
  border-bottom: 1px solid var(--agenda-border);
}
.agenda-toolbar__period {
  display: flex;
  align-items: center;
  gap: 15px;
  min-width: 0;
}
.agenda-toolbar__navigation {
  display: flex;
  align-items: center;
  gap: 5px;
  flex: 0 0 auto;
}
.agenda-toolbar__navigation > button:not(.agenda-today) {
  display: grid;
  width: 31px;
  height: 31px;
  place-items: center;
  border-radius: 6px;
  color: var(--agenda-muted);
}
.agenda-toolbar__navigation > button:not(.agenda-today):hover {
  color: var(--agenda-text);
  background: var(--agenda-surface-raised);
}
.agenda-today {
  min-height: 30px;
  padding: 0 10px;
  border: 1px solid var(--agenda-border);
  border-radius: 6px;
  color: var(--agenda-text);
  font-size: 11px;
  font-weight: 600;
}
.agenda-today:hover {
  border-color: color-mix(in srgb, var(--dp-text-dim) 30%, var(--dp-line-strong));
  background: var(--agenda-surface-raised);
}
.agenda-toolbar h2 {
  overflow: hidden;
  color: var(--agenda-text);
  font-size: 16px;
  font-weight: 600;
  text-overflow: ellipsis;
  text-transform: capitalize;
  white-space: nowrap;
}
.agenda-view-switch {
  display: flex;
  align-items: center;
  gap: 3px;
  padding: 3px;
  border: 1px solid var(--agenda-border);
  border-radius: 8px;
  background: var(--agenda-bg);
}
.agenda-view-switch button {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: 30px;
  padding: 0 9px;
  border: 1px solid transparent;
  border-radius: 5px;
  color: var(--agenda-muted);
  font-size: 10px;
  font-weight: 550;
  white-space: nowrap;
}
.agenda-view-switch button:hover {
  color: var(--agenda-text);
}
.agenda-view-switch button.is-active {
  border-color: color-mix(in srgb, var(--agenda-accent) 23%, transparent);
  color: color-mix(in srgb, var(--dp-accent) 27%, var(--dp-lift));
  background: color-mix(in srgb, var(--agenda-accent) 13%, transparent);
}

.agenda-notice {
  display: flex;
  align-items: center;
  gap: 12px;
  margin: 16px 18px 0;
  padding: 13px 15px;
  border: 1px solid color-mix(in srgb, var(--dp-warn) 25%, transparent);
  border-radius: 8px;
  background: color-mix(in srgb, var(--dp-warn) 7%, transparent);
}
.agenda-notice--auth {
  border-color: color-mix(in srgb, var(--agenda-accent) 24%, transparent);
  background: color-mix(in srgb, var(--agenda-accent) 6%, transparent);
}
.agenda-notice__icon {
  display: grid;
  width: 34px;
  height: 34px;
  flex: 0 0 34px;
  place-items: center;
  border-radius: 8px;
  color: color-mix(in srgb, var(--dp-warn) 75%, var(--dp-lift));
  background: color-mix(in srgb, var(--dp-warn) 10%, transparent);
}
.agenda-notice--auth .agenda-notice__icon {
  color: var(--agenda-accent);
  background: color-mix(in srgb, var(--agenda-accent) 10%, transparent);
}
.agenda-notice strong {
  color: var(--agenda-text);
  font-size: 12px;
}
.agenda-notice p {
  margin-top: 3px;
  color: var(--agenda-muted);
  font-size: 11px;
}
.agenda-notice__link {
  margin-left: auto;
  color: var(--agenda-accent);
  font-size: 11px;
  font-weight: 650;
  white-space: nowrap;
}
.agenda-notice__link:hover {
  color: oklch(from var(--dp-accent) 0.857 0.091 h);
}
.agenda-action-error {
  display: flex;
  align-items: center;
  gap: 9px;
  margin: 12px 18px 0;
  padding: 10px 12px;
  border: 1px solid color-mix(in srgb, var(--dp-danger) 24%, transparent);
  border-radius: 7px;
  color: color-mix(in srgb, var(--dp-danger) 55%, var(--dp-lift));
  background: color-mix(in srgb, var(--dp-danger) 8%, transparent);
  font-size: 11px;
}
.agenda-action-error span {
  flex: 1;
}
.agenda-action-error button {
  display: grid;
  place-items: center;
  color: inherit;
}

.agenda-loading {
  display: flex;
  flex: 1;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 14px;
  color: var(--agenda-muted);
  font-size: 12px;
}
.agenda-spinner {
  width: 23px;
  height: 23px;
  border: 2px solid var(--agenda-border);
  border-top-color: var(--agenda-accent);
  border-radius: 50%;
  animation: agenda-spin 0.75s linear infinite;
}
@keyframes agenda-spin {
  to {
    transform: rotate(360deg);
  }
}
.month-calendar {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 0;
  overflow: auto;
}
.month-calendar__weekdays {
  display: grid;
  flex: 0 0 39px;
  grid-template-columns: repeat(7, minmax(0, 1fr));
  border-bottom: 1px solid var(--agenda-border);
}
.month-calendar__weekdays span {
  display: flex;
  align-items: center;
  padding-left: 11px;
  color: var(--agenda-dim);
  font-size: 9px;
  font-weight: 750;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}
.month-calendar__days {
  display: grid;
  flex: 1;
  grid-template-columns: repeat(7, minmax(0, 1fr));
  grid-template-rows: repeat(var(--week-count), minmax(94px, 1fr));
  min-height: 0;
}
.month-day {
  min-width: 0;
  overflow: hidden;
  padding: 5px 6px 6px;
  border-right: 1px solid var(--agenda-border);
  border-bottom: 1px solid var(--agenda-border);
  background: var(--dp-panel);
}
.month-day:nth-child(7n) {
  border-right: 0;
}
.month-day.is-outside {
  background: var(--dp-bg);
}
.month-day.is-outside .month-day__number {
  color: color-mix(in srgb, var(--dp-text-dim) 75%, var(--dp-line-strong));
}
.month-day.is-today .month-day__number > span:not(.iconify) {
  color: color-mix(in srgb, var(--dp-accent) 15%, var(--dp-on-accent));
  background: var(--agenda-accent);
  font-weight: 750;
}
.month-day__number {
  display: flex;
  width: 100%;
  align-items: center;
  justify-content: space-between;
  padding: 0;
  color: var(--agenda-muted);
  font-size: 11px;
}
.month-day__number > span:not(.iconify) {
  display: grid;
  width: 25px;
  height: 25px;
  place-items: center;
  border-radius: 50%;
}
.month-day__number :deep(.iconify) {
  opacity: 0;
  color: var(--agenda-accent);
  transition: opacity 0.12s ease;
}
.month-day:hover .month-day__number :deep(.iconify) {
  opacity: 1;
}
.month-day__events {
  display: grid;
  gap: 3px;
  margin-top: 3px;
}
.month-event {
  display: grid;
  grid-template-columns: minmax(0, 1fr) max-content;
  align-items: center;
  gap: 5px;
  min-width: 0;
  padding: 4px 5px;
  border-left: 2px solid var(--event-color);
  border-radius: 3px;
  color: var(--agenda-text);
  background: color-mix(in srgb, var(--event-color) 12%, var(--dp-panel-2));
  text-align: left;
}
.month-event:hover {
  background: color-mix(in srgb, var(--event-color) 21%, var(--dp-panel-2));
}
.month-event time {
  justify-self: end;
  color: var(--agenda-muted);
  font-size: 9px;
  text-align: right;
  white-space: nowrap;
}
.month-event span {
  min-width: 0;
  overflow: hidden;
  font-size: 10px;
  font-weight: 550;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.month-day__more {
  justify-self: start;
  padding: 1px 6px;
  border: 0;
  border-radius: 4px;
  color: var(--agenda-muted);
  background: transparent;
  font: inherit;
  font-size: 9px;
  font-weight: 650;
  cursor: pointer;
}
.month-day__more:hover,
.month-day__more:focus-visible {
  color: var(--agenda-accent);
  background: color-mix(in srgb, var(--agenda-accent) 12%, transparent);
  outline: none;
}

.year-calendar {
  display: grid;
  flex: 1;
  grid-template-columns: repeat(auto-fit, 340px);
  justify-content: start;
  align-content: start;
  gap: 14px;
  overflow: auto;
  padding: 18px;
}
.year-month {
  position: relative;
  display: flex;
  min-width: 0;
  flex-direction: column;
  gap: 12px;
  padding: 16px;
  border: 1px solid var(--agenda-border);
  border-radius: 10px;
  color: var(--agenda-text);
  background: var(--dp-panel);
  text-align: left;
  transition:
    border-color 0.15s ease,
    background 0.15s ease;
}
.year-month:hover {
  border-color: color-mix(in srgb, var(--agenda-accent) 45%, transparent);
  background: var(--agenda-surface-raised);
}
.year-month:focus-visible {
  outline: 2px solid var(--agenda-accent);
  outline-offset: 2px;
}
.year-month__heading {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 20px;
  min-width: 0;
  padding-right: 16px;
}
.year-month__heading > strong {
  overflow: hidden;
  font-size: 12px;
  font-weight: 650;
  text-overflow: ellipsis;
  text-transform: capitalize;
}
.year-month__count {
  flex: 0 0 auto;
  color: var(--agenda-muted);
  font-size: 9px;
}
.year-month__weekdays,
.year-month__days {
  display: grid;
  grid-template-columns: repeat(7, minmax(0, 1fr));
  gap: 3px;
}
.year-month__weekdays {
  color: var(--agenda-dim);
  font-size: 8px;
  font-weight: 700;
  text-align: center;
  text-transform: uppercase;
}
.year-month__weekdays > span {
  display: grid;
  height: 18px;
  place-items: center;
}
.year-month__day {
  position: relative;
  display: grid;
  width: 32px;
  height: 32px;
  justify-self: center;
  place-items: center;
  border-radius: 50%;
  color: var(--agenda-muted);
  font-size: 10px;
  font-variant-numeric: tabular-nums;
}
.year-month__day.has-event {
  color: color-mix(in srgb, var(--dp-accent) 27%, var(--dp-lift));
  background: color-mix(in srgb, var(--agenda-accent) 14%, transparent);
  font-weight: 650;
}
.year-month__day > i {
  position: absolute;
  bottom: 4px;
  width: 3px;
  height: 3px;
  border-radius: 50%;
  background: var(--agenda-accent);
}
.year-month__day.is-today {
  color: color-mix(in srgb, var(--dp-accent) 15%, var(--dp-on-accent));
  background: var(--agenda-accent);
  font-weight: 750;
}
.year-month__day.is-today > i {
  background: color-mix(in srgb, var(--dp-accent) 15%, var(--dp-on-accent));
}
.year-month__arrow {
  position: absolute;
  top: 11px;
  right: 10px;
  color: var(--agenda-dim);
  opacity: 0;
  transition: opacity 0.15s ease;
}
.year-month:hover .year-month__arrow,
.year-month:focus-visible .year-month__arrow {
  opacity: 1;
}

.agenda-empty {
  display: flex;
  min-height: 280px;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  text-align: center;
}
.agenda-empty > span {
  display: grid;
  width: 48px;
  height: 48px;
  place-items: center;
  border: 1px solid var(--agenda-border);
  border-radius: 14px;
  color: var(--agenda-accent);
  background: color-mix(in srgb, var(--agenda-accent) 8%, transparent);
}
.agenda-empty h3 {
  font-size: 14px;
}
.agenda-empty p {
  margin-bottom: 5px;
  color: var(--agenda-muted);
  font-size: 11px;
}

/* --- Vue À venir --- */
.upcoming-list {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 6px 20px 24px;
}
.upcoming-day + .upcoming-day {
  margin-top: 6px;
}
.upcoming-day__head {
  position: sticky;
  top: 0;
  z-index: 1;
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 14px 0 10px;
  background: var(--agenda-surface);
}
.upcoming-day__num {
  display: grid;
  width: 40px;
  height: 40px;
  flex: none;
  place-items: center;
  border: 1px solid var(--agenda-border);
  border-radius: 11px;
  color: var(--agenda-text);
  background: var(--agenda-bg);
  font-size: 16px;
  font-weight: 750;
  font-variant-numeric: tabular-nums;
}
.upcoming-day.is-today .upcoming-day__num {
  border-color: transparent;
  color: color-mix(in srgb, var(--dp-accent) 15%, var(--dp-on-accent));
  background: var(--agenda-accent);
}
.upcoming-day__label {
  display: grid;
  flex: 1;
  min-width: 0;
  gap: 2px;
}
.upcoming-day__label strong {
  color: var(--agenda-text);
  font-size: 13px;
  text-transform: capitalize;
}
.upcoming-day__label small {
  color: var(--agenda-muted);
  font-size: 10.5px;
}
.upcoming-day.is-today .upcoming-day__label small {
  color: var(--agenda-accent);
  font-weight: 650;
}
.upcoming-day__count {
  padding: 3px 9px;
  border: 1px solid var(--agenda-border);
  border-radius: 999px;
  color: var(--agenda-muted);
  font-size: 10px;
  white-space: nowrap;
}
.upcoming-day__events {
  display: grid;
  gap: 6px;
  margin-left: 52px;
}
.upcoming-event {
  position: relative;
  display: flex;
  align-items: stretch;
  min-width: 0;
  border: 1px solid var(--agenda-border);
  border-radius: 10px;
  background: linear-gradient(
    90deg,
    color-mix(in srgb, var(--event-color) 9%, var(--dp-panel-2)),
    var(--dp-panel-2) 40%
  );
  transition:
    border-color 0.15s,
    transform 0.15s;
}
.upcoming-event:hover {
  transform: translateX(2px);
  border-color: color-mix(in srgb, var(--event-color) 45%, var(--agenda-border));
}
.upcoming-event__main {
  display: flex;
  flex: 1;
  align-items: flex-start;
  gap: 12px;
  min-width: 0;
  padding: 11px 12px;
  border: 0;
  color: inherit;
  background: transparent;
  text-align: left;
  cursor: pointer;
}
.upcoming-event__main:focus-visible {
  outline: 2px solid var(--agenda-accent);
  outline-offset: -2px;
  border-radius: 10px;
}
.upcoming-event__time {
  flex: 0 0 92px;
  padding-top: 1px;
  color: var(--event-color);
  font-size: 11px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
}
.upcoming-event__bar {
  align-self: stretch;
  width: 3px;
  flex: none;
  border-radius: 3px;
  background: var(--event-color);
}
.upcoming-event__body {
  display: grid;
  flex: 1;
  min-width: 0;
  gap: 4px;
}
.upcoming-event__body strong {
  display: flex;
  align-items: center;
  gap: 6px;
  color: var(--agenda-text);
  font-size: 12.5px;
  font-weight: 650;
}
.upcoming-event__body strong .iconify {
  color: var(--event-color);
}
.upcoming-event__body small {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  color: var(--agenda-muted);
  font-size: 10.5px;
}
.upcoming-event__body p {
  display: -webkit-box;
  overflow: hidden;
  color: var(--agenda-muted);
  font-size: 11px;
  line-height: 1.5;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
}
.upcoming-event__actions {
  display: flex;
  align-items: center;
  gap: 4px;
  padding-right: 10px;
  opacity: 0;
  transition: opacity 0.15s;
}
.upcoming-event:hover .upcoming-event__actions,
.upcoming-event:focus-within .upcoming-event__actions {
  opacity: 1;
}
@media (hover: none) {
  .upcoming-event__actions {
    opacity: 1;
  }
}
.upcoming-event__actions button {
  display: grid;
  width: 28px;
  height: 28px;
  place-items: center;
  border: 1px solid var(--agenda-border);
  border-radius: 7px;
  color: var(--agenda-dim);
  background: var(--agenda-bg);
}
.upcoming-event__actions button:hover {
  color: var(--agenda-accent);
}
.upcoming-event__actions button.is-danger:hover {
  color: var(--dp-danger);
  background: var(--dp-danger-soft);
}

/* --- Vues Semaine et Jour : grille horaire --- */
.time-grid {
  --gutter: 56px;
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 0;
  overflow: auto;
}
/* En-têtes dans le même conteneur que la grille : mêmes colonnes, même barre
   de défilement, donc toujours alignés. */
.time-grid__sticky {
  position: sticky;
  top: 0;
  z-index: 5;
  flex: none;
  background: var(--agenda-surface);
}
.time-grid__head,
.time-grid__banners,
.time-grid__body {
  display: grid;
  grid-template-columns: var(--gutter) repeat(var(--days), minmax(118px, 1fr));
  min-width: calc(var(--gutter) + var(--days) * 118px);
}
.time-grid--day .time-grid__head,
.time-grid--day .time-grid__banners,
.time-grid--day .time-grid__body {
  grid-template-columns: var(--gutter) minmax(0, 1fr);
  min-width: 0;
}
.time-grid__head {
  flex: none;
  border-bottom: 1px solid var(--agenda-border);
}
.time-grid__corner {
  border-right: 1px solid var(--agenda-border);
}
.time-grid__corner--label {
  display: grid;
  place-items: center;
  color: var(--agenda-dim);
  font-size: 9px;
  font-weight: 700;
  text-transform: uppercase;
}
.time-grid__day-head {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 4px;
  padding: 10px 6px;
  border-right: 1px solid var(--agenda-border);
}
.time-grid--day .time-grid__day-head {
  flex-direction: row;
  justify-content: flex-start;
  gap: 10px;
  padding: 10px 16px;
}
.time-grid__day-head > span {
  color: var(--agenda-muted);
  font-size: 9.5px;
  font-weight: 700;
  text-transform: uppercase;
}
.time-grid__day-head > strong {
  display: grid;
  width: 34px;
  height: 34px;
  place-items: center;
  border-radius: 50%;
  color: var(--agenda-text);
  font-size: 15px;
}
.time-grid__day-head > small {
  color: var(--agenda-muted);
  font-size: 11px;
  text-transform: capitalize;
}
.time-grid__day-head.is-today > span {
  color: var(--agenda-accent);
}
.time-grid__day-head.is-today > strong {
  color: color-mix(in srgb, var(--dp-accent) 15%, var(--dp-on-accent));
  background: var(--agenda-accent);
}
.time-grid__banners {
  border-bottom: 1px solid var(--agenda-border);
  background: color-mix(in srgb, var(--agenda-bg) 40%, var(--agenda-surface));
}
.time-grid__banner-cell {
  display: grid;
  align-content: start;
  gap: 3px;
  min-width: 0;
  padding: 5px 4px;
  border-right: 1px solid var(--agenda-border);
}
.time-grid__banner {
  display: flex;
  align-items: center;
  gap: 5px;
  min-width: 0;
  padding: 3px 7px;
  overflow: hidden;
  border: 0;
  border-left: 3px solid var(--event-color);
  border-radius: 5px;
  color: var(--agenda-text);
  background: color-mix(in srgb, var(--event-color) 18%, var(--dp-panel-2));
  font-size: 10.5px;
  font-weight: 650;
  text-align: left;
  text-overflow: ellipsis;
  white-space: nowrap;
  cursor: pointer;
}
.time-grid__banner:hover {
  background: color-mix(in srgb, var(--event-color) 28%, var(--dp-panel-2));
}
.time-grid__body {
  position: relative;
  flex: none;
  height: calc(var(--hour) * 24);
}
.time-grid__hours {
  position: relative;
  border-right: 1px solid var(--agenda-border);
}
.time-grid__hours span {
  display: block;
  height: var(--hour);
  padding-right: 8px;
  color: var(--agenda-dim);
  font-size: 10px;
  font-variant-numeric: tabular-nums;
  text-align: right;
  transform: translateY(-6px);
}
.time-grid__col {
  position: relative;
  min-width: 0;
  border-right: 1px solid var(--agenda-border);
  background-image:
    linear-gradient(var(--agenda-border) 1px, transparent 1px),
    linear-gradient(
      color-mix(in srgb, var(--agenda-border) 45%, transparent) 1px,
      transparent 1px
    );
  background-position:
    0 0,
    0 calc(var(--hour) / 2);
  background-size:
    100% var(--hour),
    100% var(--hour);
}
.time-grid__col.is-today {
  background-color: color-mix(in srgb, var(--agenda-accent) 4%, transparent);
}
.time-grid__col.can-add {
  cursor: copy;
}
.time-grid__now {
  position: absolute;
  right: 0;
  left: 0;
  z-index: 3;
  height: 2px;
  background: var(--dp-danger);
  pointer-events: none;
}
.time-grid__now::before {
  position: absolute;
  top: -4px;
  left: -5px;
  width: 10px;
  height: 10px;
  border-radius: 50%;
  background: var(--dp-danger);
  content: "";
}
.time-grid__event {
  position: absolute;
  z-index: 2;
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
  padding: 4px 7px;
  overflow: hidden;
  border: 1px solid color-mix(in srgb, var(--event-color) 45%, transparent);
  border-left: 3px solid var(--event-color);
  border-radius: 7px;
  color: var(--agenda-text);
  background: color-mix(in srgb, var(--event-color) 20%, var(--dp-panel-2));
  text-align: left;
  cursor: pointer;
  transition:
    background 0.15s,
    box-shadow 0.15s;
}
.time-grid__event:hover {
  z-index: 4;
  background: color-mix(in srgb, var(--event-color) 30%, var(--dp-panel-2));
  box-shadow: 0 6px 16px rgb(0 0 0 / 0.3);
}
.time-grid__event:focus-visible {
  outline: 2px solid var(--agenda-accent);
  outline-offset: 1px;
}
.time-grid__event strong {
  overflow: hidden;
  font-size: 11px;
  font-weight: 700;
  line-height: 1.25;
  text-overflow: ellipsis;
}
.time-grid__event > span {
  overflow: hidden;
  color: color-mix(in srgb, var(--event-color) 55%, var(--agenda-text));
  font-size: 10px;
  font-variant-numeric: tabular-nums;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.time-grid__event-place {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  color: var(--agenda-muted) !important;
}
.time-grid__event.is-short {
  flex-direction: row;
  align-items: center;
  gap: 6px;
  padding-block: 1px;
}
.time-grid__event.is-short strong {
  white-space: nowrap;
}
.time-grid--day .time-grid__event {
  padding: 6px 10px;
}
.time-grid--day .time-grid__event strong {
  font-size: 12.5px;
}
@media (max-width: 760px) {
  .time-grid {
    --gutter: 44px;
  }
  .upcoming-list {
    padding: 4px 12px 16px;
  }
  .upcoming-day__events {
    margin-left: 0;
  }
  .upcoming-event__main {
    flex-wrap: wrap;
    gap: 6px 10px;
  }
  .upcoming-event__time {
    flex-basis: 100%;
  }
  .upcoming-event__bar {
    display: none;
  }
}

.agenda-modal {
  position: fixed;
  inset: 0;
  z-index: 1000;
  display: grid;
  place-items: center;
  overflow-y: auto;
  padding: 24px;
  background: rgba(5, 8, 11, 0.72);
  backdrop-filter: blur(8px);
}
.agenda-dialog {
  display: flex;
  width: min(520px, 94%);
  max-height: 90vh;
  flex-direction: column;
  overflow: hidden;
  padding: 0;
  border: 1px solid var(--agenda-border);
  border-radius: 16px;
  background: var(--agenda-surface);
  color: var(--agenda-text);
  box-shadow: 0 24px 80px rgba(0, 0, 0, 0.55);
}
.agenda-dialog__header {
  display: flex;
  align-items: center;
  gap: 16px;
  padding: 20px 24px;
  border-bottom: 1px solid var(--agenda-border);
  background: var(--agenda-surface-raised);
}
.agenda-dialog__icon {
  display: grid;
  width: 40px;
  height: 40px;
  flex: 0 0 40px;
  place-items: center;
  border: 1px solid color-mix(in srgb, var(--agenda-accent) 28%, transparent);
  border-radius: 10px;
  color: var(--agenda-accent);
  background: color-mix(in srgb, var(--agenda-accent) 12%, transparent);
}
.agenda-dialog__icon--danger {
  border-color: color-mix(in srgb, var(--dp-danger) 30%, transparent);
  color: color-mix(in srgb, var(--dp-danger) 65%, var(--dp-lift));
  background: color-mix(in srgb, var(--dp-danger) 10%, transparent);
}
.agenda-dialog__heading {
  min-width: 0;
  flex: 1;
}
.agenda-dialog__header h2 {
  margin: 0;
  color: var(--agenda-text);
  font-size: 17px;
  font-weight: 700;
  letter-spacing: -0.02em;
}
.agenda-dialog__heading--detail h2 {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.agenda-dialog__header p {
  margin: 3px 0 0;
  color: var(--agenda-muted);
  font-size: 12px;
  line-height: 1.4;
}
.agenda-dialog__header > button {
  display: grid;
  width: 34px;
  height: 34px;
  flex: 0 0 34px;
  place-items: center;
  border: 1px solid var(--agenda-border);
  border-radius: 8px;
  color: var(--agenda-muted);
  background: transparent;
}
.agenda-dialog__header > button:hover:not(:disabled) {
  color: var(--agenda-text);
  background: var(--agenda-surface);
}
.agenda-dialog__header > button:disabled {
  opacity: 0.5;
}
.agenda-dialog__body {
  display: grid;
  gap: 16px;
  overflow-y: auto;
  padding: 20px 24px;
}
.agenda-dialog__body > .agenda-field {
  margin: 0;
}
.agenda-dialog__dates .agenda-field {
  margin: 0;
}
.agenda-field {
  display: grid;
  gap: 7px;
  margin: 14px 0;
  color: var(--agenda-muted);
  font-size: 11px;
  font-weight: 550;
}
.agenda-field > span i {
  color: color-mix(in srgb, var(--dp-danger) 65%, var(--dp-lift));
  font-style: normal;
}
.agenda-field input:not([type="color"]),
.agenda-field select,
.agenda-field textarea {
  width: 100%;
  min-width: 0;
  padding: 10px 11px;
  border: 1px solid var(--dp-line-strong);
  border-radius: 6px;
  outline: none;
  color: var(--agenda-text);
  background: var(--dp-bg);
  font-size: 12px;
}
.agenda-field input:focus,
.agenda-field select:focus,
.agenda-field textarea:focus {
  border-color: var(--agenda-accent);
  box-shadow: 0 0 0 2px color-mix(in srgb, var(--agenda-accent) 12%, transparent);
}
.agenda-field textarea {
  resize: vertical;
}
.agenda-calendar-row__lock {
  display: grid;
  width: 24px;
  height: 24px;
  place-items: center;
  border: 1px dashed var(--agenda-border);
  border-radius: 6px;
  color: var(--agenda-dim);
  background: var(--agenda-surface);
  cursor: help;
}
.agenda-all-day {
  min-width: 0;
  padding: 12px 14px;
  margin: 0;
  border: 1px solid var(--agenda-border);
  border-radius: 12px;
  background: color-mix(in srgb, var(--agenda-bg) 34%, transparent);
  transition:
    border-color 0.15s ease,
    background 0.15s ease;
}
.agenda-all-day.is-checked {
  border-color: var(--dp-accent-line);
  background: linear-gradient(
    110deg,
    var(--dp-accent-soft),
    color-mix(in srgb, var(--dp-accent) 2.5%, transparent)
  );
}
.agenda-all-day__header {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 10px;
}
.agenda-all-day__symbol {
  display: grid;
  width: 38px;
  height: 38px;
  flex: 0 0 38px;
  place-items: center;
  border: 1px solid var(--agenda-border);
  border-radius: 11px;
  color: var(--agenda-muted);
  background: var(--agenda-surface-raised);
  transition:
    color 0.15s ease,
    border-color 0.15s ease,
    background 0.15s ease;
}
.agenda-all-day.is-checked .agenda-all-day__symbol {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.agenda-all-day__copy {
  display: grid;
  min-width: 0;
  flex: 1;
  gap: 4px;
}
.agenda-all-day__copy strong {
  overflow: hidden;
  color: var(--agenda-text);
  font-size: 11px;
  font-weight: 700;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.agenda-all-day__copy small {
  color: var(--agenda-muted);
  font-size: 9px;
  line-height: 1.35;
}
.agenda-all-day__switch {
  position: relative;
  display: inline-flex;
  width: 38px;
  height: 22px;
  flex: 0 0 38px;
  cursor: pointer;
}
.agenda-all-day__switch input {
  position: absolute;
  inset: 0;
  z-index: 1;
  width: 100%;
  height: 100%;
  margin: 0;
  opacity: 0;
  cursor: pointer;
}
.agenda-all-day__track {
  position: relative;
  display: block;
  width: 38px;
  height: 22px;
  border: 1px solid var(--dp-line-strong);
  border-radius: 999px;
  background: var(--dp-panel-3);
  transition:
    background 0.16s ease,
    border-color 0.16s ease;
}
.agenda-all-day__track::after {
  position: absolute;
  top: 2px;
  left: 2px;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  background: var(--dp-text-dim);
  content: "";
  transition:
    transform 0.16s ease,
    background 0.16s ease;
}
.agenda-all-day__switch input:checked + .agenda-all-day__track {
  border-color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
.agenda-all-day__switch input:checked + .agenda-all-day__track::after {
  transform: translateX(16px);
  background: var(--dp-accent);
}
.agenda-all-day__switch input:focus-visible + .agenda-all-day__track {
  outline: 2px solid var(--dp-accent);
  outline-offset: 3px;
}
.agenda-dialog__dates {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 13px;
}
.agenda-field--color {
  grid-template-columns: 1fr auto;
  align-items: center;
}
.agenda-field--color input {
  width: 37px;
  height: 29px;
  padding: 2px;
  border: 1px solid var(--dp-line-strong);
  border-radius: 5px;
  background: var(--dp-bg);
}
.agenda-dialog__error {
  margin: 10px 0 0;
  color: color-mix(in srgb, var(--dp-danger) 55%, var(--dp-lift));
  font-size: 11px;
}
.agenda-dialog__footer {
  display: flex;
  justify-content: flex-end;
  gap: 9px;
  margin-top: auto;
  padding: 14px 24px;
  border-top: 1px solid var(--agenda-border);
}
.agenda-button {
  display: inline-flex;
  min-height: 36px;
  align-items: center;
  justify-content: center;
  gap: 7px;
  padding: 0 13px;
  border: 1px solid transparent;
  border-radius: 6px;
  font-size: 11px;
  font-weight: 650;
}
.agenda-button:disabled {
  cursor: wait;
  opacity: 0.65;
}
.agenda-button--quiet {
  border-color: var(--agenda-border);
  color: var(--agenda-muted);
}
.agenda-button--quiet:hover:not(:disabled) {
  color: var(--agenda-text);
  background: var(--agenda-surface-raised);
}
.agenda-dialog__footer-spacer {
  flex: 1;
}
.agenda-button--danger {
  border-color: color-mix(in srgb, var(--dp-danger) 28%, transparent);
  color: color-mix(in srgb, var(--dp-danger) 65%, var(--dp-lift));
}
.agenda-button--danger:hover:not(:disabled) {
  border-color: color-mix(in srgb, color-mix(in srgb, var(--dp-danger) 80%, var(--dp-lift)) 50%, transparent);
  background: color-mix(in srgb, var(--dp-danger) 9%, transparent);
}
.agenda-button--danger-solid {
  border-color: color-mix(in srgb, var(--dp-danger) 75%, var(--dp-text-dim));
  color: color-mix(in srgb, var(--dp-danger) 15%, black);
  background: color-mix(in srgb, var(--dp-danger) 65%, white);
}
.agenda-button--danger-solid:hover:not(:disabled) {
  border-color: color-mix(in srgb, var(--dp-danger) 80%, var(--dp-text));
  background: color-mix(in srgb, var(--dp-danger) 55%, white);
}
.agenda-button--primary {
  border-color: var(--dp-accent);
  color: color-mix(in srgb, var(--dp-accent) 10%, var(--dp-on-accent));
  background: var(--agenda-accent);
}
.agenda-button--primary:hover:not(:disabled) {
  background: oklch(from var(--dp-accent) 0.798 0.108 h);
}
.agenda-detail__body,
.agenda-confirm__body {
  display: grid;
  gap: 18px;
  overflow-y: auto;
  padding: 20px 24px;
}
.agenda-detail__section {
  display: grid;
  gap: 7px;
  padding: 14px 16px;
  border: 1px solid var(--agenda-border);
  border-radius: 10px;
  background: var(--agenda-bg);
}
.agenda-detail__section > span {
  color: var(--agenda-muted);
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.04em;
  text-transform: uppercase;
}
.agenda-detail__section > strong {
  color: var(--agenda-accent);
  font-size: 13px;
  font-weight: 650;
  line-height: 1.5;
}
.agenda-detail__section > p,
.agenda-confirm__body > p {
  margin: 0;
  color: var(--agenda-text);
  font-size: 13px;
  line-height: 1.55;
  white-space: pre-wrap;
}
.agenda-confirm__body > p strong {
  color: var(--agenda-text);
}
.agenda-confirm__body > .agenda-dialog__error {
  color: color-mix(in srgb, var(--dp-danger) 55%, var(--dp-lift));
  font-size: 11px;
}
.agenda-dialog--confirm {
  width: min(520px, 94%);
}
.is-spinning {
  animation: agenda-spin 0.75s linear infinite;
}

/* ==========================================================================
   Refonte visuelle : surfaces plates, coins arrondis réguliers, vert doux
   (fond léger + texte vert) pour l'actif et « aujourd'hui », comme la barre
   latérale. Placé avant les règles responsives, qui gardent la main.
   ========================================================================== */

.agenda-page,
.agenda-header-resources {
  --agenda-radius: 14px;
  --agenda-radius-sm: 8px;
  --agenda-soft: var(--dp-accent-soft);
  --agenda-soft-line: var(--dp-accent-line);
}

/* --- Header commun ------------------------------------------------------ */

.agenda-header__chip {
  padding: 5px 11px;
  border: 1px solid var(--agenda-border);
  border-radius: 999px;
  color: var(--agenda-muted);
  background: var(--agenda-surface);
}

.agenda-header__chip strong,
.agenda-header__chip b {
  color: var(--agenda-text);
}

/* --- Bouton « Créer un événement » -------------------------------------- */

.agenda-create {
  gap: 8px;
  border: 1px solid var(--agenda-soft-line);
  border-radius: var(--agenda-radius-sm);
  color: var(--agenda-accent);
  background: var(--agenda-soft);
  font-weight: 700;
}

.agenda-create:hover {
  transform: none;
  border-color: var(--agenda-accent);
  color: var(--agenda-text);
  background: color-mix(in srgb, var(--agenda-accent) 22%, transparent);
}

.agenda-create--side {
  justify-content: center;
  min-height: 42px;
  margin-bottom: 0;
  background: var(--agenda-soft);
}

/* --- Espace de travail -------------------------------------------------- */

.agenda-workspace {
  grid-template-columns: 264px minmax(0, 1fr);
  gap: 18px;
  padding: 18px 22px 22px;
}

/* Panneau latéral : une seule carte, sections séparées par des filets. */
.agenda-sidebar {
  display: flex;
  flex-direction: column;
  gap: 16px;
  align-self: start;
  max-height: 100%;
  padding: 14px;
  overflow-y: auto;
  border: 1px solid var(--agenda-border);
  border-radius: var(--agenda-radius);
  background: var(--agenda-surface);
  scrollbar-width: thin;
}

.mini-calendar {
  padding: 0;
  border: 0;
  border-radius: 0;
  background: transparent;
}

.mini-calendar__header {
  padding: 0 0 10px;
}

.mini-calendar__header strong {
  font-size: 13px;
  font-weight: 700;
}

.mini-calendar__header button {
  width: 28px;
  height: 28px;
  border-radius: var(--agenda-radius-sm);
}

.mini-calendar__grid {
  gap: 2px;
}

.mini-calendar__weekday {
  width: 100%;
  height: 24px;
  font-size: 9.5px;
}

.mini-calendar__grid button {
  width: 100%;
  max-width: 32px;
  height: 30px;
  border-radius: var(--agenda-radius-sm);
  font-size: 11px;
  font-variant-numeric: tabular-nums;
}

.mini-calendar__grid button:hover {
  color: var(--agenda-text);
  background: color-mix(in srgb, var(--dp-lift) 5%, transparent);
}

.mini-calendar__grid button.is-today {
  color: var(--agenda-accent);
  background: var(--agenda-soft);
  font-weight: 800;
}

.mini-calendar__grid button.is-selected:not(.is-today) {
  outline: 1px solid var(--agenda-soft-line);
  outline-offset: -1px;
  color: var(--agenda-text);
}

.mini-calendar__event-indicator,
.mini-calendar__event-indicator.has-multiple {
  right: auto;
  bottom: 3px;
  left: 50%;
  width: 4px;
  height: 4px;
  box-shadow: none;
  transform: translateX(-50%);
}

.mini-calendar__event-indicator.has-multiple {
  width: 10px;
  border-radius: 999px;
}

.agenda-calendars {
  margin-top: 0;
  padding-top: 14px;
  border-top: 1px solid var(--agenda-border);
}

.agenda-sidebar__label {
  margin: 0 0 8px 6px;
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.1em;
  text-transform: uppercase;
}

.agenda-calendars__head {
  margin-bottom: 6px;
}

.agenda-calendars__add {
  width: 26px;
  height: 26px;
  border-radius: var(--agenda-radius-sm);
  background: var(--agenda-surface);
}

.agenda-calendars__add:hover {
  border-color: var(--agenda-soft-line);
  background: var(--agenda-soft);
}

.agenda-calendar-toggle {
  gap: 10px;
  min-height: 36px;
  padding: 0 8px;
  border-radius: var(--agenda-radius-sm);
  color: var(--agenda-text);
  font-size: 12.5px;
  font-weight: 550;
}

.agenda-calendar-toggle:hover {
  background: color-mix(in srgb, var(--dp-lift) 4%, transparent);
}

.agenda-calendar-toggle input:not(:checked) ~ span:nth-of-type(2) {
  color: var(--agenda-dim);
}

.agenda-calendar-toggle__swatch {
  width: 12px;
  height: 12px;
  flex-basis: 12px;
  border-width: 2px;
  border-radius: 4px;
}

.agenda-calendar-row__actions button,
.agenda-calendar-row__lock {
  border-radius: 7px;
}

.agenda-sidebar__summary {
  margin-top: 0;
  padding: 14px 4px 0;
}

.agenda-sidebar__summary-icon {
  border-radius: var(--agenda-radius-sm);
  background: var(--agenda-soft);
}

/* --- Zone principale et barre d'outils ---------------------------------- */

.agenda-main {
  border-radius: var(--agenda-radius);
}

.agenda-toolbar {
  min-height: 62px;
  padding: 11px 16px;
}

.agenda-toolbar__period {
  gap: 14px;
}

.agenda-toolbar__navigation {
  gap: 6px;
}

.agenda-toolbar__navigation > button:not(.agenda-today) {
  width: 32px;
  height: 32px;
  border: 1px solid var(--agenda-border);
  border-radius: var(--agenda-radius-sm);
  color: var(--agenda-muted);
}

.agenda-toolbar__navigation > button:not(.agenda-today):hover,
.agenda-today:hover {
  border-color: var(--agenda-soft-line);
  color: var(--agenda-accent);
  background: var(--agenda-soft);
}

.agenda-today {
  min-height: 32px;
  padding: 0 12px;
  border-radius: var(--agenda-radius-sm);
  font-size: 11.5px;
  font-weight: 650;
}

.agenda-toolbar h2 {
  font-size: 18px;
  font-weight: 750;
  letter-spacing: -0.01em;
}

.agenda-view-switch {
  gap: 2px;
  padding: 3px;
  border-radius: 10px;
}

.agenda-view-switch button {
  min-height: 30px;
  padding: 0 11px;
  border: 0;
  border-radius: 7px;
  font-size: 11px;
  font-weight: 600;
}

.agenda-view-switch button:hover {
  background: color-mix(in srgb, var(--dp-lift) 4%, transparent);
}

.agenda-view-switch button.is-active,
.agenda-view-switch button.is-active:hover {
  color: var(--agenda-accent);
  background: var(--agenda-soft);
}

.agenda-notice,
.agenda-action-error {
  border-radius: 10px;
}

/* --- Vue mois ----------------------------------------------------------- */

.month-calendar__weekdays {
  flex-basis: 36px;
  background: color-mix(in srgb, var(--agenda-bg) 35%, var(--agenda-surface));
}

.month-calendar__weekdays span {
  padding-left: 12px;
  font-size: 10px;
  font-weight: 700;
}

.month-day {
  padding: 6px 7px 7px;
  background: var(--agenda-surface);
  transition: background 0.15s ease;
}

.month-day:hover {
  background: color-mix(in srgb, var(--dp-lift) 2%, var(--agenda-surface));
}

.month-day:nth-child(7n),
.month-day:nth-child(7n - 1) {
  background: color-mix(in srgb, var(--agenda-bg) 25%, var(--agenda-surface));
}

.month-day.is-outside,
.month-day.is-outside:hover {
  background: color-mix(in srgb, var(--agenda-bg) 70%, var(--agenda-surface));
}

.month-day.is-today,
.month-day.is-today:hover {
  background: color-mix(in srgb, var(--agenda-accent) 5%, var(--agenda-surface));
}

.month-day__number {
  font-size: 11.5px;
  font-weight: 600;
}

.month-day__number > span:not(.iconify) {
  width: 26px;
  height: 26px;
  border-radius: var(--agenda-radius-sm);
  font-variant-numeric: tabular-nums;
}

.month-day.is-today .month-day__number > span:not(.iconify) {
  color: var(--agenda-accent);
  background: var(--agenda-soft);
  font-weight: 800;
}

/* « + » du survol : une petite pastille contrastée, lisible même sur la case
   d'aujourd'hui (fond vert). */
.month-day__number :deep(.iconify) {
  box-sizing: content-box;
  padding: 5px;
  border-radius: 7px;
  color: var(--agenda-text);
  background: color-mix(in srgb, var(--dp-lift) 9%, var(--agenda-surface));
  box-shadow: inset 0 0 0 1px var(--dp-line-strong);
}

.month-day__number:hover :deep(.iconify),
.month-day__number:focus-visible :deep(.iconify) {
  opacity: 1;
  color: var(--dp-on-accent, #fff);
  background: var(--agenda-accent);
  box-shadow: none;
}

.month-day__events {
  gap: 3px;
  margin-top: 4px;
}

/* Événement : pastille colorée devant le titre, fond léger à la couleur. */
.month-event {
  position: relative;
  padding: 4px 7px 4px 17px;
  border-left: 0;
  border-radius: 6px;
  background: color-mix(in srgb, var(--event-color) 13%, transparent);
}

.month-event::before {
  position: absolute;
  top: 50%;
  left: 7px;
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--event-color);
  content: "";
  transform: translateY(-50%);
}

.month-event:hover {
  background: color-mix(in srgb, var(--event-color) 22%, transparent);
}

.month-event span {
  font-size: 10.5px;
  font-weight: 600;
}

.month-event time {
  font-size: 9.5px;
  font-variant-numeric: tabular-nums;
}

.month-day__more {
  border-radius: 6px;
  font-size: 10px;
}

/* --- Vues semaine et jour ----------------------------------------------- */

.time-grid__head {
  background: color-mix(in srgb, var(--agenda-bg) 35%, var(--agenda-surface));
}

.time-grid__day-head {
  gap: 3px;
  padding: 9px 6px;
}

.time-grid__day-head > span {
  font-size: 10px;
}

.time-grid__day-head > strong {
  width: 34px;
  height: 34px;
  border-radius: 10px;
  font-size: 16px;
  font-variant-numeric: tabular-nums;
}

.time-grid__day-head.is-today > strong {
  color: var(--agenda-accent);
  background: var(--agenda-soft);
}

.time-grid__banner {
  border-left: 0;
  border-radius: 6px;
  background: color-mix(in srgb, var(--event-color) 16%, transparent);
  box-shadow: inset 3px 0 0 var(--event-color);
}

.time-grid__banner:hover {
  background: color-mix(in srgb, var(--event-color) 26%, transparent);
}

.time-grid__col.is-today {
  background-color: color-mix(in srgb, var(--agenda-accent) 3.5%, transparent);
}

.time-grid__event {
  border: 0;
  border-radius: 8px;
  background: color-mix(in srgb, var(--event-color) 18%, var(--agenda-surface));
  box-shadow: inset 3px 0 0 var(--event-color);
}

.time-grid__event:hover {
  background: color-mix(in srgb, var(--event-color) 28%, var(--agenda-surface));
  box-shadow:
    inset 3px 0 0 var(--event-color),
    0 6px 16px rgb(0 0 0 / 0.3);
}

/* --- Vue année ---------------------------------------------------------- */

.year-calendar {
  grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
  gap: 12px;
}

.year-month {
  border-radius: 12px;
  background: var(--agenda-surface);
}

.year-month:hover {
  border-color: var(--agenda-soft-line);
  background: color-mix(in srgb, var(--dp-lift) 2%, var(--agenda-surface));
}

.year-month__heading > strong {
  font-size: 13px;
  font-weight: 700;
}

.year-month__day {
  border-radius: 6px;
}

.year-month__day.is-today {
  color: var(--agenda-accent);
  background: var(--agenda-soft);
  font-weight: 800;
}

.year-month__day.is-today > i {
  background: var(--agenda-accent);
}

/* --- À venir ------------------------------------------------------------ */

.upcoming-day.is-today .upcoming-day__num {
  border-color: var(--agenda-soft-line);
  color: var(--agenda-accent);
  background: var(--agenda-soft);
}

/* --- Fenêtres ----------------------------------------------------------- */

.agenda-cal-pick__option.is-on {
  border-color: color-mix(in srgb, var(--cal-color) 55%, transparent);
  background: color-mix(in srgb, var(--cal-color) 14%, transparent);
}

@media (max-width: 1100px) {
  .agenda-workspace {
    grid-template-columns: 215px minmax(0, 1fr);
    gap: 14px;
    padding: 15px;
  }
  .agenda-view-switch button {
    padding: 0 7px;
  }
  .agenda-view-switch button span:not(.iconify) {
    display: none;
  }
}

@media (max-width: 760px) {
  .agenda-modal {
    padding: 12px;
  }
  .agenda-dialog {
    width: 100%;
    max-height: 94vh;
  }
  .agenda-dialog__header {
    gap: 11px;
    padding: 16px;
  }
  .agenda-dialog__body,
  .agenda-detail__body,
  .agenda-confirm__body {
    gap: 13px;
    padding: 16px;
  }
  .agenda-dialog__footer {
    flex-wrap: wrap;
    padding: 12px 16px;
  }
  .agenda-dialog__footer > button {
    flex: 1;
  }
  .agenda-dialog__dates {
    grid-template-columns: 1fr;
    gap: 13px;
  }
  /* Le layout ne défile pas : sur téléphone, c'est la page qui défile. */
  .agenda-page {
    height: auto;
    overflow-y: auto;
  }
  .agenda-heading {
    gap: 9px;
  }
  .agenda-heading__icon {
    width: 33px;
    height: 33px;
  }
  .agenda-heading__eyebrow {
    font-size: 8px;
  }
  .agenda-heading h1 {
    font-size: 15px;
  }
  .agenda-header__status {
    font-size: 0;
  }
  .agenda-header__status > span {
    width: 8px;
    height: 8px;
  }
  .agenda-workspace {
    display: flex;
    flex: 0 0 auto;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
    padding: 12px;
  }
  .agenda-sidebar {
    display: grid;
    grid-template-columns: minmax(210px, 1fr) minmax(130px, 0.7fr);
    align-items: start;
    gap: 10px;
  }
  .agenda-create--side {
    display: none;
  }
  .mini-calendar {
    padding: 9px;
  }
  .mini-calendar__header {
    padding-bottom: 6px;
  }
  .mini-calendar__grid {
    gap: 0;
  }
  .mini-calendar__weekday {
    width: 23px;
    height: 19px;
  }
  .mini-calendar__grid button {
    width: 23px;
    height: 23px;
  }
  .agenda-calendars {
    margin: 4px 0 0;
    padding: 8px;
    border: 1px solid var(--agenda-border);
    border-radius: 9px;
    background: var(--agenda-surface);
  }
  .agenda-sidebar__label {
    margin-left: 0;
  }
  .agenda-calendar-toggle {
    gap: 7px;
    padding: 0 2px;
    font-size: 10px;
  }
  .agenda-sidebar__summary {
    grid-column: 1 / -1;
    margin: 0;
    padding: 6px 3px;
    border: 0;
  }
  .agenda-main {
    min-height: 610px;
    overflow: visible;
  }
  .agenda-toolbar {
    flex-wrap: wrap;
    gap: 9px;
    padding: 10px;
  }
  .agenda-toolbar__period {
    width: 100%;
    justify-content: space-between;
    gap: 8px;
  }
  .agenda-toolbar h2 {
    font-size: 13px;
  }
  .agenda-toolbar__navigation {
    gap: 2px;
  }
  .agenda-toolbar__navigation > button:not(.agenda-today) {
    width: 27px;
    height: 28px;
  }
  .agenda-today {
    min-height: 28px;
    padding: 0 7px;
    font-size: 10px;
  }
  .agenda-view-switch {
    width: 100%;
    justify-content: space-between;
  }
  .agenda-view-switch button {
    flex: 1;
    min-width: 30px;
  }
  .agenda-view-switch button span:not(.iconify) {
    display: inline;
    font-size: 9px;
  }
  .month-calendar {
    min-height: 560px;
    overflow: visible;
  }
  .month-calendar__weekdays {
    flex-basis: 31px;
  }
  .month-calendar__weekdays span {
    justify-content: center;
    padding: 0;
    font-size: 8px;
  }
  .month-calendar__days {
    grid-template-rows: repeat(var(--week-count), minmax(75px, 1fr));
  }
  .month-day {
    padding: 3px 2px;
  }
  .month-day__number {
    justify-content: center;
  }
  .month-day__number > span {
    width: 22px;
    height: 22px;
    font-size: 10px;
  }
  .month-day__number :deep(.iconify) {
    display: none;
  }
  .month-day__events {
    gap: 2px;
    margin-top: 2px;
  }
  .month-event {
    justify-content: center;
    padding: 3px 2px;
    border-left-width: 2px;
  }
  .month-event time {
    display: none;
  }
  .month-event span {
    font-size: 8px;
  }
  .month-day__more {
    padding-left: 2px;
    font-size: 8px;
  }
  .year-calendar {
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 340px), 1fr));
    gap: 8px;
    padding: 12px;
  }
  .year-month {
    padding: 10px;
    gap: 8px;
  }
  .year-month__heading {
    gap: 6px;
    padding-right: 14px;
  }
  .year-month__heading > strong {
    font-size: 10px;
  }
  .year-month__count {
    font-size: 8px;
  }
  .year-month__days {
    gap: 1px;
  }
  .year-month__day {
    width: 26px;
    height: 26px;
    font-size: 8px;
  }
  .year-month__day > i {
    bottom: 3px;
  }
  .agenda-notice {
    align-items: flex-start;
    margin: 10px;
    padding: 10px;
  }
  .agenda-notice__icon {
    width: 30px;
    height: 30px;
    flex-basis: 30px;
  }
  .agenda-notice__link {
    align-self: center;
  }
}

@media (prefers-reduced-motion: reduce) {
  .agenda-page *,
  .agenda-page *::before,
  .agenda-page *::after {
    scroll-behavior: auto !important;
    animation-duration: 0.01ms !important;
    transition-duration: 0.01ms !important;
  }
}
</style>

<style>
/* Preset à fond clair : l'accent lui-même, assez foncé, à la place des verts éclaircis. */
:root[data-scheme="light"] .agenda-page,
:root[data-scheme="light"] .agenda-header-resources {
  --agenda-accent: var(--dp-accent);
}

:root[data-scheme="light"] .agenda-create--side {
  color: var(--dp-accent);
}

:root[data-scheme="light"] .agenda-create--side:hover {
  color: color-mix(in srgb, var(--dp-accent) 15%, white);
}

:root[data-scheme="light"] .agenda-notice__link:hover {
  color: color-mix(in srgb, var(--dp-accent) 80%, var(--dp-lift));
}

:root[data-scheme="light"] .agenda-button--primary:hover:not(:disabled) {
  background: color-mix(in srgb, var(--dp-accent) 88%, var(--dp-lift));
}
</style>

<style>
/* Fenêtre « + x autres » (hors du composant : téléportée dans <body>). */
.day-popover {
  position: fixed;
  z-index: 60;
  display: flex;
  max-height: min(420px, calc(100vh - 16px));
  flex-direction: column;
  gap: 8px;
  padding: 10px;
  border: 1px solid var(--dp-line-strong);
  border-radius: 12px;
  color: var(--dp-text);
  background: var(--dp-panel);
  box-shadow: 0 18px 48px rgb(0 0 0 / 0.5);
  outline: none;
}
.day-popover__head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 8px;
  padding: 0 2px;
}
.day-popover__head h3 {
  margin: 0;
  font-size: 13px;
}
.day-popover__head h3::first-letter {
  text-transform: uppercase;
}
.day-popover__head small {
  color: var(--dp-text-dim);
  font-size: 10px;
}
.day-popover__head button {
  display: grid;
  width: 26px;
  height: 26px;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 7px;
  color: var(--dp-text-dim);
  background: transparent;
  cursor: pointer;
}
.day-popover__head button:hover {
  color: var(--dp-text);
  background: var(--dp-bg);
}
.day-popover__list {
  display: grid;
  gap: 3px;
  min-height: 0;
  overflow-y: auto;
}
.day-popover .month-event {
  display: grid;
  grid-template-columns: minmax(0, 1fr) max-content;
  align-items: center;
  gap: 6px;
  min-width: 0;
  padding: 6px 8px;
  border: 0;
  border-left: 3px solid var(--event-color);
  border-radius: 4px;
  color: var(--dp-text);
  background: color-mix(in srgb, var(--event-color) 12%, var(--dp-panel-2));
  font: inherit;
  text-align: left;
  cursor: pointer;
}
.day-popover .month-event:hover {
  background: color-mix(in srgb, var(--event-color) 22%, var(--dp-panel-2));
}
.day-popover .month-event span {
  overflow: hidden;
  font-size: 11px;
  font-weight: 550;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.day-popover .month-event time {
  color: var(--dp-text-dim);
  font-size: 10px;
  white-space: nowrap;
}
.day-popover__add {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  padding: 6px;
  border: 1px dashed var(--dp-line-strong);
  border-radius: 7px;
  color: var(--dp-text-dim);
  background: transparent;
  font: inherit;
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
}
.day-popover__add:hover {
  border-color: var(--dp-accent-line);
  color: var(--dp-accent);
  background: var(--dp-accent-soft);
}
</style>
