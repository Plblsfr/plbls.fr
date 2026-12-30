import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { audioConstraints, latenceMs, micError, voice, voiceStates } from './voice.svelte'
import { api } from '../../lib/api'
import { gateOpen, micTest } from '../../lib/mictest.svelte'
import { prefs } from '../../../../socle/lib/prefs.svelte'
import { applyCameraFx } from '../../lib/camerafx'
import { Composer, overlayRect } from '../../lib/camoverlay'
import { platform as web } from '@platform'
import { setPlatform } from '../../../../socle/lib/platform'

const switchTo = vi.fn()
const bgProcessor = vi.fn((t: { opts: Record<string, unknown> }) => ({ t, updateTransformerOptions: switchTo }))
vi.mock('@livekit/track-processors', () => ({ ProcessorWrapper: class { constructor(t: never) { return bgProcessor(t) as never } } }))
vi.mock('../../lib/person', () => ({ PersonTransformer: class { constructor(public opts: Record<string, unknown>) {} } }))

const procs: { setGain: ReturnType<typeof vi.fn>; setGate: ReturnType<typeof vi.fn>; destroy: ReturnType<typeof vi.fn>; rnnoise: boolean }[] = []
vi.mock('../../lib/micprocessor', () => ({
  MicProcessor: class {
    processedTrack = {}
    setGain = vi.fn()
    setGate = vi.fn()
    setEconomie = vi.fn()
    destroy = vi.fn()
    level = () => -30
    constructor(public rnnoise: boolean) { procs.push(this as never) }
    async init() {}
  },
}))

describe('micError', () => {
  it('indique la cause et sa conséquence', () => {
    expect(micError(new DOMException('', 'NotAllowedError'))).toMatch(/refusé.*ne t’entendent pas/)
    expect(micError(new DOMException('', 'NotFoundError'))).toMatch(/Aucun micro.*ne t’entendent pas/)
    expect(micError(new Error('x'))).toMatch(/inutilisable.*ne t’entendent pas/)
  })
})

describe('latenceMs', () => {
  const rapport = (...stats: object[]) => new Map(stats.map((s, i) => [String(i), s])) as unknown as RTCStatsReport
  const paire = { type: 'candidate-pair', nominated: true, state: 'succeeded', currentRoundTripTime: 0.0237 }

  it('rend le temps aller-retour de la paire retenue, en millisecondes', () => {
    expect(latenceMs(rapport({ type: 'outbound-rtp' }, { ...paire, nominated: false, currentRoundTripTime: 0.5 }, paire))).toBe(24)
  })

  it('ne rend rien sans mesure', () => {
    expect(latenceMs(undefined)).toBeNull()
    expect(latenceMs(rapport({ ...paire, currentRoundTripTime: undefined }))).toBeNull()
  })
})

describe('audioConstraints', () => {
  it('capture le micro en mono', () => {
    expect(audioConstraints().channelCount).toBe(1)
  })
})

describe('pickScreen', () => {
  afterEach(() => { voice.closePicker(); prefs.screenAudio = true; vi.unstubAllGlobals() })

  it("demande le son du partage sans les voix de l'appel, ou pas de son du tout", async () => {
    const video = { addEventListener: vi.fn(), stop: vi.fn() }
    const audio = { getSettings: () => ({ restrictOwnAudio: true }), stop: vi.fn() }
    const gdm = vi.fn(async (_: DisplayMediaStreamOptions) => ({ getVideoTracks: () => [video], getAudioTracks: () => [audio], getTracks: () => [video, audio] }))
    vi.stubGlobal('navigator', { mediaDevices: { getDisplayMedia: gdm } })
    prefs.screenAudio = true
    await voice.pickScreen('system')
    expect(gdm.mock.calls[0][0].audio).toEqual({ restrictOwnAudio: true })
    expect(voice.step).toBe('preview')
    prefs.screenAudio = false
    await voice.pickScreen('system')
    expect(gdm.mock.calls[1][0].audio).toBe(false)
  })
})

