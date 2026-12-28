import { config } from './config'
import { debug } from './debuglog.svelte'
import type { DrawOp, DrawView } from '../blocks/draw2gether/draw'
import type { Evenement, EvenementAdmin, EvenementSaisie } from './evenement'
import type { FilmDetail, FilmItem, FilmPlayback, FilmReject, PlaybackRequest } from '../sections/entracte/films'
import type { FilmBadge } from '../sections/entracte/badges'
import { releaseQuery, type ArrBlocked, type ArrError, type ArrHistory, type ArrImportFile, type ArrMissing, type ArrQueueItem, type ArrRelease, type ArrService, type ArrSheet, type ArrTitle, type ReleaseTarget } from '../sections/entracte/arr'
import type { ActivityHistoryItem, ActivitySystem, ActivityTasks, ActivityUsers } from '../sections/entracte/activite'
import type { EntracteMe, EntracteNotification, EntracteRequest, EntracteStatus, IntroAdmin, IntroDetail, IntroMode, RequestKind, RequestableSeries, SearchResult, SendChoice, SendOptions } from '../sections/entracte/entracte'
import type { DemandeAcces, EtatDemande, LienInvitation,
  AdminLimit, AdminLimits, AdminLive, AdminOverview, AdminBadge, Badge, BadgeInput, AdminUser, AdminStats, AdminLogEntry, AdminError, Changelog, ChangelogEntry, ChangelogInput,
  Person,
  Attachment, Channel, DM, LinkPreview, Me, Mention, Message, MessagePage,
  Server, ServerDetail, ServerInvite, Role, RoleInput, Override, Acces, AuditEntry, Ban, PermKey, VoiceParticipant, VoiceToken, WatchView, SessionKind, MusicTrack, MusicSuggestion, CustomEmoji, SoundboardSound, GifResult, Status, NotifySettings,
  NewPoll, Read, Report, ReportInput, ReportStatus, ChannelKind, NewChannel, VideosBoard, VideoList, WatchSession, Rsvp,
} from './types'

export const API_URL = config.apiUrl
export const ENTRACTE_URL = config.entracteUrl

export class ApiError extends Error {
  constructor(public status: number, public code: string, message: string, public data: Record<string, unknown> = {}) {
    super(message)
  }
}

type TokenProvider = () => Promise<string | null> | string | null
let tokenProvider: TokenProvider | null = null
let onUnauthorized: (() => void) | null = null
let onUpgradeRequired: ((message: string) => void) | null = null
let clientPlatform = ''

/** Application Windows : jeton d'accès obtenu par PKCE, envoyé en Bearer. Sur le web, le cookie de session suffit. */
export function setTokenProvider(p: TokenProvider | null) { tokenProvider = p }
/** Vrai en mode Bearer (app Windows) : les <img> ne peuvent pas envoyer l'en-tête, il faut télécharger le fichier. */
export const usesBearer = () => tokenProvider !== null
export function setUnauthorizedHandler(h: (() => void) | null) { onUnauthorized = h }
/** Appelé quand l'API refuse la version de l'app (426) : l'app affiche l'écran « Mise à jour requise ». */
export function setUpgradeHandler(h: ((message: string) => void) | null) { onUpgradeRequired = h }
/** Plateforme déclarée à l'API avec la version (en-têtes X-Estompe-Platform et X-Estompe-Version). */
export function setClientPlatform(p: string) { clientPlatform = p }

async function headers(json: boolean): Promise<Record<string, string>> {
  const h: Record<string, string> = {}
  if (clientPlatform) { h['X-Estompe-Platform'] = clientPlatform; h['X-Estompe-Version'] = __APP_VERSION__ }
  if (json) h['Content-Type'] = 'application/json'
  const t = tokenProvider ? await tokenProvider() : null
  if (t) h.Authorization = `Bearer ${t}`
  return h
}

const DELAI = 30_000
const DELAI_ENVOI = 300_000
const DELAI_RECHERCHE = 180_000
const DELAI_SECOND_ESSAI = 10_000

export interface OptionsAppel { discret?: boolean; delai?: number; signal?: AbortSignal; cache?: RequestCache; keepalive?: boolean }

function premiereReponse(demander: (signal: AbortSignal) => Promise<Response>): Promise<Response> {
  return new Promise((ok, ko) => {
    const essais: AbortController[] = []
    let minuterie: ReturnType<typeof setTimeout> | undefined
    let fini = false
    const partir = () => {
      const essai = new AbortController()
      essais.push(essai)
      setTimeout(() => essai.abort(new DOMException('', 'TimeoutError')), DELAI)
      const finir = (suite: () => void) => {
        if (fini) return
        fini = true
        clearTimeout(minuterie)
        suite()
        for (const e of essais) if (e !== essai) e.abort()
      }
      demander(essai.signal).then((r) => finir(() => ok(r)), (e) => finir(() => ko(e)))
      if (essais.length * DELAI_SECOND_ESSAI < DELAI) minuterie = setTimeout(partir, DELAI_SECOND_ESSAI)
    }
    partir()
  })
}

