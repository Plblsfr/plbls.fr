const TAUX = 16000

export class Echantillonneur {
  private position = 0
  private precedent = 0
  private pas: number

  constructor(taux: number) { this.pas = taux / TAUX }

  convertir(entree: Float32Array): number[] {
    const sortie: number[] = []
    for (; this.position < entree.length; this.position += this.pas) {
      const i = Math.floor(this.position)
      const avant = i ? entree[i - 1] : this.precedent
      const v = avant + (entree[i] - avant) * (this.position - i)
      sortie.push(Math.round(Math.max(-1, Math.min(1, v)) * 32767))
    }
    this.position -= entree.length
    this.precedent = entree[entree.length - 1] ?? this.precedent
    return sortie
  }
}
