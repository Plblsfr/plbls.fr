export type ContexteNav = 'service' | 'messagerie'

export type EtatRail = Record<ContexteNav, boolean>

export const RAIL_DEFAUT: EtatRail = { service: false, messagerie: true }

export type ServicesDispo = { films: boolean; musique: boolean; regie: boolean; stats: boolean; tirelire: boolean; griffon: boolean; voyages: boolean; admin: boolean }

export function contexteNav(route: string, dispo: ServicesDispo): ContexteNav {
  return route in dispo && dispo[route as keyof ServicesDispo] ? 'service' : 'messagerie'
}

export const basculerRail = (etat: EtatRail, contexte: ContexteNav): EtatRail => ({ ...etat, [contexte]: !etat[contexte] })

export const railReplie = (etat: EtatRail, contexte: ContexteNav, etroit: boolean, mode: ModeNav = 'classique') => (etroit ? contexte === 'messagerie' && mode !== 'arbre' : etat[contexte])

export interface DocTransition {
  documentElement: { dataset: DOMStringMap }
  startViewTransition?: (maj: () => Promise<void>) => { finished: Promise<unknown> }
}

export function animerRail(doc: DocTransition, reduit: boolean, maj: () => Promise<void>): Promise<void> {
  if (reduit || typeof doc.startViewTransition !== 'function') return maj()
  doc.documentElement.dataset.railAnim = ''
  const transition = doc.startViewTransition(maj)
  return transition.finished.then(() => {}, () => {}).finally(() => { delete doc.documentElement.dataset.railAnim })
}

export type ModeNav = 'classique' | 'lanceur' | 'espaces' | 'arbre'

export const MODES_NAV: readonly ModeNav[] = ['classique', 'lanceur', 'espaces', 'arbre']

export const modeNav = (valeur: unknown): ModeNav => (MODES_NAV.includes(valeur as ModeNav) ? (valeur as ModeNav) : 'classique')

export const basculerEpingle = (epingles: readonly string[], id: string): string[] => (epingles.includes(id) ? epingles.filter((e) => e !== id) : [...epingles, id])

export const servicesDuRail = <T extends { id: string; actif: boolean }>(services: readonly T[], epingles: readonly string[]): T[] => services.filter((s) => s.actif || epingles.includes(s.id))
