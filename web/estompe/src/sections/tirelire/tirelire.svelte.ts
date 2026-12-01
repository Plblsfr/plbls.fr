import { introuvable, messageErreur, tirelireApi, type Abonnements, type Categorie, type CleCategorie, type ClientTirelire, type DetailCategorie, type Historique, type Operation, type Periode, type Portee, type Question, type Reglage, type Releve, type Resume } from './api'
import { apresReponse, cartesDe, frequentesDe, portees, restantes, type Carte } from './calculs'
import { lots, type Issue } from './envoi'
import type { CleDetail } from './vues'

const DEFAUT = ''

export class EtatTirelire {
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
  frequentes = $state.raw<CleCategorie[]>([])
  derniere = $state.raw<Periode | null>(null)
  envoi = $state(false)
  issues = $state.raw<Issue[]>([])
  questionsImport = $state<number | null>(null)
  erreurSuppression = $state('')
  version = $state(0)
  private sources = new Map<Issue, File>()
  private tours = { releves: 0, periodes: 0, resume: 0, detail: 0, historique: 0, abonnements: 0, questions: 0 }

  constructor(private api: ClientTirelire = tirelireApi) {}

  cartes = $derived<Carte[]>(cartesDe(this.questions ?? []))
  aFaire = $derived<Carte[]>(restantes(this.cartes, this.faites))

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
    this.frequentes = []
    this.derniere = null
    this.envoi = false
    this.issues = []
    this.questionsImport = null
    this.erreurSuppression = ''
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
    if (this.releves) return
    await Promise.all([this.chargerReleves(), this.chargerCategories()])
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
      if (!periode) { this.frequentes = frequentesDe(r); this.derniere = r.period }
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
      this.detail = null
      if (introuvable(e)) this.detailAbsent = true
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
      if (marquer && carte.question.merchant_id !== null) await this.api.marquerAmbigu(carte.question.merchant_id, marquer)
      const r = await this.api.repondre(carte.operation.id, { category: categorie, scope: portee })
      this.faites = apresReponse(this.cartes, this.faites, carte, portee)
      this.repondues++
      this.compteQuestions = r.questions
      this.oublier()
      return true
    } catch (e) {
      this.erreurReponse = messageErreur(e)
      return false
    } finally {
      this.occupe = false
    }
  }

  async reclasser(operation: Operation, categorie: CleCategorie, portee: Portee): Promise<boolean> {
    if (this.occupe) return false
    this.occupe = true
    this.erreurReponse = ''
    try {
      const r = await this.api.classer(operation.id, { category: categorie, scope: portee })
      this.compteQuestions = r.questions
      this.questions = null
      this.oublier()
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
    await Promise.all([this.chargerReleves(), this.chargerPeriodes()])
  }

  async importer(fichiers: File[]) {
    if (this.envoi || !fichiers.length) return
    this.envoi = true
    this.sources.clear()
    this.issues = []
    this.questionsImport = null
    try {
      const plan = lots(fichiers)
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
    await Promise.all([this.chargerReleves(), this.chargerPeriodes()])
    return true
  }
}

export const tirelire = new EtatTirelire()
