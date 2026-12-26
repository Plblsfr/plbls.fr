import { ApiError } from '../../lib/api'
import { app } from '../../lib/store.svelte'
import { estPanne, messageOf } from '../../lib/ui'
import { voyagesApi, type EtapeEntree, type Hebergement, type PatchEtape, type PatchVoyage, type Position, type Vehicule, type VehiculeEntree, type Voyage, type VoyagePartage, type VoyageResume } from './api'
import { depotMemoire, depotPour, ecrireIndex, indexAvec, indexSans, lireIndex, type Depot, type EntreeIndex, type VoyageGarde } from './depot'
import { manques, titreAuto, versEntree } from './etapes'
import { nommerNuits } from './geocodage'

export const voyagesActifs = () => app.escale

export const horsReseau = (e: unknown) => e instanceof TypeError || (e instanceof ApiError && e.status === 0)

const CLE_VEHICULE = 'estompe-voyages-vehicule-defaut'

type Api = typeof voyagesApi

export class EtatVoyages {
  compte = ''
  depot: Depot = depotMemoire()
  liste = $state.raw<VoyageResume[]>([])
  listeChargee = $state(false)
  vehicules = $state.raw<Vehicule[]>([])
  ouvert = $state.raw<Voyage | null>(null)
  horsLigne = $state(false)
  gardeAt = $state('')
  calcul = $state<'' | 'en_cours'>('')
  erreurCalcul = $state('')
  enCours = $state(false)
  gardes = $state.raw<EntreeIndex[]>([])
  apercus = $state.raw<Record<string, VoyageGarde>>({})
  hebergements = $state.raw<{ cle: string; liste: Hebergement[]; maj_at: string | null; erreur: string } | null>(null)
  vehiculeDefaut = $state('')
  brouillons: Record<string, { choix: string[]; message: string }> = $state({})
  private tour = 0

  constructor(private api: Api = voyagesApi, private fabrique: (compte: string) => Depot = depotPour) {}

  async demarrer(compte: string) {
    if (!compte || this.compte === compte) return
    const index = lireIndex()
    if (index && index.compte !== compte) {
      await this.fabrique(index.compte).effacer()
      ecrireIndex(null)
    }
    this.compte = compte
    this.depot = this.fabrique(compte)
    this.gardes = lireIndex()?.voyages ?? []
    try { this.vehiculeDefaut = localStorage.getItem(`${CLE_VEHICULE}-${compte}`) ?? '' } catch { this.vehiculeDefaut = '' }
  }

  reinitialiser() {
    this.compte = ''
    this.liste = []
    this.listeChargee = false
    this.vehicules = []
    this.ouvert = null
    this.hebergements = null
    this.gardes = []
    this.apercus = {}
    this.brouillons = {}
    this.calcul = ''
    this.tour++
  }

  choisirVehiculeDefaut(id: string) {
    this.vehiculeDefaut = id
    try {
      if (id) localStorage.setItem(`${CLE_VEHICULE}-${this.compte}`, id)
      else localStorage.removeItem(`${CLE_VEHICULE}-${this.compte}`)
    } catch { }
  }

  async chargerListe() {
    try {
      this.liste = await this.api.liste()
      this.listeChargee = true
    } finally {
      const tous = await this.depot.tous()
      this.apercus = Object.fromEntries(tous.map((v) => [v.id, v]))
    }
  }

  async chargerVehicules() {
    this.vehicules = await this.api.vehicules()
  }

  async garder(v: Voyage | VoyagePartage, recu?: Pick<EntreeIndex, 'message' | 'de'>) {
    if (!v.calcul || !this.compte) return
    const garde_at = new Date().toISOString()
    await this.depot.enregistrer({ ...v, garde_at })
    const index = indexAvec(lireIndex(), this.compte, { id: v.id, titre: v.titre, garde_at, ...(recu ? { partage: true, ...recu } : {}) })
    ecrireIndex(index)
    this.gardes = index.voyages
  }

