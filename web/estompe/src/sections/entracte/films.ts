import type { Reseau } from '../../lib/reseau'
export { bufferedAhead, clock, IDLE_MS, mergeRanges, SEEK_STEP, seekTrack, shortcut, VOLUME_STEP, type Range, type Shortcut } from '../../lib/lecteur'
export interface FilmProgress { position: number; duration: number; seen: boolean }
export interface FilmItem {
  id: string; kind: 'movie' | 'series' | 'season' | 'episode' | 'other'; title: string; year: number | null; overview: string | null
  duration: number; genres: string[]; season: number | null; episode: number | null; series_id: string | null; series_title: string | null
  poster: boolean; backdrop: boolean; progress: FilmProgress | null
  /** Entracte : fichier présent sur le serveur (un titre vu dont le fichier a disparu reste dans l'historique). */
  available?: boolean
  /** Entracte, liste des épisodes : même valeur pour les épisodes d'un même fichier. */
  file_id?: string | null
  /** Entracte : date du dernier visionnage complet. */
  seen_at?: string | null
}
export interface FilmTrack { n: number; label: string | null; language: string | null; forced?: boolean; format?: string }
export interface FilmDetail extends FilmItem { audio: FilmTrack[]; subtitles: FilmTrack[]; qualities?: Quality[]; image_subtitles?: number | null }
export type Quality = 'original' | '1080p' | '720p' | '480p'
/** Formats que le client sait lire tels quels, annoncés à Entracte (lecture directe ou HLS). */
export interface Support { containers: string[]; video: string[]; audio: string[] }
export interface PlaybackRequest { direct: boolean; audio: number; quality?: Quality; start?: number; support?: Support }
export interface FilmPlayback {
  stream_id: string; mode: 'direct' | 'hls'; url: string; duration: number; audio: FilmTrack[]; subtitles: (FilmTrack & { url: string })[]
  /** Entracte : en HLS, le flux commence à `offset` secondes du titre. */
  offset?: number
  quality?: Quality
  qualities?: Quality[]
  intro?: Intro | null
  /** Entracte : générique de fin détecté, « Épisode suivant » est proposé dès son début. */
  outro?: Intro | null
  /** Entracte : codec de la source et vidéo recopiée sans réencodage. */
  video?: { codec: string; copy: boolean }
  /** Entracte : deux flux de même clé ont les mêmes segments (même fichier, qualité, piste audio, découpage). */
  cache?: string | null
}
export interface Intro { debut: number; fin: number }
export interface FilmTracks { audio: FilmTrack[]; subtitles: FilmTrack[]; audioN: number; subN: number | null; qualities?: Quality[]; quality?: Quality; intro?: Intro | null; outro?: Intro | null }
export const inIntro = (position: number, intro: Intro | null | undefined): intro is Intro => !!intro && intro.fin > intro.debut && position >= intro.debut && position < intro.fin
/** Diffusion sur un autre appareil (Chromecast, AirPlay) par le navigateur. */
export type CastState = 'disconnected' | 'connecting' | 'connected'
export interface CastMedia { url: string; type: string; titre: string; position: number; lecture: boolean; sousTitres: { url: string; langue: string; label: string }[]; sousTitre: number | null }
export interface CastStatus { etat: CastState; position: number; lecture: boolean; fini: boolean }
export interface CastDriver {
  disponible(): boolean
  etat(): CastState
  diffuser(m: CastMedia): void
  appareil(): void
  commande(op: 'play' | 'pause' | 'seek' | 'stop', secondes?: number): void
  ecouter(f: (s: CastStatus) => void): () => void
}
export const castType = (mode: 'direct' | 'hls'): string => (mode === 'hls' ? 'application/x-mpegURL' : 'video/mp4')

const CAST_REFUSALS: Record<string, string> = {
  NotFoundError: 'Aucune télé ni appareil de diffusion trouvé sur ce réseau.',
  NotSupportedError: 'Ce titre ne peut pas être diffusé depuis ce navigateur.',
  InvalidAccessError: 'Touche « Diffuser » encore une fois pour choisir l’appareil.',
}

/** Message à afficher quand le navigateur refuse d'ouvrir le choix de l'appareil (rien si la personne a seulement fermé le choix). */
export const castRefusal = (name: string): string | null => CAST_REFUSALS[name] ?? null

