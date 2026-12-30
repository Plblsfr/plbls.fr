import { platform } from '../../socle/lib/platform'
import { nouvelId, projecteurPar, reglagesModele, titreDepuis } from './ia'
import { appeler, ia, texteErreur } from './ia.svelte'
import { INDEX_ATELIER_VIDE, LOCAL, ajouterUsage, appliquer, cleModele, commandeArret, commandeModele, commandePrompt, nomRouteur, resumerSession, rolesConnus, terminerTour, type ChoixModele, type EtatAtelier, type EtatOrchestre, type Flux, type Harnais, type IndexAtelier, type ModelePi, type SessionAtelier } from './atelier'

export interface Vive { session: SessionAtelier; ouverte: boolean; occupe: boolean; modeles: ModelePi[]; flux: Flux }
export interface Creation { dossier: string; harnais: Harnais; modele: string; toutAutoriser: boolean; renfort: boolean; texte: string }

const lireJson = async <T>(nom: string): Promise<T | null> => {
  const brut = await appeler<ArrayBuffer>('ia_lire', { nom })
  return brut.byteLength ? (JSON.parse(new TextDecoder().decode(brut)) as T) : null
}

class Atelier {
  etat = $state<EtatAtelier | null>(null)
  index = $state<IndexAtelier>(INDEX_ATELIER_VIDE)
  cles = $state<Record<string, string>>({})
  modelesPi = $state<ModelePi[]>([])
  sondage = $state<{ en: boolean; erreur: string }>({ en: false, erreur: '' })
  vives = $state<Record<string, Vive>>({})
  installation = $state<{ recu: number; total: number | null } | null>(null)
  orchestres = $state<Record<string, EtatOrchestre | null>>({})

  constructor() {
    ia.auVerrouillage.add(() => {
      this.index = { ...INDEX_ATELIER_VIDE }
      this.cles = {}
      this.modelesPi = []
      this.vives = {}
      this.orchestres = {}
      this.etat = null
    })
  }

  get locaux(): ChoixModele[] {
    return this.modelesTexte().map((m) => ({ valeur: `${LOCAL}/${nomRouteur(m.fichier)}`, label: ia.nom(m.fichier) }))
  }

  get localActif(): string {
    return ia.modeleTexteActif && this.etat?.moteur_texte ? `${LOCAL}/${nomRouteur(ia.modeleTexteActif)}` : ''
  }

  private modelesTexte() {
    return ia.modeles.filter((m) => m.genre === 'texte' && !m.projecteur && !m.manquantes)
  }

  private environnement() {
    const modeles = this.etat?.moteur_texte ? this.modelesTexte().map((m) => ({ fichier: m.fichier, projecteur: projecteurPar(m.fichier, ia.modeles), options: reglagesModele(ia.index, m.fichier).moteur })) : []
    const cles = Object.fromEntries(Object.entries(this.cles).filter(([, v]) => v.trim()).map(([k, v]) => [k, v.trim()]))
    return { modeles, contexte: this.index.contexte, cles }
  }

  async charger() {
    this.etat = await appeler<EtatAtelier>('atelier_etat')
    const lu = await lireJson<IndexAtelier>('atelier')
    this.index = { ...INDEX_ATELIER_VIDE, ...lu, roles: { ...INDEX_ATELIER_VIDE.roles, ...lu?.roles } }
    this.cles = (await lireJson<Record<string, string>>('atelier-cles')) ?? {}
    if (this.etat.pi && !this.modelesPi.length) void this.sonder()
  }

  async sonder() {
    if (!this.etat?.pi || this.sondage.en) return
    this.sondage = { en: true, erreur: '' }
    try {
      const brut = await appeler<ModelePi[]>('atelier_modeles', { env: this.environnement() })
      this.modelesPi = brut.filter((m) => m.provider && m.id).map((m) => ({ provider: m.provider, id: m.id, name: m.name }))
      this.sondage = { en: false, erreur: '' }
    } catch (e) {
      this.sondage = { en: false, erreur: texteErreur(e) }
    }
  }

  async installer() {
    const canal = await platform.ia?.canal<{ recu: number; total: number | null }>((a) => {
      this.installation = a
      ia.activite()
    })
    this.installation = { recu: 0, total: null }
    try {
      await appeler('atelier_installer', { canal })
    } finally {
      this.installation = null
      await this.charger()
    }
  }

  async enregistrerIndex(index: IndexAtelier) {
    this.index = index
    await appeler('ia_ecrire', { nom: 'atelier', texte: JSON.stringify(index) })
  }

  async enregistrerCles(cles: Record<string, string>) {
    this.cles = cles
    await appeler('ia_ecrire', { nom: 'atelier-cles', texte: JSON.stringify(cles) })
    void this.sonder()
  }

  async ajouterProjet(): Promise<string | null> {
    const dossier = await appeler<string | null>('telechargement_choisir_dossier')
    if (dossier && !this.index.projets.includes(dossier)) await this.enregistrerIndex({ ...this.index, projets: [...this.index.projets, dossier] })
    return dossier
  }

  async retirerProjet(dossier: string) {
    await this.enregistrerIndex({ ...this.index, projets: this.index.projets.filter((p) => p !== dossier) })
  }

  async lire(id: string): Promise<Vive | null> {
    if (this.vives[id]) return this.vives[id]
    const session = await lireJson<SessionAtelier>(`atelier-${id}`)
    if (!session) return null
    this.vives[id] = { session, ouverte: false, occupe: false, modeles: [], flux: { base: 0 } }
    return this.vives[id]
  }

