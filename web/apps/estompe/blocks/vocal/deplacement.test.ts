import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { voice } from './voice.svelte'
import { api, ApiError } from '../../lib/api'
import { prefs } from '../../../../socle/lib/prefs.svelte'

const salles: FausseSalle[] = []

class FausseSalle {
  ecouteurs = new Map<string, ((...a: unknown[]) => void)[]>()
  remoteParticipants = new Map()
  localParticipant = {
    identity: 'moi', name: 'Moi', isLocal: true, attributes: {}, videoTrackPublications: new Map(),
    setAttributes: vi.fn(async () => {}),
    setMicrophoneEnabled: vi.fn(async () => { throw new DOMException('', 'NotAllowedError') }),
    getTrackPublication: () => undefined,
  }
  constructor() { salles.push(this) }
  on(evt: string, f: (...a: unknown[]) => void) { this.ecouteurs.set(evt, [...(this.ecouteurs.get(evt) ?? []), f]); return this }
  emettre(evt: string, ...a: unknown[]) { for (const f of this.ecouteurs.get(evt) ?? []) f(...a) }
  async connect() {}
  async disconnect() { this.emettre('disconnected') }
}

vi.mock('livekit-client', () => ({
  Room: FausseSalle,
  RoomEvent: new Proxy({}, { get: (_, k) => String(k).toLowerCase() }),
  DisconnectReason: { 1: 'CLIENT_INITIATED', 2: 'DUPLICATE_IDENTITY', 4: 'PARTICIPANT_REMOVED' },
  Track: { Kind: { Audio: 'audio', Video: 'video' }, Source: { Microphone: 'microphone', ScreenShare: 'screen_share', Camera: 'camera' } },
}))

describe('entrer et parler', () => {
  let publie = false
  const micro = (panne?: string) => vi.fn(async () => { if (panne) throw new DOMException('', panne); publie = true; return undefined })
  const salle = () => salles[salles.length - 1].localParticipant
  beforeEach(() => {
    publie = false
    vi.spyOn(console, 'warn').mockImplementation(() => {})
    vi.spyOn(api, 'voiceToken').mockResolvedValue({ url: 'wss://lk', token: 't' } as never)
  })
  afterEach(async () => { await voice.leave(); vi.restoreAllMocks(); salles.length = 0 })
  const brancher = (panne?: string) => {
    const l = salle() as unknown as Record<string, unknown>
    l.setMicrophoneEnabled = micro(panne)
    l.getTrackPublication = () => (publie ? { audioTrack: { mute: async () => {}, unmute: async () => {} } } : undefined)
  }

  it('micro coupé : le micro ne s’ouvre qu’au premier « Réactiver »', async () => {
    await voice.join('vocal', { muet: true })
    expect(salle().setMicrophoneEnabled).not.toHaveBeenCalled()
    expect(voice.muted).toBe(true)
    expect(voice.error).toBe('')
    brancher()
    await Promise.all([voice.toggleMute(false), voice.toggleMute(false)])
    expect(voice.muted).toBe(false)
    expect(salle().setMicrophoneEnabled).toHaveBeenCalledTimes(1)
  })
  it('micro coupé : le reste quand le vocal ne répond qu’au deuxième essai', async () => {
    vi.mocked(api.voiceToken).mockRejectedValueOnce(new TypeError('Failed to fetch'))
    await voice.join('vocal', { muet: true })
    await voice.revenir()
    expect(voice.state).toBe('connected')
    expect(voice.muted).toBe(true)
    expect(salle().setMicrophoneEnabled).not.toHaveBeenCalled()
  })
  it('micro refusé : le dit, et le bouton n’annonce jamais un micro ouvert', async () => {
    await voice.join('vocal')
    expect(voice.micManque).toBe('refus')
    expect(voice.error).toContain('ne t’entendent pas')
    await voice.toggleMute(false)
    expect(voice.muted).toBe(true)
    brancher()
    await voice.toggleMute(false)
    expect(voice.muted).toBe(false)
    expect(voice.error).toBe('')
    expect(voice.micManque).toBe('')
  })
  it('déplacé en sourdine, retrouve le micro qu’il avait avant', async () => {
    await voice.join('vocal', { muet: true })
    brancher()
    await voice.toggleMute(false)
    await voice.toggleDeafen(false)
    publie = false
    await voice.move('autre')
    expect(salle().setMicrophoneEnabled).not.toHaveBeenCalled()
    expect(voice.deafened).toBe(true)
    brancher()
    await voice.toggleDeafen(false)
    expect(voice.muted).toBe(false)
  })
})

