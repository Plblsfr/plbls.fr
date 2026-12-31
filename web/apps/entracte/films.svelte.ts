import { filmsApi } from './api'
import type { CatalogueItem } from './entracte'
import { resumeKey, type FilmItem } from './films'

export const RELECTURE_MS = 60_000

class FilmsState {
  movies = $state(0)
  series = $state(0)
  seen = $state(0)
  resume = $state<FilmItem[]>([])
  readonly listes = new Map<string, { items: FilmItem[]; total: number }>()
  readonly catalogues = new Map<string, { items: CatalogueItem[]; page: number; encore: boolean; genres: string[]; le: number }>()
  private luLe = 0
  private tour = 0

  async refresh() {
    this.luLe = Date.now()
    try {
      const [movies, series] = await Promise.all([
        filmsApi.library({ kind: 'movie', limit: '1' }),
        filmsApi.library({ kind: 'series', limit: '1' }),
        this.relire(),
      ])
      this.movies = movies.total
      this.series = series.total
    } catch (e) { this.luLe = 0; throw e }
  }

  async relire() {
    await Promise.all([this.relireReprise(), filmsApi.seen().then((r) => { this.seen = r.total })])
  }

  async relireReprise() {
    const tour = ++this.tour
    const { items } = await filmsApi.resume()
    if (tour === this.tour) this.resume = items
  }

  async naviguer(avant: string | undefined | null, vers: string | undefined) {
    if (vers === 'watch') return
    if (avant === null || avant === 'watch' || Date.now() - this.luLe >= RELECTURE_MS) await this.refresh()
  }

  async retirerReprise(item: FilmItem) {
    const cle = resumeKey(item)
    const avant = this.resume
    this.tour++
    this.resume = avant.filter((i) => resumeKey(i) !== cle)
    try { await filmsApi.removeResume(item.id) } catch (e) {
      const restants = new Set(this.resume.map((i) => i.id))
      this.resume = avant.filter((i) => resumeKey(i) === cle || restants.has(i.id))
      throw e
    }
    void this.relireReprise().catch(() => {})
  }
}

export const films = new FilmsState()
