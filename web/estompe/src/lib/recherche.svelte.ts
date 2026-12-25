import { messageOf } from './ui'

export const DELAI_RECHERCHE = 250

export class RechercheVive<T> {
  resultats = $state.raw<T[] | null>(null)
  enCours = $state(false)
  erreur = $state('')
  #source: (q: string) => Promise<T[]>
  #min: number
  #q = ''
  #tour = 0
  #promesse: Promise<T[]> | undefined

  constructor(source: (q: string) => Promise<T[]>, min = 1) {
    this.#source = source
    this.#min = min
  }

  vider() {
    this.#tour++
    this.#promesse = undefined
    this.resultats = null
    this.enCours = false
    this.erreur = ''
  }

  lancer(saisie: string): Promise<T[]> {
    const q = saisie.trim()
    if (q.length < this.#min) {
      this.vider()
      return Promise.resolve([])
    }
    if (this.#promesse && q === this.#q) return this.#promesse
    const mien = ++this.#tour
    this.#q = q
    this.enCours = true
    this.erreur = ''
    this.#promesse = this.#source(q).then((r) => {
      if (mien !== this.#tour) return []
      this.resultats = r
      this.enCours = false
      return r
    }, (e) => {
      if (mien !== this.#tour) return []
      this.vider()
      this.erreur = messageOf(e, 'La recherche ne répond pas.')
      return []
    })
    return this.#promesse
  }

  relancer(saisie: string): Promise<T[]> {
    this.#promesse = undefined
    return this.lancer(saisie)
  }

  async premier(saisie: string, ouvrir: (r: T) => void) {
    const [r] = await this.lancer(saisie)
    if (r) ouvrir(r)
  }
}
