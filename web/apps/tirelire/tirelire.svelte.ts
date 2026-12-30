import { introuvable, messageErreur, tirelireApi, type Abonnements, type Banque, type Categorie, type Compte, type Liaisons, type LimitesEnvoi, type CleCategorie, type ClientTirelire, type DetailCategorie, type Historique, type Operation, type Periode, type Portee, type Question, type Reglage, type Releve, type Resume, type TirelireMe } from './api'
import { notify } from '../../socle/lib/ui'
import { dansApp, ouvrirLien } from './banque'
import { apresReponse, cartesDe, nomDe, portees, restantes, titreOperation, type Carte } from './calculs'
import { pluriel } from './formats'
import { lots, type Issue } from './envoi'
import type { CleDetail } from './vues'

const DEFAUT = ''

export class EtatTirelire {
  moi = $state.raw<TirelireMe | null>(null)
  releves = $state.raw<Releve[] | null>(null)
  erreur = $state('')
  categories = $state.raw<Categorie[] | null>(null)
  reglage = $state.raw<Reglage | null>(null)
  erreurReglage = $state('')
  periodes = $state.raw<Periode[] | null>(null)
  connuJusquau = $state<string | null>(null)
  resumes = $state.raw<Record<string, Resume>>({})
  erreurResume = $state('')
  resumeAbsent = $state(false)
  detail = $state.raw<DetailCategorie | null>(null)
  erreurDetail = $state('')
  detailAbsent = $state(false)
  historique = $state.raw<Historique | null>(null)
  erreurHistorique = $state('')
  abonnements = $state.raw<Abonnements | null>(null)
  erreurAbonnements = $state('')
  questions = $state.raw<Question[] | null>(null)
  erreurQuestions = $state('')
  faites = $state.raw<ReadonlySet<number>>(new Set())
  repondues = $state(0)
  occupe = $state(false)
  erreurReponse = $state('')
  compteQuestions = $state(0)
  derniere = $state.raw<Periode | null>(null)
  envoi = $state(false)
  issues = $state.raw<Issue[]>([])
  questionsImport = $state<number | null>(null)
  erreurSuppression = $state('')
  version = $state(0)
  comptes = $state.raw<Compte[] | null>(null)
  erreurComptes = $state('')
  liaisons = $state.raw<Liaisons | null>(null)
  erreurBanque = $state('')
  banques = $state.raw<Banque[] | null>(null)
  erreurBanques = $state('')
  liaison = $state(false)
  ouverture = $state<string | null>(null)
  private surveillance = false
  synchro = $state<number | null>(null)
  ajoutees = $state<number | null>(null)
  private sources = new Map<Issue, File>()
  private tours = { releves: 0, comptes: 0, liaisons: 0, periodes: 0, resume: 0, detail: 0, historique: 0, abonnements: 0, questions: 0 }

  constructor(private api: ClientTirelire = tirelireApi) {}

  cartes = $derived<Carte[]>(cartesDe(this.questions ?? []))
  aFaire = $derived<Carte[]>(restantes(this.cartes, this.faites))
  donnees = $derived(!!this.releves?.length || !!this.comptes?.some((c) => c.synced_through))
  charge = $derived(this.releves !== null && this.comptes !== null && (this.liaisons !== null || !!this.erreurBanque))

  reinitialiser() {
    for (const k of Object.keys(this.tours) as (keyof typeof this.tours)[]) this.tours[k]++
    this.releves = null
    this.erreur = ''
    this.categories = null
    this.reglage = null
    this.erreurReglage = ''
    this.periodes = null
    this.connuJusquau = null
    this.questions = null
    this.erreurQuestions = ''
    this.faites = new Set()
    this.repondues = 0
    this.occupe = false
    this.erreurReponse = ''
    this.compteQuestions = 0
    this.derniere = null
    this.envoi = false
    this.issues = []
    this.questionsImport = null
    this.erreurSuppression = ''
    this.comptes = null
    this.erreurComptes = ''
    this.liaisons = null
    this.erreurBanque = ''
    this.banques = null
    this.erreurBanques = ''
    this.liaison = false
    this.ouverture = null
    this.surveillance = false
    this.synchro = null
    this.ajoutees = null
    this.sources.clear()
    this.oublier()
  }

  private oublier() {
    for (const k of ['resume', 'detail', 'historique', 'abonnements'] as const) this.tours[k]++
    this.resumes = {}
    this.erreurResume = ''
    this.resumeAbsent = false
    this.detail = null
    this.erreurDetail = ''
    this.detailAbsent = false
    this.historique = null
    this.erreurHistorique = ''
    this.abonnements = null
    this.erreurAbonnements = ''
    this.version++
  }

