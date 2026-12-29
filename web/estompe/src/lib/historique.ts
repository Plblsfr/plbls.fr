import { fermerDerniere, nombreOuvertes, surOuvertes } from '@plbls/ui-svelte'

interface Etape { i: number; couche: number; avant?: string; origine?: number }

const ANNEXES = /^#\/(?:s\/[^/]+\/)?parametres(?:[/?]|$)/
export const estAnnexe = (hash: string) => ANNEXES.test(hash)
export const cheminDe = (hash: string) => (hash || '#/').split('?')[0]
export const normaliser = (href: string) => new URL(href, 'http://plbls/').hash

const lire = (): Etape | undefined => (history.state as { etape?: Etape } | null)?.etape
interface Navigation { canGoForward: boolean; currentEntry: { index: number }; entries(): { key: string }[]; traverseTo(key: string): { committed: Promise<unknown>; finished: Promise<unknown> } }
const navigation = () => (window as unknown as { navigation?: Navigation }).navigation
const peutAvancer = () => !!navigation()?.canGoForward

function reculer(pas: number) {
  const nav = navigation()
  const cible = nav?.entries()[nav.currentEntry.index - pas]
  if (!nav || !cible) return history.go(-pas)
  const { committed, finished } = nav.traverseTo(cible.key)
  for (const fin of [committed, finished]) fin.catch(() => {})
}

export class Historique {
  private adresse = location.hash
  private ici: Etape = lire() ?? { i: 0, couche: 0 }
  private etapesDevant = 0
  private enCours = false
  private prevu = false
  private parFenetre = false
  private suite: Array<() => void> = []

  constructor(private arriver: (hash: string) => void) {
    this.ecrire(this.adresse)
    window.addEventListener('popstate', this.bouger)
    window.addEventListener('hashchange', this.bouger)
  }

  suivreFenetres() {
    if (this.parFenetre) return
    this.parFenetre = true
    surOuvertes(this.prevoir)
    this.prevoir()
  }

  pousser(href: string) {
    this.apres(() => {
      const { i, couche, origine } = this.ici
      this.ici = { i: couche ? i : i + 1, couche: 0, avant: this.adresse, ...(estAnnexe(href) ? { origine: origine ?? i - couche } : {}) }
      this.adresse = normaliser(href)
      if (couche) this.ecrire(href)
      else history.pushState({ etape: this.ici }, '', href)
      this.etapesDevant = 0
      this.prevoir()
    })
  }

  remplacer(href: string) {
    this.apres(() => {
      this.adresse = normaliser(href)
      this.ecrire(href)
    })
  }

  vientDe(chemin: string): boolean {
    return this.ici.avant !== undefined && cheminDe(this.ici.avant) === chemin
  }

  revenir(): boolean {
    if (this.ici.i <= this.ici.couche) return false
    this.apres(() => reculer(this.ici.couche + 1))
    return true
  }

  quitterAnnexe(): boolean {
    if (this.ici.origine === undefined) return false
    this.apres(() => reculer(this.ici.i - this.ici.origine!))
    return true
  }

  partir(f: () => void) {
    setTimeout(() => {
      this.accorder()
      this.apres(f)
    })
  }

  private apres(f: () => void) {
    if (this.enCours) this.suite.push(f)
    else f()
  }

  private ecrire(href: string) {
    try { history.replaceState({ ...(history.state as object | null), etape: this.ici }, '', href || `${location.pathname}${location.search}`) } catch { return }
  }

  private bouger = () => {
    const etape = lire()
    const hash = location.hash
    if (etape?.i === this.ici.i && hash === this.adresse) return
    const avant = this.ici
    this.ici = etape ?? { i: avant.i + 1, couche: 0, avant: this.adresse, ...(estAnnexe(hash) ? { origine: avant.origine ?? avant.i - avant.couche } : {}) }
    const demande = this.enCours && !!etape
    this.enCours = false
    if (demande) {
      if (hash !== this.adresse) this.ecrire(this.adresse)
      for (const f of this.suite.splice(0)) this.apres(f)
      this.prevoir()
      return
    }
    if (etape && etape.i < avant.i && etape.i >= avant.i - avant.couche) {
      if (hash !== this.adresse) this.ecrire(this.adresse)
      this.etapesDevant += avant.couche - etape.couche
      if (!fermerDerniere() && !etape.couche) reculer(1)
      this.prevoir()
      return
    }
    this.etapesDevant = 0
    if (!etape) this.ecrire(hash)
    if (hash !== this.adresse) {
      this.adresse = hash
      this.arriver(hash)
    }
    if (this.ici.couche && this.ici.i > avant.i && peutAvancer()) history.go(1)
    else this.prevoir()
  }

  private prevoir = () => {
    if (!this.parFenetre || this.prevu) return
    this.prevu = true
    setTimeout(this.accorder)
  }

  private accorder = () => {
    this.prevu = false
    if (!this.parFenetre || this.enCours) return
    const manque = nombreOuvertes() - this.ici.couche
    const devant = Math.min(manque, this.etapesDevant)
    this.etapesDevant = 0
    if (manque < 0 || devant > 0) {
      this.enCours = true
      if (manque < 0) reculer(-manque)
      else history.go(devant)
      return
    }
    for (let n = 0; n < manque; n++) {
      this.ici = { ...this.ici, i: this.ici.i + 1, couche: this.ici.couche + 1 }
      history.pushState({ etape: this.ici }, '')
    }
  }
}
