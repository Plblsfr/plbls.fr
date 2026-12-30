import { messageDe } from './admin.svelte'
import { ajouterJours, jourLocal } from './formats'
import { borner, debutDe, precedente, suivante } from './periodes'
import { sablierApi, type ChoixPartage, type ClientSablier, type Domaine, type JourDuree, type NonVus, type Partage, type Periode, type Recap, type RecapResume, type SablierMe, type Series, type Stats, type TropheeDebloque, type Trophees } from './sablier'
import { estVide, PLUS_LARGE } from './stats'

export interface Ailleurs { periode: Periode; date: string }

const DOMAINES: Domaine[] = ['usage', 'entracte', 'messaging', 'virage']
const PROPOSES = 'sablier.recaps.proposes'

function dejaPropose(id: number): boolean {
  try {
    const ids: unknown = JSON.parse(localStorage.getItem(PROPOSES) ?? '[]')
    if (Array.isArray(ids) && ids.includes(id)) return true
    localStorage.setItem(PROPOSES, JSON.stringify([...(Array.isArray(ids) ? ids : []), id].slice(-50)))
  } catch { return false }
  return false
}

export class NavigationPeriode {
  periode = $state<Periode>('month')
  date = $state('')
  premierJour = $state<string | null>(null)

  constructor(protected jour: () => string = jourLocal, private surChangement: () => void = () => {}, readonly defaut: Periode = 'month') {
    this.periode = defaut
    this.date = this.jour()
  }

  get aujourdhui() { return this.jour() }

  protected changer() { this.surChangement() }

  choisir(periode: Periode) {
    if (periode === this.periode) return
    this.periode = periode
    this.date = borner(this.date, this.premierJour, this.jour())
    this.changer()
  }

  aller(periode: Periode, date: string) {
    this.periode = periode
    this.date = borner(date, this.premierJour, this.jour())
    this.changer()
  }

  reculer() {
    const date = precedente(this.periode, this.date, this.premierJour)
    if (date === this.date) return
    this.date = date
    this.changer()
  }

  avancer() {
    const date = suivante(this.periode, this.date, this.jour())
    if (date === this.date) return
    this.date = date
    this.changer()
  }
}

export class EtatSablier extends NavigationPeriode {
  moi = $state.raw<SablierMe | null>(null)
  nonVus = $state.raw<NonVus>({ trophies: 0, recaps: 0 })
  stats = $state.raw<Stats | null>(null)
  private statsCle = $state('')
  ailleurs = $state.raw<Partial<Record<Domaine, Ailleurs | null>>>({})
  trophees = $state.raw<Trophees | null>(null)
  series = $state.raw<Series | null>(null)
  activite = $state.raw<JourDuree[] | null>(null)
  charge = $state(false)
  erreur = $state('')
  annonces = $state.raw<TropheeDebloque[]>([])
  recapAnnonce = $state.raw<RecapResume | null>(null)
  recaps = $state.raw<RecapResume[] | null>(null)
  erreurRecaps = $state('')
  partage = $state.raw<Partage | null>(null)
  erreurPartage = $state('')
  private tour = 0
  private file: Promise<unknown> = Promise.resolve()

  constructor(private api: ClientSablier = sablierApi, jour: () => string = jourLocal, private consultation = false) {
    super(jour, undefined, 'week')
  }

  protected changer() { void this.chargerStats() }

  get statsAJour() { return this.statsCle === `${this.periode} ${this.date}` ? this.stats : null }

  get pastille() { return this.nonVus.trophies + this.nonVus.recaps > 0 }

  reinitialiser() {
    this.tour++
    this.nonVus = { trophies: 0, recaps: 0 }
    this.periode = this.defaut
    this.date = this.jour()
    this.stats = null
    this.statsCle = ''
    this.ailleurs = {}
    this.trophees = null
    this.series = null
    this.activite = null
    this.premierJour = null
    this.charge = false
    this.erreur = ''
    this.annonces = []
    this.recapAnnonce = null
    this.recaps = null
    this.erreurRecaps = ''
    this.partage = null
    this.erreurPartage = ''
  }

  async chargerNonVus() {
    if (this.consultation) return
    try { this.nonVus = await this.api.nonVus() } catch { return }
  }

  private lireStats = async (periode: Periode, date: string): Promise<Stats> => {
    const [usage, entracte, messaging, virage] = await Promise.all([this.api.usage(periode, date), this.api.entracte(periode, date), this.api.messagerie(periode, date), this.api.virage(periode, date)])
    return { usage, entracte, messaging, virage }
  }

