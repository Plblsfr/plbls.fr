import { sansAccents, type IconName } from '@plbls/ui-svelte'

const LOGOS: Record<string, IconName> = { security: 'security', aegis: 'aegis', estompe: 'estompe', vigie: 'vigie', grenier: 'grenier', sentinelle: 'sentinelle', web: 'plbls', escale: 'voyages', voyages: 'voyages', redis: 'boite', livekit: 'mic', dictee: 'dictee', photon: 'cherche', plbls: 'plbls', virage: 'virage', taniere: 'taniere', entracte: 'entracte', regie: 'regie', sablier: 'stats', stats: 'stats', tirelire: 'comptes', pellicule: 'pellicule', postgres: 'dossier', keycloak: 'cle' }
export const logo = (nom: string) => Object.entries(LOGOS).find(([k]) => sansAccents(nom).includes(k))?.[1] ?? 'boite'

export function etatDe(statut: string): { nom: string; ton: 'ok' | 'attention' | 'danger'; arrete: boolean } {
  const [etat, sante = ''] = statut.split(':')
  if (etat === 'running') return sante === 'unhealthy' ? { nom: 'En mauvaise santé', ton: 'danger', arrete: false } : { nom: 'En marche', ton: 'ok', arrete: false }
  if (etat === 'starting' || etat === 'restarting') return { nom: 'Démarre', ton: 'attention', arrete: false }
  if (etat === 'degraded') return { nom: 'En partie arrêté', ton: 'danger', arrete: false }
  if (etat === 'exited' || etat === 'stopped' || etat === '') return { nom: 'Arrêté', ton: 'danger', arrete: true }
  return { nom: etat, ton: 'attention', arrete: false }
}
