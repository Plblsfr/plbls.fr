import type { IconName } from '@plbls/ui-svelte'

const LOGOS: Record<string, IconName> = { security: 'security', aegis: 'cadenas', estompe: 'bulle', vigie: 'cible', grenier: 'boite', sentinelle: 'alerte', web: 'globe', escale: 'voyages', redis: 'boite', livekit: 'mic', photon: 'cherche', plbls: 'plbls', virage: 'voiture', taniere: 'bouclier', entracte: 'entracte', regie: 'regie', sablier: 'sablier', tirelire: 'tirelire', griffon: 'griffon', pellicule: 'pellicule', postgres: 'dossier', keycloak: 'cle' }
export const logo = (nom: string) => Object.entries(LOGOS).find(([k]) => nom.toLowerCase().includes(k))?.[1] ?? 'boite'
