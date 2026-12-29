import type { IconName } from '@plbls/ui-svelte'

const LOGOS: Record<string, IconName> = { security: 'security', aegis: 'aegis', estompe: 'estompe', vigie: 'vigie', grenier: 'grenier', sentinelle: 'sentinelle', web: 'plbls', escale: 'voyages', redis: 'boite', livekit: 'mic', dictee: 'dictee', photon: 'cherche', plbls: 'plbls', virage: 'voiture', taniere: 'taniere', entracte: 'entracte', regie: 'regie', sablier: 'stats', tirelire: 'comptes', griffon: 'notes', pellicule: 'pellicule', postgres: 'dossier', keycloak: 'cle' }
export const logo = (nom: string) => Object.entries(LOGOS).find(([k]) => nom.toLowerCase().includes(k))?.[1] ?? 'boite'
