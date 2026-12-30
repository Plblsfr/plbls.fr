import { requestAt } from '../../socle/http'
import { config } from '../../socle/lib/config'

export const ESCALE_URL = config.escaleUrl
export const escaleOn = () => !!ESCALE_URL

export interface EscaleMe { sub: string; name: string; email: string; permissions: { access: boolean } }

export type Carburant = 'gazole' | 'sp95' | 'sp98' | 'e10' | 'e85' | 'gplc'
export type TypeEtape = 'depart' | 'arret' | 'passage' | 'nuit' | 'destination'
export type RaisonNuit = 'heure_limite' | 'duree_conduite' | 'distance' | 'point_manuel' | 'aucune_limite' | 'fixee'
export type StatutPeage = 'exact' | 'estime' | 'aucun' | 'manuel'
export type SourcePrix = 'trajet' | 'national' | 'manuel' | 'aucune'

import type { Position } from '../../socle/carte/geo'
export type { Position }

export interface VehiculeEntree { nom: string; carburant: Carburant; conso_l_100: number; autonomie_km: number; classe_peage: number }
export interface Vehicule extends VehiculeEntree { id: string }

export interface ReglesNuit { heure_limite: string | null; conduite_max_min: number | null; distance_max_km: number | null; point: Position | null; rayon_km: number; reprise: string }
export interface Hotel { prix_nuit_cents: number | null; nuits: number; lien: string }
export interface Options { eviter_peages: boolean; eviter_autoroutes: boolean; eviter_ferries: boolean }
export interface HebergementChoisi { id: string; nom: string; site_web: string }

export interface EtapeEntree {
  id?: string
  type: TypeEtape
  nom: string
  lat: number | null
  lon: number | null
  depart_at?: string | null
  duree_min?: number | null
  nuit?: ReglesNuit
  hotel?: Hotel
  options?: Options
  peage_manuel_cents?: number | null
}

export interface Etape extends EtapeEntree {
  id: string
  position: number
  nuit: ReglesNuit
  hotel: Hotel
  options: Options
  hebergement: HebergementChoisi | null
  fixee: boolean
}

export interface Pauses { actives: boolean; toutes_min: number; duree_min: number }

export interface ResumeCalcul { jours: number; distance_m: number; duree_conduite_s: number; total_cents: number; fin_at?: string | null; apercu?: string }
export interface VoyageResume { id: string; titre: string; depart_at: string | null; updated_at: string; calcule_at: string | null; resume: ResumeCalcul | null; lieux?: string[] }

export interface PointJour { etape_id: string; nom: string; lat: number; lon: number; heure: string }
export interface Passage { etape_id: string; type: 'arret' | 'passage'; nom: string; lat: number; lon: number; km: number; arrivee: string; depart: string }
export interface Pause { lat: number; lon: number; km: number; debut: string; fin: string }
export interface NuitCalculee { etape_id: string; raison: RaisonNuit; lat: number; lon: number; km: number; heure: string; rayon_km: number; fixee: boolean; hebergement: HebergementChoisi | null }
export interface Troncon { entree: string | null; sortie: string | null; km: number; montant_cents: number; statut: 'exact' | 'estime' }
export interface Peage { montant_cents: number; statut: StatutPeage; km_peage: number; troncons: Troncon[]; calcule_cents: number }
export interface CarburantJour { litres: number; prix_litre_mil: number; source: SourcePrix; stations: number; montant_cents: number; conso_l_100?: number; par_defaut?: boolean }
export interface Plein { station_id: number | null; adresse: string; ville: string; lat: number; lon: number; km: number; prix_litre_mil: number | null }
export interface HotelJour { prix_nuit_cents: number | null; nuits: number; montant_cents: number; lien: string }
export interface SansPeage { distance_m: number; duree_conduite_s: number; carburant_cents: number; total_cents: number; ecart_cents: number; ecart_s: number }

export interface Jour {
  index: number
  date: string
  depart: PointJour
  arrivee: PointJour
  distance_m: number
  duree_conduite_s: number
  duree_totale_s: number
  geometrie: string
  grandes_routes: string[]
  passages: Passage[]
  pauses: Pause[]
  nuit: NuitCalculee | null
  options: Options
  peage: Peage
  carburant: CarburantJour | null
  pleins: Plein[]
  hotel: HotelJour | null
  total_cents: number
  sans_peage: SansPeage | null
}

