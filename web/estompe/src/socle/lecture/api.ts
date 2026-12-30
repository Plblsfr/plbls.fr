import { config } from '../../lib/config'
import { requestAt } from '../http'
import type { FilmDetail, FilmItem, FilmPlayback, PlaybackRequest } from './films'

export const ENTRACTE_URL = config.entracteUrl

const enc = encodeURIComponent
const send = <T>(m: string, p: string, b?: unknown) => requestAt<T>(ENTRACTE_URL, m, p, b)
let positionEnvoyee: Promise<void> = Promise.resolve()

export const positionEnregistree = () => positionEnvoyee
export const normaliser = <T extends FilmItem>(i: T): T => ({ ...i, duration: i.duration ?? 0, genres: i.genres ?? [] })

export const lectureApi = {
  item: async (id: string) => normaliser(await requestAt<FilmDetail>(ENTRACTE_URL, 'GET', `/titles/${enc(id)}`)),
  progress: (id: string, position: number, duration: number) => {
    const envoi = send<void>('PUT', `/titles/${enc(id)}/progress`, { position, duration })
    positionEnvoyee = envoi.catch(() => {})
    return envoi
  },
  outroSkipped: (id: string) => send<void>('POST', `/titles/${enc(id)}/outro-skipped`),
  playback: (id: string, b: PlaybackRequest) => send<FilmPlayback>('POST', `/titles/${enc(id)}/playback`, {
    audio: b.audio, quality: b.quality ?? 'original', start: b.start ?? 0, support: b.direct && b.support ? b.support : { containers: [], video: [], audio: [] },
  }),
  close: (stream: string) => send<void>('DELETE', `/streams/${enc(stream)}`),
  closeOnExit: (stream: string) => { void fetch(`${ENTRACTE_URL}/streams/${enc(stream)}`, { method: 'DELETE', credentials: 'include', keepalive: true }).catch(() => {}) },
  base: ENTRACTE_URL,
}
