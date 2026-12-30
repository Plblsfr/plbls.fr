import { octets } from '@plbls/ui-svelte'
import { api, API_URL } from './api'
import { capter } from './dictee-son'
import { platform, type FluxDictee, type TexteDicte } from '../../../socle/lib/platform'
import { wsUrl } from './realtime'
import { app } from './store.svelte'
import { notify } from '../../../socle/lib/ui'

const TRAMES_MAX = 2950
const OUVERTURE_MAX = 5000
const FIN_MAX = 15_000
const SURVEILLANCE = 3000

type Source = (recevoir: TexteDicte, perdu: () => void) => Promise<FluxDictee>
interface Prise {
  sons: ArrayBuffer[]
  ecrire: (texte: string) => boolean
  dernier: string
  flux?: FluxDictee
  arretee: boolean
  coupee: boolean
  couper?: () => Promise<void>
  fini: Promise<void>
  finir: () => void
}

const enLigne = () => !!app.blocks && app.on('dictee') && app.connection === 'open'
const erreurLue = (e: unknown) => (e instanceof Error ? e.message : String(e))

class ModeleDictee {
  installe = $state(false)
  taille = $state(0)
  avancee = $state<{ recu: number; total: number | null } | null>(null)
  pourcent = $derived(this.avancee ? Math.floor((this.avancee.recu / (this.avancee.total || this.taille || 1)) * 100) : 0)
  private lu = false

  lire() {
    if (this.lu || !platform.dictee) return
    this.lu = true
    void this.relire()
  }

  private async relire() {
    try {
      const e = await platform.dictee!.etat()
      this.installe = e.installe
      this.taille = e.taille
    } catch { this.lu = false }
  }

  async installer() {
    if (this.avancee || !platform.dictee) return
    let annule = false
    this.annuler = () => { annule = true; void platform.dictee?.annuler() }
    this.avancee = { recu: 0, total: this.taille }
    try {
      await platform.dictee.installer((a) => (this.avancee = a))
      notify.ok('La dictée est installée sur cet appareil')
    } catch (e) {
      if (!annule) notify.fail(`La dictée n’a pas pu être installée : ${erreurLue(e)}`)
    }
    await this.relire()
    this.avancee = null
  }

  annuler = () => {}

  async supprimer() {
    try { await platform.dictee?.supprimer() } catch (e) { notify.fail(`La dictée n’a pas pu être supprimée : ${erreurLue(e)}`) }
    await this.relire()
  }

  get poids() { return octets(this.taille) }
}

export const modeleDictee = new ModeleDictee()

const serveur: Source = async (recevoir, perdu) => {
  let fini = false
  let ws: WebSocket | undefined
  let echouer = () => {}
  const ouverte = new Promise<never>((_, non) => { echouer = () => non(new Error('serveur injoignable')) })
  ouverte.catch(() => {})
  const fermer = () => {
    fini = true
    clearTimeout(garde)
    clearInterval(veille)
    ws?.close()
  }
  const rompre = () => {
    if (fini) return
    fermer()
    echouer()
    perdu()
  }
  let garde = setTimeout(rompre, OUVERTURE_MAX)
  let absences = 0
  const veille = setInterval(() => { absences = app.connection === 'open' ? 0 : absences + 1; if (absences > 1) rompre() }, SURVEILLANCE)
  const connecter = async () => {
    const { ticket } = await api.wsTicket()
    if (fini) return
    const s = (ws = new WebSocket(`${wsUrl(API_URL)}/dictee?ticket=${encodeURIComponent(ticket)}`))
    s.onclose = s.onerror = rompre
    s.onmessage = (e: MessageEvent<string>) => {
      const { texte, fin } = JSON.parse(e.data) as { texte: string; fin: boolean }
      if (fin) fermer()
      recevoir(texte, fin)
    }
    await new Promise<void>((ok) => (s.onopen = () => ok()))
    clearTimeout(garde)
  }
  try { await Promise.race([connecter(), ouverte]) } catch (e) { fermer(); throw e }
  return {
    ajouter: (son) => { if (ws?.readyState === WebSocket.OPEN) ws.send(son) },
    terminer: () => { if (ws?.readyState === WebSocket.OPEN) ws.send('fin'); garde = setTimeout(rompre, FIN_MAX) },
    abandonner: fermer,
  }
}

