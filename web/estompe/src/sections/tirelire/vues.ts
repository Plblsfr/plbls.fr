import { hrefs } from '../../lib/route.svelte'
import type { CleCategorie } from './api'
import { estCle } from './calculs'

export type Vue = 'accueil' | 'categorie' | 'questions' | 'evolution' | 'abonnements' | 'import' | 'reglages'
export type IdOnglet = 'mois' | 'evolution' | 'abonnements' | 'import'

export interface Onglet { id: IdOnglet; label: string; href: string; trace: string }

export const ONGLETS: Onglet[] = [
  { id: 'mois', label: 'Mois', href: hrefs.tirelire(), trace: 'M20 12a8 8 0 1 1-16 0 8 8 0 1 1 16 0M12 4v8l6 5' },
  { id: 'evolution', label: 'Évolution', href: hrefs.tirelire('evolution'), trace: 'M4 20V10M10 20V4M16 20v-7M22 20H2' },
  { id: 'abonnements', label: 'Abonnements', href: hrefs.tirelire('abonnements'), trace: 'M17 2l4 4-4 4M3 11V9a3 3 0 0 1 3-3h15M7 22l-4-4 4-4M21 13v2a3 3 0 0 1-3 3H3' },
  { id: 'import', label: 'Importer', href: hrefs.tirelire('import'), trace: 'M12 15V3M7 8l5-5 5 5M4 15v4a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-4' },
]

export const PERIODE = /^\d{4}-\d{2}-\d{2}$/
export const periodeValide = (id?: string) => (id && PERIODE.test(id) ? id : undefined)
export const periodeDe = (requete?: string) => periodeValide(new URLSearchParams(requete ?? '').get('periode') ?? undefined)

export type CleDetail = CleCategorie | 'a_confirmer'
export const cleDetail = (id?: string): CleDetail | undefined => (id === 'a_confirmer' || estCle(id) ? (id as CleDetail) : undefined)

export function vueDe(section?: string, id?: string): Vue {
  if (section === 'categorie') return cleDetail(id) ? 'categorie' : 'accueil'
  if (section === 'questions' || section === 'evolution' || section === 'abonnements' || section === 'import' || section === 'reglages') return section
  return 'accueil'
}

export const ongletActif = (vue: Vue): IdOnglet => (vue === 'evolution' || vue === 'abonnements' || vue === 'import' ? vue : vue === 'reglages' ? 'import' : 'mois')
export const avecBarre = (vue: Vue) => vue !== 'questions' && vue !== 'categorie'

export const hrefMois = (periode?: string) => (periode ? hrefs.tirelire('mois', periode) : hrefs.tirelire())
export const hrefCategorie = (cle: CleDetail, periode?: string) => hrefs.tirelire('categorie', cle, periode ? `periode=${periode}` : '')