export interface FilmReject { name: string; reason: string; seen_at: string }

export const SAVE_EVERY_MS = 15_000

export function saveDue(savedAt: number, now: number): boolean {
  return now - savedAt >= SAVE_EVERY_MS
}

const PROBES: { kind: keyof Support; name: string; mime: string }[] = [
  { kind: 'containers', name: 'mp4', mime: 'video/mp4' },
  { kind: 'containers', name: 'webm', mime: 'video/webm' },
  { kind: 'containers', name: 'mkv', mime: 'video/x-matroska' },
  { kind: 'video', name: 'h264', mime: 'video/mp4; codecs="avc1.42E01E"' },
  { kind: 'video', name: 'hevc', mime: 'video/mp4; codecs="hvc1.1.6.L93.B0"' },
  { kind: 'video', name: 'hevc10', mime: 'video/mp4; codecs="hvc1.2.4.L153.B0"' },
  { kind: 'video', name: 'vp9', mime: 'video/webm; codecs="vp9"' },
  { kind: 'video', name: 'av1', mime: 'video/mp4; codecs="av01.0.05M.08"' },
  { kind: 'audio', name: 'aac', mime: 'audio/mp4; codecs="mp4a.40.2"' },
  { kind: 'audio', name: 'mp3', mime: 'audio/mpeg' },
  { kind: 'audio', name: 'opus', mime: 'audio/webm; codecs="opus"' },
  { kind: 'audio', name: 'flac', mime: 'audio/flac' },
  { kind: 'audio', name: 'ac3', mime: 'audio/mp4; codecs="ac-3"' },
  { kind: 'audio', name: 'eac3', mime: 'audio/mp4; codecs="ec-3"' },
]

/** Ce que le lecteur sait lire tel quel (canPlayType), pour qu'Entracte choisisse entre lecture directe et HLS. */
export function support(canPlay: (mime: string) => string, refused: string[] = []): Support {
  const s: Support = { containers: [], video: [], audio: [] }
  for (const p of PROBES) {
    if (p.kind === 'video' && refused.some((r) => p.name.startsWith(r))) continue
    if (canPlay(p.mime) !== '') s[p.kind].push(p.name)
  }
  return s
}

const REFUSED_KEY = 'entracte.refus'

const REFUS_MS = 7 * 24 * 3600 * 1000

/** Codecs vidéo que cet appareil annonce mais n'a pas su lire : plus demandés tels quels pendant une semaine. */
export function refusedCodecs(store: Pick<Storage, 'getItem'> | null): string[] {
  try {
    const v = JSON.parse(store?.getItem(REFUSED_KEY) ?? '{}') as Record<string, unknown>
    return Object.keys(v).filter((c) => typeof v[c] === 'number' && Date.now() - v[c] < REFUS_MS)
  } catch { return [] }
}

export function refuseCodec(store: Pick<Storage, 'getItem' | 'setItem'> | null, codec: string) {
  try { store?.setItem(REFUSED_KEY, JSON.stringify(Object.fromEntries([...refusedCodecs(store), codec].map((c) => [c, Date.now()])))) } catch { return }
}

export const QUALITY_LABEL: Record<Quality, string> = { original: 'Originale (recommandée)', '1080p': '1080p', '720p': '720p', '480p': '480p' }
const QUALITY_KEY = 'entracte.qualite'

/** Palier choisi sur cet appareil, repris à la lecture suivante (repli sur « Originale » s'il n'est pas proposé). */
export function savedQuality(store: Pick<Storage, 'getItem'> | null, offered?: Quality[]): Quality {
  let q: string | null = null
  try { q = store?.getItem(QUALITY_KEY) ?? null } catch { /* stockage indisponible */ }
  const ok = (x: string | null): x is Quality => x === 'original' || x === '1080p' || x === '720p' || x === '480p'
  if (!ok(q)) return 'original'
  return !offered || offered.includes(q) ? q : 'original'
}

export function saveQuality(store: Pick<Storage, 'setItem'> | null, q: Quality) {
  try { store?.setItem(QUALITY_KEY, q) } catch { /* stockage indisponible */ }
}

