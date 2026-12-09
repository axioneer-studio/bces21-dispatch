export interface Agent {
  id: number;
  first_name: string;
  last_name: string;
  /** Nom choisi par le titulaire pour sa tuile (menu du compte) ; vide : le prénom. */
  display_name?: string | null;
  phone: string | null;
  email: string | null;
  arrival_date: string | null;
  gender: "homme" | "femme" | "autre" | null;
  birth_date: string | null;
  diploma: boolean;
  boat_license: boolean;
  boat_license_date: string | null;
  helicopter_license: boolean;
  helicopter_license_date: string | null;
  competencies: string[];
  is_active: boolean;
  /** Tuile temporaire (renfort LSES…) créée depuis le Dispatch. */
  is_temporary?: boolean;
  account_user_id: number | null;
  account_username: string | null;
  grade_id: number | null;
  grade_name: string | null;
  grade_level: number | null;
  grade_color: string | null;
  /** Grade coché « Fait partie de la Direction ». */
  grade_is_direction?: boolean;
  grade_permissions: string[];
  /** L’astreinte a été validée par la Centrale. */
  astreinte_validated: boolean;
  discord_id?: string | null;
  discord_avatar?: string | null;
}

export function sortAgentsByGradeAndArrival(agents: Agent[]): Agent[] {
  return [...agents].sort((a, b) => {
    const gradeOrder =
      (a.grade_level ?? Number.MAX_SAFE_INTEGER) -
      (b.grade_level ?? Number.MAX_SAFE_INTEGER);
    if (gradeOrder !== 0) return gradeOrder;

    const arrivalOrder = (a.arrival_date ?? "9999-12-31").localeCompare(
      b.arrival_date ?? "9999-12-31",
    );
    if (arrivalOrder !== 0) return arrivalOrder;

    return (
      a.first_name.localeCompare(b.first_name, "fr") ||
      a.last_name.localeCompare(b.last_name, "fr") ||
      a.id - b.id
    );
  });
}

export function agentFirstName(a: Agent): string {
  return a.first_name || a.account_username || "Employé";
}

const EMOJI_ONLY = /^(?:[\p{So}\p{Sk}\p{Mn}\p{Me}‍\u{E0020}-\u{E007F}]|\s)+$/u;
const SYMBOL = /\p{So}/u;

/**
 * Rien que des emojis (et des espaces) : ils s'ajoutent après le prénom au lieu
 * de le remplacer. Même règle que `is_emoji_only` (backend, controllers/human_resources).
 */
export function isEmojiOnly(text: string): boolean {
  return EMOJI_ONLY.test(text) && SYMBOL.test(text);
}

/**
 * Vrai nom, pour l'affectation des radios : le prénom, suivi de l'initiale du
 * nom si un autre employé a le même prénom. Le surnom et les emojis de la tuile
 * n'y figurent pas.
 */
export function agentRealName(a: Agent, allAgents?: Agent[]): string {
  const first = agentFirstName(a);
  const last = a.last_name || "";
  if (!last || !allAgents) return first;
  const homonyms = allAgents.filter(
    (x) => agentFirstName(x).toLowerCase() === first.toLowerCase(),
  );
  return homonyms.length > 1
    ? `${first} ${last.charAt(0).toUpperCase()}.`
    : first;
}

/** Nom choisi par le titulaire qui remplace son prénom (pas des emojis seuls). */
function chosenName(a: Agent): string {
  const chosen = a.display_name?.trim() ?? "";
  return chosen && !isEmojiOnly(chosen) ? chosen : "";
}

/**
 * Nom choisi par le titulaire s'il en a un. Sinon le prénom, suivi de l'initiale
 * du nom si une autre tuile affiche le même prénom, puis des emojis choisis
 * (« FranFran 🚑 »).
 */
export function agentDisplayName(a: Agent, allAgents?: Agent[]): string {
  const chosen = chosenName(a);
  if (chosen) return chosen;
  const emojis = a.display_name?.trim() ?? "";
  const first = agentFirstName(a);
  const last = a.last_name || "";
  const homonym =
    Boolean(last && allAgents) &&
    allAgents!.filter(
      (x) =>
        (chosenName(x) || agentFirstName(x)).toLowerCase() ===
        first.toLowerCase(),
    ).length > 1;
  const base = homonym ? `${first} ${last.charAt(0).toUpperCase()}.` : first;
  return emojis ? `${base} ${emojis}` : base;
}

/**
 * Numéro d'appel : toujours au format `555-XXXX`.
 * - `5551234`, `555-1234`, `555 1234` → `555-1234`
 * - autres longueurs → last 4 masqués (`…1234`) pour rester compact
 */
export function agentCallsign(a: Agent): string {
  const raw = (a.phone || "").trim();
  if (!raw) return "—";
  const digits = raw.replace(/\D/g, "");
  if (digits.length < 4) return raw;
  const last4 = digits.slice(-4);
  if (digits.length === 7) return `555-${last4}`;
  return `…${last4}`;
}

export function agentAvatarUrl(a: Agent): string | null {
  if (!a.discord_avatar || !a.discord_id) return null;
  return `https://cdn.discordapp.com/avatars/${a.discord_id}/${a.discord_avatar}.png?size=80`;
}
