import { hrefs } from '../../lib/route.svelte'
import type { CleCategorie } from './api'
import { estCle } from './calculs'

export type Vue = 'accueil' | 'categorie' | 'questions' | 'evolution' | 'abonnements' | 'import' | 'reglages'
export type IdOnglet = 'mois' | 'evolution' | 'abonnements' | 'import'

export interface Onglet { id: IdOnglet; label: string; href: string }

export const ONGLETS: Onglet[] = [
  { id: 'mois', label: 'Mois', href: hrefs.tirelire() },
  { id: 'evolution', label: 'Évolution', href: hrefs.tirelire('evolution') },
  { id: 'abonnements', label: 'Abonnements', href: hrefs.tirelire('abonnements') },
  { id: 'import', label: 'Importer', href: hrefs.tirelire('import') },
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

export const ongletActif = (vue: Vue): IdOnglet => (vue === 'evolution' || vue === 'abonnements' || vue === 'import' ? vue : 'mois')

export const hrefMois = (periode?: string) => (periode ? hrefs.tirelire('mois', periode) : hrefs.tirelire())
export const hrefCategorie = (cle: CleDetail, periode?: string) => hrefs.tirelire('categorie', cle, periode ? `periode=${periode}` : '')