describe('déplacement par un modérateur', () => {
  afterEach(async () => { await voice.leave(); vi.restoreAllMocks(); salles.length = 0 })

  it("garde le salon et les commandes quand l'ancienne salle est coupée pendant la connexion à la nouvelle", async () => {
    vi.spyOn(console, 'warn').mockImplementation(() => {})
    vi.spyOn(api, 'voiceToken').mockResolvedValue({ url: 'wss://lk', token: 't' } as never)
    await voice.join('vocal')
    expect(voice.state).toBe('connected')
    const ancienne = salles[0]
    let jeton!: () => void
    vi.spyOn(api, 'voiceToken').mockImplementation(() => new Promise((r) => { jeton = () => r({ url: 'wss://lk', token: 't' } as never) }))
    const deplacement = voice.move('cinema')
    await Promise.resolve()
    ancienne.emettre('disconnected')
    jeton()
    await deplacement
    expect(voice.state).toBe('connected')
    expect(voice.channelId).toBe('cinema')
  })
})

describe('coupure du vocal', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    vi.spyOn(console, 'warn').mockImplementation(() => {})
    vi.spyOn(api, 'voiceToken').mockResolvedValue({ url: 'wss://lk', token: 't' } as never)
  })
  afterEach(async () => { await voice.leave(); vi.restoreAllMocks(); vi.useRealTimers(); salles.length = 0 })

  it('annonce la reconnexion dès que la liaison est perdue', async () => {
    await voice.join('vocal')
    salles[0].emettre('connectionstatechanged', 'signalReconnecting')
    expect(voice.reconnexion).toBe(true)
    salles[0].emettre('connectionstatechanged', 'connected')
    expect(voice.reconnexion).toBe(false)
  })
  it('après une coupure subie, revient seul dans le salon avec le son comme avant', async () => {
    await voice.join('vocal')
    await voice.toggleDeafen(false)
    salles[0].emettre('disconnected')
    expect(voice.state).toBe('idle')
    expect(voice.perdu?.motif).toContain('coupé')
    await vi.advanceTimersByTimeAsync(10)
    expect(voice.channelId).toBe('vocal')
    expect(voice.deafened).toBe(true)
    expect(voice.perdu).toBeNull()
  })
  it('s\'arrête après cinq essais et laisse « Rejoindre »', async () => {
    await voice.join('vocal')
    vi.mocked(api.voiceToken).mockClear().mockRejectedValue(new TypeError('Failed to fetch'))
    salles[0].emettre('disconnected')
    await vi.advanceTimersByTimeAsync(120_000)
    expect(api.voiceToken).toHaveBeenCalledTimes(5)
    expect(voice.retourAuto).toBe(false)
    expect(voice.perdu?.channelId).toBe('vocal')
    vi.mocked(api.voiceToken).mockResolvedValue({ url: 'wss://lk', token: 't' } as never)
    await voice.revenir()
    expect(voice.state).toBe('connected')
    expect(voice.perdu).toBeNull()
  })
  it('n\'insiste pas quand le serveur refuse l\'accès', async () => {
    await voice.join('vocal')
    vi.mocked(api.voiceToken).mockClear().mockRejectedValue(new ApiError(403, 'forbidden', 'non'))
    salles[0].emettre('disconnected')
    await vi.advanceTimersByTimeAsync(120_000)
    expect(api.voiceToken).toHaveBeenCalledTimes(1)
    expect(voice.retourAuto).toBe(false)
  })
  it('ne revient ni après un départ voulu, ni après une exclusion, ni quand un autre appareil a pris la place', async () => {
    await voice.join('vocal')
    salles[0].emettre('disconnected', 4)
    expect(voice.perdu).toBeNull()
    await voice.join('vocal')
    salles[1].emettre('disconnected', 2)
    expect(voice.perdu?.motif).toContain('autre appareil')
    await vi.advanceTimersByTimeAsync(120_000)
    expect(voice.state).toBe('idle')
    await voice.join('autre')
    expect(voice.perdu).toBeNull()
  })
})

