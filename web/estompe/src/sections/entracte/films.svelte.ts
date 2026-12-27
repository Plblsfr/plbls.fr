import { entracteApi, filmsApi } from '../../lib/api'
import type { CatalogueItem } from './entracte'
import { resumeKey, type FilmItem } from './films'

export const RELECTURE_MS = 60_000
export const SUIVI_ADMIN_MS = 120_000

export interface Etape { section: string | undefined; admin: boolean }

class FilmsState {
  movies = $state(0)
  series = $state(0)
  seen = $state(0)
  resume = $state<FilmItem[]>([])
  readonly listes = new Map<string, { items: FilmItem[]; total: number }>()
  readonly catalogues = new Map<string, { items: CatalogueItem[]; page: number; encore: boolean; genres: string[]; le: number }>()
  pending = $state(0)
  private luLe = 0
  private suiviJusque = 0
  private tour = 0

  async refresh(admin = false) {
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
    if (admin) this.pending = (await entracteApi.adminRequests({ state: 'en_attente' }).catch(() => ({ items: [] }))).items.length
  }

  async relire() {
    await Promise.all([this.relireReprise(), filmsApi.seen().then((r) => { this.seen = r.total })])
  }

  async relireReprise() {
    const tour = ++this.tour
    const { items } = await filmsApi.resume()
    if (tour === this.tour) this.resume = items
  }

  async naviguer(avant: Etape | null, vers: Etape) {
    if (vers.section === 'watch') return
    const maintenant = Date.now()
    if (avant?.section === 'admin' && vers.section !== 'admin') this.suiviJusque = maintenant + SUIVI_ADMIN_MS
    const perime = maintenant < this.suiviJusque || maintenant - this.luLe >= RELECTURE_MS
    if (!avant || avant.section === 'watch' || avant.admin !== vers.admin || perime) await this.refresh(vers.admin)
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
