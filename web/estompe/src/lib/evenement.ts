export type Decor = 'noel' | 'valentin' | 'paques' | 'halloween'
export type Forme = 'rond' | 'coeur' | 'fleur' | 'feuille'

export interface Theme {
  nom: string
  mot: string
  surtitre: string
  accessoire: string
  particules: { nom: string; forme: Forme; couleurs: readonly string[]; taille: readonly [number, number]; nombre: number }
  ciel: { fond: string; encre: string; gris: string; accent: string; pied: string; points: string; boule: string }
}

export const THEMES: Readonly<Record<Decor, Theme>> = {
  noel: {
    nom: 'Noël', mot: 'illuminé', surtitre: '',
    accessoire: 'bonnet',
    particules: { nom: 'flocons', forme: 'rond', couleurs: ['rgb(150 175 210 / 55%)'], taille: [1.6, 3.4], nombre: 26 },
    ciel: { fond: 'linear-gradient(180deg, #0b1124 0%, #111a35 50%, #18244a 100%)', encre: '#e9edf5', gris: '#a3adc2', accent: '#f39abb', pied: '#5c6a88', points: 'rgb(255 255 255 / 7%)', boule: '#d8283f' },
  },
  valentin: {
    nom: 'Saint-Valentin', mot: 'partagé', surtitre: '14 février · Saint-Valentin',
    accessoire: 'cœur',
    particules: { nom: 'cœurs', forme: 'coeur', couleurs: ['rgb(232 54 93 / 45%)', 'rgb(246 150 180 / 55%)'], taille: [10, 16], nombre: 14 },
    ciel: { fond: 'linear-gradient(180deg, #2a0f2e 0%, #5a1c45 55%, #8a3a58 100%)', encre: '#fbe9f0', gris: '#e2b6c8', accent: '#ffb3c9', pied: '#c99bb0', points: 'rgb(255 255 255 / 7%)', boule: '#e8365d' },
  },
  paques: {
    nom: 'Pâques', mot: 'fleuri', surtitre: 'Joyeuses Pâques',
    accessoire: 'oreilles de lapin',
    particules: { nom: 'fleurs', forme: 'fleur', couleurs: ['rgb(247 186 205 / 70%)', 'rgb(190 220 250 / 70%)', 'rgb(214 236 190 / 75%)'], taille: [11, 17], nombre: 14 },
    ciel: { fond: 'linear-gradient(180deg, #d9efff 0%, #eef7ff 55%, #fdf3e1 100%)', encre: '#1f2a1c', gris: '#5a6655', accent: '#c2416b', pied: '#2f4a28', points: 'rgb(31 42 28 / 8%)', boule: '#c2416b' },
  },
  halloween: {
    nom: 'Halloween', mot: 'ensorcelé', surtitre: '31 octobre · Halloween',
    accessoire: 'chapeau de sorcière',
    particules: { nom: 'feuilles mortes', forme: 'feuille', couleurs: ['rgb(230 120 30 / 55%)', 'rgb(190 70 30 / 50%)', 'rgb(240 170 40 / 55%)'], taille: [12, 18], nombre: 14 },
    ciel: { fond: 'linear-gradient(180deg, #120a1f 0%, #24123a 55%, #3a1a3f 100%)', encre: '#f3e9ff', gris: '#b9a6cf', accent: '#ff9d3c', pied: '#8f7aa8', points: 'rgb(255 255 255 / 7%)', boule: '#ff8a1f' },
  },
}

export interface Evenement { id: string; decor: Decor; name: string; starts_on: string; ends_on: string; subtitle: string; message: string }
export interface EvenementAdmin extends Evenement { active: boolean; updated_at: string }
export type EvenementSaisie = Pick<EvenementAdmin, 'decor' | 'name' | 'starts_on' | 'ends_on' | 'active' | 'subtitle' | 'message'>

export const DECORS: readonly { valeur: Decor; label: string }[] = (Object.keys(THEMES) as Decor[]).map((valeur) => ({ valeur, label: THEMES[valeur].nom }))
export const NOM_MAX = 60
export const SURTITRE_MAX = 60
export const MESSAGE_MAX = 160
export const DUREE_MAX = 92

const deux = (n: number) => String(n).padStart(2, '0')

export const jourLocal = (d: Date) => `${d.getFullYear()}-${deux(d.getMonth() + 1)}-${deux(d.getDate())}`

export const decorConnu = (d: unknown): d is Decor => typeof d === 'string' && Object.hasOwn(THEMES, d)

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
  if (!decorConnu(e.decor)) return ''
  return e.decor === 'noel' ? surtitreNoel(d) : THEMES[e.decor].surtitre
}

function paques(a: number): Date {
  const b = a % 19, c = Math.floor(a / 100), d = a % 100
  const h = (19 * b + c - Math.floor(c / 4) - Math.floor((8 * c + 13) / 25) + 15) % 30
  const l = (32 + 2 * (c % 4) + 2 * Math.floor(d / 4) - h - (d % 4)) % 7
  const m = Math.floor((b + 11 * h + 22 * l) / 451)
  const n = h + l - 7 * m + 114
  return new Date(Date.UTC(a, Math.floor(n / 31) - 1, (n % 31) + 1))
}

const decale = (d: Date, jours: number) => new Date(d.getTime() + jours * JOUR).toISOString().slice(0, 10)

export function propositionDe(decor: Decor, jour: string): Pick<EvenementSaisie, 'name' | 'starts_on' | 'ends_on'> {
  const annee = Number(jour.slice(0, 4))
  const passe = (fin: string) => (jour.slice(5) > fin ? 1 : 0)
  const nom = (a: number) => `${THEMES[decor].nom} ${a}`
  if (decor === 'paques') {
    const a = annee + (jour > decale(paques(annee), 1) ? 1 : 0)
    return { name: nom(a), starts_on: decale(paques(a), -7), ends_on: decale(paques(a), 1) }
  }
  if (decor === 'valentin') { const a = annee + passe('02-15'); return { name: nom(a), starts_on: `${a}-02-07`, ends_on: `${a}-02-15` } }
  if (decor === 'halloween') { const a = annee + passe('11-01'); return { name: nom(a), starts_on: `${a}-10-24`, ends_on: `${a}-11-01` } }
  const a = annee + passe('12-25')
  return { name: nom(a), starts_on: `${a}-12-01`, ends_on: `${a + 1}-01-06` }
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
