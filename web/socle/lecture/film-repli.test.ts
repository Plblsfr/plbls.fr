import { afterEach, beforeEach, describe, expect, it, type Mock, vi } from 'vitest'
import { ApiError } from '../http'
import { lectureApi } from './api'
import { platform as installee } from '@platform'
import { castRefusal, RETRY_DELAYS, refusedCodecs, type CastDriver, type CastState, type CastStatus, type FilmDetail, type FilmPlayback } from './films'
import { providers, type PState } from './providers'

const hlsjs = vi.hoisted(() => ({ loadSource: vi.fn(), attachMedia: vi.fn(), on: {} as Record<string, (e: string, d: unknown) => void> }))
vi.mock('hls.js', () => ({
  default: class {
    static isSupported = () => true
    static Events = { ERROR: 'hlsError', MANIFEST_PARSED: 'hlsManifestParsed', LEVEL_UPDATED: 'hlsLevelUpdated' }
    static DefaultConfig = { loader: class {} }
    on(e: string, f: (e: string, d: unknown) => void) { hlsjs.on[e] = f }
    loadSource(u: string) { hlsjs.loadSource(u) }
    attachMedia(v: HTMLMediaElement) { hlsjs.attachMedia(v) }
    destroy() {}
  },
}))

const flux = (n: number, mode: 'direct' | 'hls' = 'direct'): FilmPlayback => ({ stream_id: `s${n}`, mode, url: `/stream/j${n}/${mode === 'direct' ? 'direct' : 'hls.m3u8'}`, duration: 3000, audio: [], subtitles: [] })

function largeur(video: HTMLVideoElement, w: number) {
  Object.defineProperty(video, 'videoWidth', { configurable: true, get: () => w })
}

