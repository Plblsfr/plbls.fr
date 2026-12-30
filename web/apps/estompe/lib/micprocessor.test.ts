import { afterEach, describe, expect, it, vi } from 'vitest'
import { MicProcessor, rmsDb } from './micprocessor'

vi.mock('./deepfilter.worklet?worker&url', () => ({ default: '/deepfilter.worklet.js' }))
vi.mock('@lofcz/deepfilternet-web/df_bg.wasm?url', () => ({ default: '/df_bg.wasm' }))
vi.mock('@sapphi-red/web-noise-suppressor/rnnoiseWorklet.js?url', () => ({ default: '/rnnoise.worklet.js' }))
vi.mock('@sapphi-red/web-noise-suppressor/rnnoise.wasm?url', () => ({ default: '/rnnoise.wasm' }))
vi.mock('@sapphi-red/web-noise-suppressor/rnnoise_simd.wasm?url', () => ({ default: '/rnnoise_simd.wasm' }))
vi.mock('@sapphi-red/web-noise-suppressor', () => ({
  loadRnnoise: async () => new ArrayBuffer(8),
  RnnoiseWorkletNode: class {
    kind = 'rnnoise'
    connect = (x: unknown) => x
    disconnect() {}
    destroy() {}
  },
}))

describe('rmsDb', () => {
  it('silence', () => {
    expect(rmsDb([])).toBe(-100)
    expect(rmsDb(new Float32Array(512))).toBe(-100)
  })
  it('pleine échelle ≈ -3 dBFS pour une sinusoïde', () => {
    const s = Array.from({ length: 4800 }, (_, i) => Math.sin((2 * Math.PI * 440 * i) / 48000))
    expect(rmsDb(s)).toBeCloseTo(-3.01, 1)
  })
  it('une amplitude 10× plus faible vaut 20 dB de moins', () => {
    const loud = Array.from({ length: 4800 }, (_, i) => 0.5 * Math.sin((2 * Math.PI * 440 * i) / 48000))
    const soft = loud.map((x) => x / 10)
    expect(rmsDb(loud) - rmsDb(soft)).toBeCloseTo(20, 1)
  })
})

const mockNode = () => ({ connect: (x: AudioNode) => x, disconnect() {}, gain: { value: 1, setTargetAtTime() {} }, fftSize: 0 }) as unknown as AudioNode

function faussesApi(sampleRate: number, wasmOk = true) {
  const modules: string[] = []
  const fetchs: string[] = []
  const ctx = {
    sampleRate,
    audioWorklet: { addModule: async (u: string) => void modules.push(u) },
    createMediaStreamSource: mockNode,
    createGain: mockNode,
    createAnalyser: mockNode,
    createMediaStreamDestination: () => Object.assign(mockNode(), { stream: { getAudioTracks: () => [{}] } }),
  }
  const noeuds: { nom: string; options: AudioWorkletNodeOptions }[] = []
  const messages: unknown[] = []
  vi.stubGlobal('MediaStream', class {})
  vi.stubGlobal('AudioWorkletNode', class {
    port = { postMessage: (m: unknown) => void messages.push(m) }
    connect = (x: unknown) => x
    disconnect() {}
    constructor(_ctx: unknown, nom: string, options: AudioWorkletNodeOptions) { noeuds.push({ nom, options }) }
  })
  vi.stubGlobal('fetch', async (u: string) => {
    fetchs.push(u)
    return wasmOk ? new Response(new Uint8Array(8)) : new Response(null, { status: 404 })
  })
  vi.spyOn(WebAssembly, 'compile').mockResolvedValue({} as WebAssembly.Module)
  return { ctx, modules, fetchs, noeuds, messages }
}