  async ouvrir() {
    await Promise.all([
      this.releves ? null : this.chargerReleves(),
      this.comptes ? null : this.chargerComptes(),
      this.chargerLiaisons(),
      this.chargerCategories(),
    ])
  }

  async chargerComptes() {
    const tour = ++this.tours.comptes
    try {
      const comptes = await this.api.comptes()
      if (tour !== this.tours.comptes) return
      this.comptes = comptes
      this.erreurComptes = ''
    } catch (e) {
      if (tour === this.tours.comptes) this.erreurComptes = messageErreur(e)
    }
  }

  async chargerLiaisons() {
    const tour = ++this.tours.liaisons
    this.erreurBanque = ''
    try {
      const l = await this.api.liaisons()
      if (tour === this.tours.liaisons) this.liaisons = l
    } catch (e) {
      if (tour === this.tours.liaisons) this.erreurBanque = messageErreur(e)
    }
  }

  async chargerBanques() {
    if (this.banques) return
    this.erreurBanques = ''
    try { this.banques = await this.api.banques() } catch (e) { this.erreurBanques = messageErreur(e) }
  }

  async lier(banque: string): Promise<string | null> {
    if (this.liaison) return null
    this.liaison = true
    this.erreurBanque = ''
    try {
      return (await this.api.lier(banque)).url
    } catch (e) {
      this.erreurBanque = messageErreur(e)
      return null
    } finally {
      this.liaison = false
    }
  }

  async ouvrirBanque(banque: string) {
    if (this.liaison) return
    this.ouverture = banque
    const url = await this.lier(banque)
    if (url) ouvrirLien(url)
    if (!url || dansApp()) this.ouverture = null
  }

  async surveiller() {
    if (this.surveillance) return
    this.surveillance = true
    try { await this.attendrePremiereSynchro() } finally { this.surveillance = false }
  }

  private async apresDonnees() {
    this.periodes = null
    this.questions = null
    this.oublier()
    await Promise.all([this.chargerComptes(), this.chargerPeriodes()])
  }

  async synchroniser(id: number): Promise<boolean> {
    if (this.synchro !== null) return false
    this.synchro = id
    this.erreurBanque = ''
    this.ajoutees = null
    try {
      const r = await this.api.synchroniser(id)
      if (this.liaisons) this.liaisons = { ...this.liaisons, links: this.liaisons.links.map((l) => (l.id === id ? r.link : l)) }
      this.ajoutees = r.added
      this.compteQuestions = r.questions
      await this.apresDonnees()
      return true
    } catch (e) {
      await this.chargerLiaisons()
      this.erreurBanque = messageErreur(e)
      return false
    } finally {
      this.synchro = null
    }
  }

  async attendrePremiereSynchro(essais = 20, pause = 3000) {
    for (let i = 0; i < essais; i++) {
      await this.chargerLiaisons()
      const l = this.liaisons?.links ?? []
      if (l.length && l.every((x) => x.synced_at || x.error)) break
      await new Promise((r) => setTimeout(r, pause))
    }
    await this.apresDonnees()
    await this.chargerResume()
  }

  async delier(id: number): Promise<boolean> {
    this.erreurBanque = ''
    try {
      await this.api.delier(id)
    } catch (e) {
      this.erreurBanque = messageErreur(e)
      return false
    }
    if (this.liaisons) this.liaisons = { ...this.liaisons, links: this.liaisons.links.filter((l) => l.id !== id) }
    await this.chargerComptes()
    return true
  }

  async chargerReleves() {
    const tour = ++this.tours.releves
    this.erreur = ''
    try {
      const releves = await this.api.releves()
      if (tour === this.tours.releves) this.releves = releves
    } catch (e) {
      if (tour === this.tours.releves) this.erreur = messageErreur(e)
    }
  }

  async chargerCategories() {
    if (this.categories) return
    try { this.categories = await this.api.categories() } catch { this.categories = null }
  }

  async chargerPeriodes() {
    const tour = ++this.tours.periodes
    try {
      const r = await this.api.periodes()
      if (tour !== this.tours.periodes) return
      this.periodes = r.periods
      this.connuJusquau = r.known_through
    } catch (e) {
      if (tour === this.tours.periodes) this.erreurResume = messageErreur(e)
    }
  }

  resume(periode?: string): Resume | null { return this.resumes[periode ?? DEFAUT] ?? null }

  precedent(r: Resume | null): Resume | null { return r?.previous ? (this.resumes[r.previous.period.id] ?? null) : null }

