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

export type ModeNav = 'classique' | 'arbre' | 'espaces'

export const MODES_NAV: readonly ModeNav[] = ['classique', 'arbre', 'espaces']

export const modeNav = (valeur: unknown): ModeNav => (MODES_NAV.includes(valeur as ModeNav) ? (valeur as ModeNav) : 'classique')
