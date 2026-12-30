import type { Album, Filtre, Media, Mois } from './api'

export const hrefPellicule = (section?: string, id?: string) => `#/pellicule${section ? '/' + section : ''}${id ? '/' + encodeURIComponent(id) : ''}`

export const couverture = (a: Album) => (a.cover_id ? ({ id: a.cover_id, rotation: 0, thumbnail: true, preview: true } as Media) : null)

export type Vue = 'photos' | 'favoris' | 'archive' | 'corbeille' | 'albums' | 'album' | 'recherche' | 'personnes' | 'personne' | 'carte'
export type IdLien = Exclude<Vue, 'album' | 'personne' | 'recherche'>

export function vueDe(section?: string, id?: string): Vue {
  if (section === 'album') return id ? 'album' : 'albums'
  if (section === 'personnes') return id ? 'personne' : 'personnes'
  return section === 'favoris' || section === 'archive' || section === 'corbeille' || section === 'albums' || section === 'recherche' || section === 'carte' ? section : 'photos'
}

export const FILTRE: Record<'photos' | 'favoris' | 'archive' | 'corbeille', Filtre> = { photos: 'all', favoris: 'favorites', archive: 'archive', corbeille: 'trash' }

export const LIENS: { id: IdLien; label: string; href: string }[] = [
  { id: 'photos', label: 'Photos', href: hrefPellicule() },
  { id: 'albums', label: 'Albums', href: hrefPellicule('albums') },
  { id: 'personnes', label: 'Personnes', href: hrefPellicule('personnes') },
  { id: 'carte', label: 'Carte', href: hrefPellicule('carte') },
  { id: 'favoris', label: 'Favoris', href: hrefPellicule('favoris') },
  { id: 'archive', label: 'Archive', href: hrefPellicule('archive') },
  { id: 'corbeille', label: 'Corbeille', href: hrefPellicule('corbeille') },
]

export const lienActif = (v: Vue): IdLien => (v === 'album' ? 'albums' : v === 'personne' ? 'personnes' : v === 'recherche' ? 'photos' : v)

function duree(secondes: number): string {
  if (secondes < 60) return 'moins d’une minute'
  const min = Math.round(secondes / 60)
  if (min < 60) return `environ ${min} minute${min > 1 ? 's' : ''}`
  const h = Math.floor(min / 60)
  const m = min % 60
  return `environ ${h} h${m ? ` ${String(m).padStart(2, '0')}` : ''}`
}

export const aPreparer = (n: number, secondes: number | null) => `Encore ${n} photo${n > 1 ? 's' : ''} à préparer${secondes == null ? '' : `, ${duree(secondes)}`}.`

export interface Repere { annee: string; position: number }

export function reperes(mois: Mois[]): Repere[] {
  const total = mois.reduce((n, m) => n + m.count, 0) || 1
  const r: Repere[] = []
  let avant = 0
  for (const m of mois) {
    const annee = m.month.slice(0, 4)
    if (r.at(-1)?.annee !== annee) r.push({ annee, position: avant / total })
    avant += m.count
  }
  return r
}

export function positionDe(cle: string, mois: Mois[]): number {
  const total = mois.reduce((n, m) => n + m.count, 0) || 1
  let avant = 0
  for (const m of mois) {
    if (m.month <= cle) return avant / total
    avant += m.count
  }
  return 1
}

export function moisA(position: number, mois: Mois[]): string | undefined {
  const total = mois.reduce((n, m) => n + m.count, 0)
  let avant = 0
  for (const m of mois) {
    avant += m.count
    if (avant / total > position) return m.month
  }
  return mois.at(-1)?.month
}

export interface Annee { annee: string; mois: Mois[]; total: number }

export function parAnnee(mois: Mois[]): Annee[] {
  const annees: Annee[] = []
  for (const m of mois) {
    const annee = m.month.slice(0, 4)
    const derniere = annees.at(-1)
    if (derniere?.annee === annee) { derniere.mois.push(m); derniere.total += m.count }
    else annees.push({ annee, mois: [m], total: m.count })
  }
  return annees
}

export const moisDe = (m: Media) => cleJour(new Date(m.taken_at)).slice(0, 7)

export function cadrage(box: (number | null)[]): string {
  const [x, y, l, h] = box.map((v) => v ?? 0)
  if (!l || !h) return ''
  const marge = 0.35
  const L = Math.min(1, l * (1 + 2 * marge))
  const H = Math.min(1, h * (1 + 2 * marge))
  const X = Math.max(0, Math.min(1 - L, x - l * marge))
  const Y = Math.max(0, Math.min(1 - H, y - h * marge))
  const r = (v: number) => Math.round(v * 100) / 100
  const pos = (v: number, t: number) => r(t >= 1 ? 50 : (v / (1 - t)) * 100)
  return `background-size: ${r(100 / L)}% auto; background-position: ${pos(X, L)}% ${pos(Y, H)}%`
}

