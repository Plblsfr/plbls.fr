import type { Scope } from './search'
import type { Message } from './types'

/** Recherche de messages : fenêtre ouverte ou non, et conversation affichée (portée proposée par défaut). Renseigné par le Shell. */
export const searchNav = $state({ open: false, convKey: '', serverId: '' })

export type IdChoix = 'de' | 'dans' | 'date' | 'a'
export interface Filtre { label: string; insert: string }
interface Cherchee { moi: string; convKey: string; serverId: string; query: string; filtres: Partial<Record<IdChoix, Filtre>>; searched: string; scope: Scope; sort: 'relevance' | 'date'; results: Message[]; more: boolean; ailleurs: boolean; a: number }
const GARDE_MS = 10 * 60_000
let cherchee: Cherchee | undefined
export const garderRecherche = (c: Omit<Cherchee, 'a'>) => { cherchee = c.query.trim() || Object.keys(c.filtres).length ? { ...c, a: Date.now() } : undefined }
export function rechercheGardee(moi: string): Cherchee | undefined {
  const c = cherchee
  if (!c || c.moi !== moi || Date.now() - c.a > GARDE_MS) return undefined
  if ((c.scope === 'conv' && c.convKey !== searchNav.convKey) || (c.scope === 'server' && c.serverId !== searchNav.serverId)) return undefined
  return c
}

export const openSearch = () => { searchNav.open = true }
