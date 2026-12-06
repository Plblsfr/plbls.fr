import { afterEach, beforeEach, describe, expect, it, type Mock, vi } from 'vitest'
import { filmsApi } from '../../lib/api'
import { platform as installee } from '@platform'
import { castRefusal, type CastDriver, type CastState, type CastStatus, type FilmDetail, type FilmPlayback } from '../../sections/entracte/films'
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
    vi.spyOn(filmsApi, 'close').mockResolvedValue(undefined as never)
    vi.spyOn(filmsApi, 'progress').mockResolvedValue(undefined as never)
  })
  afterEach(() => { vi.useRealTimers(); vi.restoreAllMocks() })

  it('rouvre en HLS une lecture directe dont la vidéo n’est pas décodée (image absente)', async () => {
    let n = 0
    const playback = vi.spyOn(filmsApi, 'playback').mockImplementation(async () => flux(++n, n === 1 ? 'direct' : 'hls'))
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
    const playback = vi.spyOn(filmsApi, 'playback').mockResolvedValue(flux(1))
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
    const playback = vi.spyOn(filmsApi, 'playback').mockImplementation(async () => flux(++n, n === 1 ? 'direct' : 'hls'))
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
    vi.spyOn(filmsApi, 'playback').mockResolvedValue(flux(1))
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
    vi.spyOn(filmsApi, 'playback').mockResolvedValue(flux(1, 'hls'))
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
    const playback = vi.spyOn(filmsApi, 'playback').mockImplementation(async () => copie(++n, n === 1))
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
    expect(JSON.parse(localStorage.getItem('entracte.refus')!)).toEqual(['hevc'])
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
    const playback = vi.spyOn(filmsApi, 'playback')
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
    const playback = vi.spyOn(filmsApi, 'playback').mockImplementation(async () => copie(++n, n === 1))
    const el = document.createElement('div')
    const a = await providers.film(el, { onState: () => {}, onError: () => {} })
    a.load('f', 0, true)
    await vi.waitFor(() => expect(hlsjs.loadSource).toHaveBeenCalledTimes(1))
    const video = el.querySelector('video')!
    largeur(video, 0)
    video.dispatchEvent(new Event('loadedmetadata'))
    await vi.waitFor(() => expect(playback).toHaveBeenCalledTimes(2))
    expect(JSON.parse(localStorage.getItem('entracte.refus')!)).toEqual(['hevc'])
    a.destroy()
    localStorage.clear()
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
    playback = vi.spyOn(filmsApi, 'playback').mockImplementation(async (_id, b) => ({ ...flux(++n, mode), offset: mode === 'hls' ? b.start ?? 0 : 0 }))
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
    vi.spyOn(filmsApi, 'close').mockResolvedValue(undefined as never)
    vi.spyOn(filmsApi, 'progress').mockResolvedValue(undefined as never)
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
  const ouvrir = async (mode: 'direct' | 'hls', h: { onState?: (s: PState) => void } = {}) => {
    let n = 0
    playback = vi.spyOn(filmsApi, 'playback').mockImplementation(async (_id, b) => ({ ...flux(++n, mode), offset: mode === 'hls' ? b.start ?? 0 : 0, subtitles: [{ n: 0, label: 'Français', language: 'fre', url: `/s/${n}` }] }))
    const el = document.createElement('div')
    const onCast = vi.fn<(s: CastState) => void>()
    const a = await providers.film(el, { onState: h.onState ?? (() => {}), onError: () => {}, onCast })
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
      appareil: vi.fn<CastDriver['appareil']>(),
      commande: vi.fn<CastDriver['commande']>(),
      ecouter: (f) => { ecoute = f; return () => { ecoute = null } },
    }
    Object.assign(installee, { cast: pilote })
    vi.spyOn(HTMLMediaElement.prototype, 'load').mockImplementation(() => {})
    vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {})
    vi.spyOn(filmsApi, 'close').mockResolvedValue(undefined as never)
    vi.spyOn(filmsApi, 'progress').mockResolvedValue(undefined as never)
    vi.spyOn(filmsApi, 'item').mockResolvedValue({ title: 'Le film' } as unknown as FilmDetail)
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
