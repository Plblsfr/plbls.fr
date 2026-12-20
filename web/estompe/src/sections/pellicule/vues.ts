import { hrefs } from '../../lib/route.svelte'
import type { Filtre, Media } from './api'

export type Vue = 'photos' | 'favoris' | 'archive' | 'corbeille' | 'albums' | 'album'
export type IdLien = Exclude<Vue, 'album'>

export function vueDe(section?: string, id?: string): Vue {
  if (section === 'album') return id ? 'album' : 'albums'
  return section === 'favoris' || section === 'archive' || section === 'corbeille' || section === 'albums' ? section : 'photos'
}

export const FILTRE: Record<'photos' | 'favoris' | 'archive' | 'corbeille', Filtre> = { photos: 'all', favoris: 'favorites', archive: 'archive', corbeille: 'trash' }

export const LIENS: { id: IdLien; label: string; href: string }[] = [
  { id: 'photos', label: 'Photos', href: hrefs.pellicule() },
  { id: 'albums', label: 'Albums', href: hrefs.pellicule('albums') },
  { id: 'favoris', label: 'Favoris', href: hrefs.pellicule('favoris') },
  { id: 'archive', label: 'Archive', href: hrefs.pellicule('archive') },
  { id: 'corbeille', label: 'Corbeille', href: hrefs.pellicule('corbeille') },
]

export const lienActif = (v: Vue): IdLien => (v === 'album' ? 'albums' : v)

const cleJour = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
const jourSemaine = new Intl.DateTimeFormat('fr-FR', { weekday: 'long', day: 'numeric', month: 'long' })
const jourAnnee = new Intl.DateTimeFormat('fr-FR', { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' })

export function titreJour(cle: string, maintenant = new Date()): string {
  const [a, m, j] = cle.split('-').map(Number)
  const d = new Date(a, m - 1, j)
  const hier = new Date(maintenant.getFullYear(), maintenant.getMonth(), maintenant.getDate() - 1)
  if (cle === cleJour(maintenant)) return 'Aujourd’hui'
  if (cle === cleJour(hier)) return 'Hier'
  const t = (a === maintenant.getFullYear() ? jourSemaine : jourAnnee).format(d)
  return t.charAt(0).toUpperCase() + t.slice(1)
}

export interface Jour { cle: string; medias: Media[] }

export function parJour(medias: Media[]): Jour[] {
  const jours: Jour[] = []
  for (const m of medias) {
    const cle = cleJour(new Date(m.taken_at))
    const dernier = jours.at(-1)
    if (dernier?.cle === cle) dernier.medias.push(m)
    else jours.push({ cle, medias: [m] })
  }
  return jours
}

export const avant = (a: Media, b: Media) => (a.taken_at === b.taken_at ? (a.id < b.id ? 1 : -1) : a.taken_at < b.taken_at ? 1 : -1)

const dateLongue = new Intl.DateTimeFormat('fr-FR', { dateStyle: 'full', timeStyle: 'short' })
export const quand = (iso: string) => dateLongue.format(new Date(iso))

export function joursRestants(supprime: string, jours = 30, maintenant = Date.now()): number {
  return Math.max(0, Math.ceil((new Date(supprime).getTime() + jours * 86_400_000 - maintenant) / 86_400_000))
}
