import { Echantillonneur } from './dictee-echantillons'

declare const sampleRate: number
declare class AudioWorkletProcessor { port: MessagePort }
declare function registerProcessor(nom: string, classe: new () => AudioWorkletProcessor): void

const TRAME = 1600

registerProcessor('dictee', class extends AudioWorkletProcessor {
  private echantillonneur = new Echantillonneur(sampleRate)
  private attente: number[] = []
  private finie = false

  constructor() {
    super()
    this.port.onmessage = () => {
      this.finie = true
      if (this.attente.length) this.envoyer(this.attente.length)
      this.port.postMessage(null)
    }
  }

  private envoyer(n: number) {
    const son = Int16Array.from(this.attente.splice(0, n)).buffer
    this.port.postMessage(son, [son])
  }

  process([entree]: Float32Array[][]) {
    if (entree[0] && !this.finie) this.attente.push(...this.echantillonneur.convertir(entree[0]))
    while (this.attente.length >= TRAME) this.envoyer(TRAME)
    return !this.finie
  }
})