async function call(base: string, method: string, path: string, body?: unknown, options: OptionsAppel = {}, insister = false): Promise<Response> {
  const brut = body instanceof Blob
  const attempt = () => insister ? premiereReponse(demander) : demander(options.signal ?? AbortSignal.timeout(options.delai ?? (brut || body instanceof FormData ? DELAI_ENVOI : DELAI)))
  const demander = async (signal: AbortSignal) => {
    const h = await headers(body !== undefined && !brut && !(body instanceof FormData))
    const init: RequestInit = { method, credentials: 'include', headers: h, cache: options.cache, keepalive: options.keepalive, signal }
    if (brut) { h['Content-Type'] = body.type; init.body = body }
    else if (body instanceof FormData) init.body = body
    else if (body !== undefined) init.body = JSON.stringify(body)
    return fetch(base + path, init).catch((e) => {
      if (e instanceof DOMException && e.name === 'AbortError') throw e
      debug.log('error', 'réseau', `${method} ${path.split('?')[0]} ✗ ${e}`)
      if (e instanceof DOMException && e.name === 'TimeoutError') throw new ApiError(0, 'timeout', 'Le serveur ne répond pas.')
      throw e
    })
  }
  let res = await attempt()
  // Un 401 isolé peut venir d'un jeton expiré en route ou d'un cookie renouvelé : on réessaie une fois avant de conclure.
  if (res.status === 401 && !options.discret) res = await attempt()
  // 429 sur une lecture : une seule relance, après le délai du serveur (jamais pour une action de la personne, qui l'indique et la laisse réessayer)
  if (res.status === 429 && method === 'GET') {
    await new Promise((r) => setTimeout(r, Math.min(Math.max(Number(res.headers.get('Retry-After')) || 1, 1), 30) * 1000))
    res = await attempt()
  }
  debug.log(res.ok ? 'info' : 'warn', 'réseau', `${method} ${path.split('?')[0]} → ${res.status}`)
  if (!res.ok) {
    let code = 'http_' + res.status
    let msg = res.statusText
    let data: Record<string, unknown> = {}
    try {
      const e = await res.json()
      code = e.error ?? code
      msg = e.message ?? msg
      if (e && typeof e === 'object') data = e
    } catch { /* corps non JSON */ }
    debug.log('warn', 'réseau', `${method} ${path.split('?')[0]} ✗ ${code} : ${msg}`)
    if (res.status === 401 && !options.discret) onUnauthorized?.()
    if (res.status === 426 && base === API_URL) onUpgradeRequired?.(msg)
    throw new ApiError(res.status, code, msg, data)
  }
  return res
}

export async function requestAt<T>(base: string, method: string, path: string, body?: unknown, options?: OptionsAppel): Promise<T> {
  const res = await call(base, method, path, body, options, method === 'GET' && !options?.signal && !options?.delai)
  if (res.status === 204) return undefined as T
  const ct = res.headers.get('Content-Type') ?? ''
  return (ct.includes('json') ? res.json() : undefined) as Promise<T>
}

export async function fluxAt(base: string, path: string, signal: AbortSignal): Promise<ReadableStream<Uint8Array>> {
  const res = await call(base, 'GET', path, undefined, { signal })
  if (!res.body) throw new ApiError(0, 'stream', 'Flux indisponible.')
  return res.body
}

export function nomDeFichier(disposition: string | null, defaut: string): string {
  const etendu = /filename\*=UTF-8''([^;]+)/i.exec(disposition ?? '')
  if (etendu) { try { return decodeURIComponent(etendu[1]) } catch { return defaut } }
  return /filename="?([^";]+)"?/i.exec(disposition ?? '')?.[1] ?? defaut
}

export async function fichierAt(base: string, path: string, defaut: string, options?: OptionsAppel): Promise<{ blob: Blob; nom: string }> {
  const res = await call(base, 'GET', path, undefined, options)
  return { blob: await res.blob(), nom: nomDeFichier(res.headers.get('Content-Disposition'), defaut) }
}

const request = <T>(method: string, path: string, body?: unknown) => requestAt<T>(API_URL, method, path, body)

/** Envoie une image en corps brut (PUT), avec son type. */
const putImage = (path: string, img: Blob) => requestAt<void>(API_URL, 'PUT', path, img)

/** Télécharge une image avec l'authentification. */
const blobAt = async (base: string, path: string) => (await call(base, 'GET', path)).blob()
/** Télécharge une image avec l'authentification et la rend en URL locale. */
export const imageAt = async (base: string, path: string) => URL.createObjectURL(await blobAt(base, path))
const imageUrl = (path: string) => imageAt(API_URL, path)

const enc = encodeURIComponent
/** Préfixe d'API d'une conversation d'après sa clé ("c:<id>" ou "d:<id>"). */
const convPath = (key: string) => (key.startsWith('c:') ? `/channels/${key.slice(2)}` : `/dms/${key.slice(2)}`)
const get = <T>(p: string) => request<T>('GET', p)
const post = <T>(p: string, b?: unknown) => request<T>('POST', p, b ?? {})
const send = <T>(m: string, p: string, b?: unknown) => request<T>(m, p, b)