  private async chercherAilleurs(tour: number, stats: Stats, periode: Periode, date: string) {
    let vides = DOMAINES.filter((d) => estVide(stats, d))
    const trouve: Partial<Record<Domaine, Ailleurs | null>> = Object.fromEntries(vides.map((d) => [d, null]))
    let large = PLUS_LARGE[periode]
    while (vides.length && large) {
      let autres: Stats
      try { autres = await this.lireStats(large, date) } catch { break }
      if (tour !== this.tour) return
      for (const d of vides) if (!estVide(autres, d)) trouve[d] = { periode: large, date }
      vides = vides.filter((d) => !trouve[d])
      large = PLUS_LARGE[large]
    }
    if (tour === this.tour) this.ailleurs = trouve
  }

  async chargerStats() {
    const tour = ++this.tour
    const { periode, date } = this
    this.erreur = ''
    try {
      const [stats, avant] = await Promise.all([this.lireStats(periode, date), periode === 'week' ? this.api.usage('week', ajouterJours(debutDe('week', date), -1)).catch(() => undefined) : undefined])
      if (tour !== this.tour) return
      this.stats = { ...stats, avant }
      this.statsCle = `${periode} ${date}`
      this.premierJour = stats.usage.first_day
      this.ailleurs = {}
      this.charge = true
      void this.chercherAilleurs(tour, stats, periode, date)
    } catch (e) {
      if (tour !== this.tour) return
      this.erreur = messageDe(e)
    }
  }

  private async lireActivite(): Promise<JourDuree[] | null> {
    if (this.consultation) return null
    try {
      const aujourdhui = this.jour()
      const debut = `${aujourdhui.slice(0, 4)}-01-01`
      const annee = await this.api.usage('year', aujourdhui)
      if (!annee.first_day || annee.first_day >= debut) return annee.by_day
      const avant = await this.api.usage('year', ajouterJours(debut, -1))
      return [...avant.by_day, ...annee.by_day]
    } catch {
      return null
    }
  }

  private async chargerJeu() {
    const [trophees, series, activite] = await Promise.all([this.api.trophees(), this.api.series(), this.lireActivite()])
    this.trophees = trophees
    this.series = series
    this.activite = activite
    this.annonces = this.consultation ? [] : trophees.unlocked.filter((t) => !t.seen)
  }

  async ouvrir() {
    try {
      await this.chargerJeu()
    } catch (e) {
      this.erreur = messageDe(e)
      return
    }
    await this.chargerStats()
    if (this.erreur) return
    await this.chargerNonVus()
    if (this.nonVus.recaps > 0 && !this.annonces.length) {
      await this.chargerRecaps()
      const recap = this.recaps?.find((r) => !r.seen)
      if (recap && !dejaPropose(recap.id)) this.recapAnnonce = recap
    }
  }

  async ouvrirTrophees() {
    this.erreur = ''
    try { this.trophees = await this.api.trophees() } catch (e) { this.erreur = messageDe(e); return }
    this.annonces = []
    await this.tropheesVus(this.trophees.unlocked.filter((t) => !t.seen).map((t) => t.id))
  }

  async tropheesVus(ids: number[]) {
    if (this.consultation || !ids.length) return
    this.annonces = this.annonces.filter((t) => !ids.includes(t.id))
    if (this.trophees) this.trophees = { ...this.trophees, unlocked: this.trophees.unlocked.map((t) => (ids.includes(t.id) ? { ...t, seen: true } : t)) }
    try { await this.api.marquerVus({ trophies: ids }) } catch { return }
    await this.chargerNonVus()
  }

  remettreRecap() { this.recapAnnonce = null }

  async chargerRecaps() {
    try { this.recaps = await this.api.recaps(); this.erreurRecaps = '' } catch (e) { this.erreurRecaps = messageDe(e) }
  }

  async lireRecap(id: number): Promise<Recap> {
    const recap = await this.api.recap(id)
    if (this.consultation) return recap
    this.recapAnnonce = null
    if (this.recaps) this.recaps = this.recaps.map((r) => (r.id === id ? { ...r, seen: true } : r))
    void this.api.marquerVus({ recaps: [id] }).then(() => this.chargerNonVus(), () => {})
    return recap
  }

  async chargerPartage() {
    try { this.partage = await this.api.partage(); this.erreurPartage = '' } catch (e) { this.erreurPartage = messageDe(e) }
  }

  async partager(choix: ChoixPartage) {
    const envoi = this.file.catch(() => {}).then(() => this.api.partager(choix))
    this.file = envoi
    const reglages = await envoi
    this.partage = reglages
    if (this.trophees && choix.trophies) {
      const partages = new Map(reglages.trophies.map((t) => [t.id, t.shared]))
      this.trophees = { ...this.trophees, unlocked: this.trophees.unlocked.map((t) => ({ ...t, shared: partages.get(t.id) ?? t.shared })) }
    }
  }
}

export const sablier = new EtatSablier()
