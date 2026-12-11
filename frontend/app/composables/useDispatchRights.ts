/**
 * Droits du compte sur le Dispatch, donnés par son grade (Direction › Grades).
 * Un super-admin a tout ; un spectateur n'a rien. Le middleware d'accès les pose
 * à chaque navigation et le Dispatch les relit en direct (useLiveRefresh) ; le
 * serveur refuse de toute façon une action sans le droit.
 */
export const DISPATCH_RIGHTS = {
  interventions: "dispatch.manage_slots",
  tiles: "dispatch.manage_assignments",
  radios: "dispatch.manage_radios",
  hospital: "dispatch.manage_state",
  frequencies: "dispatch.manage_frequencies",
  note: "dispatch.manage_note",
  temporary: "dispatch.manage_temporary",
} as const;

export type DispatchRight = keyof typeof DISPATCH_RIGHTS;

interface GradeRights {
  superAdmin: boolean;
  permissions: string[];
}

export function useGradeRights() {
  return useState<GradeRights>("grade-rights", () => ({
    superAdmin: false,
    permissions: [],
  }));
}

/** Met à jour les droits d'après une réponse de `/api/me`. */
export function setGradeRights(
  user: { is_super_admin?: boolean; grade_permissions?: string[] } | null,
) {
  useGradeRights().value = {
    superAdmin: Boolean(user?.is_super_admin),
    permissions: user?.grade_permissions ?? [],
  };
}

export function useDispatchRights() {
  const rights = useGradeRights();
  const spectator = useSpectator();
  const can = (right: DispatchRight) =>
    computed(
      () =>
        !spectator.value &&
        (rights.value.superAdmin ||
          rights.value.permissions.includes(DISPATCH_RIGHTS[right])),
    );
  return {
    /** Créer et supprimer les interventions, leur ZIP et leur statut. */
    interventions: can("interventions"),
    /** Déplacer les tuiles (affecter et retirer les employés). */
    tiles: can("tiles"),
    /** Affecter les radios. */
    radios: can("radios"),
    /** Statut de l'hôpital. */
    hospital: can("hospital"),
    /** Fréquences radio. */
    frequencies: can("frequencies"),
    /** Prise de note centrale. */
    note: can("note"),
    /** Tuiles temporaires (LSES). */
    temporary: can("temporary"),
  };
}
