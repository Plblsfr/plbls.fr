export type TypeDate = 'date' | 'datetime-local' | 'time'

export type Jour = { iso: string; jour: number; horsMois: boolean }

export const JOURS_COURTS = ['lu', 'ma', 'me', 'je', 've', 'sa', 'di']
const JOURS_LONGS = ['dimanche', 'lundi', 'mardi', 'mercredi', 'jeudi', 'vendredi', 'samedi']
export const MOIS = ['janvier', 'février', 'mars', 'avril', 'mai', 'juin', 'juillet', 'août', 'septembre', 'octobre', 'novembre', 'décembre']
const MOIS_COURTS = ['janv.', 'févr.', 'mars', 'avr.', 'mai', 'juin', 'juil.', 'août', 'sept.', 'oct.', 'nov.', 'déc.']

const deux = (n: number) => String(n).padStart(2, '0')

export const isoJour = (a: number, m: number, j: number) => {
  const d = new Date(a, m, j)
  return `${String(d.getFullYear()).padStart(4, '0')}-${deux(d.getMonth() + 1)}-${deux(d.getDate())}`
}

export const isoDe = (d: Date) => isoJour(d.getFullYear(), d.getMonth(), d.getDate())

export function lireJour(iso: string): { a: number; m: number; j: number } | null {
  const r = /^(\d{4})-(\d{2})-(\d{2})/.exec(iso)
  if (!r) return null
  const [a, m, j] = [Number(r[1]), Number(r[2]) - 1, Number(r[3])]
  return isoJour(a, m, j) === r[0] ? { a, m, j } : null
}

export function lireHeure(v: string): { h: number; min: number } | null {
  const r = /(?:^|T)(\d{2}):(\d{2})/.exec(v)
  if (!r) return null
  const [h, min] = [Number(r[1]), Number(r[2])]
  return h < 24 && min < 60 ? { h, min } : null
}

export const heureIso = (h: number, min: number) => `${deux(h)}:${deux(min)}`

export function grilleMois(a: number, m: number): Jour[] {
  const premier = new Date(a, m, 1)
  const decalage = (premier.getDay() + 6) % 7
  return Array.from({ length: 42 }, (_, i) => {
    const d = new Date(a, m, 1 - decalage + i)
    return { iso: isoDe(d), jour: d.getDate(), horsMois: d.getMonth() !== premier.getMonth() }
  })
}

export function decalerJour(iso: string, jours: number): string {
  const d = lireJour(iso)
  return d ? isoJour(d.a, d.m, d.j + jours) : iso
}

export function decalerMois(iso: string, mois: number): string {
  const d = lireJour(iso)
  if (!d) return iso
  const fin = new Date(d.a, d.m + mois + 1, 0).getDate()
  return isoJour(d.a, d.m + mois, Math.min(d.j, fin))
}

export function debutSemaine(iso: string): string {
  const d = lireJour(iso)
  return d ? decalerJour(iso, -((new Date(d.a, d.m, d.j).getDay() + 6) % 7)) : iso
}

export const dansBornes = (iso: string, min?: string, max?: string) => (!min || iso >= min.slice(0, 10)) && (!max || iso <= max.slice(0, 10))

export function composer(type: TypeDate, jour: string, heure: string): string {
  if (type === 'time') return heure
  if (type === 'date') return jour
  return jour && heure ? `${jour}T${heure}` : ''
}

export function libelleJour(iso: string): string {
  const d = lireJour(iso)
  if (!d) return ''
  return `${JOURS_LONGS[new Date(d.a, d.m, d.j).getDay()].slice(0, 3)}. ${d.j} ${MOIS_COURTS[d.m]} ${d.a}`
}

export const libelleJourLong = (iso: string) => {
  const d = lireJour(iso)
  return d ? `${JOURS_LONGS[new Date(d.a, d.m, d.j).getDay()]} ${d.j} ${MOIS[d.m]} ${d.a}` : ''
}

export function libelleValeur(type: TypeDate, v: string): string {
  const h = lireHeure(v)
  if (type === 'time') return h ? heureIso(h.h, h.min) : ''
  const j = libelleJour(v)
  if (type === 'date' || !j) return j
  return h ? `${j} · ${heureIso(h.h, h.min)}` : j
}

export function minutesProposees(pas: number, actuelle?: number): number[] {
  const p = Math.min(30, Math.max(1, Math.round(pas)))
  const liste = Array.from({ length: Math.ceil(60 / p) }, (_, i) => i * p)
  return actuelle === undefined || liste.includes(actuelle) ? liste : [...liste, actuelle].sort((x, y) => x - y)
}

export function arrondirMinute(min: number, pas: number): { min: number; heureEnPlus: boolean } {
  const p = Math.min(30, Math.max(1, Math.round(pas)))
  const r = Math.ceil(min / p) * p
  return r >= 60 ? { min: 0, heureEnPlus: true } : { min: r, heureEnPlus: false }
}

type Boite = { left: number; top: number; right: number; bottom: number }

export function placerSous(a: Boite, w: number, h: number, vw: number, vh: number, marge = 8, ecart = 6) {
  const left = Math.max(marge, Math.min(a.left, vw - w - marge))
  const dessous = a.bottom + ecart
  const placeDessous = vh - marge - dessous
  const placeDessus = a.top - ecart - marge
  if (h <= placeDessous) return { left, top: dessous, hauteurMax: null }
  if (h <= placeDessus) return { left, top: a.top - ecart - h, hauteurMax: null }
  return placeDessous >= placeDessus ? { left, top: dessous, hauteurMax: placeDessous } : { left, top: marge, hauteurMax: placeDessus }
}
