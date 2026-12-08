/** Pages de l'application : la barre latérale les liste, le header y prend le titre de la page. */
export interface NavItem {
  to: string;
  label: string;
  icon: string;
  page: string;
}

export const NAV_ITEMS: readonly NavItem[] = [
  {
    to: "/dispatch",
    label: "Dispatch",
    icon: "lucide:radio-tower",
    page: "dispatch",
  },
  {
    to: "/hopital",
    label: "Hôpital",
    icon: "lucide:hospital",
    page: "hospital",
  },
  { to: "/crise", label: "Crise", icon: "lucide:siren", page: "crisis" },
  {
    to: "/agenda",
    label: "Agenda",
    icon: "lucide:calendar-days",
    page: "agenda",
  },
  {
    to: "/documents",
    label: "Documents",
    icon: "lucide:folder-open",
    page: "documents",
  },
  { to: "/stock", label: "Stock", icon: "lucide:boxes", page: "stock" },
  {
    to: "/poles-specialites",
    label: "Pôles & Spé",
    icon: "lucide:badge-check",
    page: "training",
  },
  {
    to: "/formation",
    label: "Formation",
    icon: "lucide:graduation-cap",
    page: "trainer",
  },
  {
    to: "/ressources-humaines",
    label: "Ressources humaines",
    icon: "lucide:users-round",
    page: "human-resources",
  },
  {
    to: "/direction",
    label: "Direction",
    icon: "lucide:landmark",
    page: "direction",
  },
  {
    to: "/administration",
    label: "Administration",
    icon: "lucide:settings",
    page: "administration",
  },
];