  private async enregistrer(v: Vive) {
    if (!ia.ouvert) return
    v.session.maj = Date.now()
    const s = $state.snapshot(v.session) as SessionAtelier
    await appeler('ia_ecrire', { nom: `atelier-${s.id}`, texte: JSON.stringify(s) })
    await this.enregistrerIndex(resumerSession(this.index, s))
  }

  async creer(c: Creation): Promise<string> {
    const session: SessionAtelier = { id: nouvelId(), titre: titreDepuis(c.texte), harnais: c.harnais, dossier: c.dossier, modele: c.modele, toutAutoriser: c.toutAutoriser, renfort: c.renfort, tours: [], maj: Date.now() }
    this.vives[session.id] = { session, ouverte: false, occupe: false, modeles: [], flux: { base: 0 } }
    const choix = c.harnais === 'pi' ? { modelePi: c.modele } : c.harnais === 'claude' ? { modeleClaude: c.modele } : {}
    await this.enregistrerIndex({ ...this.index, ...choix, projets: this.index.projets.includes(c.dossier) ? this.index.projets : [...this.index.projets, c.dossier] })
    await this.enregistrer(this.vives[session.id])
    void this.envoyer(session.id, c.texte)
    return session.id
  }

  private async demarrer(v: Vive) {
    const s = v.session
    const canal = await platform.ia?.canal<string>((ligne) => this.recevoir(s.id, ligne))
    const orchestre = s.harnais === 'orchestre' ? { roles: rolesConnus(this.index.roles, this.locaux.map((l) => l.valeur)), tours: this.index.tours } : {}
    await appeler('atelier_ouvrir', { requete: { id: s.id, harnais: s.harnais, dossier: s.dossier, reprise: s.reprise ?? null, modele_claude: s.harnais === 'claude' ? s.modele || null : null, tout_autoriser: s.toutAutoriser, sans_renfort: s.renfort === false, env: this.environnement(), ...orchestre }, canal })
    v.ouverte = true
    if (s.harnais !== 'pi') return
    const choix = commandeModele('pi', s.modele, nouvelId())
    if (choix) await this.commande(s.id, choix)
    await this.commande(s.id, { type: 'get_state' })
    await this.commande(s.id, { type: 'get_available_models' })
    setTimeout(() => { if (v.ouverte) void this.commande(s.id, { type: 'get_available_models' }).catch(() => {}) }, 4000)
  }

  private commande(id: string, c: Record<string, unknown>) {
    return appeler('atelier_envoyer', { id, ligne: JSON.stringify(c) })
  }

  async envoyer(id: string, texte: string) {
    const v = this.vives[id]
    if (!v || !texte.trim()) return
    const s = v.session
    const continuer = v.occupe
    s.tours.push({ role: 'user', blocs: [{ genre: 'texte', texte }] })
    if (!continuer) s.tours.push({ role: 'assistant', blocs: [], debut: Date.now() })
    v.occupe = true
    ia.activite()
    try {
      if (!v.ouverte) await this.demarrer(v)
      await this.commande(id, commandePrompt(s.harnais, texte, continuer))
    } catch (e) {
      v.occupe = false
      const dernier = s.tours.at(-1)
      if (dernier?.role === 'assistant') dernier.erreur = texteErreur(e)
      else s.tours.push({ role: 'assistant', blocs: [], erreur: texteErreur(e) })
    }
    await this.enregistrer(v)
  }

  private recevoir(id: string, ligne: string) {
    const v = this.vives[id]
    if (!v) return
    let ev: Record<string, unknown>
    try {
      ev = JSON.parse(ligne)
    } catch {
      return
    }
    ia.activite()
    const r = appliquer(v.session.harnais, v.session.tours, v.flux, ev)
    if (r.modeles?.length) v.modeles = r.modeles
    if (r.modele && v.session.harnais === 'pi' && cleModele(r.modele) !== v.session.modele) {
      v.session.modele = cleModele(r.modele)
      void this.enregistrer(v)
    }
    if (r.erreur && (v.occupe || r.arret)) {
      const dernier = v.session.tours.at(-1)
      if (dernier?.role === 'assistant') dernier.erreur = r.erreur
    }
    if (r.source || r.abonnement || r.usage) {
      const suivi = (v.session.suivi ??= { usage: {} })
      if (r.source) suivi.source = r.source
      if (r.abonnement) suivi.abonnement = r.abonnement
      if (r.usage) ajouterUsage(suivi.usage, r.usage)
    }
    if (r.arret) v.ouverte = false
    if (r.reprise && r.reprise !== v.session.reprise) {
      v.session.reprise = r.reprise
      void this.enregistrer(v)
    }
    if (r.fin && v.occupe) {
      v.occupe = false
      terminerTour(v.session.tours)
      void this.enregistrer(v)
    }
  }

  async suivreOrchestre(id: string) {
    this.orchestres[id] = await appeler<EtatOrchestre | null>('atelier_orchestre_etat', { id })
  }

  async arreter(id: string) {
    const v = this.vives[id]
    if (v?.ouverte) await this.commande(id, commandeArret(v.session.harnais, nouvelId()))
  }

  async choisirModele(id: string, valeur: string) {
    const v = this.vives[id]
    if (!v) return
    v.session.modele = valeur
    const c = v.ouverte ? commandeModele(v.session.harnais, valeur, nouvelId()) : null
    if (c) await this.commande(id, c)
    await this.enregistrer(v)
  }

  async supprimer(id: string) {
    await appeler('atelier_fermer', { id })
    delete this.vives[id]
    ia.ecrire(`a-${id}`, { texte: '' })
    await appeler('ia_supprimer', { nom: `atelier-${id}` })
    await this.enregistrerIndex({ ...this.index, sessions: this.index.sessions.filter((s) => s.id !== id) })
  }
}

export const atelier = new Atelier()