describe('lecteur de films : repli sur le flux transcodé', () => {
  let play: ReturnType<typeof vi.fn>
  beforeEach(() => {
    vi.spyOn(HTMLMediaElement.prototype, 'load').mockImplementation(() => {})
    vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {})
    play = vi.fn().mockResolvedValue(undefined)
    vi.spyOn(HTMLMediaElement.prototype, 'play').mockImplementation(play as never)
    vi.spyOn(lectureApi, 'close').mockResolvedValue(undefined as never)
    vi.spyOn(lectureApi, 'progress').mockResolvedValue(undefined as never)
  })
  afterEach(() => { vi.useRealTimers(); vi.restoreAllMocks() })

  it('rouvre en HLS une lecture directe dont la vidéo n’est pas décodée (image absente)', async () => {
    let n = 0
    const playback = vi.spyOn(lectureApi, 'playback').mockImplementation(async () => flux(++n, n === 1 ? 'direct' : 'hls'))
    const el = document.createElement('div')
    const a = await providers.film(el, { onState: () => {}, onError: () => {} })
    a.load('f', 0, true)
    await vi.waitFor(() => expect(playback).toHaveBeenCalledTimes(1))
    const video = el.querySelector('video')!
    await vi.waitFor(() => expect(video.getAttribute('src')).toContain('/direct'))
    largeur(video, 0)
    video.dispatchEvent(new Event('loadedmetadata'))
    await vi.waitFor(() => expect(playback).toHaveBeenCalledTimes(2))
    expect(playback).toHaveBeenLastCalledWith('f', expect.objectContaining({ direct: false }))
    a.destroy()
  })

  it('garde la lecture directe quand l’image est bien décodée', async () => {
    const playback = vi.spyOn(lectureApi, 'playback').mockResolvedValue(flux(1))
    const el = document.createElement('div')
    const a = await providers.film(el, { onState: () => {}, onError: () => {} })
    a.load('f', 0, true)
    const video = el.querySelector('video')!
    await vi.waitFor(() => expect(video.getAttribute('src')).toContain('/direct'))
    largeur(video, 1920)
    video.dispatchEvent(new Event('loadedmetadata'))
    await new Promise((r) => setTimeout(r, 20))
    expect(playback).toHaveBeenCalledTimes(1)
    a.destroy()
  })

  it('rouvre en HLS une lecture directe restée sans image après le délai d’attente', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    let n = 0
    const playback = vi.spyOn(lectureApi, 'playback').mockImplementation(async () => flux(++n, n === 1 ? 'direct' : 'hls'))
    const el = document.createElement('div')
    const a = await providers.film(el, { onState: () => {}, onError: () => {} })
    a.load('f', 0, true)
    const video = el.querySelector('video')!
    await vi.waitFor(() => expect(video.getAttribute('src')).toContain('/direct'))
    await vi.advanceTimersByTimeAsync(15_000)
    await vi.waitFor(() => expect(playback).toHaveBeenCalledTimes(2))
    expect(playback).toHaveBeenLastCalledWith('f', expect.objectContaining({ direct: false }))
    a.destroy()
  })

  it.each(['AbortError', 'NotSupportedError'])('ne passe pas en pause quand la lecture lancée est rejetée par %s (autre flux chargé ou repli)', async (nom) => {
    vi.spyOn(lectureApi, 'playback').mockResolvedValue(flux(1))
    play.mockRejectedValueOnce(new DOMException('rejet', nom))
    const etats: PState[] = []
    const el = document.createElement('div')
    const a = await providers.film(el, { onState: (s) => etats.push(s), onError: () => {} })
    a.load('f', 0, true)
    const video = el.querySelector('video')!
    await vi.waitFor(() => expect(video.getAttribute('src')).toContain('/direct'))
    largeur(video, 1920)
    video.dispatchEvent(new Event('loadedmetadata'))
    await new Promise((r) => setTimeout(r, 20))
    expect(play).toHaveBeenCalled()
    expect(etats).not.toContain('paused')
    a.destroy()
  })

  it('lit un flux HLS avec hls.js même quand le navigateur annonce un lecteur HLS natif', async () => {
    vi.spyOn(HTMLMediaElement.prototype, 'canPlayType').mockImplementation((t: string) => (t === 'application/vnd.apple.mpegurl' ? 'maybe' : ''))
    vi.spyOn(lectureApi, 'playback').mockResolvedValue(flux(1, 'hls'))
    const el = document.createElement('div')
    const a = await providers.film(el, { onState: () => {}, onError: () => {} })
    a.load('f', 0, true)
    await vi.waitFor(() => expect(hlsjs.loadSource).toHaveBeenCalledWith(expect.stringContaining('/hls.m3u8')))
    const video = el.querySelector('video')!
    expect(hlsjs.attachMedia).toHaveBeenCalledWith(video)
    expect(video.getAttribute('src') ?? '').not.toContain('.m3u8')
    a.destroy()
  })

  const copie = (n: number, copy: boolean): FilmPlayback => ({ ...flux(n, 'hls'), video: { codec: 'hevc', copy } })
  const annonces = (appel: unknown[]) => (appel[1] as { support: { video: string[] } }).support.video

  it('rouvre seul un flux réencodé quand la vidéo recopiée n’est pas décodée, et ne redemande plus ce codec', async () => {
    vi.spyOn(HTMLMediaElement.prototype, 'canPlayType').mockReturnValue('probably')
    let n = 0
    const playback = vi.spyOn(lectureApi, 'playback').mockImplementation(async () => copie(++n, n === 1))
    const erreurs: string[] = []
    const el = document.createElement('div')
    const a = await providers.film(el, { onState: () => {}, onError: (m) => erreurs.push(m) })
    a.load('f', 120, true)
    await vi.waitFor(() => expect(hlsjs.loadSource).toHaveBeenCalledTimes(1))
    expect(annonces(playback.mock.calls[0])).toEqual(expect.arrayContaining(['hevc', 'hevc10']))
    hlsjs.on.hlsError('hlsError', { fatal: true, type: 'mediaError', details: 'bufferAddCodecError' })
    await vi.waitFor(() => expect(playback).toHaveBeenCalledTimes(2))
    expect(playback.mock.calls[1][1]).toEqual(expect.objectContaining({ start: 120, quality: 'original' }))
    expect(annonces(playback.mock.calls[1])).toEqual(['h264', 'vp9', 'av1'])
    expect(refusedCodecs(localStorage)).toEqual(['hevc'])
    expect(erreurs).toEqual([])
    a.destroy()

    const b = await providers.film(document.createElement('div'), { onState: () => {}, onError: () => {} })
    b.load('g', 0, true)
    await vi.waitFor(() => expect(playback).toHaveBeenCalledTimes(3))
    expect(annonces(playback.mock.calls[2])).not.toContain('hevc')
    b.destroy()
    localStorage.clear()
  })

  it('ne refuse pas le codec pour une erreur de réseau ni pour une vidéo réencodée', async () => {
    vi.spyOn(HTMLMediaElement.prototype, 'canPlayType').mockReturnValue('probably')
    const playback = vi.spyOn(lectureApi, 'playback')
    for (const [copy, type] of [[true, 'networkError'], [false, 'mediaError']] as const) {
      playback.mockReset()
      playback.mockResolvedValue(copie(1, copy))
      hlsjs.loadSource.mockClear()
      const erreurs: string[] = []
      const a = await providers.film(document.createElement('div'), { onState: () => {}, onError: (m) => erreurs.push(m) })
      a.load('f', 0, true)
      await vi.waitFor(() => expect(hlsjs.loadSource).toHaveBeenCalledTimes(1))
      hlsjs.on.hlsError('hlsError', { fatal: true, type, details: 'x' })
      await vi.waitFor(() => expect(playback).toHaveBeenCalledTimes(2))
      expect(localStorage.getItem('entracte.refus')).toBeNull()
      expect(annonces(playback.mock.calls[1])).toContain('hevc')
      expect(erreurs).toEqual([])
      a.destroy()
    }
  })

  it('rouvre un flux réencodé quand la vidéo recopiée arrive sans image', async () => {
    vi.spyOn(HTMLMediaElement.prototype, 'canPlayType').mockReturnValue('probably')
    let n = 0
    const playback = vi.spyOn(lectureApi, 'playback').mockImplementation(async () => copie(++n, n === 1))
    const el = document.createElement('div')
    const a = await providers.film(el, { onState: () => {}, onError: () => {} })
    a.load('f', 0, true)
    await vi.waitFor(() => expect(hlsjs.loadSource).toHaveBeenCalledTimes(1))
    const video = el.querySelector('video')!
    largeur(video, 0)
    video.dispatchEvent(new Event('loadedmetadata'))
    await vi.waitFor(() => expect(playback).toHaveBeenCalledTimes(2))
    expect(refusedCodecs(localStorage)).toEqual(['hevc'])
    a.destroy()
    localStorage.clear()
  })
})

