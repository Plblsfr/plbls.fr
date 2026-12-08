import { afterEach, describe, expect, it, vi } from 'vitest'
import { voice } from './voice.svelte'
import { api } from '../../lib/api'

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
  emettre(evt: string) { for (const f of this.ecouteurs.get(evt) ?? []) f() }
  async connect() {}
  async disconnect() { this.emettre('disconnected') }
}

vi.mock('livekit-client', () => ({
  Room: FausseSalle,
  RoomEvent: new Proxy({}, { get: (_, k) => String(k).toLowerCase() }),
  Track: { Kind: { Audio: 'audio', Video: 'video' }, Source: { Microphone: 'microphone', ScreenShare: 'screen_share', Camera: 'camera' } },
}))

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
