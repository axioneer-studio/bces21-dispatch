/**
 * Nom, logo et image de fond du site, réglés dans Administration › Paramètres.
 *
 * Le même logo sert partout (barre latérale, pages de connexion, favicon).
 * Les adresses viennent de `/api/branding` (publique : la page de connexion la
 * lit sans session) ; elles sont versionnées, un nouvel envoi change l'adresse.
 * Rien de défini : les images par défaut de `public/assets/img/`.
 */
export interface Branding {
  name: string;
  logo_url: string;
  logo_custom: boolean;
  background_url: string;
  background_custom: boolean;
  storage_available: boolean;
}

const FALLBACK: Branding = {
  name: "BCES",
  logo_url: "/assets/img/logo.png",
  logo_custom: false,
  background_url: "/assets/img/background.png",
  background_custom: false,
  storage_available: false,
};

export function useBranding() {
  const branding = useState<Branding>("branding", () => ({ ...FALLBACK }));

  async function load() {
    try {
      const requestFetch = import.meta.server ? useRequestFetch() : $fetch;
      branding.value = await requestFetch<Branding>("/api/branding");
    } catch {
      // API injoignable : les images par défaut restent affichées.
    }
  }

  function set(value: Branding) {
    branding.value = value;
  }

  return {
    branding,
    siteName: computed(() => branding.value.name),
    logoUrl: computed(() => branding.value.logo_url),
    backgroundUrl: computed(() => branding.value.background_url),
    load,
    set,
  };
}
