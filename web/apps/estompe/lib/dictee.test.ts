import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const m = vi.hoisted(() => ({
  app: { blocks: ['dictee'] as string[] | undefined, connection: 'open', on: () => true },
  recevoir: (_: ArrayBuffer) => {},
  couper: vi.fn(async () => {}),
  capter: vi.fn(),
  notify: { fail: vi.fn(), info: vi.fn(), ok: vi.fn() },
  local: { installe: false },
  driver: undefined as unknown,
}))
vi.mock('./store.svelte', () => ({ app: m.app }))
vi.mock('./api', () => ({ API_URL: 'http://x', api: { wsTicket: vi.fn(async () => ({ ticket: 't' })) } }))
vi.mock('./dictee-son', () => ({ capter: m.capter }))
vi.mock('../../../socle/lib/ui', () => ({ notify: m.notify }))
vi.mock('../../../socle/lib/platform', () => ({ platform: { micHelp: ' Aide.', get dictee() { return m.driver } } }))

class FauxWs {
  static OPEN = 1
  static tous: FauxWs[] = []
  readyState = 1
  envois: unknown[] = []
  onopen?: () => void
  onclose?: () => void
  onmessage?: (e: { data: string }) => void
  constructor(readonly url: string) { FauxWs.tous.push(this) }
  send(x: unknown) { this.envois.push(x) }
  close() { this.readyState = 3 }
  dire(texte: string, fin = false) { this.onmessage?.({ data: JSON.stringify({ texte, fin }) }) }
}

const son = (n: number) => new Uint8Array([n]).buffer
const attendre = () => new Promise((ok) => setTimeout(ok, 0))
const charger = async () => { vi.resetModules(); return import('./dictee.svelte') }

function pilote() {
  const flux = { ajouter: vi.fn(), terminer: vi.fn(), abandonner: vi.fn() }
  let dire: (t: string, fin: boolean) => void = () => {}
  const ouvrir = vi.fn(async (r: typeof dire) => { dire = r; return flux })
  m.driver = { etat: async () => ({ installe: true, taille: 700e6 }), ouvrir }
  return { flux, ouvrir, dire: (t: string, fin = false) => dire(t, fin) }
}

beforeEach(() => {
  FauxWs.tous = []
  vi.stubGlobal('WebSocket', FauxWs)
  vi.stubGlobal('navigator', { mediaDevices: {} })
  m.app.connection = 'open'
  m.driver = undefined
  m.capter.mockImplementation(async (r: typeof m.recevoir) => { m.recevoir = r; return m.couper })
})
afterEach(() => { vi.unstubAllGlobals(); vi.clearAllMocks() })

describe('dictée', () => {
  it('garde le son dit avant l’ouverture et remplace le texte', async () => {
    const { Dictee } = await charger()
    const d = new Dictee()
    const textes: string[] = []
    void d.demarrer((t) => { textes.push(t); return true })
    m.recevoir(son(1))
    await attendre()
    const ws = FauxWs.tous[0]
    expect(ws.url).toBe('ws://x/ws/dictee?ticket=t')
    ws.onopen!()
    await attendre()
    m.recevoir(son(2))
    expect(ws.envois).toEqual([son(1), son(2)])
    ws.dire('bon')
    ws.dire('bonjour')
    const fin = d.arreter()
    await attendre()
    expect(m.couper).toHaveBeenCalled()
    expect(ws.envois.at(-1)).toBe('fin')
    ws.dire('bonjour.', true)
    await fin
    expect(textes).toEqual(['bon', 'bonjour', 'bonjour.'])
    expect(d.phase).toBe('repos')
  })

  it('rejoue tout le son sur l’appareil quand la connexion tombe, sans raccourcir le texte affiché', async () => {
    const local = pilote()
    const { Dictee } = await charger()
    const d = new Dictee()
    await attendre()
    const textes: string[] = []
    void d.demarrer((t) => { textes.push(t); return true })
    m.recevoir(son(1))
    await attendre()
    FauxWs.tous[0].onopen!()
    await attendre()
    FauxWs.tous[0].dire('un deux')
    m.recevoir(son(2))
    FauxWs.tous[0].onclose!()
    await attendre()
    expect(local.flux.ajouter.mock.calls.map((c) => c[0])).toEqual([son(1), son(2)])
    local.dire('un')
    local.dire('un deux trois')
    void d.arreter()
    await attendre()
    expect(local.flux.terminer).toHaveBeenCalled()
    local.dire('un deux trois', true)
    expect(textes).toEqual(['un deux', 'un deux trois', 'un deux trois'])
    expect(m.notify.fail).not.toHaveBeenCalled()
  })

  it('sans modèle, garde le texte reçu et prévient', async () => {
    const { Dictee } = await charger()
    const d = new Dictee()
    void d.demarrer(() => true)
    await attendre()
    FauxWs.tous[0].onopen!()
    await attendre()
    FauxWs.tous[0].dire('un')
    FauxWs.tous[0].onclose!()
    await attendre()
    expect(d.phase).toBe('repos')
    expect(m.couper).toHaveBeenCalled()
    expect(m.notify.fail).toHaveBeenCalledWith(expect.stringContaining('gardé'), undefined)
  })

  it('l’IA locale ne passe jamais par le serveur', async () => {
    const { Dictee } = await charger()
    expect(new Dictee(true).visible).toBe(false)
    const local = pilote()
    const { Dictee: Avec } = await charger()
    const d = new Avec(true)
    await attendre()
    await d.demarrer(() => true)
    expect(local.ouvrir).toHaveBeenCalled()
    expect(FauxWs.tous).toHaveLength(0)
    d.abandonner()
    expect(local.flux.abandonner).toHaveBeenCalled()
  })

  it('dit pourquoi elle est grisée', async () => {
    const { Dictee } = await charger()
    const d = new Dictee()
    expect(d.raison).toBe('')
    m.app.connection = 'closed'
    expect(d.raison).toMatch(/connexion/)
    await d.demarrer(() => true)
    expect(m.capter).not.toHaveBeenCalled()
  })

  it('explique un micro refusé', async () => {
    m.capter.mockRejectedValue(new DOMException('', 'NotAllowedError'))
    const { Dictee } = await charger()
    const d = new Dictee()
    await d.demarrer(() => true)
    expect(m.notify.fail).toHaveBeenCalledWith('Accès au micro refusé. Aide.', undefined)
    expect(d.phase).toBe('repos')
  })
})
