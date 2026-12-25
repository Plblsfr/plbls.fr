import { messageOf } from './ui'

export class Lecture<T> {
  data = $state.raw<T | null>(null)
  erreur = $state('')
  private tour = 0

  constructor(private source: () => Promise<T>, private phrase = 'Impossible de lire cette liste pour le moment.') {}

  lire = async (): Promise<void> => {
    const tour = ++this.tour
    try {
      const lu = await this.source()
      if (tour !== this.tour) return
      this.data = lu
      this.erreur = ''
    } catch (e) {
      if (tour === this.tour) this.erreur = messageOf(e, this.phrase)
    }
  }

  recommencer = (): Promise<void> => {
    this.data = null
    this.erreur = ''
    return this.lire()
  }
}