export const api = {
  me: () => get<Me>('/me'),
  acces: <T = void>(methode: string, chemin: string, corps?: unknown) => send<T>(methode, `/admin/acces${chemin}`, corps),
  adminLive: () => get<AdminLive>('/admin/live'),
  adminOverview: () => get<AdminOverview>('/admin/overview'),
  adminBadges: () => get<AdminBadge[]>('/admin/badges'),
  createBadge: (b: BadgeInput) => post<Badge>('/admin/badges', b),
  deleteBadge: (id: string) => send<void>('DELETE', `/admin/badges/${id}`),
  grantBadge: (id: string, pseudo: string) => send<void>('PUT', `/admin/badges/${id}/users/${enc(pseudo)}`),
  revokeBadge: (id: string, pseudo: string) => send<void>('DELETE', `/admin/badges/${id}/users/${enc(pseudo)}`),
  adminUsers: (q: string) => get<AdminUser[]>(`/admin/users?q=${enc(q)}`),
  suspendUser: (id: string, on: boolean) => send<void>(on ? 'PUT' : 'DELETE', `/admin/users/${id}/suspension`),
  adminDeleteServer: (id: string) => send<void>('DELETE', `/admin/servers/${id}`),
  adminStats: () => get<AdminStats>('/admin/stats'),
  adminLimits: () => get<AdminLimits>('/admin/limits'),
  setAdminLimit: (key: string, bytes: number) => send<AdminLimit>('PUT', `/admin/limits/${key}`, { bytes }),
  resetAdminLimit: (key: string) => send<AdminLimit>('DELETE', `/admin/limits/${key}`),
  adminLog: () => get<AdminLogEntry[]>('/admin/log'),
  adminErrors: () => get<AdminError[]>('/admin/errors'),
  changelog: () => get<Changelog>('/changelog'),
  changelogSeen: () => post<void>('/changelog/seen'),
  adminChangelog: () => get<ChangelogEntry[]>('/admin/changelog'),
  createChangelog: (c: ChangelogInput) => post<ChangelogEntry>('/admin/changelog', c),
  updateChangelog: (id: string, c: ChangelogInput) => send<ChangelogEntry>('PUT', `/admin/changelog/${id}`, c),
  deleteChangelog: (id: string) => send<void>('DELETE', `/admin/changelog/${id}`),
  evenements: () => requestAt<{ events: Evenement[] }>(API_URL, 'GET', '/events', undefined, { discret: true }),
  adminEvenements: () => get<EvenementAdmin[]>('/admin/events'),
  createEvenement: (e: EvenementSaisie) => post<EvenementAdmin>('/admin/events', e),
  updateEvenement: (id: string, e: EvenementSaisie) => send<EvenementAdmin>('PUT', `/admin/events/${id}`, e),
  deleteEvenement: (id: string) => send<void>('DELETE', `/admin/events/${id}`),
  botMessage: (content: string, to: string) => post<{ sent: number }>('/admin/bot/messages', { content, to }),
  adminReports: (f: Record<string, string>) => get<Report[]>(`/admin/reports?${new URLSearchParams(Object.entries(f).filter(([, v]) => v))}`),
  accessRequests: () => get<DemandeAcces[]>('/admin/acces/requests'),
  refuseAccess: (id: string) => send<void>('DELETE', `/admin/acces/requests/${enc(id)}`),
  adminReport: (id: string) => get<Report>(`/admin/reports/${id}`),
  updateReport: (id: string, r: { status: string; duplicate_of?: string; notes: string; reply?: string; message?: string }) => send<Report>('PATCH', `/admin/reports/${id}`, r),
  deleteReport: (id: string) => send<void>('DELETE', `/admin/reports/${id}`),
  sendReport: (r: ReportInput) => post<{ id: string; status: ReportStatus }>('/reports', r),
  myReports: () => get<Report[]>('/reports'),
  userBadges: (id: string) => get<Badge[]>(`/users/${id}/badges`),
  activate: (pseudo: string) => post<{ id: string; pseudo: string }>('/activate', { pseudo }),

  servers: () => get<Server[]>('/servers'),
  createServer: (name: string) => post<Server>('/servers', { name }),
  server: (id: string) => get<ServerDetail>(`/servers/${id}`),
  renameServer: (id: string, name: string) => send<void>('PATCH', `/servers/${id}`, { name }),
  deleteServer: (id: string) => send<void>('DELETE', `/servers/${id}`),
  leaveServer: (id: string) => post<void>(`/servers/${id}/leave`),
  createChannel: (sid: string, b: NewChannel) => post<Channel>(`/servers/${sid}/channels`, b),
  renameChannel: (sid: string, cid: string, name: string) => send<void>('PATCH', `/servers/${sid}/channels/${cid}`, { name }),
  reorderChannels: (sid: string, kind: ChannelKind, ids: string[]) => send<void>('PUT', `/servers/${sid}/channels/order`, { kind, ids }),
  deleteChannel: (sid: string, cid: string) => send<void>('DELETE', `/servers/${sid}/channels/${cid}`),
  serverInvites: (sid: string) => get<ServerInvite[]>(`/servers/${sid}/invites`),
  createServerInvite: (sid: string, opts: { max_uses?: number; expires_in?: number } = {}) => post<ServerInvite>(`/servers/${sid}/invites`, opts),
  revokeServerInvite: (sid: string, code: string) => send<void>('DELETE', `/servers/${sid}/invites/${enc(code)}`),
  createRole: (sid: string, r: RoleInput) => post<Role>(`/servers/${sid}/roles`, r),
  updateRole: (sid: string, rid: string, r: Partial<RoleInput>) => send<Role>('PATCH', `/servers/${sid}/roles/${rid}`, r),
  deleteRole: (sid: string, rid: string) => send<void>('DELETE', `/servers/${sid}/roles/${rid}`),
  reorderRoles: (sid: string, ids: string[]) => send<void>('PUT', `/servers/${sid}/roles-order`, { ids }),
  setMemberRole: (sid: string, uid: string, rid: string, on: boolean) => send<void>(on ? 'PUT' : 'DELETE', `/servers/${sid}/members/${uid}/roles/${rid}`),
  channelOverrides: (sid: string, cid: string) => get<Override[]>(`/servers/${sid}/channels/${cid}/overrides`),
  setOverride: (sid: string, cid: string, rid: string, allow: PermKey[], deny: PermKey[]) => send<void>('PUT', `/servers/${sid}/channels/${cid}/overrides/${rid}`, { allow, deny }),
  channelAccess: (sid: string, cid: string) => get<Acces>(`/servers/${sid}/channels/${cid}/private`),
  setChannelAccess: (sid: string, cid: string, a: Acces) => send<void>('PUT', `/servers/${sid}/channels/${cid}/private`, a),
  auditLog: (sid: string, f: { action?: string; target?: string } = {}) => get<AuditEntry[]>(`/servers/${sid}/audit-log?${new URLSearchParams(Object.entries(f).filter(([, v]) => v) as [string, string][])}`),
  kickMember: (sid: string, uid: string, reason: string) => post<void>(`/servers/${sid}/members/${uid}/kick`, { reason }),
  banMember: (sid: string, uid: string, b: { reason: string; duration: number; delete_messages: number }) => post<void>(`/servers/${sid}/members/${uid}/ban`, b),
  bans: (sid: string) => get<Ban[]>(`/servers/${sid}/bans`),
  unban: (sid: string, uid: string) => send<void>('DELETE', `/servers/${sid}/bans/${uid}`),
  timeoutMember: (sid: string, uid: string, duration: number, reason: string) => send<void>('PUT', `/servers/${sid}/members/${uid}/timeout`, { duration, reason }),
  untimeoutMember: (sid: string, uid: string) => send<void>('DELETE', `/servers/${sid}/members/${uid}/timeout`),
  warnMember: (sid: string, uid: string, reason: string) => post<void>(`/servers/${sid}/members/${uid}/warn`, { reason }),
  setNickname: (sid: string, uid: string, nickname: string) => send<void>('PUT', `/servers/${sid}/members/${uid}/nickname`, { nickname }),
  memberHistory: (sid: string, uid: string) => get<AuditEntry[]>(`/servers/${sid}/members/${uid}/history`),
  channelModeration: (sid: string, cid: string, slowmode: number, locked: boolean) => send<void>('PUT', `/servers/${sid}/channels/${cid}/moderation`, { slowmode, locked }),
  bulkDelete: (cid: string, b: { ids?: string[]; last?: number; author?: string }) => post<{ deleted: string[] }>(`/channels/${cid}/messages/bulk-delete`, b),
  voiceMove: (cid: string, uid: string, channel_id: string) => send<void>('PUT', `/voice/${cid}/participants/${uid}/move`, { channel_id }),
  voiceDisconnect: (cid: string, uid: string) => post<void>(`/voice/${cid}/participants/${uid}/disconnect`),
  transferServer: (sid: string, user_id: string) => post<void>(`/servers/${sid}/transfer`, { user_id }),
  invite: (code: string) => get<LienInvitation>(`/server-invites/${enc(code)}`),
  inviteIcon: (code: string, version: number) => `${API_URL}/server-invites/${enc(code)}/icon?v=${version}`,
  enterByInvite: (code: string) => post<{ granted: boolean }>(`/server-invites/${enc(code)}/access`),
  requestAccess: (service: string) => post<{ state: EtatDemande }>('/me/access-requests', { service }),
  joinServer: (code: string) => post<Server>(`/server-invites/${enc(code)}/join`),
  serverWatch: (sid: string, kind: SessionKind = 'watch') => get<Record<string, WatchView>>(`/servers/${sid}/${kind}`),
  musicSearch: (q: string) => get<MusicTrack[]>(`/music/search?q=${enc(q)}`),
  musicSimilar: (artist: string, title: string) => get<MusicSuggestion[]>(`/music/similar?artist=${enc(artist)}&title=${enc(title)}`),
  musicResolve: (url: string) => get<{ title: string; tracks: MusicTrack[] }>(`/music/resolve?url=${enc(url)}`),
  watch: (cid: string, kind: SessionKind = 'watch') => get<WatchView>(`/voice/${cid}/${kind}`),
  watchStart: (cid: string, video: string, queue?: string[], kind: SessionKind = 'watch') => send<void>('PUT', `/voice/${cid}/${kind}`, { video, queue }),
  draw: (cid: string) => get<DrawView>(`/voice/${cid}/draw`),
  drawJoin: (cid: string) => send<void>('PUT', `/voice/${cid}/draw`),
  drawLeave: (cid: string) => send<void>('DELETE', `/voice/${cid}/draw/me`),
  drawStop: (cid: string) => send<void>('DELETE', `/voice/${cid}/draw`),
  drawSettings: (cid: string, b: Record<string, unknown>) => send<void>('PUT', `/voice/${cid}/draw/settings`, b),
  drawStart: (cid: string) => post<void>(`/voice/${cid}/draw/start`),
  drawChoose: (cid: string, index: number) => post<void>(`/voice/${cid}/draw/choose`, { index }),
  drawGuess: (cid: string, text: string) => post<void>(`/voice/${cid}/draw/guess`, { text }),
  drawOp: (cid: string, op: DrawOp) => post<void>(`/voice/${cid}/draw/draw`, op),
  drawVote: (cid: string, kind: 'report' | 'skip' | 'kick', target?: string) => post<void>(`/voice/${cid}/draw/vote`, { kind, target }),
  watchStop: (cid: string, kind: SessionKind = 'watch') => send<void>('DELETE', `/voice/${cid}/${kind}`),
  watchAction: (cid: string, action: string, b: { position?: number; rate?: number; rev?: number; video?: string } = {}, kind: SessionKind = 'watch') => post<void>(`/voice/${cid}/${kind}/action`, { action, ...b }),
  watchRepeat: (cid: string, repeat: '' | 'one' | 'all', kind: SessionKind = 'watch') => send<void>('PUT', `/voice/${cid}/${kind}/options`, { repeat }),
  musicAuto: (cid: string, auto: boolean) => send<void>('PUT', `/voice/${cid}/music/options`, { auto }),
  watchReady: (cid: string, ready: boolean, kind: SessionKind = 'watch', wait = false) => post<void>(`/voice/${cid}/${kind}/ready`, wait ? { ready, wait } : { ready }),
  watchHostOnly: (cid: string, host_only: boolean, kind: SessionKind = 'watch') => send<void>('PUT', `/voice/${cid}/${kind}/options`, { host_only }),
  watchEnqueue: (cid: string, video: string, kind: SessionKind = 'watch') => post<void>(`/voice/${cid}/${kind}/queue`, { video }),
  watchReorder: (cid: string, ids: string[], kind: SessionKind = 'watch') => send<void>('PUT', `/voice/${cid}/${kind}/queue`, { ids }),
  videos: (cid: string) => get<VideosBoard>(`/channels/${cid}/videos`),
  videoThumb: (cid: string, mid: string) => get<{ thumb: string }>(`/channels/${cid}/videos/posts/${mid}/thumb`),
  videoWatched: (cid: string, mid: string, watched: boolean) => send<void>('PUT', `/channels/${cid}/videos/posts/${mid}/watched`, { watched }),
  videoListCreate: (cid: string, name: string, collaborative = true) => post<VideoList>(`/channels/${cid}/videos/lists`, { name, collaborative }),
  videoListRename: (cid: string, lid: string, name: string, collaborative?: boolean) => send<void>('PUT', `/channels/${cid}/videos/lists/${lid}`, { name, collaborative }),
  videoListDelete: (cid: string, lid: string) => send<void>('DELETE', `/channels/${cid}/videos/lists/${lid}`),
  videoListItems: (cid: string, lid: string, ids: string[]) => send<void>('PUT', `/channels/${cid}/videos/lists/${lid}/items`, { ids }),
  sessionCreate: (cid: string, b: { title: string; starts_at: string; voice_channel_id: string; remind_minutes: number; list_id?: string; message_ids?: string[] }) => post<WatchSession>(`/channels/${cid}/videos/sessions`, b),
  sessionDelete: (cid: string, sid: string) => send<void>('DELETE', `/channels/${cid}/videos/sessions/${sid}`),
  sessionRsvp: (cid: string, sid: string, answer: Rsvp) => send<void>('PUT', `/channels/${cid}/videos/sessions/${sid}/rsvp`, { answer }),
  watchDequeue: (cid: string, id: string, kind: SessionKind = 'watch') => send<void>('DELETE', `/voice/${cid}/${kind}/queue/${id}`),
  serverVoice: (sid: string) => get<Record<string, VoiceParticipant[]>>(`/servers/${sid}/voice`),

  channelMessages: (cid: string, before?: string, limit = 50, after?: string) =>
    get<MessagePage>(`/channels/${cid}/messages?limit=${limit}${before ? `&before=${before}` : ''}${after ? `&after=${after}` : ''}`),
  sendChannelMessage: (cid: string, content: string, fileIds: string[] = [], replyTo?: string, poll?: NewPoll, envoi?: string) =>
    post<Message>(`/channels/${cid}/messages`, { content, file_ids: fileIds, envoi_id: envoi, ...(replyTo ? { reply_to: replyTo } : {}), ...(poll ? { poll } : {}) }),
  dms: () => get<DM[]>('/dms'),
  openDM: (pseudo: string) => post<DM>('/dms', { pseudo }),
  dmMessages: (id: string, before?: string, limit = 50, after?: string) =>
    get<MessagePage>(`/dms/${id}/messages?limit=${limit}${before ? `&before=${before}` : ''}${after ? `&after=${after}` : ''}`),
  sendDMMessage: (id: string, content: string, fileIds: string[] = [], replyTo?: string, poll?: NewPoll, envoi?: string) =>
    post<Message>(`/dms/${id}/messages`, { content, file_ids: fileIds, envoi_id: envoi, ...(replyTo ? { reply_to: replyTo } : {}), ...(poll ? { poll } : {}) }),
  pins: (key: string) => get<{ messages: Message[] }>(`${convPath(key)}/pins`),
  /** Recherche de messages ; `scope` : un seul de server_id, channel_id, dm_id (rien : partout). */
  search: (q: string, scope: { server_id?: string; channel_id?: string; dm_id?: string }, sort: 'relevance' | 'date', offset: number) =>
    get<MessagePage>(`/search?${new URLSearchParams({ q, sort, offset: String(offset), ...scope })}`),
  reads: (key: string) => get<Read[]>(`${convPath(key)}/reads`),
  typing: (key: string) => post<void>(`${convPath(key)}/typing`),
  vote: (id: string, optionId: string) => send<void>('PUT', `/messages/${id}/vote`, { option_id: optionId }),
  pollVotes: (id: string) => get<Record<string, Person[]>>(`/messages/${id}/poll/votes`),
  closePoll: (id: string) => send<void>('POST', `/messages/${id}/poll/close`),
  unvote: (id: string, optionId: string) => send<void>('DELETE', `/messages/${id}/vote`, { option_id: optionId }),
  pin: (id: string) => send<void>('PUT', `/messages/${id}/pin`),
  unpin: (id: string) => send<void>('DELETE', `/messages/${id}/pin`),
  emojis: () => get<CustomEmoji[]>('/emojis'),
  createEmoji: (serverId: string, name: string, img: Blob) => send<void>('POST', `/servers/${serverId}/emojis?name=${enc(name)}`, img),
  renameEmoji: (serverId: string, id: string, name: string) => send<void>('PATCH', `/servers/${serverId}/emojis/${id}`, { name }),
  deleteEmoji: (serverId: string, id: string) => send<void>('DELETE', `/servers/${serverId}/emojis/${id}`),
  emojiBlobUrl: (id: string) => imageUrl(`/emojis/${id}/image`),
  sounds: () => get<SoundboardSound[]>('/sounds'),
  createSound: (serverId: string, name: string, audio: Blob) => send<SoundboardSound>('POST', `/servers/${serverId}/sounds?name=${enc(name)}`, audio),
  renameSound: (serverId: string, id: string, name: string) => send<void>('PATCH', `/servers/${serverId}/sounds/${id}`, { name }),
  deleteSound: (serverId: string, id: string) => send<void>('DELETE', `/servers/${serverId}/sounds/${id}`),
  soundBlobUrl: (id: string) => imageUrl(`/sounds/${id}/audio`),
  playSound: (cid: string, id: string) => send<void>('POST', `/voice/${cid}/sounds/${id}`),
  gifSearch: (q: string, offset = 0) => get<GifResult[]>(q ? `/gifs/search?q=${enc(q)}&offset=${offset}` : `/gifs/trending?offset=${offset}`),
  gifImport: (url: string) => post<Attachment>('/gifs/import', { url }),
  editMessage: (id: string, content: string, fileIds?: string[]) => send<Message>('PATCH', `/messages/${id}`, { content, file_ids: fileIds }),
  deleteMessage: (id: string) => send<void>('DELETE', `/messages/${id}`),
  react: (id: string, emoji: string) => send<void>('PUT', `/messages/${id}/reactions/${enc(emoji)}`),
  unreact: (id: string, emoji: string) => send<void>('DELETE', `/messages/${id}/reactions/${enc(emoji)}`),

  unread: () => get<{ channels: string[]; dms: string[]; counts: Record<string, number>; last_read?: Record<string, string> }>('/unread'),
  markRead: (key: string, dernier?: string) => requestAt<void>(API_URL, 'POST', `${convPath(key)}/read`, dernier ? { last_id: dernier } : {}, { keepalive: true }),

  notifications: () => get<Mention[]>('/notifications'),
  readNotifications: (messageIds: string[] = []) => requestAt<void>(API_URL, 'POST', '/notifications/read', { message_ids: messageIds }, { keepalive: true }),

  /** Envoie un fichier en attente d'un message ; `voice` pour un message vocal (durée en ms, forme d'onde). */
  upload: (file: Blob, name: string, voice?: { duration: number; waveform: number[] }) => {
    const fd = new FormData()
    if (voice) {
      fd.append('kind', 'voice')
      fd.append('duration_ms', String(voice.duration))
      fd.append('waveform', voice.waveform.join(','))
    }
    fd.append('file', file, name)
    return request<Attachment>('POST', '/files', fd)
  },
  /** Transcription d'un message vocal : calculée par le serveur (une fois, pour tous). */
  transcribe: (id: string) => post<{ transcript: string; transcript_auto: boolean }>(`/files/${id}/transcript`),
  /** Auteur seul : corrige la transcription, ou la retire (texte vide). */
  setTranscript: (id: string, text: string) => send<{ transcript: string; transcript_auto: boolean }>('PUT', `/files/${id}/transcript`, { text }),
  /**
   * Envoie une vidéo MP4 (replay) avec sa miniature JPEG ; XMLHttpRequest pour suivre la progression de l'envoi.
   * `signal` l'annule. Les erreurs réseau ont le statut 0 (voir `isTransient`).
   */
  uploadVideo: async (file: Blob, name: string, thumb: Blob | null, onProgress: (sent: number, total: number) => void, signal?: AbortSignal) => {
    const fd = new FormData()
    fd.append('kind', 'video')
    if (thumb) fd.append('thumb', thumb, 'thumb.jpg')
    fd.append('file', file, name)
    const h = await headers(false)
    return new Promise<Attachment>((resolve, reject) => {
      const x = new XMLHttpRequest()
      x.open('POST', `${API_URL}/files`)
      x.withCredentials = true
      for (const [k, v] of Object.entries(h)) x.setRequestHeader(k, v)
      x.upload.onprogress = (e) => e.lengthComputable && onProgress(e.loaded, e.total)
      x.onload = () => {
        let body: { error?: string; message?: string } = {}
        try { body = JSON.parse(x.responseText) } catch { /* corps non JSON */ }
        if (x.status === 201) resolve(body as unknown as Attachment)
        else {
          if (x.status === 401) onUnauthorized?.()
          reject(new ApiError(x.status, body.error ?? 'http_' + x.status, body.message ?? x.statusText))
        }
      }
      x.onerror = x.ontimeout = () => reject(new ApiError(0, 'network', 'Connexion au serveur impossible.'))
      x.onabort = () => reject(new DOMException('annulé', 'AbortError'))
      signal?.addEventListener('abort', () => x.abort(), { once: true })
      if (signal?.aborted) return x.abort()
      x.send(fd)
    })
  },
  /** Jeton d'un lien signé d'une heure : <video> et <img> n'envoient pas l'en-tête Bearer (`?t=` sur `fileUrl` et `thumbUrl`). */
  fileToken: async (id: string) => (await post<{ token: string }>(`/files/${id}/link`)).token,
  thumbUrl: (id: string) => `${API_URL}/files/${id}/thumb`,
  fileUrl: (id: string) => `${API_URL}/files/${id}`,
  fileDownloadUrl: async (id: string) => (usesBearer() ? `${API_URL}/files/${id}?t=${(await post<{ token: string }>(`/files/${id}/link`)).token}&download=1` : `${API_URL}/files/${id}?download=1`),
  /** Télécharge un fichier avec l'authentification courante et renvoie une URL locale (mode Bearer). */
  fileBlobUrl: async (id: string) => {
    const res = await fetch(`${API_URL}/files/${id}`, { credentials: 'include', headers: await headers(false) })
    if (!res.ok) throw new ApiError(res.status, 'http_' + res.status, res.statusText)
    return URL.createObjectURL(await res.blob())
  },
  statuses: () => get<Record<string, Status>>('/statuses'),
  setActivity: (name: string) => send<void>('PUT', '/me/activity', { name }),
  banners: () => get<Record<string, string>>('/banners'),
  setBanner: (color: string) => send<void>('PUT', '/me/banner', { color }),
  setStatus: (status: Status) => send<void>('PUT', '/me/status', { status }),
  notifySettings: () => get<NotifySettings>('/me/notify-settings'),
  setNotifySettings: (s: NotifySettings) => send<void>('PUT', '/me/notify-settings', s),
  avatars: () => get<Record<string, number>>('/avatars'),
  deleteAvatar: () => send<void>('DELETE', '/me/avatar'),
  setAvatar: (img: Blob) => putImage('/me/avatar', img),
  cameraBackground: () => blobAt(API_URL, '/me/camera-background'),
  deleteCameraBackground: () => send<void>('DELETE', '/me/camera-background'),
  setCameraBackground: (img: Blob) => putImage('/me/camera-background', img),
  serverAvatars: (sid: string) => get<Record<string, number>>(`/servers/${sid}/avatars`),
  deleteServerAvatar: (sid: string) => send<void>('DELETE', `/servers/${sid}/me/avatar`),
  setServerAvatar: (sid: string, img: Blob) => putImage(`/servers/${sid}/me/avatar`, img),
  deleteServerIcon: (sid: string) => send<void>('DELETE', `/servers/${sid}/icon`),
  setServerIcon: (sid: string, img: Blob) => putImage(`/servers/${sid}/icon`, img),
  serverIconBlobUrl: (sid: string, version: number) => imageUrl(`/servers/${sid}/icon?v=${version}`),
  updateBadge: (id: string, b: BadgeInput) => send<Badge>('PUT', `/admin/badges/${id}`, b),
  setBadgeIcon: (id: string, img: Blob) => putImage(`/admin/badges/${id}/icon`, img),
  deleteBadgeIcon: (id: string) => send<void>('DELETE', `/admin/badges/${id}/icon`),
  badgeIconBlobUrl: (id: string, version: number) => imageUrl(`/badges/${id}/icon?v=${version}`),
  grantBadges: (id: string, pseudos: string[]) => post<{ granted: number; missing: string[] }>(`/admin/badges/${id}/users`, { pseudos }),
  voiceStats: (sid: string) => get<Record<string, number>>(`/servers/${sid}/voice/stats`),
  avatarBlob: (userId: string, version: number, serverId = '') => blobAt(API_URL, `${serverId ? `/servers/${serverId}` : ''}/users/${userId}/avatar?v=${version}`),
  pushKey: () => get<{ public_key: string }>('/push/key'),
  pushTest: () => send<void>('POST', '/push/test'),
  pushSubscribe: (sub: PushSubscriptionJSON) => send<void>('PUT', '/push/subscription', sub),
  fcmSubscribe: (token: string) => send<void>('PUT', '/push/fcm', { token }),
  fcmUnsubscribe: (token: string) => send<void>('DELETE', '/push/fcm', { token }),
  pushUnsubscribe: (endpoint: string) => send<void>('DELETE', '/push/subscription', { endpoint }),
  linkPreview: (url: string, message?: string) => get<LinkPreview>(`/link-preview?url=${enc(url)}${message ? `&message=${enc(message)}` : ''}`),

  wsTicket: () => post<{ ticket: string }>('/ws-ticket'),
  voiceToken: (cid: string) => post<VoiceToken>(`/voice/${cid}/token`),
  /** Jeton du participant `<userId>#screen` qui publie le partage d'écran natif (EST-18). */
  voiceScreenToken: (cid: string) => post<{ url: string; token: string; room: string }>(`/voice/${cid}/token?screen=1`),
  voiceScreenPreview: (cid: string, image: Blob) => putImage(`/voice/${cid}/screen-preview`, image),
  voiceScreenPreviewClear: (cid: string) => send<void>('DELETE', `/voice/${cid}/screen-preview`),
  voiceScreenPreviewUrl: (cid: string, uid: string) => imageUrl(`/voice/${cid}/screen-preview/${enc(uid)}`),
  /** Coupe ou rétablit le micro et/ou le son d'un participant pour tout le salon (créateur seulement, EST-102). */
  voiceModerate: (cid: string, uid: string, mod: { mic_off: boolean; sound_off: boolean }) => request<void>('PUT', `/voice/${cid}/participants/${uid}/mod`, mod),

}

