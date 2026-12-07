export type Decor = 'noel'

export interface Evenement { id: string; decor: Decor; name: string; starts_on: string; ends_on: string; subtitle: string; message: string }
export interface EvenementAdmin extends Evenement { active: boolean; updated_at: string }
export type EvenementSaisie = Pick<EvenementAdmin, 'decor' | 'name' | 'starts_on' | 'ends_on' | 'active' | 'subtitle' | 'message'>

export const DECORS: readonly { valeur: Decor; label: string }[] = [{ valeur: 'noel', label: 'Noël' }]
export const NOM_MAX = 60
export const SURTITRE_MAX = 60
export const MESSAGE_MAX = 160
export const DUREE_MAX = 92

const deux = (n: number) => String(n).padStart(2, '0')

export const jourLocal = (d: Date) => `${d.getFullYear()}-${deux(d.getMonth() + 1)}-${deux(d.getDate())}`

const decorConnu = (d: unknown): d is Decor => DECORS.some((x) => x.valeur === d)

export function evenementDu(liste: readonly Evenement[], jour: string): Evenement | null {
  return liste.find((e) => decorConnu(e.decor) && e.starts_on <= jour && jour <= e.ends_on) ?? null
}

const JOUR = 86_400_000

function surtitreNoel(d: Date): string {
  if (d.getMonth() === 0) return `Bonne année · ${d.getFullYear()}`
  const ecart = Math.round((Date.UTC(d.getFullYear(), 11, 25) - Date.UTC(d.getFullYear(), d.getMonth(), d.getDate())) / JOUR)
  if (ecart > 1) return `J-${ecart} · nuit de Noël`
  if (ecart === 1) return 'Veillée de Noël'
  if (ecart === 0) return 'Joyeux Noël'
  return "Nuit d'hiver"
}

export function surtitreDu(d: Date, e: Evenement | null): string {
  if (!e) return ''
  if (e.subtitle.trim()) return e.subtitle.trim()
  return e.decor === 'noel' ? surtitreNoel(d) : ''
}

const dateUtc = (j: string) => { const [a, m, d] = j.split('-').map(Number); return Date.UTC(a, m - 1, d) }

export function erreurSaisie(s: EvenementSaisie): string {
  if (!s.name.trim()) return 'Nom requis'
  if (s.name.trim().length > NOM_MAX) return `Nom : ${NOM_MAX} caractères au plus`
  if (!/^\d{4}-\d{2}-\d{2}$/.test(s.starts_on) || !/^\d{4}-\d{2}-\d{2}$/.test(s.ends_on)) return 'Dates de début et de fin requises'
  const duree = (dateUtc(s.ends_on) - dateUtc(s.starts_on)) / JOUR
  if (duree < 0) return 'La fin doit suivre le début'
  if (duree >= DUREE_MAX) return `${DUREE_MAX} jours au plus`
  return ''
}

export function etatDe(e: EvenementAdmin, jour: string): 'en-cours' | 'a-venir' | 'termine' | 'inactif' {
  if (!e.active) return 'inactif'
  if (jour > e.ends_on) return 'termine'
  return jour < e.starts_on ? 'a-venir' : 'en-cours'
}
