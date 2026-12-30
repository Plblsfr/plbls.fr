import { call, requestAt } from '../../socle/http'
import { ENTRACTE_URL, lectureApi, normaliser, positionEnregistree } from '../../socle/lecture/api'
import type { ActivityHistoryItem, ActivitySystem, ActivityTasks, ActivityUsers } from './activite'
import { releaseQuery, type ArrBlocked, type ArrError, type ArrHistory, type ArrImportFile, type ArrMissing, type ArrQueueItem, type ArrRelease, type ArrService, type ArrSheet, type ArrTitle, type ReleaseTarget } from './arr'
import type { FilmBadge } from './badges'
import type { EntracteMe, EntracteNotification, EntracteRequest, EntracteStatus, IntroAdmin, IntroDetail, IntroMode, RequestKind, RequestableSeries, SearchResult, SendChoice, SendOptions } from './entracte'
import type { FilmItem, FilmReject } from './films'

export const entracteOn = () => !!ENTRACTE_URL

const DELAI_RECHERCHE = 180_000

const enc = encodeURIComponent
const blobAt = async (base: string, path: string) => (await call(base, 'GET', path)).blob()
const imageAt = async (base: string, path: string) => URL.createObjectURL(await blobAt(base, path))
const eget = <T>(p: string) => requestAt<T>(ENTRACTE_URL, 'GET', p)
const esend = <T>(m: string, p: string, b?: unknown) => requestAt<T>(ENTRACTE_URL, m, p, b)
/** Saison d'une série d'Entracte vue comme un élément de la bibliothèque : `<id de la série>~<numéro>`. */
const SEP = '~'
const width = (w: number) => (w <= 342 ? 342 : w <= 500 ? 500 : 1280)
type SaisonEntracte = { number: number; title: string; episode_count: number; available_count: number; available: boolean; poster: boolean }
const liste = async (p: Promise<{ items: FilmItem[]; total?: number }>) => {
  const r = await p
  return { ...r, items: r.items.map(normaliser), total: r.total ?? r.items.length }
}

export const filmsApi = {
  ...lectureApi,
  library: (f: Record<string, string>) => liste(eget(`/library?${new URLSearchParams(f)}`)),
  genres: () => eget<{ genres: string[] }>('/genres'),
  resume: async () => { await positionEnregistree(); return liste(eget('/continue')) },
  seen: async (start = 0) => { await positionEnregistree(); return liste(eget(`/history?start=${start}&limit=100`)) },
  markSeen: (id: string, seen: boolean) => {
    const [titre, saison] = id.split(SEP)
    return esend<void>('PUT', `/titles/${enc(titre)}${saison === undefined ? '' : `/seasons/${enc(saison)}`}/seen`, { seen })
  },
  removeResume: (id: string) => esend<void>('DELETE', `/titles/${enc(id)}/continue`),
  removeHistory: (titles: string[]) => esend<void>('DELETE', '/history', { titles }),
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
  badges: () => eget<{ items: FilmBadge[] }>('/badges'),
  rejects: () => eget<{ items: FilmReject[] }>('/admin/rejected'),
}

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
