import { hrefs } from '../../lib/route.svelte'

export type Vue = 'accueil' | 'dossier' | 'note' | 'tag' | 'recherche' | 'partages' | 'corbeille' | 'lien'

const VUES: Vue[] = ['dossier', 'note', 'tag', 'recherche', 'partages', 'corbeille', 'lien']

export function vueDe(section?: string, id?: string): Vue {
  const v = VUES.find((x) => x === section)
  if (!v) return 'accueil'
  if ((v === 'dossier' || v === 'note' || v === 'tag' || v === 'lien') && !id) return 'accueil'
  return v
}

export const requeteDe = (requete?: string) => {
  const p = new URLSearchParams(requete ?? '')
  return { q: p.get('q') ?? '', tag: p.get('tag') ?? '' }
}

export type IdLien = 'notes' | 'partages' | 'corbeille'

export const LIENS: { id: IdLien; label: string; href: string }[] = [
  { id: 'notes', label: 'Mes notes', href: hrefs.griffon() },
  { id: 'partages', label: 'Partagées', href: hrefs.griffon('partages') },
  { id: 'corbeille', label: 'Corbeille', href: hrefs.griffon('corbeille') },
]

export const lienActif = (vue: Vue): IdLien => (vue === 'partages' ? 'partages' : vue === 'corbeille' ? 'corbeille' : 'notes')

export const hrefNote = (id: string) => hrefs.griffon('note', id)
export const hrefDossier = (id: string) => hrefs.griffon('dossier', id)
export const hrefTag = (tag: string) => hrefs.griffon('tag', tag)
export const hrefRecherche = (q: string, tag = '') => hrefs.griffon('recherche', undefined, new URLSearchParams({ q, ...(tag ? { tag } : {}) }).toString())

const jour = new Intl.DateTimeFormat('fr-FR', { day: 'numeric', month: 'short' })
const annee = new Intl.DateTimeFormat('fr-FR', { day: 'numeric', month: 'short', year: 'numeric' })
const heure = new Intl.DateTimeFormat('fr-FR', { hour: '2-digit', minute: '2-digit' })

export function quand(iso: string, maintenant = new Date()): string {
  const d = new Date(iso)
  if (Number.isNaN(d.getTime())) return ''
  const ecart = maintenant.getTime() - d.getTime()
  if (ecart < 60_000) return 'à l’instant'
  if (d.toDateString() === maintenant.toDateString()) return heure.format(d)
  return d.getFullYear() === maintenant.getFullYear() ? jour.format(d) : annee.format(d)
}