export type AudioPref = 'auto' | 'vf' | 'vff' | 'vfq' | 'en'
export type SubtitlePref = 'none' | 'forced' | 'fr' | 'en'
export type BufferPref = 'normal' | 'long' | 'all'
export interface PlayPrefs { audio: AudioPref; subtitles: SubtitlePref; volume: number; muted: boolean; buffer: BufferPref; wifiOnly: boolean; captions: boolean; autoNext: boolean }
export const BUFFER_PREFS: [BufferPref, string][] = [['normal', 'Normal (1 à 3 min)'], ['long', 'Long (15 min)'], ['all', 'Tout le film']]
export const AUDIO_PREFS: [AudioPref, string][] = [['auto', 'Piste du fichier'], ['vf', 'Français (VF)'], ['vff', 'Français de France (VFF)'], ['vfq', 'Français du Québec (VFQ)'], ['en', 'Anglais']]
export const SUBTITLE_PREFS: [SubtitlePref, string][] = [['none', 'Aucun'], ['forced', 'Forcés seulement'], ['fr', 'Français'], ['en', 'Anglais']]
const PLAY_KEY = 'entracte.lecture'
const PLAY_DEFAULTS: PlayPrefs = { audio: 'auto', subtitles: 'none', volume: 100, muted: false, buffer: 'normal', wifiOnly: false, captions: false, autoNext: true }

export function playPrefs(store: Pick<Storage, 'getItem'> | null): PlayPrefs {
  let p: Partial<PlayPrefs> = {}
  try { const v: unknown = JSON.parse(store?.getItem(PLAY_KEY) ?? '{}'); if (v && typeof v === 'object') p = v } catch { p = {} }
  const volume = typeof p.volume === 'number' && Number.isFinite(p.volume) ? Math.min(100, Math.max(0, Math.round(p.volume))) : PLAY_DEFAULTS.volume
  return {
    audio: AUDIO_PREFS.some(([id]) => id === p.audio) ? p.audio! : PLAY_DEFAULTS.audio,
    subtitles: SUBTITLE_PREFS.some(([id]) => id === p.subtitles) ? p.subtitles! : PLAY_DEFAULTS.subtitles,
    volume, muted: p.muted === true,
    buffer: BUFFER_PREFS.some(([id]) => id === p.buffer) ? p.buffer! : PLAY_DEFAULTS.buffer,
    wifiOnly: p.wifiOnly === true,
    captions: p.captions === true,
    autoNext: p.autoNext !== false,
  }
}

/** Réglage appliqué : « Wi-Fi seulement » ramène au réglage normal en données mobiles. */
export function effectiveBuffer(p: Pick<PlayPrefs, 'buffer' | 'wifiOnly'>, reseau: Reseau): BufferPref {
  return p.wifiOnly && reseau === 'cellular' ? 'normal' : p.buffer
}

export function savePlayPrefs(store: Pick<Storage, 'getItem' | 'setItem'> | null, patch: Partial<PlayPrefs>) {
  try { store?.setItem(PLAY_KEY, JSON.stringify({ ...playPrefs(store), ...patch })) } catch { return }
}

const text = (t: FilmTrack) => `${t.label ?? ''} ${t.language ?? ''}`
const FAMILIES: [string, RegExp, RegExp][] = [
  ['fr', /^(fr|fre|fra)(-|$)/i, /\b(vf[fqi2]?|vostfr|truefrench|french|fran[cç]ais)/i],
  ['en', /^(en|eng)(-|$)/i, /\b(english|anglais)/i],
]

export function trackFamily(t: FilmTrack): string | null {
  const known = FAMILIES.find(([, code, word]) => (t.language ? code.test(t.language) : word.test(t.label ?? '')))
  return known ? known[0] : t.language ? t.language.toLowerCase().split('-')[0] : null
}

export const isForced = (t: FilmTrack) => t.forced === true || /forc/i.test(t.label ?? '')

const VFF = /\bvff\b|truefrench|\bfrance\b|\bfr-fr\b/i
const VFQ = /\bvfq\b|qu[ée]b|canad|\bfr-ca\b/i
const ASIDE = /comment|audio ?desc|descripti/i
const IMPAIRED = /\bsdh\b|malentendant|\bcc\b/i