  async oublier(id: string) {
    await this.depot.supprimer(id)
    const index = indexSans(lireIndex(), id)
    ecrireIndex(index)
    this.gardes = index?.voyages ?? []
  }

  async ouvrir(id: string) {
    if (this.ouvert?.id !== id) { this.ouvert = null; this.hebergements = null; this.erreurCalcul = ''; this.calcul = ''; this.tour++ }
    try {
      const v = await this.api.lire(id)
      this.ouvert = v
      this.horsLigne = false
      if (v.calcul && !v.calcul_perime) void this.garder(v)
      void this.nommer(v)
    } catch (e) {
      if (!estPanne(e)) throw e
      const g = await this.depot.lire(id)
      if (!g || 'lecture_seule' in g) throw e
      const { garde_at, ...v } = g
      this.ouvert = v as Voyage
      this.gardeAt = garde_at
      this.horsLigne = true
    }
  }

  private async nommer(v: Voyage) {
    if (!v.calcul) return
    const calcul = await nommerNuits(v.calcul)
    if (calcul === v.calcul || this.ouvert?.calcul !== v.calcul) return
    this.ouvert = { ...this.ouvert, calcul }
    if (!this.ouvert.calcul_perime) await this.garder(this.ouvert)
  }

  async lireGarde(id: string): Promise<VoyageGarde | null> {
    return this.depot.lire(id)
  }

  async creer(titre: string, etapes?: EtapeEntree[]): Promise<Voyage> {
    const vehicule = this.vehiculeDefaut && this.vehicules.some((v) => v.id === this.vehiculeDefaut) ? this.vehiculeDefaut : (this.vehicules[0]?.id ?? null)
    const v = await this.api.creer({ titre, vehicule_id: vehicule, ...(etapes ? { etapes } : {}) })
    this.ouvert = v
    this.liste = [{ id: v.id, titre: v.titre, depart_at: null, updated_at: v.updated_at, calcule_at: null, resume: null }, ...this.liste]
    return v
  }

  async renommer(id: string, titre: string) {
    const v = await this.api.modifier(id, { titre })
    if (this.ouvert?.id === id) this.ouvert = v
    this.liste = this.liste.map((r) => (r.id === id ? { ...r, titre: v.titre, updated_at: v.updated_at } : r))
  }

  async supprimer(id: string) {
    await this.api.supprimer(id)
    this.liste = this.liste.filter((v) => v.id !== id)
    if (this.ouvert?.id === id) this.ouvert = null
    await this.oublier(id)
  }

  private async apres(v: Voyage, recalculer: boolean) {
    const titre = titreAuto(v)
    if (titre) v = await this.api.modifier(v.id, { titre }).catch(() => v)
    this.ouvert = v
    this.liste = this.liste.map((r) => (r.id === v.id ? { ...r, titre: v.titre, updated_at: v.updated_at } : r))
    if (recalculer && !manques(v.etapes.map(versEntree)).length) void this.calculer()
  }

  private async ecrire(faire: (id: string) => Promise<Voyage>, recalculer = true) {
    const id = this.ouvert?.id
    if (!id) return
    this.enCours = true
    try { await this.apres(await faire(id), recalculer) } finally { this.enCours = false }
  }

  modifier = (p: PatchVoyage) => this.ecrire((id) => this.api.modifier(id, p), p.titre === undefined || Object.keys(p).length > 1)
  remplacerEtapes = (etapes: EtapeEntree[]) => this.ecrire((id) => this.api.remplacerEtapes(id, etapes))
  modifierEtape = (eid: string, p: PatchEtape) => this.ecrire((id) => this.api.modifierEtape(id, eid, p))