describe('lecteur de films : reprise après une panne', () => {
  const coupee = () => new ApiError(502, 'http_502', 'Bad Gateway')
  const attente = RETRY_DELAYS.reduce((a, b) => a + b, 0)
  let playback: ReturnType<typeof vi.spyOn>
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    hlsjs.loadSource.mockClear()
    vi.spyOn(HTMLMediaElement.prototype, 'load').mockImplementation(() => {})
    vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {})
    vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue(undefined)
    vi.spyOn(lectureApi, 'close').mockResolvedValue(undefined as never)
    vi.spyOn(lectureApi, 'progress').mockResolvedValue(undefined as never)
    playback = vi.spyOn(lectureApi, 'playback')
  })
  afterEach(() => { vi.useRealTimers(); vi.restoreAllMocks() })
  const ouvrir = async (solo = true) => {
    const h = { onState: vi.fn(), onError: vi.fn(), ...(solo ? { onRetry: vi.fn() } : {}) }
    const el = document.createElement('div')
    const a = await providers.film(el, h)
    return { a, h, video: el.querySelector('video')! }
  }
  const appels = (n: number) => vi.waitFor(() => expect(playback).toHaveBeenCalledTimes(n))

  it('réessaie une ouverture coupée, de plus en plus tard, puis lit à la position demandée', async () => {
    playback.mockRejectedValueOnce(coupee()).mockRejectedValueOnce(new TypeError('Failed to fetch')).mockResolvedValue(flux(1))
    const { a, h, video } = await ouvrir()
    a.load('f', 300, true)
    await vi.waitFor(() => expect(h.onRetry).toHaveBeenCalledWith('Connexion perdue, nouvelle tentative…'))
    expect(a.time()).toBe(300)
    await vi.advanceTimersByTimeAsync(RETRY_DELAYS[0])
    await appels(2)
    await vi.advanceTimersByTimeAsync(RETRY_DELAYS[1] / 2)
    expect(playback).toHaveBeenCalledTimes(2)
    await vi.advanceTimersByTimeAsync(RETRY_DELAYS[1] / 2)
    await appels(3)
    expect(playback).toHaveBeenLastCalledWith('f', expect.objectContaining({ start: 300, direct: true }))
    await vi.waitFor(() => expect(video.getAttribute('src')).toContain('/direct'))
    expect(h.onError).not.toHaveBeenCalled()
    a.destroy()
  })

  it('une coupure en cours de film reprend à la position atteinte et garde la durée du titre', async () => {
    playback.mockResolvedValueOnce({ ...flux(1, 'hls'), offset: 100 }).mockRejectedValueOnce(coupee()).mockResolvedValue(flux(2, 'hls'))
    const { a, h, video } = await ouvrir()
    a.load('f', 100, true)
    await vi.waitFor(() => expect(hlsjs.loadSource).toHaveBeenCalledTimes(1))
    Object.defineProperty(video, 'currentTime', { configurable: true, writable: true, value: 42 })
    Object.defineProperty(video, 'duration', { configurable: true, value: 10 })
    video.dispatchEvent(new Event('timeupdate'))
    hlsjs.on.hlsError('hlsError', { fatal: true, type: 'networkError', details: 'fragLoadError', response: { code: 502 } })
    expect(h.onRetry).toHaveBeenCalledTimes(1)
    video.dispatchEvent(new Event('pause'))
    expect(h.onState).toHaveBeenLastCalledWith('buffering')
    expect([a.time(), a.duration!()]).toEqual([142, 3000])
    await vi.advanceTimersByTimeAsync(RETRY_DELAYS[0])
    await vi.waitFor(() => expect(h.onRetry).toHaveBeenCalledTimes(2))
    expect([a.time(), a.duration!()]).toEqual([142, 3000])
    await vi.advanceTimersByTimeAsync(RETRY_DELAYS[1])
    await vi.waitFor(() => expect(hlsjs.loadSource).toHaveBeenCalledTimes(2))
    expect(playback).toHaveBeenLastCalledWith('f', expect.objectContaining({ start: 142 }))
    expect(h.onError).not.toHaveBeenCalled()
    a.destroy()
  })

  it.each([[true, 'en salon'], [false, 'en pause, lecteur seul']])('un retour vers des segments effacés rouvre le flux à la position visée (lecture : %s, %s)', async (lecture) => {
    playback.mockResolvedValueOnce({ ...flux(1, 'hls'), offset: 100 }).mockResolvedValue({ ...flux(2, 'hls'), offset: 150 })
    const { a, h, video } = await ouvrir(!lecture)
    a.load('f', 100, true)
    await vi.waitFor(() => expect(hlsjs.loadSource).toHaveBeenCalledTimes(1))
    Object.defineProperty(video, 'duration', { configurable: true, value: 2900 })
    Object.defineProperty(video, 'currentTime', { configurable: true, writable: true, value: 800 })
    video.dispatchEvent(new Event('timeupdate'))
    if (!lecture) a.pause()
    a.seek(150)
    Object.defineProperty(video, 'seeking', { configurable: true, value: true })
    expect(video.currentTime).toBe(50)
    expect(playback).toHaveBeenCalledTimes(1)
    hlsjs.on.hlsError('hlsError', { fatal: true, type: 'networkError', details: 'fragLoadError', response: { code: 401 } })
    await vi.waitFor(() => expect(hlsjs.loadSource).toHaveBeenCalledTimes(2))
    expect(playback).toHaveBeenLastCalledWith('f', expect.objectContaining({ start: 150 }))
    hlsjs.on.hlsManifestParsed('hlsManifestParsed', {})
    expect(HTMLMediaElement.prototype.play).toHaveBeenCalledTimes(lecture ? 1 : 0)
    expect(h.onError).not.toHaveBeenCalled()
    a.destroy()
  })

  it('un déplacement ou une pause pendant l’attente sont respectés à la reprise', async () => {
    playback.mockRejectedValueOnce(coupee()).mockResolvedValue(flux(1))
    const { a, h, video } = await ouvrir()
    a.load('f', 0, true)
    await vi.waitFor(() => expect(h.onRetry).toHaveBeenCalled())
    a.seek(900)
    a.pause()
    expect(h.onState).toHaveBeenLastCalledWith('paused')
    await vi.advanceTimersByTimeAsync(RETRY_DELAYS[0])
    await vi.waitFor(() => expect(video.getAttribute('src')).toContain('/direct'))
    expect(playback).toHaveBeenLastCalledWith('f', expect.objectContaining({ start: 900 }))
    largeur(video, 1920)
    video.dispatchEvent(new Event('loadedmetadata'))
    expect(HTMLMediaElement.prototype.play).not.toHaveBeenCalled()
    a.destroy()
  })

  it('abandonne après la dernière tentative ; « Réessayer » repart de la même position', async () => {
    playback.mockRejectedValue(coupee())
    const { a, h } = await ouvrir()
    a.load('f', 300, true)
    await vi.advanceTimersByTimeAsync(attente)
    await vi.waitFor(() => expect(h.onError).toHaveBeenCalledTimes(1))
    expect(h.onError.mock.calls[0][0]).toBe('Le serveur ne répond pas. Vérifie ta connexion, puis réessaie.')
    expect(playback).toHaveBeenCalledTimes(RETRY_DELAYS.length + 1)
    await vi.advanceTimersByTimeAsync(attente)
    expect(playback).toHaveBeenCalledTimes(RETRY_DELAYS.length + 1)
    playback.mockResolvedValue(flux(1))
    a.retry!()
    await appels(RETRY_DELAYS.length + 2)
    expect(playback).toHaveBeenLastCalledWith('f', expect.objectContaining({ start: 300 }))
    a.destroy()
  })

  it.each([[404, 'not_found'], [403, 'forbidden'], [429, 'too_many_streams'], [502, 'transcode_failed']])('n’insiste pas après une erreur définitive (%i %s)', async (statut, code) => {
    playback.mockRejectedValue(new ApiError(statut, code, 'texte brut'))
    const { a, h } = await ouvrir()
    a.load('f', 0, true)
    await vi.waitFor(() => expect(h.onError).toHaveBeenCalledTimes(1))
    expect(h.onError.mock.calls[0][0]).not.toContain('texte brut')
    await vi.advanceTimersByTimeAsync(attente)
    expect(playback).toHaveBeenCalledTimes(1)
    expect(h.onRetry).not.toHaveBeenCalled()
    a.destroy()
  })

  it('un transcodage qui échoue pendant la lecture n’a que l’essai de repli', async () => {
    playback.mockImplementation(async () => flux(1, 'hls'))
    const { a, h } = await ouvrir()
    a.load('f', 0, true)
    const echec = { fatal: true, type: 'networkError', details: 'manifestLoadError', response: { code: 502 }, networkDetails: { response: '{"error":"transcode_failed","message":"le transcodage a échoué"}' } }
    await vi.waitFor(() => expect(hlsjs.loadSource).toHaveBeenCalledTimes(1))
    hlsjs.on.hlsError('hlsError', echec)
    await vi.waitFor(() => expect(hlsjs.loadSource).toHaveBeenCalledTimes(2))
    hlsjs.on.hlsError('hlsError', echec)
    expect(h.onError).toHaveBeenCalledWith('Le serveur n’a pas réussi à préparer cette vidéo.')
    expect(h.onRetry).not.toHaveBeenCalled()
    a.destroy()
  })

  it('la fermeture et le changement de titre annulent la tentative en attente', async () => {
    playback.mockRejectedValue(coupee())
    const { a, h } = await ouvrir()
    a.load('f', 0, true)
    await vi.waitFor(() => expect(h.onRetry).toHaveBeenCalledTimes(1))
    playback.mockResolvedValue(flux(2))
    a.load('g', 0, true)
    await appels(2)
    await vi.advanceTimersByTimeAsync(attente)
    expect(playback.mock.calls.filter((c: unknown[]) => c[0] === 'f')).toHaveLength(1)
    playback.mockRejectedValue(coupee())
    a.load('h', 0, true)
    await vi.waitFor(() => expect(h.onRetry).toHaveBeenCalledTimes(2))
    const avant = playback.mock.calls.length
    a.destroy()
    await vi.advanceTimersByTimeAsync(attente)
    expect(playback).toHaveBeenCalledTimes(avant)
  })

  it('le salon, qui n’écoute pas les reprises, reçoit l’erreur aussitôt', async () => {
    playback.mockRejectedValue(coupee())
    const { a, h } = await ouvrir(false)
    a.load('f', 0, true)
    await vi.waitFor(() => expect(h.onError).toHaveBeenCalledTimes(1))
    await vi.advanceTimersByTimeAsync(attente)
    expect(playback).toHaveBeenCalledTimes(1)
    a.destroy()
  })
})