let enCours: Dictee | null = null

export class Dictee {
  phase = $state<'repos' | 'ecoute' | 'fin'>('repos')
  private prise: Prise | null = null

  constructor(readonly surAppareil = false) { modeleDictee.lire() }

  get actif() { return this.phase !== 'repos' }

  get visible() { return !!platform.dictee || (!this.surAppareil && !!app.blocks && app.on('dictee')) }

  private get sources(): Source[] {
    const s: Source[] = !this.surAppareil && enLigne() ? [serveur] : []
    if (platform.dictee && modeleDictee.installe) s.push(platform.dictee.ouvrir)
    return s
  }

  get aInstaller() { return !!platform.dictee && !modeleDictee.avancee && !this.sources.length }

  get raison() {
    if (this.sources.length) return navigator.mediaDevices ? '' : 'Ce navigateur ne donne pas accès au micro'
    if (modeleDictee.avancee) return `La dictée se télécharge : ${modeleDictee.pourcent} %`
    return platform.dictee ? `La dictée n’est pas encore sur cet appareil (${modeleDictee.poids})` : 'La dictée a besoin d’une connexion'
  }

  async demarrer(ecrire: Prise['ecrire']) {
    if (this.prise || this.raison) return
    if (enCours !== this) void enCours?.arreter()
    enCours = this
    let finir = () => {}
    const fini = new Promise<void>((ok) => (finir = ok))
    const p: Prise = { sons: [], ecrire, dernier: '', arretee: false, coupee: false, fini, finir }
    this.prise = p
    this.phase = 'ecoute'
    void this.brancher(p, this.sources)
    try {
      const couper = await capter((son) => {
        if (p !== this.prise) return
        p.sons.push(son)
        p.flux?.ajouter(son)
        if (p.sons.length === TRAMES_MAX) { notify.info('La dictée s’arrête au bout de 5 minutes'); void this.arreter() }
      }, () => void this.arreter())
      if (p !== this.prise) return void couper()
      p.couper = couper
      if (p.arretee) await this.couperMicro(p)
    } catch (e) {
      const refuse = e instanceof DOMException && (e.name === 'NotAllowedError' || e.name === 'SecurityError')
      this.clore(p, refuse ? `Accès au micro refusé.${platform.micHelp}` : 'Micro inutilisable. Vérifie qu’il est branché.')
    }
  }

  async arreter() {
    const p = this.prise
    if (!p) return
    if (!p.arretee) {
      p.arretee = true
      this.phase = 'fin'
      if (p.couper) await this.couperMicro(p)
    }
    await p.fini
  }

  abandonner() { if (this.prise) this.clore(this.prise) }

  private async couperMicro(p: Prise) {
    const couper = p.couper
    p.couper = undefined
    await couper?.()
    p.coupee = true
    p.flux?.terminer()
  }

  private async brancher(p: Prise, [source, ...autres]: Source[]) {
    if (!source) {
      const suite = p.dernier ? 'La dictée s’est coupée. Le texte déjà écrit est gardé.' : 'La dictée est occupée ou injoignable. Réessaie dans un moment.'
      return this.clore(p, suite)
    }
    let perdue = false
    const perdre = () => {
      if (perdue || p !== this.prise) return
      perdue = true
      p.flux?.abandonner()
      p.flux = undefined
      void this.brancher(p, autres)
    }
    try {
      const flux = await source((texte, fin) => {
        if (perdue || p !== this.prise) return
        const propre = texte.trim()
        if (propre.length >= p.dernier.length || fin) {
          p.dernier = propre
          if (!p.ecrire(propre)) return this.clore(p)
        }
        if (fin) this.clore(p)
      }, perdre)
      if (perdue || p !== this.prise) return flux.abandonner()
      p.flux = flux
      for (const s of p.sons) flux.ajouter(s)
      if (p.coupee) flux.terminer()
    } catch { perdre() }
  }

  private clore(p: Prise, erreur = '') {
    if (p !== this.prise) return
    this.prise = null
    this.phase = 'repos'
    if (enCours === this) enCours = null
    void p.couper?.()
    p.flux?.abandonner()
    p.finir()
    if (erreur) notify.fail(erreur, this.aInstaller ? { label: 'Dicter sur cet appareil', run: () => modeleDictee.installer() } : undefined)
  }
}
