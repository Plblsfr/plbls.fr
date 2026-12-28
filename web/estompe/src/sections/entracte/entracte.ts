import { hrefs } from '../../lib/route.svelte'
import type { ArrTitle } from './arr'
import type { FilmItem } from './films'

export interface EntracteMe {
  sub: string
  name: string
  email: string
  permissions: { access: boolean; request: boolean; admin: boolean; download?: boolean }
  push: { web: boolean; fcm: boolean }
}

export type RequestState = 'en_attente' | 'acceptee' | 'refusee' | 'disponible'
export type RequestKind = 'movie' | 'series'

export interface EntracteRequest {
  id: string
  kind: RequestKind
  tmdb_id: number
  seasons: number[] | null
  title: string
  year: number | null
  poster_url: string | null
  state: RequestState
  reason: string | null
  created_at: string
  updated_at: string
  title_id?: string | null
  joined_existing?: boolean
  sent?: boolean
  send_error?: string | null
  folder_kept?: boolean
  requesters?: { sub?: string; name: string; joined_at: string }[]
}

/** Réglages d'envoi proposés par Radarr ou Sonarr, et ceux qu'ils utilisent déjà le plus (`defaults`). */
export interface SendOptions {
  folders: { path: string; free: number | null }[]
  profiles: { id: number; name: string }[]
  tags: { id: number; label: string }[]
  defaults: { folder: string | null; profile: number | null; tags: number[]; availability: string | null }
}
export interface SendChoice { folder: string; profile: number; tags: number[] }

/** Choix présenté à l'ouverture : les réglages habituels de Radarr/Sonarr, à défaut les premiers proposés ; rien s'il manque un dossier ou un profil. */
export function initialChoice(o: SendOptions, existing?: Pick<ArrTitle, 'folder' | 'profile' | 'tags'> | null): SendChoice | null {
  const d = existing ?? o.defaults
  const folder = o.folders.find((f) => f.path === d.folder) ?? o.folders[0]
  const profile = o.profiles.find((p) => p.id === d.profile) ?? o.profiles[0]
  if (!folder || !profile) return null
  return { folder: folder.path, profile: profile.id, tags: (d.tags ?? []).filter((t) => o.tags.some((x) => x.id === t)) }
}

export function changedChoice(initial: SendChoice | null, choice: SendChoice | null): Partial<SendChoice> {
  if (!initial || !choice) return {}
  const tags = (l: number[]) => [...l].sort((a, b) => a - b).join()
  return {
    ...(choice.folder !== initial.folder ? { folder: choice.folder } : {}),
    ...(choice.profile !== initial.profile ? { profile: choice.profile } : {}),
    ...(tags(choice.tags) !== tags(initial.tags) ? { tags: choice.tags } : {}),
  }
}

export const folderKept = (title: string, service: string) => `« ${title} » était déjà dans ${service} : son emplacement n’a pas été changé, pour ne déplacer aucun fichier. Change-le dans ${service} si besoin.`

export function freeSpace(octets: number | null): string {
  if (octets === null || octets < 0) return ''
  const go = octets / 1024 ** 3
  const texte = go >= 1000 ? `${(go / 1024).toLocaleString('fr-FR', { maximumFractionDigits: 1 })} To` : `${Math.round(go).toLocaleString('fr-FR')} Go`
  return `${texte} libres`
}

export interface SearchResult extends Partial<Omit<FilmItem, 'id' | 'kind' | 'title' | 'year'>> {
  id: string | null
  kind: FilmItem['kind']
  title: string
  year: number | null
  present: boolean
  tmdb_id: number
  poster_url?: string | null
  backdrop_url?: string | null
  requestable: boolean
  request?: EntracteRequest | null
}

export type CatalogueItem = Omit<SearchResult, 'tmdb_id' | 'requestable'> & Partial<Pick<SearchResult, 'tmdb_id' | 'requestable'>>
export const cleCatalogue = (i: CatalogueItem) => (i.tmdb_id == null ? `${i.id}` : `${i.kind}-${i.tmdb_id}`)
export const demandeEnCours = (i: CatalogueItem) => !!i.request && (i.request.state === 'en_attente' || i.request.state === 'acceptee')
export function sansDoublons(items: CatalogueItem[]): CatalogueItem[] {
  return [...new Map(items.map((i) => [cleCatalogue(i), i])).values()]
}

