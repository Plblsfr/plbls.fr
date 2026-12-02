import { decouperSse, quaiApi, type Deploiement, type Evenement } from './quai'
import { analyserSseLogs, fusionnerLignes, surveillanceApi, type FiltresLogs, type LigneLog } from './surveillance'

type Ouvrir = (service: string, id: number, signal: AbortSignal) => Promise<ReadableStream<Uint8Array>>

export class SuiviDeploiement {
  evenements = $state.raw<Evenement[]>([])
  fin = $state.raw<Deploiement | null>(null)
  coupe = $state('')
  enCours = $state(false)
  private controle: AbortController | null = null

  constructor(private ouvrir: Ouvrir = quaiApi.evenements) {}

  async suivre(service: string, id: number) {
    this.arreter()
    const controle = new AbortController()
    this.controle = controle
    this.evenements = []
    this.fin = null
    this.coupe = ''
    this.enCours = true
    try {
      const flux = await this.ouvrir(service, id, controle.signal)
      const lecteur = flux.getReader()
      const decodeur = new TextDecoder()
      let tampon = ''
      while (true) {
        const { value, done } = await lecteur.read()
        if (controle.signal.aborted) return
        if (done) break
        tampon += decodeur.decode(value, { stream: true })
        const { messages, reste } = decouperSse(tampon)
        tampon = reste
        for (const m of messages) this.recevoir(m.event, m.data)
        if (this.fin) { void lecteur.cancel().catch(() => {}); break }
      }
      if (!this.fin) this.coupe = 'Le suivi en direct s’est interrompu.'
    } catch (e) {
      if (controle.signal.aborted) return
      this.coupe = e instanceof Error ? e.message : String(e)
    } finally {
      if (this.controle === controle) { this.enCours = false; this.controle = null }
    }
  }

  private recevoir(genre: string, donnees: string) {
    let v: unknown
    try { v = JSON.parse(donnees) } catch { return }
    if (genre === 'end') { this.fin = (v as { deployment: Deploiement }).deployment ?? null; return }
    const e = v as Evenement
    if (typeof e?.seq !== 'number' || this.evenements.some((x) => x.seq === e.seq)) return
    this.evenements = [...this.evenements, e]
  }

  arreter() {
    this.controle?.abort()
    this.controle = null
    this.enCours = false
  }
}

type OuvrirLogs = (service: string, f: FiltresLogs, signal: AbortSignal) => Promise<ReadableStream<Uint8Array>>

export class SuiviLogs {
  lignes = $state.raw<LigneLog[]>([])
  enAttente = $state.raw<LigneLog[]>([])
  perdues = $state(0)
  pause = $state(false)
  coupe = $state('')
  enCours = $state(false)
  private controle: AbortController | null = null

  constructor(private ouvrir: OuvrirLogs = surveillanceApi.fluxLogs, private max = 2000) {}

  async suivre(service: string, filtres: FiltresLogs, garder = false) {
    this.arreter()
    const controle = new AbortController()
    this.controle = controle
    if (!garder) { this.lignes = []; this.enAttente = []; this.perdues = 0 }
    this.coupe = ''
    this.enCours = true
    try {
      const flux = await this.ouvrir(service, filtres, controle.signal)
      const lecteur = flux.getReader()
      const decodeur = new TextDecoder()
      let tampon = ''
      while (true) {
        const { value, done } = await lecteur.read()
        if (controle.signal.aborted) return
        if (done) break
        tampon += decodeur.decode(value, { stream: true })
        const { messages, reste } = decouperSse(tampon)
        tampon = reste
        const lot: LigneLog[] = []
        for (const m of messages) {
          const r = analyserSseLogs(m)
          if (r?.genre === 'line') lot.push(r.ligne)
          else if (r?.genre === 'dropped') this.perdues += r.count
        }
        this.recevoir(lot)
      }
      this.coupe = 'Le suivi en direct s’est interrompu.'
    } catch (e) {
      if (controle.signal.aborted) return
      this.coupe = e instanceof Error ? e.message : String(e)
    } finally {
      if (this.controle === controle) { this.enCours = false; this.controle = null }
    }
  }

  recevoir(lot: LigneLog[]) {
    if (!lot.length) return
    if (this.pause) this.enAttente = fusionnerLignes(this.enAttente, lot.filter((l) => !this.lignes.some((x) => x.id === l.id)), this.max)
    else this.lignes = fusionnerLignes(this.lignes, lot, this.max)
  }

  basculer() {
    this.pause = !this.pause
    if (!this.pause) { this.lignes = fusionnerLignes(this.lignes, this.enAttente, this.max); this.enAttente = [] }
  }

  arreter() {
    this.controle?.abort()
    this.controle = null
    this.enCours = false
  }
}