  private retenir(cle: string, r: Resume) {
    this.resumes = { ...this.resumes, [cle]: r, ...(r.period ? { [r.period.id]: r } : {}) }
  }

  async chargerResume(periode?: string) {
    const tour = ++this.tours.resume
    this.erreurResume = ''
    this.resumeAbsent = false
    try {
      const r = this.resume(periode) ?? (await this.api.resume(periode))
      if (tour !== this.tours.resume) return
      const avant = r.previous?.period.id
      const p = avant && !this.resumes[avant] ? await this.api.resume(avant).catch(() => null) : null
      if (tour !== this.tours.resume) return
      if (avant && p) this.retenir(avant, p)
      this.retenir(periode ?? DEFAUT, r)
      this.compteQuestions = r.questions
      if (!periode) this.derniere = r.period
    } catch (e) {
      if (tour !== this.tours.resume) return
      if (introuvable(e)) this.resumeAbsent = true
      else this.erreurResume = messageErreur(e)
    }
  }

  async chargerDetail(cle: CleDetail, periode?: string) {
    const tour = ++this.tours.detail
    this.erreurDetail = ''
    this.detailAbsent = false
    try {
      const d = await this.api.detail(cle, periode)
      if (tour === this.tours.detail) this.detail = d
    } catch (e) {
      if (tour !== this.tours.detail) return
      if (introuvable(e)) { this.detail = null; this.detailAbsent = true }
      else this.erreurDetail = messageErreur(e)
    }
  }

  async chargerHistorique() {
    const tour = ++this.tours.historique
    this.erreurHistorique = ''
    try {
      const h = await this.api.historique()
      if (tour === this.tours.historique) this.historique = h
    } catch (e) {
      if (tour === this.tours.historique) this.erreurHistorique = messageErreur(e)
    }
  }

  async chargerAbonnements() {
    const tour = ++this.tours.abonnements
    this.erreurAbonnements = ''
    try {
      const a = await this.api.abonnements()
      if (tour === this.tours.abonnements) this.abonnements = a
    } catch (e) {
      if (tour === this.tours.abonnements) this.erreurAbonnements = messageErreur(e)
    }
  }

  async chargerQuestions() {
    const tour = ++this.tours.questions
    this.erreurQuestions = ''
    this.erreurReponse = ''
    try {
      const q = await this.api.questions()
      if (tour !== this.tours.questions) return
      this.questions = q.questions
      this.faites = new Set()
      this.repondues = 0
      this.compteQuestions = q.total
    } catch (e) {
      if (tour === this.tours.questions) this.erreurQuestions = messageErreur(e)
    }
  }

  async repondre(carte: Carte, categorie: CleCategorie, demander: boolean): Promise<boolean> {
    if (this.occupe) return false
    this.occupe = true
    this.erreurReponse = ''
    const { portee, marquer } = portees(demander, carte.question)
    try {
      if (marquer && carte.question.merchant_id !== null) await this.api.reglerCommercant(carte.question.merchant_id, { ambiguous: marquer })
      const r = await this.api.repondre(carte.operation.id, { category: categorie, scope: portee })
      if (marquer) this.questions = this.questions?.map((q) => (q.merchant_id === carte.question.merchant_id ? { ...q, reason: 'ambigu' as const } : q)) ?? null
      this.faites = apresReponse(this.cartes, this.faites, carte, portee)
      this.repondues++
      this.compteQuestions = r.questions
      this.oublier()
      this.dire(r.before, categorie, portee, marquer, carte.question.count)
      return true
    } catch (e) {
      this.erreurReponse = messageErreur(e)
      return false
    } finally {
      this.occupe = false
    }
  }

  private oublierSaufDetail() {
    const detail = this.detail
    this.oublier()
    this.detail = detail
  }

  private dire(avant: Operation | undefined, categorie: CleCategorie, portee: Portee, marque = false, nombre = 0) {
    if (!avant) return
    const nom = portee === 'merchant' ? (avant.merchant_name?.trim() || titreOperation(avant)) : titreOperation(avant)
    const quoi = portee === 'operation' ? `« ${nom} » rangée` : nombre ? `${nom} : ${pluriel(nombre, 'dépense rangée', 'dépenses rangées')}` : `${nom} : dépenses rangées`
    notify.annulable(`${quoi} dans ${nomDe(categorie, this.categories)}.`, () => this.remettre(avant, portee, marque))
  }