export interface RequestableSeason {
  number: number
  title: string
  episode_count: number
  available_count: number
  complete: boolean
  request_state: RequestState | null
}

export interface RequestableSeries {
  tmdb_id: number
  title: string
  year: number | null
  poster_url: string | null
  seasons: RequestableSeason[]
}

export interface SyncStatus { source: string; succeeded_at: string | null; attempted_at: string | null; error: string | null }
export interface EntracteStatus {
  sync: SyncStatus[]
  transcoding: { requested: string; active: string; message: string | null; running: number }
  configured: { radarr: boolean; sonarr: boolean; tmdb: boolean; push: boolean }
}

export type IntroMode = 'manuel' | 'automatique'
export type IntroState = 'jamais' | 'en_file' | 'en_cours' | 'trouvee' | 'rien' | 'erreur'
export interface IntroSeason { number: number; episodes: number; found: number; outros?: number; state: IntroState; error: string | null; updated_at: string | null }
export interface IntroSeries { id: string; title: string; year: number | null; seasons: IntroSeason[] }
export interface IntroAdmin { mode: IntroMode; available: boolean; items: IntroSeries[] }
export interface IntroSegment { debut: number; fin: number }
export interface IntroEpisode { id: string; number: number; title: string; duration: number | null; intro: IntroSegment | null; outro: IntroSegment | null; outro_estimated?: boolean }
export interface IntroDetail { id: string; seasons: { number: number; episodes: IntroEpisode[] }[] }

const INTRO_LABEL: Record<IntroState, string> = {
  jamais: 'Jamais analysée',
  en_file: 'En file',
  en_cours: 'Analyse en cours',
  trouvee: 'Intro trouvée',
  rien: 'Rien trouvé',
  erreur: 'Erreur',
}
export const introLabel = (s: IntroSeason) => INTRO_LABEL[s.state] ?? s.state
export const coverageTone = (n: number, total: number) => (total > 0 && n >= total ? 'ok' : n > 0 ? 'att' : 'dgr')
export const introCoverage = (s: IntroSeason) => [
  { label: 'Intro', n: s.found, tone: coverageTone(s.found, s.episodes) },
  { label: 'Générique', n: s.outros ?? 0, tone: coverageTone(s.outros ?? 0, s.episodes) },
]
export const outroShare = (e: IntroEpisode) => (e.outro && e.duration ? Math.round((e.outro.debut / e.duration) * 100) : null)
export const introTone = (s: IntroState) => (s === 'trouvee' ? 'ok' : s === 'erreur' ? 'dgr' : s === 'en_file' || s === 'en_cours' ? 'info' : '')
export const introPending = (s: IntroSeries) => s.seasons.some((x) => x.state === 'en_file' || x.state === 'en_cours')
export const introAnalysed = (s: IntroSeries) => s.seasons.some((x) => x.state !== 'jamais')

export interface EntracteNotification { id: number; kind: string; request_id: string | null; title: string; body: string; created_at: string }

export const TMDB_COURT = 'Affiches et résumés : TMDB'
export const TMDB_ATTRIBUTION = 'Affiches et résumés fournis par TMDB. Entracte utilise l’API de TMDB sans être approuvé ni certifié par TMDB.'

const STATE_LABEL: Record<RequestState, string> = {
  en_attente: 'En attente',
  acceptee: 'Acceptée',
  refusee: 'Refusée',
  disponible: 'Disponible',
}
export const stateLabel = (s: RequestState) => STATE_LABEL[s] ?? s
export const stateTone = (s: RequestState) => (s === 'disponible' ? 'ok' : s === 'refusee' ? 'dgr' : s === 'acceptee' ? 'info' : '')

export function seasonsLabel(r: Pick<EntracteRequest, 'kind' | 'seasons'>): string {
  if (r.kind === 'movie') return 'Film'
  if (!r.seasons?.length) return 'Série entière'
  return r.seasons.length === 1 ? `Saison ${r.seasons[0]}` : `Saisons ${r.seasons.join(', ')}`
}

export type RubriqueIcon = 'grid' | 'maison' | 'film' | 'tele' | 'ok' | 'bulle' | 'bouclier' | 'medaille' | 'telecharge' | 'reglages'
export interface Rubrique { id: string | undefined; label: string; icon: RubriqueIcon; count: number; alerte: boolean }

