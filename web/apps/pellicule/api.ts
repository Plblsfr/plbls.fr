import { ApiError, fichierAt, requestAt, usesBearer } from '../../socle/http'
import type { Cible } from '../../socle/components/Partager.svelte'
import { config } from '../../socle/lib/config'
import { estPanne } from '../../socle/lib/ui'
import type { Retouche as RetoucheComplete } from './editeur/modele'
import type { Retouche } from './retouche'

export const PELLICULE_URL = config.pelliculeUrl
export const pelliculeOn = () => !!PELLICULE_URL

export interface PelliculeMe { sub: string; name: string; email: string; permissions: { access: boolean } }

export interface Media {
  id: string
  owner: string
  sha256: string
  name: string
  type: string
  kind: 'photo' | 'video'
  size: number
  width: number | null
  height: number | null
  duration_ms: number | null
  taken_at: string
  latitude: number | null
  longitude: number | null
  place?: string | null
  camera: string | null
  device: string | null
  source_id: string | null
  favorite: boolean
  archived: boolean
  rotation: 0 | 90 | 180 | 270
  edits?: Retouche | null
  rendered?: string | null
  state: 'processing' | 'ready'
  thumbnail: boolean
  preview: boolean
  playable: boolean
  revision: number
  created_at: string
  deleted_at: string | null
}

export type Filtre = 'all' | 'favorites' | 'archive' | 'trash'
export interface Page { media: Media[]; next: string | null }
export interface Envoi { id: string; size: number; offset: number }
export interface Annonce { upload: Envoi | null; media: Media | null }
export type Role = 'owner' | 'add' | 'read'
export interface Album { id: string; owner: string; owner_name?: string; shared_with?: { account: string | null; name: string }[]; name: string; cover_id: string | null; count: number; role: Role; created_at: string; updated_at: string }
export interface Partage { id: string; account?: string | null; name?: string; email: string; role: 'read' | 'add'; created_at: string }
export interface AlbumDetail { album: Album; media: Media[]; shares: Partage[] }
export interface Modification { favorite?: boolean; archived?: boolean; rotation?: number; taken_at?: string; edits?: Retouche | null }
export type Variante = 'thumbnail' | 'preview' | 'original' | 'video' | 'edited' | 'edited/thumbnail'
export interface Avancement { remaining: number; queue: number; eta_seconds: number | null }
export interface Recherche { q?: string; person?: string; faces?: 'solo' | 'group'; zone?: string }
export interface Mois { month: string; count: number }
export interface Lieu { id: string; latitude: number; longitude: number; taken_at: string; thumbnail: boolean }
export interface PersonneVue { id: string; name: string | null; hidden?: boolean; count: number; cover_id: string | null; cover_box: [number | null, number | null, number | null, number | null] }
export interface VisageVu { person_id: string | null; name: string | null; box: [number, number, number, number] }
export interface AnalyseVue { labels: string[]; faces: VisageVu[] }
export interface AnalyseDepot { labels: { label: string; score: number }[]; faces: { box: number[]; embedding: number[] }[] }
export interface AAnalyser { id: string; kind: 'photo' | 'video'; preview: boolean; thumbnail: boolean }

const enc = encodeURIComponent
const appel = <T>(methode: string, chemin: string, corps?: unknown) => requestAt<T>(PELLICULE_URL, methode, chemin, corps)

export const urlFichier = (id: string, v: Variante) => `${PELLICULE_URL}/media/${enc(id)}/${v}`

