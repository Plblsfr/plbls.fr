import { prefs } from '../../../socle/lib/prefs.svelte'

const COUPE_HAUT = 7200

export async function capter(recevoir: (son: ArrayBuffer) => void, coupe: () => void): Promise<() => Promise<void>> {
  const ctx = new AudioContext()
  let micro: MediaStream | undefined
  const fermer = () => {
    micro?.getTracks().forEach((t) => t.stop())
    void ctx.close()
  }
  try {
    const module = import('./dictee.worklet?worker&url').then((w) => ctx.audioWorklet.addModule(w.default))
    module.catch(() => {})
    micro = await navigator.mediaDevices.getUserMedia({ audio: { deviceId: prefs.micId || undefined, channelCount: 1, echoCancellation: true, noiseSuppression: true, autoGainControl: true } })
    await module
    await ctx.resume()
    const filtre = new BiquadFilterNode(ctx, { type: 'lowpass', frequency: COUPE_HAUT })
    const prise = new AudioWorkletNode(ctx, 'dictee', { numberOfOutputs: 0, channelCount: 1, channelCountMode: 'explicit' })
    let vide = () => {}
    prise.port.onmessage = (e: MessageEvent<ArrayBuffer | null>) => (e.data ? recevoir(e.data) : vide())
    ctx.createMediaStreamSource(micro).connect(filtre).connect(prise)
    micro.getAudioTracks()[0].onended = coupe
    return async () => {
      await new Promise<void>((ok) => {
        vide = ok
        setTimeout(ok, 500)
        prise.port.postMessage('fin')
      })
      fermer()
    }
  } catch (e) {
    fermer()
    throw e
  }
}
