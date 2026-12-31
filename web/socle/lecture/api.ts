import { config } from '../lib/config'
import { platform } from '../lib/platform'
import { ApiError, isoler, requestAt } from '../http'
import type { FilmDetail, FilmItem, FilmPlayback, PlaybackRequest } from './films'
import { duCompte, lireServeur, serveurLibre } from './serveur'

export const ENTRACTE_URL = serveurLibre ? (lireServeur()?.url ?? '') : config.entracteUrl

if (serveurLibre && !duCompte(ENTRACTE_URL)) isoler(ENTRACTE_URL, async () => {
  if (!ENTRACTE_URL) throw new ApiError(0, 'sans_serveur', 'Choisis d’abord ton serveur dans Entracte.')
  return platform.lecteur!.jeton()
})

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
  closeOnExit: (stream: string) => { void fetch(`${ENTRACTE_URL}/streams/${enc(stream)}`, { method: 'DELETE', credentials: duCompte(ENTRACTE_URL) || !serveurLibre ? 'include' : 'omit', keepalive: true }).catch(() => {}) },
  base: ENTRACTE_URL,
}
