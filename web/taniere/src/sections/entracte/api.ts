import type { EntracteRequest, RequestKind, RequestableSeries, SearchResult } from '$apps/entracte/entracte'
import { imageAt, requestAt } from '../../lib/api'
import type { ActivityHistoryItem, ActivitySystem, ActivityTasks, ActivityUsers } from './activite'
import { releaseQuery, type ArrBlocked, type ArrError, type ArrHistory, type ArrImportFile, type ArrMissing, type ArrQueueItem, type ArrRelease, type ArrService, type ArrSheet, type ArrTitle, type ReleaseTarget } from './arr'
import type { EntracteStatus, FilmReject, IntroAdmin, IntroDetail, IntroMode, SendChoice, SendOptions } from './entracte'

const ENTRACTE = '/api/entracte/admin'
const DELAI_RECHERCHE = 180_000

const enc = encodeURIComponent
const lire = <T>(p: string) => requestAt<T>(ENTRACTE, 'GET', p)
const envoyer = <T>(m: string, p: string, b?: unknown) => requestAt<T>(ENTRACTE, m, p, b)

export const entracteApi = {
  search: (q: string) => lire<{ items: SearchResult[]; tmdb_error: boolean }>(`/search?q=${enc(q)}`),
  series: (tmdbId: number) => lire<RequestableSeries>(`/search/series/${tmdbId}`),
  poster: (url: string) => imageAt(ENTRACTE, url),
  rejects: () => lire<{ items: FilmReject[] }>('/rejected'),
  adminRequests: (f: Record<string, string>) => lire<{ items: EntracteRequest[] }>(`/requests?${new URLSearchParams(Object.entries(f).filter(([, v]) => v))}`),
  sendOptions: (kind: RequestKind) => lire<SendOptions>(`/requests/options?kind=${kind}`),
  accept: (id: string, choice?: Partial<SendChoice>) => envoyer<EntracteRequest>('POST', `/requests/${enc(id)}/accept`, choice),
  refuse: (id: string, reason: string) => envoyer<EntracteRequest>('POST', `/requests/${enc(id)}/refuse`, { reason }),
  status: () => lire<EntracteStatus>('/status'),
  sync: () => envoyer<void>('POST', '/sync'),
  activityTasks: () => lire<ActivityTasks>('/activity/tasks'),
  activityStopTranscode: (id: number) => envoyer<void>('DELETE', `/activity/transcodes/${id}`),
  activityHistory: (user = '') => lire<{ items: ActivityHistoryItem[] }>(`/activity/history?${new URLSearchParams(user ? { user } : {})}`),
  activityUsers: () => lire<ActivityUsers>('/activity/users'),
  activitySystem: () => lire<ActivitySystem>('/activity/system'),
  intros: () => lire<IntroAdmin>('/intros'),
  introMode: (mode: IntroMode) => envoyer<{ mode: IntroMode }>('PUT', '/intros/mode', { mode }),
  introDetail: (id: string) => lire<IntroDetail>(`/intros/titles/${enc(id)}`),
  introAnalyze: (id: string, season?: number) => envoyer<{ queued: number }>('POST', `/intros/titles/${enc(id)}/analyze`, season == null ? {} : { season }),
  introClear: (id: string) => envoyer<void>('DELETE', `/intros/titles/${enc(id)}`),
  arrTitles: () => lire<{ items: ArrTitle[]; errors: ArrError[]; services: Record<ArrService, boolean> }>('/arr/titles'),
  arrAdd: (service: ArrService, b: { tmdb_id: number; folder?: string; profile?: number; tags?: number[]; seasons?: number[]; search?: boolean }) => envoyer<{ folder_kept: boolean }>('POST', `/arr/${service}/titles`, b),
  arrSheet: (service: ArrService, id: number) => lire<ArrSheet>(`/arr/${service}/titles/${id}`),
  arrUpdate: (service: ArrService, id: number, b: { monitored?: boolean; profile?: number; monitor_new?: boolean; seasons?: { number: number; monitored: boolean }[] }) => envoyer<ArrSheet>('PUT', `/arr/${service}/titles/${id}`, b),
  arrDelete: (service: ArrService, id: number, o: { files: boolean; exclude: boolean; reason: string }) => envoyer<void>('DELETE', `/arr/${service}/titles/${id}?${new URLSearchParams({ files: String(o.files), exclude: String(o.exclude), reason: o.reason })}`),
  arrMonitorEpisodes: (episodes: number[], monitored: boolean) => envoyer<void>('PUT', '/arr/sonarr/episodes/monitor', { episodes, monitored }),
  arrSearch: (service: ArrService, b: { title?: number; season?: number; episodes?: number[]; missing?: boolean }) => envoyer<void>('POST', `/arr/${service}/search`, b),
  arrReleases: (t: ReleaseTarget) => requestAt<{ items: ArrRelease[] }>(ENTRACTE, 'GET', `/arr/${t.service}/releases?${releaseQuery(t)}`, undefined, { delai: DELAI_RECHERCHE }),
  arrGrab: (service: ArrService, r: Pick<ArrRelease, 'guid' | 'indexer_id'>) => requestAt<void>(ENTRACTE, 'POST', `/arr/${service}/releases`, { guid: r.guid, indexer_id: r.indexer_id }, { delai: DELAI_RECHERCHE }),
  arrQueue: () => lire<{ items: ArrQueueItem[]; errors: ArrError[] }>('/arr/queue'),
  arrRemove: (service: ArrService, id: number, o: { blocklist: boolean; search: boolean }) => envoyer<void>('DELETE', `/arr/${service}/queue/${id}?blocklist=${o.blocklist}&search=${o.search}`),
  arrImportable: (service: ArrService, id: number) => lire<{ items: ArrImportFile[] }>(`/arr/${service}/queue/${id}/import`),
  arrImport: (service: ArrService, id: number, files: string[]) => envoyer<{ files: number }>('POST', `/arr/${service}/queue/${id}/import`, { files }),
  arrMissing: () => lire<{ items: ArrMissing[]; totals: Partial<Record<ArrService, number>>; errors: ArrError[] }>('/arr/missing'),
  arrHistory: (f: { service?: ArrService; title?: number } = {}) => lire<{ items: ArrHistory[]; errors: ArrError[] }>(`/arr/history?${new URLSearchParams(Object.entries(f).map(([k, v]) => [k, String(v)]))}`),
  arrBlocklist: () => lire<{ items: ArrBlocked[]; errors: ArrError[] }>('/arr/blocklist'),
  arrUnblock: (service: ArrService, id: number) => envoyer<void>('DELETE', `/arr/${service}/blocklist/${id}`),
}
