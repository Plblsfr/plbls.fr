import type { AudioProcessorOptions, Track, TrackProcessor } from 'livekit-client'
import { debug } from '../../../socle/lib/debuglog.svelte'

/** Niveau efficace d'un bloc d'échantillons (de -1 à 1) en dBFS ; -100 pour le silence. */
export function rmsDb(samples: ArrayLike<number>): number {
  if (!samples.length) return -100
  let sum = 0
  for (let i = 0; i < samples.length; i++) sum += samples[i] * samples[i]
  const rms = Math.sqrt(sum / samples.length)
  return rms < 1e-5 ? -100 : Math.max(-100, 20 * Math.log10(rms))
}

/** Force un nœud en mono de bout en bout : un signal à un canal est dupliqué à gauche et à droite en sortie (EST-141). */
export function forceMono<T extends AudioNode>(n: T): T {
  n.channelCount = 1
  n.channelCountMode = 'explicit'
  n.channelInterpretation = 'speakers'
  return n
}

export type MoteurBruit = 'deepfilternet' | 'rnnoise'

let deepFilterCompile: Promise<WebAssembly.Module> | undefined

function compilerDeepFilter(url: string) {
  deepFilterCompile ??= fetch(url)
    .then((r) => {
      if (!r.ok) throw new Error(`DeepFilterNet indisponible (${r.status})`)
      return r.arrayBuffer()
    })
    .then((b) => WebAssembly.compile(b))
    .catch((e) => {
      deepFilterCompile = undefined
      throw e
    })
  return deepFilterCompile
}

async function noeudDeepFilter(ctx: AudioContext): Promise<AudioWorkletNode> {
  if (ctx.sampleRate !== 48000) throw new Error(`DeepFilterNet demande 48 kHz, contexte à ${ctx.sampleRate} Hz`)
  const [worklet, wasm] = await Promise.all([import('./deepfilter.worklet?worker&url'), import('@lofcz/deepfilternet-web/df_bg.wasm?url')])
  const [wasmModule] = await Promise.all([compilerDeepFilter(wasm.default), ctx.audioWorklet.addModule(worklet.default)])
  return new AudioWorkletNode(ctx, 'deepfilternet-processor', {
    numberOfInputs: 1,
    numberOfOutputs: 1,
    channelCount: 1,
    channelCountMode: 'explicit',
    processorOptions: { wasmModule, attenuationLimit: 100 },
  })
}

async function noeudRnnoise(ctx: AudioContext) {
  const [lib, worklet, wasm, simd] = await Promise.all([
    import('@sapphi-red/web-noise-suppressor'),
    import('@sapphi-red/web-noise-suppressor/rnnoiseWorklet.js?url'),
    import('@sapphi-red/web-noise-suppressor/rnnoise.wasm?url'),
    import('@sapphi-red/web-noise-suppressor/rnnoise_simd.wasm?url'),
  ])
  await ctx.audioWorklet.addModule(worklet.default)
  const wasmBinary = await lib.loadRnnoise({ url: wasm.default, simdUrl: simd.default })
  return new lib.RnnoiseWorkletNode(ctx, { maxChannels: 1, wasmBinary })
}

/** Traitement du micro : suppression de bruit DeepFilterNet3 (WASM, local : bruit de fond, musique, clavier), RNNoise s'il ne peut pas tourner, puis gain réglable. Chargé à la demande. */
export class MicProcessor implements TrackProcessor<Track.Kind.Audio, AudioProcessorOptions> {
  name = 'estompe-mic'
  processedTrack?: MediaStreamTrack
  private nodes: AudioNode[] = []
  private rn?: { destroy(): void }
  private df?: AudioWorkletNode
  private economie = false
  moteur?: MoteurBruit
  private gain?: GainNode
  private gate?: GainNode
  private gateOpen = true
  private analyser?: AnalyserNode
  private buf?: Float32Array<ArrayBuffer>

  /** @param renforce active la suppression de bruit renforcée ; @param gain multiplicateur du volume (1 = inchangé, jusqu'à 3). */
  constructor(private renforce: boolean, private gainLevel = 1) {}

  setGain(v: number) {
    this.gainLevel = v
    if (this.gain) this.gain.gain.value = v
  }

  setEconomie(on: boolean) {
    this.economie = on
    this.df?.port.postMessage({ type: 'setEnabled', value: !on })
  }

  /**
   * Porte de la détection de voix : fermée, le micro envoie du silence (la piste reste publiée et mesurée,
   * ce qu'une coupure de la piste empêcherait).
   */
  setGate(open: boolean) {
    this.gateOpen = open
    if (this.gate && this.gate.context.state !== 'closed') this.gate.gain.setTargetAtTime(open ? 1 : 0, this.gate.context.currentTime, 0.01)
  }

  /** Niveau actuel du micro (après la suppression de bruit, avant le gain), en dBFS. */
  level(): number {
    if (!this.analyser || !this.buf) return -100
    this.analyser.getFloatTimeDomainData(this.buf)
    return rmsDb(this.buf)
  }

  async init(opts: AudioProcessorOptions) {
    const ctx = opts.audioContext
    const source = ctx.createMediaStreamSource(new MediaStream([opts.track]))
    const dest = forceMono(ctx.createMediaStreamDestination())
    const gain = forceMono(ctx.createGain())
    gain.gain.value = this.gainLevel
    this.gain = gain
    this.nodes = [source, gain, dest]
    let last: AudioNode = source
    if (this.renforce) {
      const node = forceMono(await this.noeudBruit(ctx))
      last.connect(node)
      last = node
      this.nodes.push(node)
    }
    const analyser = ctx.createAnalyser()
    analyser.fftSize = 1024
    last.connect(analyser)
    this.analyser = analyser
    this.buf = new Float32Array(analyser.fftSize)
    this.nodes.push(analyser)
    const gate = forceMono(ctx.createGain())
    gate.gain.value = this.gateOpen ? 1 : 0
    this.gate = gate
    this.nodes.push(gate)
    last.connect(gain).connect(gate).connect(dest)
    this.processedTrack = dest.stream.getAudioTracks()[0]
  }

  private async noeudBruit(ctx: AudioContext): Promise<AudioNode> {
    try {
      const node = await noeudDeepFilter(ctx)
      this.df = node
      if (this.economie) this.setEconomie(true)
      this.moteur = 'deepfilternet'
      return node
    } catch (e) {
      debug.log('warn', 'vocal', `DeepFilterNet indisponible, RNNoise à la place : ${e instanceof Error ? e.message : String(e)}`)
    }
    const node = await noeudRnnoise(ctx)
    this.rn = node
    this.moteur = 'rnnoise'
    return node
  }

  async restart(opts: AudioProcessorOptions) {
    await this.destroy()
    await this.init(opts)
  }

  async destroy() {
    this.rn?.destroy()
    this.nodes.forEach((n) => n.disconnect())
    this.nodes = []
    this.rn = undefined
    this.df = undefined
    this.moteur = undefined
    this.gain = undefined
    this.gate = undefined
    this.analyser = undefined
    this.buf = undefined
    this.processedTrack = undefined
  }
}
