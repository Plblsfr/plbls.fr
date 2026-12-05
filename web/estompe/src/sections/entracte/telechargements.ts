import { QUALITY_LABEL, fullTitle, type FilmItem, type FilmTrack, type Quality } from './films'

export type EtatPreparation = 'queued' | 'running' | 'ready' | 'failed'

export interface Preparation {
  id: string
  title_id: string
  quality: Quality
  audio: number
  state: EtatPreparation
  progress: number
  size: number | null
  estimated_size: number
  duration: number | null
  error: string | null
  url?: string
  subtitles?: (FilmTrack & { url: string })[]
  expires_at?: string
}

export interface Renouvellement { expires_at: string; items: { id: string; available: boolean }[] }

export type EtatTelechargement = 'preparation' | 'telechargement' | 'pret' | 'erreur'

export interface Telechargement {
  id: string
  item: FilmItem
  quality: Quality
  audio: number
  preparation: string
  etat: EtatTelechargement
  avancement: number
  recu: number
  taille: number | null
  estimee: number
  url: string | null
  sousTitres: FilmTrack[]
  affiche: boolean
  expire: string | null
  ajoute: string
  erreur: string | null
  position: number
  aEnvoyer: boolean
}

export const INDEX = 'entracte.telechargements'
const AUDIO_KBPS = 160
const KBPS: Record<Quality, number> = { original: 12_000, '1080p': 8_000, '720p': 4_000, '480p': 1_500 }
export const QUALITE_PAR_DEFAUT: Quality = '720p'
const QUALITE_KEY = 'entracte.telechargements.qualite'

export const estimation = (duree: number, q: Quality) => Math.round(((KBPS[q] + AUDIO_KBPS) * 1000) / 8 * Math.max(0, duree))

export function taille(octets: number | null | undefined): string {
  if (octets == null || !Number.isFinite(octets) || octets < 0) return ''
  const mo = octets / 1024 ** 2
  if (mo < 1000) return `${Math.max(1, Math.round(mo)).toLocaleString('fr-FR')} Mo`
  return `${(mo / 1024).toLocaleString('fr-FR', { maximumFractionDigits: 1 })} Go`
}

export interface ChoixQualite { q: Quality; label: string; octets: number }

export function choixQualites(offertes: Quality[] | undefined, duree: number): ChoixQualite[] {
  const liste = offertes?.length ? offertes : (['original'] as Quality[])
  return liste.map((q) => ({ q, label: QUALITY_LABEL[q], octets: estimation(duree, q) }))
}

export function qualiteRetenue(store: Pick<Storage, 'getItem'> | null, offertes: Quality[] | undefined): Quality {
  let q: string | null = null
  try { q = store?.getItem(QUALITE_KEY) ?? null } catch { q = null }
  const liste = offertes?.length ? offertes : (['original'] as Quality[])
  if (q && liste.includes(q as Quality)) return q as Quality
  return liste.includes(QUALITE_PAR_DEFAUT) ? QUALITE_PAR_DEFAUT : liste[liste.length - 1]
}

export function retenirQualite(store: Pick<Storage, 'setItem'> | null, q: Quality) {
  try { store?.setItem(QUALITE_KEY, q) } catch { return }
}

export const lienFichier = (url: string, item: FilmItem) => `${url}${url.includes('?') ? '&' : '?'}nom=${encodeURIComponent(fullTitle(item))}`

export const cleFichier = (id: string) => `film-${id.replace(/[^A-Za-z0-9_-]/g, '_')}.mp4`
export const cleSousTitre = (id: string, n: number) => `st-${id.replace(/[^A-Za-z0-9_-]/g, '_')}-${n}.vtt`
export const cleAffiche = (id: string) => `affiche-${id.replace(/[^A-Za-z0-9_-]/g, '_')}`

export const expire = (t: Pick<Telechargement, 'expire'>, now: number) => !!t.expire && Date.parse(t.expire) <= now

export const lisible = (t: Telechargement, now: number) => t.etat === 'pret' && !expire(t, now)

export function joursRestants(t: Pick<Telechargement, 'expire'>, now: number): number | null {
  if (!t.expire) return null
  return Math.max(0, Math.ceil((Date.parse(t.expire) - now) / 86_400_000))
}

