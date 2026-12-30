import type { CleCategorie } from './api'
import { estCle } from './calculs'

export const hrefTirelire = (section?: string, id?: string | number, requete = '') => `#/tirelire${section ? '/' + section : ''}${id !== undefined && id !== '' ? '/' + encodeURIComponent(id) : ''}${requete ? '?' + requete : ''}`

export type Vue = 'accueil' | 'categorie' | 'questions' | 'evolution' | 'abonnements' | 'import' | 'reglages'
export type IdOnglet = 'mois' | 'evolution' | 'abonnements' | 'import'

export interface Onglet { id: IdOnglet; label: string; href: string }

export const ONGLETS: Onglet[] = [
  { id: 'mois', label: 'Mois', href: hrefTirelire() },
  { id: 'evolution', label: 'Évolution', href: hrefTirelire('evolution') },
  { id: 'abonnements', label: 'Réguliers', href: hrefTirelire('abonnements') },
  { id: 'import', label: 'Importer', href: hrefTirelire('import') },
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

export const hrefMois = (periode?: string) => (periode ? hrefTirelire('mois', periode) : hrefTirelire())
export const hrefCategorie = (cle: CleDetail, periode?: string) => hrefTirelire('categorie', cle, periode ? `periode=${periode}` : '')
