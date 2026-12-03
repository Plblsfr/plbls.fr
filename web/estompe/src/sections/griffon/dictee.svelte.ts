import type { DicteeDriver } from '../../lib/platform'

export const LANGUE = 'fr-FR'

export class Dictee {
  disponible = $state(false)
  actif = $state(false)
  partiel = $state('')
  erreur = $state('')
  private stop: (() => Promise<void>) | null = null
  private tour = 0

  constructor(private pilote: () => DicteeDriver | undefined) {}

  async verifier() {
    const p = this.pilote()
    try { this.disponible = !!p && (await p.disponible(LANGUE)) } catch { this.disponible = false }
    return this.disponible
  }

  async demarrer(final: (texte: string) => void) {
    const p = this.pilote()
    if (!p || this.actif) return
    const tour = ++this.tour
    this.erreur = ''
    this.partiel = ''
    this.actif = true
    try {
      this.stop = await p.demarrer(LANGUE, {
        partiel: (t) => { if (tour === this.tour) this.partiel = t },
        final: (t) => {
          if (tour !== this.tour) return
          this.partiel = ''
          const propre = t.trim()
          if (propre) final(propre)
        },
        fin: (e) => {
          if (tour !== this.tour) return
          this.actif = false
          this.partiel = ''
          this.stop = null
          if (e) this.erreur = e
        },
      })
    } catch (e) {
      if (tour !== this.tour) return
      this.actif = false
      this.erreur = e instanceof Error ? e.message : String(e)
    }
  }

  async arreter() {
    const s = this.stop
    this.stop = null
    if (s) {
      try { await s() } catch { }
    }
    this.actif = false
  }
}
