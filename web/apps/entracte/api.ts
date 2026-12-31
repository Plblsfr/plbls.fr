import { call, requestAt } from '../../socle/http'
import { ENTRACTE_URL, lectureApi, normaliser, positionEnregistree } from '../../socle/lecture/api'
import type { FilmBadge } from './badges'
import type { EntracteMe, EntracteNotification, EntracteRequest, RequestKind, RequestableSeries, SearchResult } from './entracte'
import type { FilmItem } from './films'

export const entracteOn = () => !!ENTRACTE_URL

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
}

export const entracteApi = {
  me: () => eget<EntracteMe>('/me'),
  search: (q: string) => eget<{ items: SearchResult[]; tmdb_error: boolean }>(`/search?q=${enc(q)}`),
  discover: (f: Record<string, string>) => eget<{ items: SearchResult[]; more: boolean; genres: string[] }>(`/discover?${new URLSearchParams(f)}`),
  series: (tmdbId: number) => eget<RequestableSeries>(`/search/series/${tmdbId}`),
  poster: (url: string) => imageAt(ENTRACTE_URL, url),
  request: (b: { kind: RequestKind; tmdb_id: number; seasons?: number[] }) => esend<EntracteRequest>('POST', '/requests', b),
  mine: () => eget<{ items: EntracteRequest[] }>('/requests/mine'),
  pushKey: () => eget<{ key: string }>('/push/key'),
  pushSubscribe: (sub: PushSubscriptionJSON) => esend<void>('PUT', '/push/subscription', sub),
  pushUnsubscribe: (endpoint: string) => esend<void>('DELETE', '/push/subscription', { endpoint }),
  fcmSubscribe: (token: string) => esend<void>('PUT', '/push/fcm', { token }),
  notifications: (after: number) => eget<{ items: EntracteNotification[]; last_id: number }>(`/notifications?after=${after}`),
}