describe('chooseSource', () => {
  const source = { id: 'window:1:0', kind: 'window' as const, title: 'Éditeur', app: '', width: 0, height: 0 }
  const pour = (designer: () => Promise<void>) => setPlatform({ ...web, capture: { listSources: async () => [source], thumbUrl: async () => '', designer } })
  afterEach(() => { voice.closePicker(); setPlatform(web); vi.unstubAllGlobals() })

  it('passe par le moteur web quand la plateforme désigne la source', async () => {
    const ordre: string[] = []
    const piste = { addEventListener() {}, stop() {}, getCapabilities: () => ({ height: { max: 1440 } }) }
    vi.stubGlobal('navigator', { mediaDevices: { getDisplayMedia: async () => { ordre.push('capture'); return { getVideoTracks: () => [piste], getAudioTracks: () => [], getTracks: () => [piste] } } } })
    pour(async () => { ordre.push('désignée') })
    await voice.pickScreen()
    expect(voice.step).toBe('source')
    await voice.chooseSource(source)
    expect(ordre).toEqual(['désignée', 'capture'])
    expect([voice.step, voice.nativeSource, voice.maxScreen.height]).toEqual(['preview', null, 1440])
  })

  it('garde la liste et le dit quand la fenêtre a disparu', async () => {
    pour(async () => { throw new Error('source inconnue') })
    await voice.pickScreen()
    await voice.chooseSource(source)
    expect(voice.step).toBe('source')
    expect(voice.error).toMatch(/Actualise la liste/)
  })
})

describe('gateOpen', () => {
  it('suit push-to-talk, détection de voix ou reste ouverte', () => {
    expect(gateOpen(true, true, false, true)).toBe(false)
    expect(gateOpen(true, false, true, false)).toBe(true)
    expect(gateOpen(false, true, false, false)).toBe(false)
    expect(gateOpen(false, true, false, true)).toBe(true)
    expect(gateOpen(false, false, false, false)).toBe(true)
  })
})

describe('micTest', () => {
  const gum = vi.fn()
  const recs: { state: string; pause: () => void; resume: () => void }[] = []
  beforeEach(() => {
    procs.length = recs.length = 0
    gum.mockReset().mockImplementation(async () => ({ getAudioTracks: () => [{}], getTracks: () => [{ stop() {} }] }))
    vi.stubGlobal('navigator', { mediaDevices: { getUserMedia: gum } })
    vi.stubGlobal('AudioContext', class { close = vi.fn() })
    vi.stubGlobal('MediaStream', class {})
    vi.stubGlobal('Audio', class { play = vi.fn(); pause = vi.fn(); removeAttribute = vi.fn() })
    vi.stubGlobal('MediaRecorder', class {
      state = 'inactive'; mimeType = 'audio/webm'; ondataavailable?: unknown; onstop?: () => void
      constructor() { recs.push(this as never) }
      start() { this.state = 'recording' }
      pause() { this.state = 'paused' }
      resume() { this.state = 'recording' }
      stop() { this.state = 'inactive'; this.onstop?.() }
    })
    URL.createObjectURL = vi.fn(() => 'blob:x')
    URL.revokeObjectURL = vi.fn()
    Object.assign(prefs, { noise: 'strong', ptt: false, vad: false })
  })
  afterEach(() => { micTest.reset(); vi.unstubAllGlobals() })

  it('démarre l\'écoute avec le traitement choisi et l\'arrête proprement', async () => {
    await micTest.startLive()
    expect(micTest.live).toBe(true)
    expect(procs).toHaveLength(1)
    expect(procs[0].rnnoise).toBe(true)
    micTest.stop()
    expect(micTest.live).toBe(false)
    expect(procs[0].destroy).toHaveBeenCalled()
  })

  it('applique le volume et le changement de bruit tout de suite', async () => {
    await micTest.startLive()
    prefs.micGain = 200
    prefs.noise = 'off'
    micTest.refresh()
    expect(procs[0].setGain).toHaveBeenCalledWith(2)
    await vi.waitFor(() => expect(procs).toHaveLength(2))
    expect(procs[1].rnnoise).toBe(false)
  })

  it('enregistre les trois niveaux de bruit, 10 s au plus, et les garde', async () => {
    await micTest.record()
    expect(recs).toHaveLength(3)
    micTest.tick(11000)
    expect(micTest.recording).toBe(false)
    expect(micTest.clip).toBe(true)
  })

  it('en push-to-talk, n\'enregistre que touche enfoncée', async () => {
    prefs.ptt = true
    await micTest.record()
    expect(recs.every((r) => r.state === 'paused')).toBe(true)
    micTest.tick(5000)
    expect(micTest.elapsed).toBe(0)
    micTest.setTalking(true)
    expect(recs.every((r) => r.state === 'recording')).toBe(true)
    micTest.tick(2000)
    expect(micTest.elapsed).toBe(2)
    micTest.setTalking(false)
    expect(recs.every((r) => r.state === 'paused')).toBe(true)
  })
})