const eget = <T>(p: string) => requestAt<T>(ENTRACTE_URL, 'GET', p)
const esend = <T>(m: string, p: string, b?: unknown) => requestAt<T>(ENTRACTE_URL, m, p, b)
/** Saison d'une série d'Entracte vue comme un élément de la bibliothèque : `<id de la série>~<numéro>`. */
const SEP = '~'
const width = (w: number) => (w <= 342 ? 342 : w <= 500 ? 500 : 1280)
type SaisonEntracte = { number: number; title: string; episode_count: number; available_count: number; available: boolean; poster: boolean }
const normalise = (i: FilmItem): FilmItem => ({ ...i, duration: i.duration ?? 0, genres: i.genres ?? [] })
const liste = async (p: Promise<{ items: FilmItem[]; total?: number }>) => {
  const r = await p
  return { ...r, items: r.items.map(normalise), total: r.total ?? r.items.length }
}

let positionEnvoyee: Promise<void> = Promise.resolve()

/** Bibliothèque de l'onglet films et du salon cinéma, servie par l'API d'Entracte. */
export const filmsApi = {
  library: (f: Record<string, string>) => liste(eget(`/library?${new URLSearchParams(f)}`)),
  genres: () => eget<{ genres: string[] }>('/genres'),
  resume: async () => { await positionEnvoyee; return liste(eget('/continue')) },
  seen: async (start = 0) => { await positionEnvoyee; return liste(eget(`/history?start=${start}&limit=100`)) },
  markSeen: (id: string, seen: boolean) => {
    const [titre, saison] = id.split(SEP)
    return esend<void>('PUT', `/titles/${enc(titre)}${saison === undefined ? '' : `/seasons/${enc(saison)}`}/seen`, { seen })
  },
  removeResume: (id: string) => esend<void>('DELETE', `/titles/${enc(id)}/continue`),
  removeHistory: (titles: string[]) => esend<void>('DELETE', '/history', { titles }),
  item: async (id: string) => normalise(await eget<FilmDetail>(`/titles/${enc(id)}`)) as FilmDetail,
  seasons: async (id: string) => {
    const r = await eget<{ items: SaisonEntracte[] }>(`/titles/${enc(id)}/seasons`)
    return {
      items: r.items.map((s) => ({
        id: `${id}${SEP}${s.number}`, kind: 'season' as const, title: s.title, year: null, overview: null, duration: 0, genres: [],
        season: s.number, episode: null, series_id: id, series_title: null, poster: s.poster, backdrop: false, progress: null, available: s.available,
      })),
    }
  },
  episodes: (sid: string) => {
    const [id, n] = sid.split(SEP)
    return liste(eget(`/titles/${enc(id)}/seasons/${enc(n ?? '')}/episodes`))
  },
  image: async (id: string, type: 'poster' | 'fond', w: number) => URL.createObjectURL(await filmsApi.imageBlob(id, type, w)),
  imageBlob: (id: string, type: 'poster' | 'fond', w: number) => {
    const [titre, saison] = id.split(SEP)
    if (saison !== undefined) return blobAt(ENTRACTE_URL, `/titles/${enc(titre)}/seasons/${enc(saison)}/image`)
    return blobAt(ENTRACTE_URL, `/titles/${enc(id)}/image?type=${type === 'fond' ? 'backdrop' : 'poster'}&w=${width(w)}`)
  },
  progress: (id: string, position: number, duration: number) => {
    const envoi = esend<void>('PUT', `/titles/${enc(id)}/progress`, { position, duration })
    positionEnvoyee = envoi.catch(() => {})
    return envoi
  },
  outroSkipped: (id: string) => esend<void>('POST', `/titles/${enc(id)}/outro-skipped`),
  badges: () => eget<{ items: FilmBadge[] }>('/badges'),
  playback: (id: string, b: PlaybackRequest) => esend<FilmPlayback>('POST', `/titles/${enc(id)}/playback`, {
    audio: b.audio, quality: b.quality ?? 'original', start: b.start ?? 0, support: b.direct && b.support ? b.support : { containers: [], video: [], audio: [] },
  }),
  close: (stream: string) => esend<void>('DELETE', `/streams/${enc(stream)}`),
  closeOnExit: (stream: string) => { void fetch(`${ENTRACTE_URL}/streams/${enc(stream)}`, { method: 'DELETE', credentials: 'include', keepalive: true }).catch(() => {}) },
  rejects: () => eget<{ items: FilmReject[] }>('/admin/rejected'),
  base: ENTRACTE_URL,
}