describe('lecteur de films : diffusion sur une télé', () => {
  let prompt: ReturnType<typeof vi.fn>
  let appareil = true
  let playback: ReturnType<typeof vi.spyOn>
  const distant = () => {
    const cible = new EventTarget()
    const watchAvailability = vi.fn((vu: (trouve: boolean) => void) => { queueMicrotask(() => vu(appareil)); return Promise.resolve(1) })
    Object.assign(cible, { state: 'disconnected', prompt, watchAvailability, cancelWatchAvailability: vi.fn().mockResolvedValue(undefined) })
    Object.defineProperty(HTMLMediaElement.prototype, 'remote', { configurable: true, get: () => cible })
    return cible
  }
  const ouvrir = async (mode: 'direct' | 'hls', onCast = vi.fn()) => {
    let n = 0
    playback = vi.spyOn(lectureApi, 'playback').mockImplementation(async (_id, b) => ({ ...flux(++n, mode), offset: mode === 'hls' ? b.start ?? 0 : 0 }))
    const el = document.createElement('div')
    const a = await providers.film(el, { onState: () => {}, onError: () => {}, onCast })
    a.load('f', 0, false)
    await vi.waitFor(() => expect(mode === 'hls' ? hlsjs.loadSource : vi.mocked(HTMLMediaElement.prototype.load)).toHaveBeenCalled())
    return { a, video: el.querySelector('video')!, onCast }
  }
  const hlsNatif = () => vi.spyOn(HTMLMediaElement.prototype, 'canPlayType').mockImplementation((t) => (t === 'application/vnd.apple.mpegurl' ? 'maybe' : ''))
  const versLaTele = async (a: Awaited<ReturnType<typeof ouvrir>>['a'], video: HTMLVideoElement) => {
    const fini = a.cast!()
    await vi.waitFor(() => expect(video.getAttribute('src')).toContain('/stream/j2/hls.m3u8'))
    video.dispatchEvent(new Event('loadedmetadata'))
    return fini
  }
  beforeEach(() => {
    appareil = true
    hlsjs.loadSource.mockClear()
    prompt = vi.fn().mockResolvedValue(undefined)
    vi.spyOn(HTMLMediaElement.prototype, 'load').mockImplementation(() => {})
    vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {})
    vi.spyOn(lectureApi, 'close').mockResolvedValue(undefined as never)
    vi.spyOn(lectureApi, 'progress').mockResolvedValue(undefined as never)
  })
  afterEach(() => { Reflect.deleteProperty(HTMLMediaElement.prototype, 'remote'); vi.restoreAllMocks() })

  it('ne propose rien sans l’API de diffusion du navigateur', async () => {
    const { a, onCast } = await ouvrir('direct')
    expect(a.cast).toBeUndefined()
    expect(onCast).not.toHaveBeenCalled()
    a.destroy()
  })

  it('annonce la diffusion puis suit l’état de la connexion', async () => {
    const cible = distant()
    const { a, onCast } = await ouvrir('direct')
    await vi.waitFor(() => expect(onCast).toHaveBeenLastCalledWith('disconnected'))
    Object.assign(cible, { state: 'connected' })
    cible.dispatchEvent(new Event('connect'))
    expect(onCast).toHaveBeenLastCalledWith('connected')
    a.destroy()
  })

  it('ne propose rien quand le navigateur a désactivé la diffusion', async () => {
    const cible = distant()
    Object.assign(cible, { watchAvailability: vi.fn().mockRejectedValue(new DOMException('désactivée', 'NotSupportedError')) })
    const { a, onCast } = await ouvrir('direct')
    await Promise.resolve()
    expect(onCast).not.toHaveBeenCalled()
    a.destroy()
  })

  it('ouvre le choix de l’appareil sur une lecture directe', async () => {
    distant()
    const { a } = await ouvrir('direct')
    expect(await a.cast!()).toBeNull()
    expect(prompt).toHaveBeenCalledTimes(1)
    a.destroy()
  })

  it('laisse la lecture HLS intacte quand aucun appareil n’est trouvé', async () => {
    distant()
    hlsNatif()
    appareil = false
    const { a, video } = await ouvrir('hls')
    expect(await a.cast!()).toBe(castRefusal('NotFoundError'))
    expect(playback).toHaveBeenCalledTimes(1)
    expect(video.getAttribute('src')).toBeNull()
    expect(prompt).not.toHaveBeenCalled()
    a.destroy()
  })

  it('rouvre un flux HLS à la position en cours dans le lecteur natif avant de proposer la diffusion', async () => {
    distant()
    hlsNatif()
    const { a, video } = await ouvrir('hls')
    Object.defineProperty(video, 'currentTime', { configurable: true, writable: true, value: 642 })
    const fini = a.cast!()
    await vi.waitFor(() => expect(playback).toHaveBeenCalledTimes(2))
    expect(playback).toHaveBeenLastCalledWith('f', expect.objectContaining({ start: 642 }))
    await vi.waitFor(() => expect(video.getAttribute('src')).toContain('/stream/j2/hls.m3u8'))
    expect(hlsjs.loadSource).toHaveBeenCalledTimes(1)
    expect(prompt).not.toHaveBeenCalled()
    video.dispatchEvent(new Event('loadedmetadata'))
    expect(await fini).toBeNull()
    expect(prompt).toHaveBeenCalledTimes(1)
    a.destroy()
  })

  it('rouvre le flux à chaque saut pendant la diffusion, le lecteur natif ne sachant pas s’y déplacer', async () => {
    distant()
    hlsNatif()
    const { a, video } = await ouvrir('hls')
    await versLaTele(a, video)
    a.seek(3)
    await vi.waitFor(() => expect(playback).toHaveBeenCalledTimes(3))
    expect(playback).toHaveBeenLastCalledWith('f', expect.objectContaining({ start: 3 }))
    a.destroy()
  })

  it('revient au lecteur HLS habituel à la fin de la diffusion', async () => {
    const cible = distant()
    hlsNatif()
    const { a, video } = await ouvrir('hls')
    await versLaTele(a, video)
    cible.dispatchEvent(new Event('disconnect'))
    await vi.waitFor(() => expect(hlsjs.loadSource).toHaveBeenCalledTimes(2))
    expect(hlsjs.loadSource).toHaveBeenLastCalledWith(expect.stringContaining('/stream/j3/hls.m3u8'))
    a.destroy()
  })

  it('explique le refus quand le navigateur ne lit pas le HLS lui-même', async () => {
    distant()
    vi.spyOn(HTMLMediaElement.prototype, 'canPlayType').mockReturnValue('')
    const { a } = await ouvrir('hls')
    expect(await a.cast!()).toBe(castRefusal('NotSupportedError'))
    expect(prompt).not.toHaveBeenCalled()
    a.destroy()
  })

  it('rend le message du refus du navigateur, rien si le choix est seulement fermé', async () => {
    distant()
    const { a } = await ouvrir('direct')
    prompt.mockRejectedValueOnce(new DOMException('aucun appareil', 'NotFoundError'))
    expect(await a.cast!()).toBe(castRefusal('NotFoundError'))
    prompt.mockRejectedValueOnce(new DOMException('fermé', 'NotAllowedError'))
    expect(await a.cast!()).toBeNull()
    a.destroy()
  })
})

