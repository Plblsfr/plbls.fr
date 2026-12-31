/// <reference types="svelte" />
/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** URL de l'API Estompe (ex. https://api.plbls.fr/estompe). Vide = même origine. */
  readonly VITE_API_URL?: string
  /** URL d'auth-gateway (ex. https://api.plbls.fr/security). */
  readonly VITE_GATEWAY_URL?: string
  /** Émetteur Keycloak pour la connexion de l'app Windows. */
  readonly VITE_KEYCLOAK_ISSUER?: string
  /** URL de l'API d'Entracte (ex. https://api.plbls.fr/entracte) ; vide = pas de section Entracte. */
  readonly VITE_ENTRACTE_URL?: string
  readonly VITE_ENTRACTE_LIBRE?: string
  readonly VITE_SABLIER_URL?: string
  readonly VITE_TIRELIRE_URL?: string
  readonly VITE_PELLICULE_URL?: string
  readonly VITE_ESCALE_URL?: string
  readonly VITE_TANIERE_URL?: string
  readonly VITE_TANIERE_API_URL?: string
  readonly VITE_WEB_URL?: string
  readonly VITE_GEOPF_URL?: string
  readonly VITE_FUSEAU?: string
  readonly VITE_CAPTURES_MAX?: string
}

declare module 'virtual:pwa-register' {
  export function registerSW(options?: { immediate?: boolean }): (reloadPage?: boolean) => Promise<void>
}

declare module '@sapphi-red/web-noise-suppressor/*?url' {
  const url: string
  export default url
}

declare module '@lofcz/deepfilternet-web/*?url' {
  const url: string
  export default url
}

declare module '@lofcz/deepfilternet-web/worklet'

declare const __APP_VERSION__: string
