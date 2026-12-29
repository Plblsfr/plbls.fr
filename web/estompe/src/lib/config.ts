/** Configuration d'exécution : /config.js (écrasé au démarrage du conteneur), sinon variables Vite. */
interface RuntimeConfig {
  apiUrl?: string
  gatewayUrl?: string
  /** Émetteur Keycloak (ex. https://auth.plbls.fr/realms/default), pour la connexion PKCE de l'app Windows. */
  keycloakIssuer?: string
  /** API d'Entracte (films et séries) ; vide = pas de section Entracte ni de salon cinéma. */
  entracteUrl?: string
  sablierUrl?: string
  tirelireUrl?: string
  griffonUrl?: string
  pelliculeUrl?: string
  /** API d'Escale (voyages en voiture) ; vide = pas de section Voyages. */
  escaleUrl?: string
  taniereUrl?: string
  taniereApiUrl?: string
  /** Adresse publique du front web, pour les liens partagés depuis les apps natives ; vide = origine de la page. */
  webUrl?: string
  /** Géoplateforme de l'IGN : fonds de carte et géocodage. */
  geopfUrl?: string
  fuseau?: string
  /** Images au plus par signalement. */
  capturesMax?: number
  copie?: boolean
}

const rc: RuntimeConfig = (typeof window !== 'undefined' && (window as unknown as { __ESTOMPE__?: RuntimeConfig }).__ESTOMPE__) || {}
const strip = (s: string) => s.replace(/\/$/, '')

export const config = {
  apiUrl: strip(rc.apiUrl || import.meta.env.VITE_API_URL || ''),
  gatewayUrl: strip(rc.gatewayUrl || import.meta.env.VITE_GATEWAY_URL || ''),
  keycloakIssuer: strip(rc.keycloakIssuer || import.meta.env.VITE_KEYCLOAK_ISSUER || ''),
  entracteUrl: strip(rc.entracteUrl || import.meta.env.VITE_ENTRACTE_URL || ''),
  sablierUrl: strip(rc.sablierUrl || import.meta.env.VITE_SABLIER_URL || ''),
  tirelireUrl: strip(rc.tirelireUrl || import.meta.env.VITE_TIRELIRE_URL || ''),
  griffonUrl: strip(rc.griffonUrl || import.meta.env.VITE_GRIFFON_URL || ''),
  pelliculeUrl: strip(rc.pelliculeUrl || import.meta.env.VITE_PELLICULE_URL || ''),
  escaleUrl: strip(rc.escaleUrl || import.meta.env.VITE_ESCALE_URL || ''),
  taniereUrl: strip(rc.taniereUrl || import.meta.env.VITE_TANIERE_URL || ''),
  taniereApiUrl: strip(rc.taniereApiUrl || import.meta.env.VITE_TANIERE_API_URL || ''),
  webUrl: strip(rc.webUrl || import.meta.env.VITE_WEB_URL || ''),
  geopfUrl: strip(rc.geopfUrl || import.meta.env.VITE_GEOPF_URL || ''),
  fuseau: rc.fuseau || import.meta.env.VITE_FUSEAU || undefined,
  capturesMax: Number(rc.capturesMax || import.meta.env.VITE_CAPTURES_MAX || 0),
  copie: !!rc.copie,
}

export const adresseMisesAJour = (web = config.webUrl) => `${web || location.origin}/updates`

export const lienPublic = (chemin: string, web = config.webUrl) => `${web ? `${web}/` : `${location.origin}${location.pathname}`}${chemin}`