/** Rubriques d'Entracte selon les permissions : « Reprendre » vit dans l'accueil, la recherche dans l'en-tête. */
export function rubriques(droits: EntracteMe['permissions'] | undefined, n: { movies: number; series: number; pending: number }): Rubrique[] {
  const liste: Rubrique[] = [
    { id: undefined, label: 'Accueil', icon: 'maison', count: 0, alerte: false },
    { id: 'catalogue', label: 'Catalogue', icon: 'grid', count: 0, alerte: false },
    { id: 'movies', label: 'Films', icon: 'film', count: n.movies, alerte: false },
    { id: 'series', label: 'Séries', icon: 'tele', count: n.series, alerte: false },
    { id: 'seen', label: 'Historique', icon: 'ok', count: 0, alerte: false },
    { id: 'badges', label: 'Badges', icon: 'medaille', count: 0, alerte: false },
  ]
  if (droits?.request) liste.push({ id: 'requests', label: 'Mes demandes', icon: 'bulle', count: 0, alerte: false })
  liste.push({ id: 'reglages', label: 'Réglages', icon: 'reglages', count: 0, alerte: false })
  if (droits?.admin) liste.push({ id: 'admin', label: 'Administration', icon: 'bouclier', count: n.pending, alerte: n.pending > 0 })
  return liste
}

/** « Reprendre » appartient à l'accueil ; pendant une recherche, aucune rubrique n'est en avant. */
export const hrefRecherche = (q: string) => `${hrefs.films('search')}?${new URLSearchParams({ q })}`

export function rubriqueActive(id: string | undefined, section: string | undefined): boolean {
  if (id === undefined) return !section || section === 'continue'
  return section === id
}

export type RequestStep = 'fait' | 'ok' | 'refus' | 'vide'
/** Jauge d'une demande : demandée, acceptée, disponible. */
export function requestSteps(state: RequestState): [RequestStep, RequestStep, RequestStep] {
  if (state === 'disponible') return ['ok', 'ok', 'ok']
  if (state === 'refusee') return ['refus', 'vide', 'vide']
  if (state === 'acceptee') return ['fait', 'fait', 'vide']
  return ['fait', 'vide', 'vide']
}

/** Demandes acceptées dont l'envoi à Radarr ou Sonarr a échoué : elles attendent un renvoi. */
export const failedSends = (items: EntracteRequest[]) => items.filter((r) => r.state === 'acceptee' && !r.sent && !!r.send_error)

const SOURCES: Record<string, string> = { tmdb: 'TMDB', radarr: 'Radarr', sonarr: 'Sonarr' }
export const sourceLabel = (source: string) => SOURCES[source] ?? source

/** Présents d'abord (dans l'ordre de la bibliothèque), puis absents, que l'on peut demander. */
export function splitSearch(items: SearchResult[]): { present: SearchResult[]; absent: SearchResult[] } {
  return { present: items.filter((i) => i.present), absent: items.filter((i) => !i.present) }
}

/** Saisons qu'on peut encore demander : ni complètes, ni déjà demandées. */
export function requestableSeasons(s: RequestableSeries): RequestableSeason[] {
  return s.seasons.filter((x) => !x.complete && !x.request_state)
}

/** Corps de la demande : série entière si toutes les saisons demandables sont cochées et qu'aucune n'est déjà là. */
export function requestBody(kind: RequestKind, tmdb_id: number, chosen: number[], series?: RequestableSeries) {
  if (kind === 'movie') return { kind, tmdb_id }
  const all = series ? requestableSeasons(series).map((x) => x.number) : []
  const whole = !!series && series.seasons.every((x) => !x.complete && !x.request_state && x.available_count === 0) && all.length > 0 && all.every((n) => chosen.includes(n))
  return whole ? { kind, tmdb_id } : { kind, tmdb_id, seasons: [...new Set(chosen)].sort((a, b) => a - b) }
}

/** Notifications à afficher depuis le dernier relevé (app Windows, sans push). */
export function freshNotifications(items: EntracteNotification[], lastSeen: number): EntracteNotification[] {
  return items.filter((n) => n.id > lastSeen).sort((a, b) => a.id - b.id)
}

/** Sections de l'app selon les permissions : la messagerie d'Estompe et Entracte, chacune seulement si accordée. */
export function sections(estompe: boolean, entracte: EntracteMe | null) {
  return { messagerie: estompe, entracte: !!entracte?.permissions.access }
}