export interface Totaux { distance_m: number; duree_conduite_s: number; peage_cents: number; carburant_cents: number; hotel_cents: number; total_cents: number }

export interface Calcul {
  version: number
  calcule_at: string
  apercu: string
  vehicule: VehiculeEntree | null
  jours: Jour[]
  totaux: Totaux
  donnees: { carburants_maj_at: string | null; peages_maj_at: string | null; hebergements_maj_at: string | null }
}

export interface Voyage {
  id: string
  titre: string
  vehicule_id: string | null
  vehicule: Vehicule | null
  pauses: Pauses
  prix_litre_manuel_mil: number | null
  etapes: Etape[]
  calcul: Calcul | null
  calcul_perime: boolean
  created_at: string
  updated_at: string
}

export interface VoyagePartage extends Omit<Voyage, 'vehicule_id'> { proprietaire: { id: string; pseudo: string }; lecture_seule: true }

export interface Hebergement { id: string; nom: string; categorie: string; adresse: string; commune: string; lat: number; lon: number; site_web: string; telephone: string; distance_km: number }
export interface Hebergements { maj_at: string | null; hebergements: Hebergement[] }

export interface PatchVoyage { titre?: string; vehicule_id?: string | null; pauses?: Pauses; prix_litre_manuel_mil?: number | null }
export interface PatchEtape { hebergement_id?: string | null; hotel?: Hotel; nuit?: ReglesNuit; options?: Options; peage_manuel_cents?: number | null; nom?: string; lat?: number; lon?: number }

const enc = encodeURIComponent
const DELAI_CALCUL = 180_000
const appel = <T>(methode: string, chemin: string, corps?: unknown, delai?: number) => requestAt<T>(ESCALE_URL, methode, chemin, corps, delai ? { delai } : undefined)

export const voyagesApi = {
  me: () => appel<EscaleMe>('GET', '/me'),
  invitationVirage: () => requestAt<{ url: string | null }>(ESCALE_URL, 'GET', '/virage/invitation', undefined, { discret: true }),
  vehicules: () => appel<Vehicule[]>('GET', '/voyages/vehicules'),
  creerVehicule: (v: VehiculeEntree) => appel<Vehicule>('POST', '/voyages/vehicules', v),
  modifierVehicule: (id: string, v: VehiculeEntree) => appel<Vehicule>('PUT', `/voyages/vehicules/${enc(id)}`, v),
  supprimerVehicule: (id: string) => appel<void>('DELETE', `/voyages/vehicules/${enc(id)}`),
  liste: () => appel<VoyageResume[]>('GET', '/voyages'),
  creer: (c: { titre: string; vehicule_id?: string | null; etapes?: EtapeEntree[] }) => appel<Voyage>('POST', '/voyages', c),
  lire: (id: string) => appel<Voyage>('GET', `/voyages/${enc(id)}`),
  modifier: (id: string, p: PatchVoyage) => appel<Voyage>('PATCH', `/voyages/${enc(id)}`, p),
  supprimer: (id: string) => appel<void>('DELETE', `/voyages/${enc(id)}`),
  remplacerEtapes: (id: string, etapes: EtapeEntree[]) => appel<Voyage>('PUT', `/voyages/${enc(id)}/etapes`, { etapes }),
  modifierEtape: (id: string, eid: string, p: PatchEtape) => appel<Voyage>('PATCH', `/voyages/${enc(id)}/etapes/${enc(eid)}`, p),
  calculer: (id: string) => appel<Calcul>('POST', `/voyages/${enc(id)}/calcul`, {}, DELAI_CALCUL),
  hebergements: (p: Position, rayonKm: number) => appel<Hebergements>('GET', `/voyages/hebergements?lat=${p.lat}&lon=${p.lon}&rayon_km=${rayonKm}`),
  partage: (id: string, message: string) => appel<VoyagePartage>('GET', `/voyages/partages/${enc(id)}?message=${enc(message)}`),
}
