/**
 * Tutoriels (visites guidées) : chaque étape ouvre sa page et met en évidence
 * un élément marqué `data-tour="…"`, avec une bulle d'explication. Tout se passe
 * dans le navigateur : une visite ne modifie rien, ni pour soi ni pour les autres.
 */
export interface TutorialStep {
  /** Page de l'étape, avec l'onglet éventuel en ancre (« /hopital#morgue »). */
  route: string;
  /**
   * Élément mis en évidence : la valeur de son attribut `data-tour` (le premier
   * visible s'il y en a plusieurs). Absent : la bulle s'affiche au centre.
   */
  target?: string;
  title: string;
  /** Paragraphes de la bulle ; `**texte**` le met en gras. */
  text: string[];
  /** Texte affiché à la place de la mise en évidence si l'élément est absent. */
  missing?: string;
  /** Étape montrée seulement à qui a accès à cette page (clé de NAV_ITEMS). */
  requires?: string;
  /** Avant l'étape (ouvrir une fenêtre en lecture…) ; ne doit rien enregistrer. */
  enter?: () => void | Promise<void>;
  /** En quittant l'étape (refermer ce qu'`enter` a ouvert). */
  leave?: () => void;
}

export interface Tutorial {
  id: string;
  /** Page à laquelle il faut avoir accès pour voir ce tutoriel (clé de NAV_ITEMS). */
  page: string;
  title: string;
  description: string;
  icon: string;
  steps: TutorialStep[];
}