  async calculer() {
    const v = this.ouvert
    if (!v) return
    const tour = ++this.tour
    this.calcul = 'en_cours'
    this.erreurCalcul = ''
    try {
      const calcul = await nommerNuits(await this.api.calculer(v.id))
      if (tour !== this.tour || this.ouvert?.id !== v.id) return
      const maj = { ...this.ouvert, calcul, calcul_perime: false }
      this.ouvert = maj
      const premier = calcul.jours[0]
      this.liste = this.liste.map((r) => (r.id === v.id ? { ...r, calcule_at: calcul.calcule_at, depart_at: premier?.depart.heure ?? r.depart_at, resume: { jours: calcul.jours.length, distance_m: calcul.totaux.distance_m, duree_conduite_s: calcul.totaux.duree_conduite_s, total_cents: calcul.totaux.total_cents, fin_at: calcul.jours.at(-1)?.arrivee.heure, apercu: calcul.apercu } } : r))
      await this.garder(maj)
    } catch (e) {
      if (tour === this.tour) this.erreurCalcul = messageCalcul(e)
    } finally {
      if (tour === this.tour) this.calcul = ''
    }
  }

  async chercherHebergements(p: Position, rayonKm: number) {
    const cle = `${p.lat.toFixed(4)},${p.lon.toFixed(4)},${rayonKm}`
    if (this.hebergements?.cle === cle && !this.hebergements.erreur) return
    this.hebergements = { cle, liste: [], maj_at: null, erreur: '' }
    try {
      const r = await this.api.hebergements(p, rayonKm)
      if (this.hebergements?.cle === cle) this.hebergements = { cle, liste: r.hebergements, maj_at: r.maj_at, erreur: '' }
    } catch (e) {
      if (this.hebergements?.cle === cle) this.hebergements = { cle, liste: [], maj_at: null, erreur: messageOf(e, 'Impossible de lire les hébergements pour le moment.') }
    }
  }

  async enregistrerVehicule(v: VehiculeEntree, id?: string): Promise<Vehicule> {
    const r = id ? await this.api.modifierVehicule(id, v) : await this.api.creerVehicule(v)
    this.vehicules = id ? this.vehicules.map((x) => (x.id === id ? r : x)) : [...this.vehicules, r]
    return r
  }

  async supprimerVehicule(id: string) {
    await this.api.supprimerVehicule(id)
    this.vehicules = this.vehicules.filter((x) => x.id !== id)
    if (this.vehiculeDefaut === id) this.choisirVehiculeDefaut('')
  }

  async partage(id: string, message: string): Promise<VoyagePartage> {
    try {
      const lu = await this.api.partage(id, message)
      const v = lu.calcul ? { ...lu, calcul: await nommerNuits(lu.calcul) } : lu
      void this.garder(v, { message, de: v.proprietaire })
      return v
    } catch (e) {
      if (!estPanne(e)) throw e
      const g = await this.depot.lire(id)
      if (!g || !('lecture_seule' in g)) throw e
      const { garde_at: _, ...v } = g
      return v as VoyagePartage
    }
  }
}

export function messageCalcul(e: unknown): string {
  if (e instanceof ApiError && (e.code === 'timeout' || e.status === 504)) return 'Le calcul a pris trop de temps : réessaie dans un moment.'
  if (horsReseau(e)) return typeof navigator !== 'undefined' && navigator.onLine === false ? 'Pas de réseau : réessaie une fois reconnecté.' : 'Le serveur n’a pas pu être joint : réessaie dans un moment.'
  if (!(e instanceof ApiError)) return 'Le calcul a échoué.'
  if (e.code === 'no_route') return 'Aucun itinéraire trouvé entre ces étapes.'
  if (e.code === 'no_routing') return 'Le calcul d’itinéraire n’est pas disponible sur ce serveur.'
  if (e.code === 'routing_unavailable') return 'Le calcul d’itinéraire ne répond pas, réessaie dans un moment.'
  if (e.code === 'too_many_requests') return 'Trop de calculs d’affilée : patiente une minute.'
  if (e.code === 'invalid_steps') return e.message || 'Le voyage est incomplet.'
  return e.message || 'Le calcul a échoué.'
}

export const voyages = new EtatVoyages()
