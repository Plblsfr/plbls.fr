import { config } from '../../socle/lib/config'

const FUSEAU = config.fuseau
const nombre = (n: number, decimales = 0) => n.toLocaleString('fr-FR', { minimumFractionDigits: decimales, maximumFractionDigits: decimales }).replace(/ | /g, ' ')

export const km = (metres: number) => `${nombre(Math.round(metres / 1000))} km`
export const kmPrecis = (kilometres: number) => `${nombre(kilometres, kilometres < 10 ? 1 : 0)} km`

export function duree(secondes: number): string {
  const minutes = Math.round(secondes / 60)
  const h = Math.floor(minutes / 60)
  const m = minutes % 60
  if (!h) return `${m} min`
  return m ? `${h} h ${String(m).padStart(2, '0')}` : `${h} h`
}

export const euros = (centimes: number) => `${nombre(centimes / 100, 2)} €`
export const eurosRonds = (centimes: number) => `${nombre(Math.round(centimes / 100))} €`
export const prixLitre = (milliemes: number) => `${nombre(milliemes / 1000, 3)} €/L`

export function centimesDe(texte: string): number | null {
  const t = texte.replace(/[\s €]/g, '').replace(',', '.')
  if (!t) return null
  if (!/^\d+(\.\d{0,2})?$/.test(t)) return Number.NaN
  return Math.round(Number(t) * 100)
}

export const saisieEuros = (centimes: number | null | undefined) => (centimes == null ? '' : nombre(centimes / 100, centimes % 100 ? 2 : 0).replace(/ /g, ''))

export function milliemesDe(texte: string): number | null {
  const t = texte.replace(/[\s €/L]/gi, '').replace(',', '.')
  if (!t) return null
  if (!/^\d+(\.\d{0,3})?$/.test(t)) return Number.NaN
  return Math.round(Number(t) * 1000)
}

const partie = (date: Date, options: Intl.DateTimeFormatOptions) => new Intl.DateTimeFormat('fr-FR', { timeZone: FUSEAU, ...options }).format(date)

export const heure = (iso: string) => partie(new Date(iso), { hour: '2-digit', minute: '2-digit' })
export const jourSemaine = (iso: string) => { const j = partie(new Date(iso), { weekday: 'long' }); return j.charAt(0).toUpperCase() + j.slice(1) }
export const jourCourt = (iso: string) => partie(new Date(iso), { weekday: 'short' })
export const dateLongue = (iso: string) => partie(new Date(iso), { weekday: 'long', day: 'numeric', month: 'long' }).replace(/^./, (c) => c.toUpperCase())
export const jourDeDate = (date: string) => jourSemaine(`${date}T12:00:00Z`)

export function periode(debut: string | null, fin: string | null): string {
  if (!debut) return ''
  const a = new Date(debut)
  const b = new Date(fin ?? debut)
  const mois = (d: Date) => partie(d, { month: 'short' })
  const ja = partie(a, { day: 'numeric' })
  const jb = partie(b, { day: 'numeric' })
  const ma = mois(a)
  const mb = mois(b)
  if (ja === jb && ma === mb) return `${ja} ${ma}`
  return ma === mb ? `${ja} – ${jb} ${mb}` : `${ja} ${ma} – ${jb} ${mb}`
}

export function vers(local: string): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})$/.exec(local)
  if (!m) return ''
  const [, a, mo, j, h, mi] = m.map(Number)
  const approx = Date.UTC(a, mo - 1, j, h, mi)
  const decalage = (t: number) => {
    const p = new Intl.DateTimeFormat('en-GB', { timeZone: FUSEAU, hourCycle: 'h23', year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit' }).formatToParts(new Date(t))
    const v = (k: string) => Number(p.find((x) => x.type === k)?.value)
    return Date.UTC(v('year'), v('month') - 1, v('day'), v('hour'), v('minute')) - t
  }
  return new Date(approx - decalage(approx - decalage(approx))).toISOString().replace(/\.\d{3}Z$/, 'Z')
}

export function local(iso: string | null | undefined): string {
  if (!iso) return ''
  const p = new Intl.DateTimeFormat('en-GB', { timeZone: FUSEAU, hourCycle: 'h23', year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit' }).formatToParts(new Date(iso))
  const v = (k: string) => p.find((x) => x.type === k)?.value ?? ''
  return `${v('year')}-${v('month')}-${v('day')}T${v('hour')}:${v('minute')}`
}

export const minutesEnHeure = (min: number) => `${String(Math.floor(min / 60)).padStart(2, '0')}:${String(min % 60).padStart(2, '0')}`