export function depuisPreparation(t: Telechargement, p: Preparation): Telechargement {
  const base = { ...t, preparation: p.id, estimee: p.estimated_size || t.estimee }
  if (p.state === 'failed') return { ...base, etat: 'erreur', erreur: p.error || 'La préparation a échoué.' }
  if (p.state !== 'ready') return { ...base, etat: 'preparation', avancement: p.progress, erreur: null }
  return {
    ...base, etat: t.etat === 'pret' ? 'pret' : 'telechargement', taille: p.size, url: p.url ?? null,
    sousTitres: (p.subtitles ?? []).map(({ n, label, language, forced }) => ({ n, label, language, forced })),
    expire: p.expires_at ?? t.expire, erreur: null, avancement: t.etat === 'pret' ? 1 : 0,
  }
}

export function apresRenouvellement(liste: Telechargement[], r: Renouvellement): { garder: Telechargement[]; retirer: Telechargement[] } {
  const dispo = new Map(r.items.map((i) => [i.id, i.available]))
  const garder: Telechargement[] = []
  const retirer: Telechargement[] = []
  for (const t of liste) {
    const d = dispo.get(t.id)
    if (d === false) retirer.push(t)
    else garder.push(d === true && t.etat === 'pret' ? { ...t, expire: r.expires_at } : t)
  }
  return { garder, retirer }
}

export function etatLisible(t: Telechargement, now: number): string {
  if (t.etat === 'erreur') return t.erreur || 'Erreur'
  if (t.etat === 'preparation') return t.avancement > 0 ? `Préparation sur le serveur · ${Math.floor(t.avancement * 100)} %` : 'En attente du serveur'
  if (t.etat === 'telechargement') {
    const total = t.taille ?? t.estimee
    return total > 0 ? `Téléchargement · ${Math.floor((t.recu / total) * 100)} % de ${taille(total)}` : 'Téléchargement'
  }
  if (expire(t, now)) return 'Expiré : reconnectez-vous pour le renouveler'
  const j = joursRestants(t, now)
  return `${taille(t.taille)}${j === null ? '' : ` · ${j} jour${j > 1 ? 's' : ''} restant${j > 1 ? 's' : ''}`}`
}

export function trierTelechargements(liste: Telechargement[]): Telechargement[] {
  return [...liste].sort((a, b) => {
    const sa = a.item.series_title ?? a.item.title
    const sb = b.item.series_title ?? b.item.title
    if (sa !== sb) return sa.localeCompare(sb, 'fr')
    return (a.item.season ?? 0) - (b.item.season ?? 0) || (a.item.episode ?? 0) - (b.item.episode ?? 0) || fullTitle(a.item).localeCompare(fullTitle(b.item), 'fr')
  })
}

const ETATS: EtatTelechargement[] = ['preparation', 'telechargement', 'pret', 'erreur']
const nombre = (v: unknown, d = 0) => (typeof v === 'number' && Number.isFinite(v) ? v : d)
const texte = (v: unknown) => (typeof v === 'string' ? v : null)

function valide(v: unknown): Telechargement | null {
  if (!v || typeof v !== 'object') return null
  const o = v as Record<string, unknown>
  const item = o.item as FilmItem | undefined
  if (typeof o.id !== 'string' || !item || typeof item !== 'object' || typeof item.title !== 'string' || typeof o.preparation !== 'string') return null
  if (!(['original', '1080p', '720p', '480p'] as unknown[]).includes(o.quality)) return null
  return {
    id: o.id, item, quality: o.quality as Quality, audio: nombre(o.audio), preparation: o.preparation,
    etat: ETATS.includes(o.etat as EtatTelechargement) ? (o.etat as EtatTelechargement) : 'erreur',
    avancement: nombre(o.avancement), recu: nombre(o.recu), taille: typeof o.taille === 'number' ? o.taille : null, estimee: nombre(o.estimee),
    url: texte(o.url), sousTitres: Array.isArray(o.sousTitres) ? (o.sousTitres as FilmTrack[]) : [], affiche: o.affiche === true,
    expire: texte(o.expire), ajoute: texte(o.ajoute) ?? new Date(0).toISOString(), erreur: texte(o.erreur), position: nombre(o.position), aEnvoyer: o.aEnvoyer === true,
  }
}

export function lireIndex(store: Pick<Storage, 'getItem'> | null): Telechargement[] {
  try {
    const v: unknown = JSON.parse(store?.getItem(INDEX) ?? '[]')
    return Array.isArray(v) ? v.map(valide).filter((t): t is Telechargement => t !== null) : []
  } catch { return [] }
}

export function ecrireIndex(store: Pick<Storage, 'setItem'> | null, liste: Telechargement[]) {
  try { store?.setItem(INDEX, JSON.stringify(liste)) } catch { return }
}
