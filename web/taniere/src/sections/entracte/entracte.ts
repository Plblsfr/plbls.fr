import type { EntracteRequest } from '$apps/entracte/entracte'
import type { ArrTitle } from './arr'

export interface SendOptions {
  folders: { path: string; free: number | null }[]
  profiles: { id: number; name: string }[]
  tags: { id: number; label: string }[]
  defaults: { folder: string | null; profile: number | null; tags: number[]; availability: string | null }
}
export interface SendChoice { folder: string; profile: number; tags: number[] }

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

export const failedSends = (items: EntracteRequest[]) => items.filter((r) => r.state === 'acceptee' && !r.sent && !!r.send_error)

const SOURCES: Record<string, string> = { tmdb: 'TMDB', radarr: 'Radarr', sonarr: 'Sonarr' }
export const sourceLabel = (source: string) => SOURCES[source] ?? source

export interface FilmReject { name: string; reason: string; seen_at: string }

const REASONS: Record<string, string> = {
  extension_interdite: 'Extension interdite',
  double_extension: 'Deux extensions à la suite',
  conteneur_incoherent: 'Le contenu ne correspond pas à l’extension',
  sans_flux_video: 'Aucune image dans le fichier',
  nom_suspect: 'Nom suspect',
  serie_sans_tmdb: 'Série ignorée : aucun identifiant TMDB dans Sonarr',
}
export const reasonLabel = (code: string) => REASONS[code] ?? code
