export type Acces = 'ok' | 'partiel' | 'non'

export interface EtatSauvegarde {
  disponible: boolean
  actif: boolean
  wifi: boolean
  dossiers: string[] | null
  acces: Acces
  gestion: boolean
  gestionPossible: boolean
  enCours: boolean
  restants: number
  fichier: string
  envoyes: number
  derniere: number
  erreur: string
  aConfirmer: number
  aEffacer: number
}

export interface Dossier { id: string; label: string; nombre: number; parDefaut: boolean }

export const ETAT_VIDE: EtatSauvegarde = {
  disponible: false, actif: false, wifi: true, dossiers: null, acces: 'non', gestion: false, gestionPossible: false,
  enCours: false, restants: 0, fichier: '', envoyes: 0, derniere: 0, erreur: '', aConfirmer: 0, aEffacer: 0,
}

const lire = (json: string): Record<string, unknown> => {
  try { const j = JSON.parse(json); return j && typeof j === 'object' && !Array.isArray(j) ? j : {} } catch { return {} }
}

export function parseEtat(json: string): EtatSauvegarde {
  const j = lire(json)
  const d = ETAT_VIDE
  const b = (k: keyof EtatSauvegarde) => (typeof j[k] === 'boolean' ? (j[k] as boolean) : (d[k] as boolean))
  const n = (k: keyof EtatSauvegarde) => (typeof j[k] === 'number' && Number.isFinite(j[k]) ? (j[k] as number) : (d[k] as number))
  const s = (k: keyof EtatSauvegarde) => (typeof j[k] === 'string' ? (j[k] as string) : (d[k] as string))
  return {
    disponible: b('disponible'), actif: b('actif'), wifi: b('wifi'),
    dossiers: Array.isArray(j.dossiers) ? j.dossiers.filter((x): x is string => typeof x === 'string') : null,
    acces: j.acces === 'ok' || j.acces === 'partiel' ? j.acces : 'non',
    gestion: b('gestion'), gestionPossible: b('gestionPossible'), enCours: b('enCours'), restants: n('restants'), fichier: s('fichier'),
    envoyes: n('envoyes'), derniere: n('derniere'), erreur: s('erreur'), aConfirmer: n('aConfirmer'), aEffacer: n('aEffacer'),
  }
}

export function parseDossiers(json: string): Dossier[] {
  try {
    const a: unknown = JSON.parse(json)
    return Array.isArray(a)
      ? a.filter((x): x is Dossier => typeof x?.id === 'string' && typeof x?.label === 'string' && typeof x?.nombre === 'number').map((x) => ({ ...x, parDefaut: x.parDefaut === true }))
      : []
  } catch {
    return []
  }
}

export const choisis = (etat: EtatSauvegarde, dossiers: Dossier[]) => new Set(etat.dossiers ?? dossiers.filter((x) => x.parDefaut).map((x) => x.id))

export function basculer(etat: EtatSauvegarde, dossiers: Dossier[], id: string, oui: boolean): string[] {
  const s = choisis(etat, dossiers)
  if (oui) s.add(id)
  else s.delete(id)
  return [...s].sort()
}