export const pelliculeApi = {
  me: () => requestAt<PelliculeMe>(PELLICULE_URL, 'GET', '/me', undefined, { discret: true }),
  lister: (filtre: Filtre, curseur?: string | null, limite = 200, r: Recherche = {}) =>
    appel<Page>('GET', `/media?${new URLSearchParams({ filter: filtre, limit: String(limite), ...(curseur ? { cursor: curseur } : {}), ...(r.q ? { q: r.q } : {}), ...(r.person ? { person: r.person } : {}), ...(r.faces ? { faces: r.faces } : {}), ...(r.zone ? { zone: r.zone } : {}) })}`),
  avancement: () => appel<Avancement>('GET', '/processing'),
  frise: () => appel<{ months: Mois[] }>('GET', '/timeline'),
  lieux: () => appel<{ places: Lieu[] }>('GET', '/places'),
  souvenirs: () => appel<{ media: Media[] }>('GET', '/memories'),
  personnes: (caches = false) => appel<{ people: PersonneVue[] }>('GET', `/people${caches ? '?hidden=true' : ''}`),
  masquerPersonne: (id: string, oui: boolean) => appel<{ id: string; name: string | null; hidden: boolean }>('PATCH', `/people/${enc(id)}`, { hidden: oui }),
  renommerPersonne: (id: string, nom: string | null) => appel<{ id: string; name: string | null }>('PATCH', `/people/${enc(id)}`, { name: nom }),
  fusionnerPersonne: (id: string, dans: string) => appel<void>('POST', `/people/${enc(id)}/merge`, { into: dans }),
  analyse: (id: string) => appel<AnalyseVue>('GET', `/media/${enc(id)}/analysis`),
  deposerAnalyse: (id: string, a: AnalyseDepot) => appel<void>('PUT', `/media/${enc(id)}/analysis`, a),
  aAnalyser: (limite = 20) => appel<{ media: AAnalyser[]; remaining: number }>('GET', `/analysis/pending?limit=${limite}`),
  billetVideo: (id: string) => appel<{ path: string; expires_at: number }>('POST', `/media/${enc(id)}/stream`, {}),
  octets: async (id: string, v: Variante) => (await fichierAt(PELLICULE_URL, `/media/${enc(id)}/${v}`, id, usesBearer() ? undefined : { cache: 'reload' })).blob,
  lire: (id: string) => appel<Media>('GET', `/media/${enc(id)}`),
  modifier: (id: string, m: Modification) => appel<Media>('PATCH', `/media/${enc(id)}`, m),
  retouche: (id: string) => appel<{ edits: unknown }>('GET', `/media/${enc(id)}/edits`),
  retoucher: (id: string, r: { edits: RetoucheComplete; rotation: number; image: string }) => requestAt<Media>(PELLICULE_URL, 'PUT', `/media/${enc(id)}/edits`, r, { delai: 120_000 }),
  supprimer: (id: string) => appel<void>('DELETE', `/media/${enc(id)}`),
  restaurer: (id: string) => appel<Media>('POST', `/media/${enc(id)}/restore`),
  viderCorbeille: () => appel<{ deleted: number }>('DELETE', '/trash'),
  annoncer: (a: { sha256: string; name: string; size: number; type: string; taken_at?: string; device?: string; source_id?: string }) => appel<Annonce>('POST', '/uploads', a),
  morceau: (id: string, offset: number, octets: Blob) => requestAt<Envoi>(PELLICULE_URL, 'PUT', `/uploads/${enc(id)}?offset=${offset}`, octets),
  terminer: (id: string) => appel<Media>('POST', `/uploads/${enc(id)}/complete`, {}),
  albums: () => appel<Album[]>('GET', '/albums'),
  creerAlbum: (nom: string) => appel<Album>('POST', '/albums', { id: crypto.randomUUID(), name: nom }),
  album: (id: string) => appel<AlbumDetail>('GET', `/albums/${enc(id)}`),
  modifierAlbum: (id: string, m: { name?: string; cover_id?: string | null }) => appel<Album>('PATCH', `/albums/${enc(id)}`, m),
  supprimerAlbum: (id: string) => appel<void>('DELETE', `/albums/${enc(id)}`),
  ajouterAuAlbum: (id: string, ids: string[]) => appel<{ added: number }>('POST', `/albums/${enc(id)}/media`, { ids }),
  retirerDeAlbum: (id: string, media: string) => appel<void>('DELETE', `/albums/${enc(id)}/media/${enc(media)}`),
  partager: (id: string, qui: Cible, role: 'read' | 'add') => appel<Partage>('POST', `/albums/${enc(id)}/shares`, { ...qui, role }),
  retirerPartage: (id: string, partage: string) => appel<void>('DELETE', `/albums/${enc(id)}/shares/${enc(partage)}`),
  original: (m: Media) => fichierAt(PELLICULE_URL, `/media/${enc(m.id)}/original`, m.name),
}

const urls = new Map<string, Promise<string>>()
const enAttente: (() => void)[] = []
let actifs = 0
const PARALLELES = 6

async function file<T>(travail: () => Promise<T>, urgent = false): Promise<T> {
  if (actifs >= PARALLELES) await new Promise<void>((r) => (urgent ? enAttente.unshift(r) : enAttente.push(r)))
  actifs++
  try { return await travail() } finally { actifs--; enAttente.shift()?.() }
}

export function source(id: string, v: Variante, urgent = false, version = ''): Promise<string> {
  const suite = version && `?v=${enc(version)}`
  if (!usesBearer()) return Promise.resolve(urlFichier(id, v) + suite)
  if (v === 'video') return pelliculeApi.billetVideo(id).then((b) => `${PELLICULE_URL}${b.path}`)
  const cle = `${id}/${v}${suite}`
  let p = urls.get(cle)
  if (!p) {
    p = file(async () => URL.createObjectURL((await fichierAt(PELLICULE_URL, `/media/${enc(id)}/${v}${suite}`, id)).blob), urgent)
    p.catch(() => urls.delete(cle))
    urls.set(cle, p)
  }
  return p
}

export function sourceVue(m: Media, v: 'thumbnail' | 'preview' | 'original' | 'video', urgent = false): Promise<string> {
  if (!m.rendered || (v !== 'thumbnail' && v !== 'preview')) return source(m.id, v, urgent)
  return source(m.id, v === 'preview' ? 'edited' : 'edited/thumbnail', urgent, m.rendered)
}

export function precharger(m: Media | undefined): void {
  if (!m || m.kind === 'video' || !m.preview || m.deleted_at) return
  sourceVue(m, 'preview', true).then((u) => { if (!usesBearer()) new Image().src = u }, () => {})
}

export function message(e: unknown, defaut: string): string {
  if (estPanne(e)) return 'Le serveur de Pellicule ne répond pas. Réessaie dans un instant.'
  if (!(e instanceof ApiError)) return defaut
  if (e.status === 403) return 'Action réservée au propriétaire.'
  if (e.status === 404) return 'Introuvable : supprimé ou plus partagé.'
  if (e.status === 409 && e.code === 'processing') return 'Encore en cours de traitement.'
  return e.message || defaut
}
