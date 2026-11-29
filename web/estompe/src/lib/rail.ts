export type ContexteNav = 'service' | 'messagerie'

export type EtatRail = Record<ContexteNav, boolean>

export const RAIL_DEFAUT: EtatRail = { service: false, messagerie: true }

export type ServicesDispo = { films: boolean; musique: boolean; regie: boolean; stats: boolean; tirelire: boolean; admin: boolean }

export function contexteNav(route: string, dispo: ServicesDispo): ContexteNav {
  return route in dispo && dispo[route as keyof ServicesDispo] ? 'service' : 'messagerie'
}

export const basculerRail = (etat: EtatRail, contexte: ContexteNav): EtatRail => ({ ...etat, [contexte]: !etat[contexte] })

export const railReplie = (etat: EtatRail, contexte: ContexteNav, etroit: boolean) => (etroit ? contexte === 'messagerie' : etat[contexte])