describe('applyCameraFx (EST-151)', () => {
  const track = () => ({ setProcessor: vi.fn(), stopProcessor: vi.fn().mockResolvedValue(undefined) })
  beforeEach(() => {
    bgProcessor.mockClear()
    switchTo.mockClear()
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue({ createLinearGradient: () => ({ addColorStop() {} }), fillRect() {} } as never)
    vi.spyOn(HTMLCanvasElement.prototype, 'toDataURL').mockReturnValue('data:image/jpeg;base64,')
  })
  afterEach(() => { prefs.cameraFx = 'none'; vi.restoreAllMocks() })

  it('« Aucun » ne charge aucun modèle et ne touche pas à la caméra', async () => {
    const t = track()
    prefs.cameraFx = 'none'
    expect(await applyCameraFx(t as never)).toBe(true)
    expect(bgProcessor).not.toHaveBeenCalled()
    expect(t.setProcessor).not.toHaveBeenCalled()
  })

  it('charge le processeur au premier choix, le met à jour à la volée, puis le libère', async () => {
    const t = track()
    prefs.cameraFx = 'blur'
    await applyCameraFx(t as never)
    expect(bgProcessor).toHaveBeenCalledWith(expect.objectContaining({ opts: expect.objectContaining({ blurRadius: prefs.cameraBlur }) }))
    expect(t.setProcessor).toHaveBeenCalledTimes(1)

    prefs.cameraFx = 'cutout'
    await applyCameraFx(t as never)
    expect(switchTo).toHaveBeenCalledWith(expect.objectContaining({ imagePath: expect.any(String) }))
    expect(bgProcessor).toHaveBeenCalledTimes(1)

    prefs.cameraFx = 'none'
    await applyCameraFx(t as never)
    expect(t.stopProcessor).toHaveBeenCalledTimes(1)
  })

  it('signale un effet impossible et libère la caméra', async () => {
    const t = track()
    t.setProcessor.mockRejectedValue(new Error('webgl'))
    prefs.cameraFx = 'blur'
    expect(await applyCameraFx(t as never)).toBe(false)
    expect(t.stopProcessor).toHaveBeenCalled()
  })
})

describe('incrustation de la caméra (EST-150)', () => {
  const o = { x: 1, y: 1, size: 0.25, shape: 'rect' as const, margin: 20 }

  it('place le rectangle dans le coin choisi avec la marge', () => {
    expect(overlayRect(o, 1920, 1080, 16 / 9)).toEqual({ x: 1920 - 480 - 20, y: 1080 - 270 - 20, w: 480, h: 270 })
    expect(overlayRect({ ...o, x: 0, y: 0 }, 1920, 1080, 16 / 9)).toMatchObject({ x: 20, y: 20 })
  })

  it('cercle carré, et marge réduite pour ne jamais sortir de l\'image', () => {
    expect(overlayRect({ ...o, shape: 'circle' }, 1920, 1080, 16 / 9)).toMatchObject({ w: 480, h: 480 })
    const r = overlayRect({ ...o, size: 0.5, margin: 5000 }, 1000, 1000, 1)
    expect(r.x).toBeGreaterThanOrEqual(0)
    expect(r.x + r.w).toBeLessThanOrEqual(1000)
  })

  it('descend d\'un palier avec un message quand le rendu dépasse le budget, puis ne descend plus sous le dernier', () => {
    const onSlow = vi.fn()
    const c = new Composer(document.createElement('video'), undefined, onSlow)
    for (let i = 0; i < 30; i++) c.measure(2)
    expect(c.level).toBe(0)
    for (let i = 0; i < 30 * 5; i++) c.measure(20)
    expect(c.level).toBe(2)
    expect(onSlow).toHaveBeenCalledTimes(2)
  })

  it('libère la lecture de la caméra', () => {
    const v = document.createElement('video')
    v.pause = vi.fn()
    new Composer(v).destroy()
    expect(v.pause).toHaveBeenCalled()
    expect(v.srcObject).toBeNull()
  })
})

describe('voiceStates (EST-162)', () => {
  const ps: { identity: string; attributes: Record<string, string> }[] = [{ identity: 'a', attributes: { muted: '1' } }, { identity: 'b', attributes: { muted: '1', deaf: '1' } }, { identity: 'c', attributes: {} }]
  it('affiche le micro coupé et la sourdine', () => {
    expect(voiceStates(ps, {})).toEqual({ a: { muted: true, deaf: false }, b: { muted: true, deaf: true }, c: { muted: false, deaf: false } })
  })
  it("n'affiche jamais le micro coupé de qui parle", () => {
    expect(voiceStates(ps, { a: true }).a.muted).toBe(false)
  })
})