describe('entrée ratée dans un salon', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    vi.spyOn(console, 'warn').mockImplementation(() => {})
  })
  afterEach(async () => { await voice.leave(); vi.restoreAllMocks(); vi.useRealTimers(); salles.length = 0 })

  it('le dit sans le texte du serveur, puis entre seul quand le vocal revient', async () => {
    const jeton = vi.spyOn(api, 'voiceToken').mockRejectedValue(new ApiError(503, '', 'Service Unavailable'))
    await voice.join('vocal')
    expect(voice.state).toBe('idle')
    expect(voice.perdu?.motif).toBe('Le vocal ne répond pas.')
    expect(voice.retourAuto).toBe(true)
    jeton.mockResolvedValue({ url: 'wss://lk', token: 't' } as never)
    await vi.advanceTimersByTimeAsync(4_000)
    expect(voice.state).toBe('connected')
    expect(voice.perdu).toBeNull()
  })
  it('un refus garde sa raison et ne se retente pas', async () => {
    const jeton = vi.spyOn(api, 'voiceToken').mockRejectedValue(new ApiError(409, 'voice_full', 'plein'))
    await voice.join('vocal')
    await vi.advanceTimersByTimeAsync(60_000)
    expect(jeton).toHaveBeenCalledTimes(1)
    expect(voice.error).toContain('complet')
    expect(voice.perdu).toBeNull()
  })
  it('« Annuler » pendant l’attente : la réponse tardive n’ouvre pas le salon', async () => {
    let rendre!: () => void
    vi.spyOn(api, 'voiceToken').mockImplementation(() => new Promise((r) => { rendre = () => r({ url: 'wss://lk', token: 't' } as never) }))
    const entree = voice.join('vocal')
    await vi.advanceTimersByTimeAsync(0)
    await voice.leave()
    rendre()
    await entree
    expect(voice.state).toBe('idle')
    expect(salles).toHaveLength(0)
  })
})

describe('push-to-talk dans un champ de texte', () => {
  const champ = document.createElement('textarea')
  const touche = (type: string, code: string, key: string) => champ.dispatchEvent(new KeyboardEvent(type, { code, key, bubbles: true }))
  beforeEach(async () => {
    document.body.append(champ)
    vi.spyOn(console, 'warn').mockImplementation(() => {})
    vi.spyOn(api, 'voiceToken').mockResolvedValue({ url: 'wss://lk', token: 't' } as never)
    prefs.ptt = true
    await voice.join('vocal')
  })
  afterEach(async () => { await voice.leave(); prefs.ptt = false; prefs.pttKey = 'KeyV'; champ.remove(); vi.restoreAllMocks(); salles.length = 0 })

  it('une touche qui n\'écrit rien ouvre le micro, une lettre reste du texte', () => {
    prefs.pttKey = 'F8'
    touche('keydown', 'F8', 'F8')
    expect(voice.talking).toBe(true)
    touche('keyup', 'F8', 'F8')
    expect(voice.talking).toBe(false)
    prefs.pttKey = 'KeyV'
    touche('keydown', 'KeyV', 'v')
    expect(voice.talking).toBe(false)
  })

  it('le raccourci du micro marche aussi en écrivant, une seule fois après un déplacement', async () => {
    await voice.move('autre')
    const couper = vi.spyOn(voice, 'toggleMute').mockResolvedValue(undefined as never)
    const appui = new KeyboardEvent('keydown', { code: 'KeyM', key: 'M', altKey: true, shiftKey: true, bubbles: true, cancelable: true })
    champ.dispatchEvent(appui)
    expect(couper).toHaveBeenCalledOnce()
    expect(appui.defaultPrevented).toBe(true)
    champ.dispatchEvent(new KeyboardEvent('keydown', { code: 'KeyM', key: 'm', bubbles: true }))
    expect(couper).toHaveBeenCalledOnce()
  })
})
