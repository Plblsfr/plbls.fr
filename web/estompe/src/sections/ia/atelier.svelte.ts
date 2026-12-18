import { platform } from '../../lib/platform'
import { nouvelId, reglagesModele, titreDepuis } from './ia'
import { appeler, ia, texteErreur } from './ia.svelte'
import { INDEX_ATELIER_VIDE, appliquer, commandeArret, commandePrompt, resumerSession, type EtatAtelier, type Flux, type Harnais, type IndexAtelier, type ModelePi, type SessionAtelier } from './atelier'

export interface Vive { session: SessionAtelier; ouverte: boolean; occupe: boolean; modeles: ModelePi[]; modele?: ModelePi; flux: Flux }
export interface Creation { dossier: string; harnais: Harnais; modele: string; contexte: number | null; toutAutoriser: boolean; texte: string }

const lireJson = async <T>(nom: string): Promise<T | null> => {
  const brut = await appeler<ArrayBuffer>('ia_lire', { nom })
  return brut.byteLength ? (JSON.parse(new TextDecoder().decode(brut)) as T) : null
}

class Atelier {
  etat = $state<EtatAtelier | null>(null)
  index = $state<IndexAtelier>(INDEX_ATELIER_VIDE)
  vives = $state<Record<string, Vive>>({})
  installation = $state<{ recu: number; total: number | null } | null>(null)

  constructor() {
    ia.auVerrouillage.add(() => {
      this.index = { ...INDEX_ATELIER_VIDE }
      this.vives = {}
      this.etat = null
    })
  }

  async charger() {
    this.etat = await appeler<EtatAtelier>('atelier_etat')
    this.index = { ...INDEX_ATELIER_VIDE, ...(await lireJson<IndexAtelier>('atelier')) }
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

  private async enregistrerIndex(index: IndexAtelier) {
    this.index = index
    await appeler('ia_ecrire', { nom: 'atelier', texte: JSON.stringify(index) })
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
    const session: SessionAtelier = { id: nouvelId(), titre: titreDepuis(c.texte), harnais: c.harnais, dossier: c.dossier, modele: c.harnais === 'pi' ? c.modele : '', contexte: c.contexte, toutAutoriser: c.toutAutoriser, tours: [], maj: Date.now() }
    this.vives[session.id] = { session, ouverte: false, occupe: false, modeles: [], flux: { base: 0 } }
    await this.enregistrer(this.vives[session.id])
    void this.envoyer(session.id, c.texte)
    return session.id
  }

  private async demarrer(v: Vive) {
    const s = v.session
    const canal = await platform.ia?.canal<string>((ligne) => this.recevoir(s.id, ligne))
    const options = s.modele ? reglagesModele(ia.index, s.modele).moteur : undefined
    await appeler('atelier_ouvrir', { requete: { id: s.id, harnais: s.harnais, dossier: s.dossier, reprise: s.reprise ?? null, modele: s.modele || null, contexte: s.contexte, options, tout_autoriser: s.toutAutoriser }, canal })
    v.ouverte = true
    if (s.harnais === 'pi') {
      await this.commande(s.id, { type: 'get_state' })
      await this.commande(s.id, { type: 'get_available_models' })
    }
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
    if (!continuer) s.tours.push({ role: 'assistant', blocs: [] })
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
    if (r.modeles) v.modeles = r.modeles
    if (r.modele) v.modele = r.modele
    if (r.erreur && (v.occupe || r.arret)) {
      const dernier = v.session.tours.at(-1)
      if (dernier?.role === 'assistant') dernier.erreur = r.erreur
    }
    if (r.arret) v.ouverte = false
    if (r.reprise && r.reprise !== v.session.reprise) {
      v.session.reprise = r.reprise
      void this.enregistrer(v)
    }
    if (r.fin && v.occupe) {
      v.occupe = false
      void this.enregistrer(v)
    }
  }

  async arreter(id: string) {
    const v = this.vives[id]
    if (v?.ouverte) await this.commande(id, commandeArret(v.session.harnais, nouvelId()))
  }

  async choisirModele(id: string, m: ModelePi) {
    await this.commande(id, { type: 'set_model', provider: m.provider, modelId: m.id })
  }

  async renommer(id: string, titre: string) {
    const v = this.vives[id]
    if (!v || !titre.trim()) return
    v.session.titre = titre.trim()
    await this.enregistrer(v)
  }

  async supprimer(id: string) {
    await appeler('atelier_fermer', { id })
    delete this.vives[id]
    await appeler('ia_supprimer', { nom: `atelier-${id}` })
    await this.enregistrerIndex({ ...this.index, sessions: this.index.sessions.filter((s) => s.id !== id) })
  }
}

export const atelier = new Atelier()