const best = <T extends FilmTrack>(tracks: T[], score: (t: T) => number): T | undefined => {
  let top: T | undefined
  let max = 0
  for (const t of tracks) { const s = score(t); if (s > max) { max = s; top = t } }
  return top
}

export function pickAudio(tracks: FilmTrack[], pref: AudioPref): number {
  if (pref === 'auto') return 0
  const family = pref === 'en' ? 'en' : 'fr'
  const wanted = pref === 'vff' ? VFF : pref === 'vfq' ? VFQ : null
  const other = pref === 'vff' ? VFQ : pref === 'vfq' ? VFF : null
  return best(tracks, (t) => {
    if (trackFamily(t) !== family) return 0
    const variant = wanted?.test(text(t)) ? 2 : other?.test(text(t)) ? 0 : 1
    return 1 + variant + (ASIDE.test(t.label ?? '') ? 0 : 3)
  })?.n ?? 0
}

export function pickSubtitle(tracks: FilmTrack[], pref: SubtitlePref, audio?: FilmTrack): number | null {
  if (pref === 'none') return null
  if (pref === 'forced') {
    const family = audio ? trackFamily(audio) : null
    return best(tracks, (t) => (isForced(t) && (!family || trackFamily(t) === family) ? 1 : 0))?.n ?? null
  }
  return best(tracks, (t) => (trackFamily(t) !== pref ? 0 : 1 + (isForced(t) ? 0 : 2) + (IMPAIRED.test(t.label ?? '') ? 0 : 1)))?.n ?? null
}

/** Position dans le titre d'après le temps du lecteur (un flux HLS d'Entracte commence à `offset`). */
export const absolute = (t: number, offset: number) => t + offset

/** Ramène les répliques d'une piste (horaires du titre) au temps du lecteur, dont le flux HLS commence à `offset`. */
export function shiftCues(cues: ArrayLike<{ startTime: number; endTime: number }> | null | undefined, offset: number) {
  if (!cues || !offset) return
  for (let i = 0; i < cues.length; i++) { cues[i].startTime -= offset; cues[i].endTime -= offset }
}

/** Faut-il rouvrir le flux pour atteindre `target` ? (HLS : avant le début du flux ou au-delà de ce qui est transcodé) */
export function needsReopen(target: number, offset: number, ready: number): boolean {
  return target < offset - 0.5 || target > offset + ready + 5
}

export function shortDuration(sec: number): string {
  const min = Math.round(sec / 60)
  if (min < 60) return `${min} min`
  return `${Math.floor(min / 60)} h ${String(min % 60).padStart(2, '0')}`
}

export function remaining(p: FilmProgress): string {
  return `reste ${shortDuration(Math.max(0, p.duration - p.position))}`
}

export const percent = (p: FilmProgress | null) => (p && p.duration > 0 ? `${Math.min(100, (p.position / p.duration) * 100)}%` : '0%')

export function episodeLabel(i: Pick<FilmItem, 'season' | 'episode'>): string {
  return i.season != null && i.episode != null ? `S${i.season} É${i.episode}` : ''
}

export interface HistoryEntry { key: string; item: FilmItem; episodes: FilmItem[]; seen_at: string }
export interface HistoryDay { key: string; label: string; entries: HistoryEntry[] }