describe('watching (EST-163)', () => {
  it('ne republie pas les attributs quand rien ne change', () => {
    const setAttributes = vi.fn()
    ;(voice as unknown as { room: unknown }).room = { localParticipant: { setAttributes } }
    const off = voice.view('s1')
    off()
    voice.view('s1')
    voice.view('s1')
    expect(setAttributes.mock.calls.map((c) => c[0].watching)).toEqual(['s1', '', 's1'])
    ;(voice as unknown as { room: unknown }).room = undefined
  })
})

describe('vocal en arrière-plan', () => {
  it('prévient la plateforme quand le vocal se termine', async () => {
    const update = vi.fn()
    setPlatform({ ...web, voiceCall: { update } })
    await voice.leave()
    setPlatform(web)
    expect(update).toHaveBeenCalledWith({ channelId: null, muted: false, deafened: false })
  })
})

describe('réduction de bruit en arrière-plan', () => {
  const interne = voice as unknown as { processor: unknown; listenKeys(): void; offKeys: (() => void) | null }
  let cache = false
  const passer = (hidden: boolean) => { cache = hidden; document.dispatchEvent(new Event('visibilitychange')) }
  const suivre = (userAgent: string) => {
    vi.stubGlobal('navigator', { userAgent, maxTouchPoints: 0 })
    vi.spyOn(document, 'hidden', 'get').mockImplementation(() => cache)
    const setEconomie = vi.fn()
    interne.processor = { setEconomie }
    interne.listenKeys()
    return setEconomie
  }
  afterEach(() => {
    interne.offKeys?.()
    interne.offKeys = null
    interne.processor = null
    vi.unstubAllGlobals()
    vi.restoreAllMocks()
  })

  it('se met en pause sur téléphone et reprend au retour, plus rien après le vocal', () => {
    const setEconomie = suivre('Mozilla/5.0 (Linux; Android 16)')
    passer(true)
    passer(false)
    expect(setEconomie.mock.calls).toEqual([[true], [false]])
    interne.offKeys?.()
    passer(true)
    expect(setEconomie).toHaveBeenCalledTimes(2)
  })

  it('reste active sur ordinateur', () => {
    const setEconomie = suivre('Mozilla/5.0 (Windows NT 10.0)')
    passer(true)
    expect(setEconomie).toHaveBeenCalledWith(false)
  })
})

describe('changement de micro pendant un appel', () => {
  afterEach(() => {
    ;(voice as unknown as { room: unknown }).room = undefined
    prefs.micId = ''
  })

  it('republie le micro sur le périphérique choisi', async () => {
    let pub: { track: { deviceId: string; stop: () => void; mute: () => Promise<void>; unmute: () => Promise<void> }; audioTrack?: unknown } | undefined
    const lp = {
      identity: 'moi',
      getTrackPublication: () => pub,
      setMicrophoneEnabled: vi.fn(async (on: boolean, opts?: { deviceId?: string }) => {
        if (pub) return
        if (on) pub = { track: { deviceId: opts?.deviceId ?? '', stop() {}, mute: async () => {}, unmute: async () => {} } }
      }),
      unpublishTrack: vi.fn(async () => { pub = undefined }),
    }
    ;(voice as unknown as { room: unknown }).room = { localParticipant: lp }
    prefs.micId = 'ancien'
    await voice.reconfigureMic()
    prefs.micId = 'nouveau'
    await voice.switchDevice('audioinput')
    expect(pub?.track.deviceId).toBe('nouveau')
  })
})

