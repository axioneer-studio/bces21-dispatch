import { ADMINISTRATION_TUTORIALS } from "./administration";
import { AGENDA_TUTORIALS } from "./agenda";
import { CRISIS_TUTORIALS } from "./crisis";
import { DIRECTION_TUTORIALS } from "./direction";
import { DISPATCH_TUTORIALS } from "./dispatch";
import { DOCUMENTS_TUTORIALS } from "./documents";
import { HOSPITAL_TUTORIALS } from "./hospital";
import { HUMAN_RESOURCES_TUTORIALS } from "./human-resources";
import { STOCK_TUTORIALS } from "./stock";
import { TRAINER_TUTORIALS } from "./trainer";
import { TRAINING_TUTORIALS } from "./training";
import type { Tutorial } from "./types";

/** Tous les tutoriels, page par page (la fenêtre les range dans l'ordre de NAV_ITEMS). */
export const TUTORIALS: Tutorial[] = [
  ...DISPATCH_TUTORIALS,
  ...HOSPITAL_TUTORIALS,
  ...CRISIS_TUTORIALS,
  ...AGENDA_TUTORIALS,
  ...DOCUMENTS_TUTORIALS,
  ...STOCK_TUTORIALS,
  ...TRAINING_TUTORIALS,
  ...TRAINER_TUTORIALS,
  ...HUMAN_RESOURCES_TUTORIALS,
  ...DIRECTION_TUTORIALS,
  ...ADMINISTRATION_TUTORIALS,
];