const dayKey = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`

export function dayLabel(day: Date, now: Date): string {
  const ecart = Math.round((new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime() - new Date(day.getFullYear(), day.getMonth(), day.getDate()).getTime()) / 86_400_000)
  if (ecart === 0) return 'Aujourd’hui'
  if (ecart === 1) return 'Hier'
  const texte = day.toLocaleDateString('fr-FR', { weekday: 'long', day: 'numeric', month: 'long', ...(day.getFullYear() === now.getFullYear() ? {} : { year: 'numeric' }) })
  return texte.charAt(0).toUpperCase() + texte.slice(1)
}

export function episodesLabel(episodes: Pick<FilmItem, 'season' | 'episode'>[]): string {
  const saisons = new Map<number, number[]>()
  for (const e of episodes) {
    if (e.season == null || e.episode == null) continue
    saisons.set(e.season, [...(saisons.get(e.season) ?? []), e.episode])
  }
  return [...saisons.entries()].sort((a, b) => a[0] - b[0]).map(([saison, numeros]) => {
    const tries = [...new Set(numeros)].sort((a, b) => a - b)
    const plages: string[] = []
    for (let i = 0; i < tries.length; i++) {
      let fin = i
      while (fin + 1 < tries.length && tries[fin + 1] === tries[fin] + 1) fin++
      plages.push(fin === i ? `É${tries[i]}` : fin === i + 1 ? `É${tries[i]}, É${tries[fin]}` : `É${tries[i]} à É${tries[fin]}`)
      i = fin
    }
    return `S${saison} ${plages.join(', ')}`
  }).join(' ; ')
}

export function historyDays(items: FilmItem[], now: Date): HistoryDay[] {
  const jours: HistoryDay[] = []
  const parCle = new Map<string, HistoryEntry>()
  for (const item of items) {
    if (!item.seen_at) continue
    const date = new Date(item.seen_at)
    if (Number.isNaN(date.getTime())) continue
    const cle = dayKey(date)
    let jour = jours.find((j) => j.key === cle)
    if (!jour) {
      jour = { key: cle, label: dayLabel(date, now), entries: [] }
      jours.push(jour)
    }
    const groupe = item.kind === 'episode' && item.series_id ? `${cle}:${item.series_id}` : `${cle}:${item.id}`
    const entree = parCle.get(groupe)
    if (entree) entree.episodes.push(item)
    else {
      const nouvelle = { key: groupe, item, episodes: [item], seen_at: item.seen_at }
      parCle.set(groupe, nouvelle)
      jour.entries.push(nouvelle)
    }
  }
  return jours
}

export function fullTitle(i: FilmItem): string {
  const ep = episodeLabel(i)
  return i.series_title && ep ? `${i.series_title} · ${ep}, ${i.title}` : i.title
}

export function resumeAt(i: Pick<FilmItem, 'progress'>): number {
  return i.progress && !i.progress.seen ? i.progress.position : 0
}

export function markedProgress(i: Pick<FilmItem, 'progress' | 'duration'>, seen: boolean): FilmProgress | null {
  return seen ? { position: i.progress?.position ?? 0, duration: i.progress?.duration ?? i.duration, seen } : null
}

export const resumeKey = (i: Pick<FilmItem, 'id' | 'series_id'>): string => i.series_id ?? i.id

export function pickEpisode(episodes: FilmItem[]): FilmItem | undefined {
  const lisibles = episodes.filter((e) => e.available !== false)
  return lisibles.find((e) => e.progress && !e.progress.seen && e.progress.position > 0) ?? lisibles.find((e) => !e.progress?.seen) ?? lisibles[0]
}

export const RETRY_DELAYS = [1000, 2000, 4000, 8000, 15_000, 15_000]

const failure = (e: unknown): { status: number; code: string; message: string } => {
  const { status, code, message } = (e ?? {}) as { status?: unknown; code?: unknown; message?: unknown }
  return { status: typeof status === 'number' ? status : 0, code: typeof code === 'string' ? code : '', message: typeof message === 'string' ? message : '' }
}

export function transientFailure(e: unknown): boolean {
  const { status, code } = failure(e)
  return code !== 'transcode_failed' && [0, 502, 503, 504].includes(status)
}

const PLAY_ERRORS: Record<string, string> = {
  serveur_charge: 'Le serveur prépare déjà trop de vidéos. Réessaie dans quelques minutes.',
  too_many_streams: 'Trop de lectures sont en cours sur ton compte. Arrêtes-en une sur un autre appareil, puis réessaie.',
  stream_expired: 'Cette lecture a expiré. Réessaie pour la reprendre où tu en étais.',
  aegis_unavailable: 'Tes droits d’accès n’ont pas pu être vérifiés. Réessaie dans un instant.',
  transcode_failed: 'Le serveur n’a pas réussi à préparer cette vidéo.',
  not_found: 'Ce titre n’est plus disponible.',
}

export function playError(e: unknown): string {
  const { status, code, message } = failure(e)
  if (PLAY_ERRORS[code]) return PLAY_ERRORS[code]
  if (status === 404) return PLAY_ERRORS.not_found
  if (status === 403) return 'Tu n’as pas accès à ce titre.'
  if (transientFailure(e)) return 'Le serveur ne répond pas. Vérifie ta connexion, puis réessaie.'
  return code && !code.startsWith('http_') && message ? message : 'La lecture n’a pas pu démarrer.'
}

export const retryMessage = (e: unknown): string => failure(e).code === 'serveur_charge' ? 'Le serveur est très sollicité, nouvelle tentative…' : 'Connexion perdue, nouvelle tentative…'

export const NEXT_COUNTDOWN = 10

export const NEXT_BEFORE_END = 120

export const nearEnd = (position: number, duration: number) => duration > 0 && position >= duration - NEXT_BEFORE_END

export const atCredits = (position: number, duration: number, outro: Intro | null | undefined) =>
  outro && outro.fin > outro.debut ? position >= outro.debut : nearEnd(position, duration)

export function episodeAfter(episodes: FilmItem[], id: string): FilmItem | undefined {
  const i = episodes.findIndex((e) => e.id === id)
  const fichier = episodes[i]?.file_id
  return i < 0 ? undefined : episodes.slice(i + 1).find((e) => e.available !== false && (!fichier || e.file_id !== fichier))
}

export function seasonAfter(seasons: FilmItem[], n: number): FilmItem | undefined {
  return seasons.filter((s) => s.season != null && s.season > n && s.available !== false).sort((x, y) => x.season! - y.season!)[0]
}

export const trackName = (t: FilmTrack) => t.label ?? t.language ?? `Piste ${t.n + 1}`

export function trackNames(tracks: FilmTrack[]): string[] {
  const bruts = tracks.map(trackName)
  const noms = bruts.map((n, i) => (tracks[i].format && bruts.filter((x) => x === n).length > 1 ? `${n} · ${tracks[i].format}` : n))
  return noms.map((n, i) => { const rang = noms.slice(0, i).filter((x) => x === n).length; return rang ? `${n} · ${rang + 1}` : n })
}

export const spokenTracks = (tracks: FilmTrack[]) => [...new Set(tracks.map((t) => { const n = trackName(t); return n.charAt(0).toLowerCase() + n.slice(1) }))].join(', ')

export const imageSubtitles = (n: number) => n > 1 ? `${n} pistes de sous-titres image non prises en charge` : `${n} piste de sous-titres image non prise en charge`

const REASONS: Record<string, string> = {
  extension_interdite: 'Extension interdite',
  double_extension: 'Deux extensions à la suite',
  conteneur_incoherent: 'Le contenu ne correspond pas à l’extension',
  sans_flux_video: 'Aucune image dans le fichier',
  nom_suspect: 'Nom suspect',
  serie_sans_tmdb: 'Série ignorée : aucun identifiant TMDB dans Sonarr',
}
export const reasonLabel = (code: string) => REASONS[code] ?? code

export function yearOptions(now: number): { value: string; label: string }[] {
  return [
    { value: '', label: 'Toutes' },
    { value: `2020-${Math.max(now, 2020)}`, label: '2020 et après' },
    { value: '2010-2019', label: '2010 à 2019' },
    { value: '2000-2009', label: '2000 à 2009' },
    { value: '1880-1999', label: 'Avant 2000' },
  ]
}

const TINTS = [
  { bg: '#12474f', fg: '#f6efe0', ac: '#e8b04a' },
  { bg: '#4a1f3d', fg: '#f6efe0', ac: '#e07a9a' },
  { bg: '#1d2a55', fg: '#f6efe0', ac: '#f4c7d5' },
  { bg: '#8c3b24', fg: '#fbeedb', ac: '#e9a66b' },
  { bg: '#c98a1b', fg: '#2a1c08', ac: '#f3d27a' },
  { bg: '#222222', fg: '#f2eee7', ac: '#6f8fd1' },
  { bg: '#2c6e7f', fg: '#f6efe0', ac: '#a9d6d0' },
  { bg: '#4d5a2a', fg: '#f4efcf', ac: '#c5c76b' },
]

export function tint(id: string) {
  let h = 0
  for (const c of id) h = (h * 31 + c.charCodeAt(0)) >>> 0
  return TINTS[h % TINTS.length]
}
