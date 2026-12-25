import type { Sens } from './api'

const FINE = ' '
const INSECABLE = ' '
const MOINS = '−'

const entier = (n: number) => {
  if (!Number.isSafeInteger(n)) throw new RangeError('montant en centimes entiers attendu')
  return n
}

const milliers = (n: number) => String(n).replace(/\B(?=(\d{3})+$)/g, FINE)

export const nombre = (n: number) => milliers(entier(n))

export function euros(centimes: number): string {
  const abs = Math.abs(entier(centimes))
  return `${centimes < 0 ? MOINS : ''}${milliers(Math.trunc(abs / 100))},${String(abs % 100).padStart(2, '0')}${INSECABLE}€`
}

export const arrondi = (centimes: number) => Math.round(entier(centimes) / 100)

export function eurosRonds(centimes: number): string {
  const e = arrondi(centimes)
  return `${e < 0 ? MOINS : ''}${milliers(Math.abs(e))}${INSECABLE}€`
}

export function ecartRond(centimes: number): string {
  const e = arrondi(centimes)
  if (e === 0) return '='
  return `${e > 0 ? '+' : MOINS}${milliers(Math.abs(e))}${INSECABLE}€`
}

export type Sens3 = 'hausse' | 'baisse' | 'egal'
export const sensDe = (centimes: number): Sens3 => {
  const e = arrondi(centimes)
  return e > 0 ? 'hausse' : e < 0 ? 'baisse' : 'egal'
}

export const montant = (centimes: number, sens: Sens) => (sens === 'credit' ? `+${euros(Math.abs(centimes))}` : euros(Math.abs(centimes)))

export const pourcent = (pointsDeBase: number) => `${Math.round(pointsDeBase / 100)}${INSECABLE}%`

const JOUR = /^(\d{4})-(\d{2})-(\d{2})$/

export function lire(jour: string): Date | null {
  const m = JOUR.exec(jour)
  if (!m) return null
  const d = new Date(Date.UTC(Number(m[1]), Number(m[2]) - 1, Number(m[3])))
  return d.getUTCMonth() === Number(m[2]) - 1 ? d : null
}

export const iso = (d: Date) => d.toISOString().slice(0, 10)

const fmt = (options: Intl.DateTimeFormatOptions) => new Intl.DateTimeFormat('fr-FR', { timeZone: 'UTC', ...options })
const SEMAINE = fmt({ weekday: 'long' })
const SEMAINE_COURTE = fmt({ weekday: 'short' })
const MOIS_LONG = fmt({ month: 'long' })
const MOIS_COURT = fmt({ month: 'short' })

const quantieme = (d: Date) => (d.getUTCDate() === 1 ? '1er' : String(d.getUTCDate()))
export const majuscule = (s: string) => s.charAt(0).toUpperCase() + s.slice(1)

export function jourDeSemaine(jour: string): string {
  const d = lire(jour)
  return d ? `${majuscule(SEMAINE.format(d))} ${quantieme(d)}` : jour
}

export function jourCourt(jour: string): string {
  const d = lire(jour)
  return d ? `${majuscule(SEMAINE_COURTE.format(d))} ${quantieme(d)} ${MOIS_COURT.format(d)}` : jour
}

export function dateCourte(jour: string): string {
  const d = lire(jour)
  return d ? `${quantieme(d)} ${MOIS_COURT.format(d)} ${d.getUTCFullYear()}` : jour
}

export function leJour(jour: string): string {
  const d = lire(jour)
  return d ? `${quantieme(d)} ${MOIS_COURT.format(d)}` : jour
}

export function jourMois(jour: string): string {
  const d = lire(jour)
  return d ? `${quantieme(d)} ${MOIS_LONG.format(d)}` : jour
}

export function moisSeul(jour: string): string {
  const d = lire(jour)
  return d ? MOIS_LONG.format(d) : jour
}

export function moisCourt(jour: string): string {
  const d = lire(jour)
  return d ? MOIS_COURT.format(d) : jour
}

export function moisLong(jour: string): string {
  const d = lire(jour)
  return d ? `${majuscule(MOIS_LONG.format(d))} ${d.getUTCFullYear()}` : jour
}

export function intervalle(du: string, au: string): string {
  const a = lire(du)
  const b = lire(au)
  if (!a || !b) return `${du} – ${au}`
  if (a.getUTCFullYear() !== b.getUTCFullYear()) return `Du ${dateCourte(du)} au ${dateCourte(au)}`
  if (a.getUTCMonth() !== b.getUTCMonth()) return `Du ${quantieme(a)} ${MOIS_COURT.format(a)} au ${dateCourte(au)}`
  return `Du ${quantieme(a)} au ${dateCourte(au)}`
}

export function instant(texte: string): string {
  const d = new Date(texte)
  if (Number.isNaN(d.getTime())) return texte
  return new Intl.DateTimeFormat('fr-FR', { day: 'numeric', month: 'short', year: 'numeric' }).format(d).replace(/^1 /, '1er ')
}

export const pluriel = (n: number, un: string, plusieurs: string) => `${nombre(n)} ${n > 1 ? plusieurs : un}`