describe('MicProcessor', () => {
  afterEach(() => {
    vi.unstubAllGlobals()
    vi.restoreAllMocks()
  })

  it('mode renforcé : DeepFilterNet3 à 48 kHz, en mono, sans limite d\'atténuation', async () => {
    const f = faussesApi(48000)
    const p = new MicProcessor(true)
    await p.init({ audioContext: f.ctx, track: {} } as never)
    expect(p.moteur).toBe('deepfilternet')
    expect(f.modules).toEqual(['/deepfilter.worklet.js'])
    expect(f.noeuds).toHaveLength(1)
    expect(f.noeuds[0].nom).toBe('deepfilternet-processor')
    expect([f.noeuds[0].options.channelCount, f.noeuds[0].options.channelCountMode]).toEqual([1, 'explicit'])
    expect(f.noeuds[0].options.processorOptions.attenuationLimit).toBe(100)
    await p.destroy()
    expect(p.moteur).toBeUndefined()
  })

  it('en économie, DeepFilterNet3 laisse passer le son sans calcul, même recréé entre-temps', async () => {
    const f = faussesApi(48000)
    const p = new MicProcessor(true)
    await p.init({ audioContext: f.ctx, track: {} } as never)
    expect(f.messages).toEqual([])
    p.setEconomie(true)
    await p.restart({ audioContext: f.ctx, track: {} } as never)
    p.setEconomie(false)
    expect(f.messages).toEqual([false, false, true].map((value) => ({ type: 'setEnabled', value })))
  })

  it('le module WASM de DeepFilterNet3 n\'est téléchargé et compilé qu\'une fois', async () => {
    vi.resetModules()
    const { MicProcessor } = await import('./micprocessor')
    const f = faussesApi(48000)
    const p = new MicProcessor(true)
    await p.init({ audioContext: f.ctx, track: {} } as never)
    await p.restart({ audioContext: f.ctx, track: {} } as never)
    await new MicProcessor(true).init({ audioContext: f.ctx, track: {} } as never)
    expect(f.noeuds).toHaveLength(3)
    expect(f.fetchs).toEqual(['/df_bg.wasm'])
    expect(WebAssembly.compile).toHaveBeenCalledTimes(1)
  })

  it('WASM introuvable : RNNoise pour cet appel, nouvel essai de DeepFilterNet3 au suivant', async () => {
    vi.resetModules()
    const { MicProcessor } = await import('./micprocessor')
    const echec = faussesApi(48000, false)
    const p = new MicProcessor(true)
    await p.init({ audioContext: echec.ctx, track: {} } as never)
    expect(p.moteur).toBe('rnnoise')
    const ok = faussesApi(48000)
    await p.restart({ audioContext: ok.ctx, track: {} } as never)
    expect(p.moteur).toBe('deepfilternet')
    expect(ok.fetchs).toEqual(['/df_bg.wasm'])
  })

  it('hors 48 kHz, RNNoise remplace DeepFilterNet3', async () => {
    const f = faussesApi(44100)
    const p = new MicProcessor(true)
    await p.init({ audioContext: f.ctx, track: {} } as never)
    expect(p.moteur).toBe('rnnoise')
    expect(f.noeuds).toHaveLength(0)
    expect(f.modules).toEqual(['/rnnoise.worklet.js'])
  })

  it('sans suppression renforcée, aucun moteur n\'est chargé', async () => {
    const f = faussesApi(48000)
    const p = new MicProcessor(false)
    await p.init({ audioContext: f.ctx, track: {} } as never)
    expect(p.moteur).toBeUndefined()
    expect(f.modules).toEqual([])
  })

  it('publie une piste mono : chaque nœud est forcé à un canal', async () => {
    const made: AudioNode[] = []
    const gains: AudioNode[] = []
    const node = () => {
      const n = { connect: (x: AudioNode) => x, disconnect() {}, gain: { value: 1, setTargetAtTime() {} }, fftSize: 0 } as unknown as AudioNode
      made.push(n)
      return n
    }
    const ctx = {
      createMediaStreamSource: node,
      createGain: () => {
        const g = node()
        gains.push(g)
        return g
      },
      createAnalyser: node,
      createMediaStreamDestination: () => Object.assign(node(), { stream: { getAudioTracks: () => [{}] } }),
    }
    vi.stubGlobal('MediaStream', class {})
    await new MicProcessor(false).init({ audioContext: ctx, track: {} } as never)
    const dest = made.find((n) => 'stream' in n)!
    expect([dest.channelCount, dest.channelCountMode]).toEqual([1, 'explicit'])
    expect(gains.length).toBe(2)
    expect(gains.every((n) => n.channelCount === 1 && n.channelCountMode === 'explicit')).toBe(true)
  })
})