export const entracteOn = () => !!ENTRACTE_URL

export const entracteApi = {
  me: () => eget<EntracteMe>('/me'),
  search: (q: string) => eget<{ items: SearchResult[]; tmdb_error: boolean }>(`/search?q=${enc(q)}`),
  discover: (f: Record<string, string>) => eget<{ items: SearchResult[]; more: boolean; genres: string[] }>(`/discover?${new URLSearchParams(f)}`),
  series: (tmdbId: number) => eget<RequestableSeries>(`/search/series/${tmdbId}`),
  poster: (url: string) => imageAt(ENTRACTE_URL, url),
  request: (b: { kind: RequestKind; tmdb_id: number; seasons?: number[] }) => esend<EntracteRequest>('POST', '/requests', b),
  mine: () => eget<{ items: EntracteRequest[] }>('/requests/mine'),
  adminRequests: (f: Record<string, string>) => eget<{ items: EntracteRequest[] }>(`/admin/requests?${new URLSearchParams(Object.entries(f).filter(([, v]) => v))}`),
  sendOptions: (kind: RequestKind) => eget<SendOptions>(`/admin/requests/options?kind=${kind}`),
  accept: (id: string, choice?: Partial<SendChoice>) => esend<EntracteRequest>('POST', `/admin/requests/${enc(id)}/accept`, choice),
  refuse: (id: string, reason: string) => esend<EntracteRequest>('POST', `/admin/requests/${enc(id)}/refuse`, { reason }),
  status: () => eget<EntracteStatus>('/admin/status'),
  sync: () => esend<void>('POST', '/admin/sync'),
  activityTasks: () => eget<ActivityTasks>('/admin/activity/tasks'),
  activityStopTranscode: (id: number) => esend<void>('DELETE', `/admin/activity/transcodes/${id}`),
  activityHistory: (user = '') => eget<{ items: ActivityHistoryItem[] }>(`/admin/activity/history?${new URLSearchParams(user ? { user } : {})}`),
  activityUsers: () => eget<ActivityUsers>('/admin/activity/users'),
  activitySystem: () => eget<ActivitySystem>('/admin/activity/system'),
  intros: () => eget<IntroAdmin>('/admin/intros'),
  introMode: (mode: IntroMode) => esend<{ mode: IntroMode }>('PUT', '/admin/intros/mode', { mode }),
  introDetail: (id: string) => eget<IntroDetail>(`/admin/intros/titles/${enc(id)}`),
  introAnalyze: (id: string, season?: number) => esend<{ queued: number }>('POST', `/admin/intros/titles/${enc(id)}/analyze`, season == null ? {} : { season }),
  introClear: (id: string) => esend<void>('DELETE', `/admin/intros/titles/${enc(id)}`),
  arrTitles: () => eget<{ items: ArrTitle[]; errors: ArrError[]; services: Record<ArrService, boolean> }>('/admin/arr/titles'),
  arrAdd: (service: ArrService, b: { tmdb_id: number; folder?: string; profile?: number; tags?: number[]; seasons?: number[]; search?: boolean }) => esend<{ folder_kept: boolean }>('POST', `/admin/arr/${service}/titles`, b),
  arrSheet: (service: ArrService, id: number) => eget<ArrSheet>(`/admin/arr/${service}/titles/${id}`),
  arrUpdate: (service: ArrService, id: number, b: { monitored?: boolean; profile?: number; monitor_new?: boolean; seasons?: { number: number; monitored: boolean }[] }) => esend<ArrSheet>('PUT', `/admin/arr/${service}/titles/${id}`, b),
  arrDelete: (service: ArrService, id: number, o: { files: boolean; exclude: boolean; reason: string }) => esend<void>('DELETE', `/admin/arr/${service}/titles/${id}?${new URLSearchParams({ files: String(o.files), exclude: String(o.exclude), reason: o.reason })}`),
  arrMonitorEpisodes: (episodes: number[], monitored: boolean) => esend<void>('PUT', '/admin/arr/sonarr/episodes/monitor', { episodes, monitored }),
  arrSearch: (service: ArrService, b: { title?: number; season?: number; episodes?: number[]; missing?: boolean }) => esend<void>('POST', `/admin/arr/${service}/search`, b),
  arrReleases: (t: ReleaseTarget) => requestAt<{ items: ArrRelease[] }>(ENTRACTE_URL, 'GET', `/admin/arr/${t.service}/releases?${releaseQuery(t)}`, undefined, { delai: DELAI_RECHERCHE }),
  arrGrab: (service: ArrService, r: Pick<ArrRelease, 'guid' | 'indexer_id'>) => requestAt<void>(ENTRACTE_URL, 'POST', `/admin/arr/${service}/releases`, { guid: r.guid, indexer_id: r.indexer_id }, { delai: DELAI_RECHERCHE }),
  arrQueue: () => eget<{ items: ArrQueueItem[]; errors: ArrError[] }>('/admin/arr/queue'),
  arrRemove: (service: ArrService, id: number, o: { blocklist: boolean; search: boolean }) => esend<void>('DELETE', `/admin/arr/${service}/queue/${id}?blocklist=${o.blocklist}&search=${o.search}`),
  arrImportable: (service: ArrService, id: number) => eget<{ items: ArrImportFile[] }>(`/admin/arr/${service}/queue/${id}/import`),
  arrImport: (service: ArrService, id: number, files: string[]) => esend<{ files: number }>('POST', `/admin/arr/${service}/queue/${id}/import`, { files }),
  arrMissing: () => eget<{ items: ArrMissing[]; totals: Partial<Record<ArrService, number>>; errors: ArrError[] }>('/admin/arr/missing'),
  arrHistory: (f: { service?: ArrService; title?: number } = {}) => eget<{ items: ArrHistory[]; errors: ArrError[] }>(`/admin/arr/history?${new URLSearchParams(Object.entries(f).map(([k, v]) => [k, String(v)]))}`),
  arrBlocklist: () => eget<{ items: ArrBlocked[]; errors: ArrError[] }>('/admin/arr/blocklist'),
  arrUnblock: (service: ArrService, id: number) => esend<void>('DELETE', `/admin/arr/${service}/blocklist/${id}`),
  pushKey: () => eget<{ key: string }>('/push/key'),
  pushSubscribe: (sub: PushSubscriptionJSON) => esend<void>('PUT', '/push/subscription', sub),
  pushUnsubscribe: (endpoint: string) => esend<void>('DELETE', '/push/subscription', { endpoint }),
  fcmSubscribe: (token: string) => esend<void>('PUT', '/push/fcm', { token }),
  notifications: (after: number) => eget<{ items: EntracteNotification[]; last_id: number }>(`/notifications?after=${after}`),
}