describe('appel interrompu par un rechargement', () => {
  const nomDe = (id: string) => (id === 'v1' ? 'Salon' : undefined)
  beforeEach(() => { sessionStorage.clear(); voice.oublierPerdu() })
  afterEach(() => { sessionStorage.clear(); voice.oublierPerdu() })

  it('propose d’y revenir, avec le même état du micro, sans rien relancer seul', () => {
    sessionStorage.setItem('estompe.vocal', JSON.stringify({ channelId: 'v1', muted: false }))
    voice.rappeler(nomDe)
    expect(voice.perdu).toMatchObject({ channelId: 'v1', muted: false, rappel: true, motif: 'Tu étais dans Salon.' })
    expect(voice.retourAuto).toBe(false)
  })

  it('oublie un salon disparu, une mémoire illisible, et ce que la personne a refusé', async () => {
    sessionStorage.setItem('estompe.vocal', JSON.stringify({ channelId: 'parti', muted: false }))
    voice.rappeler(nomDe)
    expect(voice.perdu).toBeNull()
    expect(sessionStorage.getItem('estompe.vocal')).toBeNull()
    sessionStorage.setItem('estompe.vocal', '{')
    voice.rappeler(nomDe)
    expect(voice.perdu).toBeNull()
    sessionStorage.setItem('estompe.vocal', JSON.stringify({ channelId: 'v1', muted: true }))
    voice.rappeler(nomDe)
    await voice.leave()
    voice.rappeler(nomDe)
    expect(voice.perdu).toBeNull()
  })
})

describe('sortie audio choisie', () => {
  const rejoindre = async (sortie: string) => {
    const appels: string[] = []
    const Room = class {
      remoteParticipants = new Map()
      localParticipant = { identity: 'moi', attributes: {}, trackPublications: new Map(), videoTrackPublications: new Map(), setAttributes: async () => {} }
      on() { return this }
      connect = async () => { appels.push('connect') }
      disconnect = async () => {}
      switchActiveDevice = async (type: string, id: string) => { appels.push(`${type} ${id}`); throw new Error('sortie débranchée') }
    }
    vi.doMock('livekit-client', async (original) => ({ ...(await original<object>()), Room }))
    vi.spyOn(api, 'voiceToken').mockResolvedValue({ url: 'ws://x', token: 't' } as never)
    prefs.speakerId = sortie
    await voice.join('salon', { muet: true })
    const etat = voice.state
    await voice.leave()
    return { appels, etat }
  }
  afterEach(() => {
    prefs.speakerId = ''
    vi.doUnmock('livekit-client')
    vi.restoreAllMocks()
  })

  it('est appliquée une fois la salle connectée, sans bloquer le vocal si elle est débranchée', async () => {
    expect(await rejoindre('enceintes')).toEqual({ appels: ['connect', 'audiooutput enceintes'], etat: 'connected' })
  })

  it('ne change rien avec la sortie par défaut', async () => {
    expect(await rejoindre('')).toEqual({ appels: ['connect'], etat: 'connected' })
  })
})

describe('micro rendu par un modérateur', () => {
  const MICRO = 2
  const moderer = async (moi: { muet: boolean; sources: number[] }) => {
    let permissions: ((avant: unknown, p: unknown) => void) | undefined
    let publie = false
    const lp = {
      identity: 'moi', isLocal: true, attributes: {}, trackPublications: new Map(), videoTrackPublications: new Map(), setAttributes: async () => {},
      permissions: { canPublishSources: [] as number[] },
      getTrackPublication: () => (publie ? { audioTrack: { mute: async () => {}, unmute: async () => {}, setProcessor: async () => {} } } : undefined),
      setMicrophoneEnabled: vi.fn(async () => { publie = true }),
    }
    const Room = class {
      remoteParticipants = new Map()
      localParticipant = lp
      on(ev: string, f: never) { if (ev === 'participantPermissionsChanged') permissions = f; return this }
      connect = async () => {}
      disconnect = async () => {}
    }
    vi.doMock('livekit-client', async (original) => ({ ...(await original<object>()), Room }))
    vi.spyOn(api, 'voiceToken').mockResolvedValue({ url: 'ws://x', token: 't' } as never)
    prefs.noise = 'off'
    await voice.join('salon', { muet: moi.muet })
    publie = false
    lp.setMicrophoneEnabled.mockClear()
    lp.permissions = { canPublishSources: moi.sources }
    permissions?.({}, lp)
    await new Promise((r) => setTimeout(r))
    const appels = lp.setMicrophoneEnabled.mock.calls.length
    await voice.leave()
    return appels
  }
  afterEach(() => {
    prefs.noise = 'strong'
    vi.doUnmock('livekit-client')
    vi.restoreAllMocks()
  })

  it('republie le micro sans quitter le salon', async () => {
    expect(await moderer({ muet: false, sources: [1, MICRO] })).toBe(1)
  })

  it('laisse le micro fermé tant qu’il est coupé par le modérateur ou par la personne', async () => {
    expect(await moderer({ muet: false, sources: [1] })).toBe(0)
    expect(await moderer({ muet: true, sources: [1, MICRO] })).toBe(0)
  })
})