describe('lecteur de films : diffusion native (app Android)', () => {
  let ecoute: ((s: CastStatus) => void) | null
  let pilote: CastDriver & { diffuser: Mock<CastDriver['diffuser']>; commande: Mock<CastDriver['commande']>; appareil: Mock<CastDriver['appareil']> }
  let playback: ReturnType<typeof vi.spyOn>
  const etat = (s: Partial<CastStatus>) => ecoute!({ etat: 'connected', position: 0, lecture: false, fini: false, ...s })
  const ouvrir = async (mode: 'direct' | 'hls', h: { onState?: (s: PState) => void; onError?: (m: string) => void } = {}) => {
    let n = 0
    playback = vi.spyOn(lectureApi, 'playback').mockImplementation(async (_id, b) => ({ ...flux(++n, mode), offset: mode === 'hls' ? b.start ?? 0 : 0, subtitles: [{ n: 0, label: 'Français', language: 'fre', url: `/s/${n}` }] }))
    const el = document.createElement('div')
    const onCast = vi.fn<(s: CastState) => void>()
    const a = await providers.film(el, { onState: h.onState ?? (() => {}), onError: h.onError ?? (() => {}), onCast })
    a.load('f', 0, false)
    await vi.waitFor(() => expect(mode === 'hls' ? hlsjs.loadSource : vi.mocked(HTMLMediaElement.prototype.load)).toHaveBeenCalled())
    return { a, video: el.querySelector('video')!, onCast }
  }
  beforeEach(() => {
    ecoute = null
    hlsjs.loadSource.mockClear()
    pilote = {
      disponible: () => true,
      etat: () => 'disconnected',
      diffuser: vi.fn<CastDriver['diffuser']>(),
      choisir: vi.fn<CastDriver['choisir']>(),
      fermer: vi.fn<CastDriver['fermer']>(),
      appareil: vi.fn<CastDriver['appareil']>(),
      commande: vi.fn<CastDriver['commande']>(),
      ecouter: (f) => { ecoute = f; return () => { ecoute = null } },
    }
    Object.assign(installee, { cast: pilote })
    vi.spyOn(HTMLMediaElement.prototype, 'load').mockImplementation(() => {})
    vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {})
    vi.spyOn(lectureApi, 'close').mockResolvedValue(undefined as never)
    vi.spyOn(lectureApi, 'progress').mockResolvedValue(undefined as never)
    vi.spyOn(lectureApi, 'item').mockResolvedValue({ title: 'Le film' } as unknown as FilmDetail)
  })
  afterEach(() => { Reflect.deleteProperty(installee, 'cast'); vi.restoreAllMocks() })

  it('propose la diffusion sans l’API du navigateur et envoie le flux en cours à l’appareil', async () => {
    const { a, video, onCast } = await ouvrir('direct')
    expect(onCast).toHaveBeenLastCalledWith('disconnected')
    Object.defineProperty(video, 'currentTime', { configurable: true, writable: true, value: 120 })
    expect(await a.cast!()).toBeNull()
    expect(pilote.diffuser).toHaveBeenCalledWith({
      url: expect.stringContaining('/stream/j1/direct'), type: 'video/mp4', titre: 'Le film', position: 120, lecture: true,
      sousTitres: [{ url: expect.stringContaining('/s/1'), langue: 'fre', label: 'Français' }], sousTitre: null,
    })
    a.destroy()
  })

  it('suit la position de la télé et lui transmet lecture, pause et saut', async () => {
    const etats: PState[] = []
    const { a, onCast } = await ouvrir('direct', { onState: (s) => etats.push(s) })
    etat({ position: 300, lecture: true })
    expect(onCast).toHaveBeenLastCalledWith('connected')
    expect(HTMLMediaElement.prototype.pause).toHaveBeenCalled()
    expect(a.time()).toBe(300)
    expect(a.state()).toBe('playing')
    etat({ position: 301, lecture: true })
    expect(etats.filter((s) => s === 'playing')).toHaveLength(1)
    a.pause()
    expect(pilote.commande).toHaveBeenLastCalledWith('pause')
    a.seek(900)
    expect(pilote.commande).toHaveBeenLastCalledWith('seek', 900)
    expect(a.time()).toBe(900)
    a.destroy()
    expect(pilote.commande).toHaveBeenLastCalledWith('stop')
  })

  it('rouvre un flux HLS au saut et l’envoie à la télé, sans sous-titres décalés', async () => {
    const { a } = await ouvrir('hls')
    etat({ position: 10, lecture: true })
    a.seek(1200)
    await vi.waitFor(() => expect(pilote.diffuser).toHaveBeenCalled())
    expect(playback).toHaveBeenLastCalledWith('f', expect.objectContaining({ start: 1200 }))
    expect(pilote.diffuser).toHaveBeenLastCalledWith(expect.objectContaining({ url: expect.stringContaining('/stream/j2/hls.m3u8'), type: 'application/x-mpegURL', position: 0, lecture: true, sousTitres: [], sousTitre: null }))
    a.destroy()
  })

  it('rouvre un flux que la télé sait lire quand la vidéo ne convient qu’au téléphone', async () => {
    const { a } = await ouvrir('direct')
    playback.mockImplementation(async () => ({ ...flux(3, 'hls'), video: { codec: 'hevc', copy: true } }))
    a.load('h', 0, false)
    await vi.waitFor(() => expect(hlsjs.loadSource).toHaveBeenCalledTimes(1))
    playback.mockImplementation(async () => ({ ...flux(4, 'hls'), video: { codec: 'hevc', copy: false } }))
    await a.cast!()
    expect(playback).toHaveBeenLastCalledWith('h', expect.objectContaining({ support: { containers: ['mp4'], video: ['h264'], audio: ['aac', 'mp3'] } }))
    expect(pilote.diffuser).toHaveBeenCalledTimes(1)
    expect(pilote.diffuser).toHaveBeenCalledWith(expect.objectContaining({ url: expect.stringContaining('/stream/j4/hls.m3u8') }))
    a.destroy()
  })

  it('dit une seule fois que la télé n’a pas pu lire la vidéo', async () => {
    const onError = vi.fn()
    const { a } = await ouvrir('direct', { onError })
    etat({ erreur: true })
    etat({ erreur: true })
    expect(onError).toHaveBeenCalledTimes(1)
    expect(onError).toHaveBeenCalledWith(expect.stringContaining('La télé'))
    a.destroy()
  })

  it('ouvre le réglage de l’appareil pendant la diffusion et reprend sur le téléphone à la déconnexion', async () => {
    const { a, onCast } = await ouvrir('direct')
    etat({ position: 450, lecture: true })
    expect(await a.cast!()).toBeNull()
    expect(pilote.appareil).toHaveBeenCalledTimes(1)
    expect(pilote.diffuser).not.toHaveBeenCalled()
    etat({ etat: 'disconnected' })
    expect(onCast).toHaveBeenLastCalledWith('disconnected')
    await vi.waitFor(() => expect(playback).toHaveBeenCalledTimes(2))
    expect(playback).toHaveBeenLastCalledWith('f', expect.objectContaining({ start: 450 }))
    a.destroy()
    expect(pilote.commande).not.toHaveBeenCalledWith('stop')
  })
})