export function ilYA(taken_at: string, maintenant = new Date()): string {
  const n = maintenant.getFullYear() - new Date(taken_at).getFullYear()
  return n <= 1 ? 'Il y a un an' : `Il y a ${n} ans`
}

export function parAnciennete(medias: Media[], maintenant = new Date()): { titre: string; medias: Media[] }[] {
  const groupes: { titre: string; medias: Media[] }[] = []
  for (const m of medias) {
    const titre = ilYA(m.taken_at, maintenant)
    const g = groupes.find((x) => x.titre === titre)
    if (g) g.medias.push(m)
    else groupes.push({ titre, medias: [m] })
  }
  return groupes
}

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

const nomMois = new Intl.DateTimeFormat('fr-FR', { month: 'long', year: 'numeric' })

export interface MoisGroupe { cle: string; titre: string; jours: Jour[] }

export function parMois(jours: Jour[]): MoisGroupe[] {
  const mois: MoisGroupe[] = []
  for (const j of jours) {
    const cle = j.cle.slice(0, 7)
    const dernier = mois.at(-1)
    if (dernier?.cle === cle) { dernier.jours.push(j); continue }
    const t = nomMois.format(new Date(Number(cle.slice(0, 4)), Number(cle.slice(5)) - 1, 1))
    mois.push({ cle, titre: t.charAt(0).toUpperCase() + t.slice(1), jours: [j] })
  }
  return mois
}

export const COURT = 4

export interface Bloc { court: boolean; jours: Jour[] }

export function enBlocs(jours: Jour[]): Bloc[] {
  const blocs: Bloc[] = []
  for (const j of jours) {
    const court = j.medias.length < COURT
    const dernier = blocs.at(-1)
    if (court && dernier?.court) dernier.jours.push(j)
    else blocs.push({ court, jours: [j] })
  }
  return blocs
}

const jourBref = new Intl.DateTimeFormat('fr-FR', { weekday: 'short', day: 'numeric', month: 'short' })

export function jourCourt(cle: string, maintenant = new Date()): string {
  const t = titreJour(cle, maintenant)
  if (t === 'Aujourd’hui' || t === 'Hier') return t
  const [a, m, j] = cle.split('-').map(Number)
  const bref = jourBref.format(new Date(a, m - 1, j))
  return bref.charAt(0).toUpperCase() + bref.slice(1)
}

export const plat = (t: string) => t.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()

export function albumsNommes(albums: Album[], recherche: string): Album[] {
  const mots = plat(recherche).split(/[\s,]+/).filter(Boolean)
  return mots.length ? albums.filter((a) => mots.every((m) => plat(a.name).includes(m))) : []
}

export function zoneDe(points: { latitude: number; longitude: number }[]): string {
  const bornes = (v: number[]) => [Math.min(...v) - 1e-6, Math.max(...v) + 1e-6]
  const [la0, la1] = bornes(points.map((p) => p.latitude))
  const [lo0, lo1] = bornes(points.map((p) => p.longitude))
  return [la0, lo0, la1, lo1].map((v) => v.toFixed(6)).join(',')
}

export function dansZone(p: { latitude: number | null; longitude: number | null }, zone: string): boolean {
  const [la0, lo0, la1, lo1] = zone.split(',').map(Number)
  return p.latitude != null && p.longitude != null && p.latitude >= la0 && p.latitude <= la1 && p.longitude >= lo0 && p.longitude <= lo1
}

export function plage(ordre: string[], de: string, a: string): string[] {
  const i = ordre.indexOf(de)
  const j = ordre.indexOf(a)
  if (i < 0 || j < 0) return [a]
  return ordre.slice(Math.min(i, j), Math.max(i, j) + 1)
}

export const avant = (a: Media, b: Media) => (a.taken_at === b.taken_at ? (a.id < b.id ? 1 : -1) : a.taken_at < b.taken_at ? 1 : -1)

const dateLongue = new Intl.DateTimeFormat('fr-FR', { dateStyle: 'full', timeStyle: 'short' })
export const quand = (iso: string) => dateLongue.format(new Date(iso))

export function joursRestants(supprime: string, jours = 30, maintenant = Date.now()): number {
  return Math.max(0, Math.ceil((new Date(supprime).getTime() + jours * 86_400_000 - maintenant) / 86_400_000))
}