  private async remettre(avant: Operation, portee: Portee, marque: boolean) {
    if (avant.merchant_id !== null && (portee === 'merchant' || marque)) {
      const ambiguous = !marque && avant.merchant_ambiguous
      if (ambiguous) await this.api.classer(avant.id, { category: null, scope: 'merchant' })
      await this.api.reglerCommercant(avant.merchant_id, { ambiguous, category: avant.merchant_category ?? null })
    }
    const r = await this.api.classer(avant.id, { category: avant.category_source === 'manuelle' ? avant.category : null, scope: 'operation' })
    this.compteQuestions = r.questions
    this.oublierSaufDetail()
    if (this.questions) await this.chargerQuestions()
  }

  async reclasser(operation: Operation, categorie: CleCategorie, portee: Portee): Promise<boolean> {
    if (this.occupe) return false
    this.occupe = true
    this.erreurReponse = ''
    try {
      const r = await this.api.classer(operation.id, { category: categorie, scope: portee })
      this.compteQuestions = r.questions
      this.questions = null
      this.oublierSaufDetail()
      this.dire(r.before, categorie, portee)
      return true
    } catch (e) {
      this.erreurReponse = messageErreur(e)
      return false
    } finally {
      this.occupe = false
    }
  }

  async chargerReglage() {
    this.erreurReglage = ''
    try { this.reglage = await this.api.reglage() } catch (e) { this.erreurReglage = messageErreur(e) }
  }

  async changerReglage(r: Reglage): Promise<boolean> {
    this.erreurReglage = ''
    try {
      this.reglage = await this.api.changerReglage(r)
    } catch (e) {
      this.erreurReglage = messageErreur(e)
      return false
    }
    this.periodes = null
    this.oublier()
    await this.chargerPeriodes()
    return true
  }

  private async envoyer(fichiers: File[]): Promise<Issue[]> {
    try {
      const r = await this.api.importer(fichiers)
      this.questionsImport = r.questions
      this.compteQuestions = r.questions
      return fichiers.map((f, i) => {
        const res = r.results[i]
        return res ? { ...res, file: f.name } : { file: f.name, status: 'failed', message: 'Tirelire n’a rendu aucun résultat pour ce fichier.' }
      })
    } catch (e) {
      const message = messageErreur(e)
      return fichiers.map((f) => ({ file: f.name, status: 'failed', message }))
    }
  }

  private garder(issues: Issue[], fichiers: File[]) {
    issues.forEach((issue, i) => { if (issue.status === 'failed' || issue.status === 'rejected') this.sources.set(issue, fichiers[i]) })
  }

  private async apresImport(issues: Issue[]) {
    if (!issues.some((i) => i.status === 'imported')) return
    this.periodes = null
    this.questions = null
    this.oublier()
    await Promise.all([this.chargerReleves(), this.chargerComptes(), this.chargerPeriodes()])
  }

  async importer(fichiers: File[], max: LimitesEnvoi) {
    if (this.envoi || !fichiers.length) return
    this.envoi = true
    this.sources.clear()
    this.issues = []
    this.questionsImport = null
    try {
      const plan = lots(fichiers, max)
      const parFichier = new Map<File, Issue>()
      for (const f of plan.tropGros) parFichier.set(f, { file: f.name, status: 'rejected', error: { code: 'too_large', message: 'fichier trop volumineux' } })
      for (const lot of plan.lots) {
        const issues = await this.envoyer(lot)
        this.garder(issues, lot)
        lot.forEach((f, i) => parFichier.set(f, issues[i]))
        this.issues = fichiers.flatMap((f) => parFichier.get(f) ?? [])
      }
      this.issues = fichiers.flatMap((f) => parFichier.get(f) ?? [])
      await this.apresImport(this.issues)
    } finally {
      this.envoi = false
    }
  }

  peutReessayer(issue: Issue) { return this.sources.has(issue) }

  async reessayer(issue: Issue) {
    const fichier = this.sources.get(issue)
    if (this.envoi || !fichier) return
    this.envoi = true
    try {
      const [nouvelle] = await this.envoyer([fichier])
      this.sources.delete(issue)
      this.garder([nouvelle], [fichier])
      this.issues = this.issues.map((i) => (i === issue ? nouvelle : i))
      await this.apresImport([nouvelle])
    } finally {
      this.envoi = false
    }
  }

  async supprimer(id: number): Promise<boolean> {
    this.erreurSuppression = ''
    try {
      await this.api.supprimer(id)
    } catch (e) {
      this.erreurSuppression = messageErreur(e)
      return false
    }
    this.issues = this.issues.filter((i) => !('statement' in i) || i.statement.id !== id)
    this.periodes = null
    this.questions = null
    this.oublier()
    await Promise.all([this.chargerReleves(), this.chargerComptes(), this.chargerPeriodes()])
    return true
  }
}

export const tirelire = new EtatTirelire()
